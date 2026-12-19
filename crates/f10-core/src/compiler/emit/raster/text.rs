//! Raster typography engine: `skrifa 0.49` `SmoothMode::Light` hinted glyph outline extraction,
//! 2-level per-session `GlyphOutlineCache`, baseline Y pixel snapping, and link-clipped underlines.

use std::fmt;
use std::hash::{Hash, Hasher};

use indexmap::{Equivalent, IndexMap};
use skrifa::instance::{Location, Size};
use skrifa::outline::{
    DrawSettings, Engine, HintingInstance, HintingOptions, OutlinePen, SmoothMode, Target,
};
use skrifa::{FontRef, GlyphId, MetadataProvider as _, Tag};
use tiny_skia::{FillRule, LineCap, LineJoin, Path, PathBuilder, Stroke, Transform};

use crate::compiler::bind::BoundRunStyle;
use crate::compiler::emit::raster::paint::{RenderTarget, solid_paint};
use crate::error::F10Error;
use crate::fonts::{FontSet, FontVariationCoord};
use crate::id::FontBlobId;
use crate::spec::Rgba;
use crate::text::{ShapedGlyphRun, ShapedParagraph};

/// `skrifa::outline::OutlinePen` flipping y-up font coordinates into `tiny-skia` y-down paths.
struct SkiaPen {
    pb: PathBuilder,
}

impl SkiaPen {
    fn new() -> Self {
        Self {
            pb: PathBuilder::new(),
        }
    }

    fn finish(self) -> Option<Path> {
        self.pb.finish()
    }
}

impl OutlinePen for SkiaPen {
    fn move_to(&mut self, x: f32, y: f32) {
        self.pb.move_to(x, -y);
    }

    fn line_to(&mut self, x: f32, y: f32) {
        self.pb.line_to(x, -y);
    }

    fn quad_to(&mut self, cx0: f32, cy0: f32, x: f32, y: f32) {
        self.pb.quad_to(cx0, -cy0, x, -y);
    }

    fn curve_to(&mut self, cx0: f32, cy0: f32, cx1: f32, cy1: f32, x: f32, y: f32) {
        self.pb.cubic_to(cx0, -cy0, cx1, -cy1, x, -y);
    }

    fn close(&mut self) {
        self.pb.close();
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct GlyphInstanceKey {
    blob_id: FontBlobId,
    face_index: u32,
    px_size_bits: u32,
    variations: Vec<FontVariationCoord>,
}

impl Hash for GlyphInstanceKey {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.blob_id.hash(state);
        self.face_index.hash(state);
        self.px_size_bits.hash(state);
        self.variations.as_slice().hash(state);
    }
}

struct GlyphInstanceLookup<'a> {
    blob_id: FontBlobId,
    face_index: u32,
    px_size_bits: u32,
    variations: &'a [FontVariationCoord],
}

impl Hash for GlyphInstanceLookup<'_> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.blob_id.hash(state);
        self.face_index.hash(state);
        self.px_size_bits.hash(state);
        self.variations.hash(state);
    }
}

impl Equivalent<GlyphInstanceKey> for GlyphInstanceLookup<'_> {
    fn equivalent(&self, key: &GlyphInstanceKey) -> bool {
        self.blob_id == key.blob_id
            && self.face_index == key.face_index
            && self.px_size_bits == key.px_size_bits
            && self.variations == key.variations.as_slice()
    }
}

struct CachedGlyphInstance {
    id: u32,
    px_size: f32,
    location: Location,
    hinting: Option<HintingInstance>,
}

/// 2-level per-session glyph outline cache (`Send + Sync + 'static`).
///
/// Level 1 maps `(FontBlobId, face_index, px_size_bits, variations)` to a dense `u32` `instance_id`
/// holding `(Location, Option<HintingInstance>)`; Level 2 maps the 8-byte `Copy` key
/// `(instance_id, glyph_id)` to the extracted `Option<tiny_skia::Path>`.
#[derive(Default)]
pub(super) struct GlyphOutlineCache {
    instances: IndexMap<GlyphInstanceKey, CachedGlyphInstance>,
    outlines: IndexMap<(u32, u32), Option<Path>>,
}

impl fmt::Debug for GlyphOutlineCache {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("GlyphOutlineCache")
            .field("instance_count", &self.instances.len())
            .field("outline_count", &self.outlines.len())
            .finish()
    }
}

impl GlyphOutlineCache {
    pub(super) fn new() -> Self {
        Self {
            instances: IndexMap::new(),
            outlines: IndexMap::new(),
        }
    }

    #[cfg(test)]
    pub(super) fn instance_count(&self) -> usize {
        self.instances.len()
    }

    #[cfg(test)]
    pub(super) fn outline_count(&self) -> usize {
        self.outlines.len()
    }

    #[cfg(test)]
    pub(super) fn resolve_instance_for_test(
        &mut self,
        fonts: &FontSet,
        blob_id: FontBlobId,
        face_index: u32,
        px_size: f32,
        variations: &[FontVariationCoord],
    ) -> Result<u32, F10Error> {
        self.resolve_instance(fonts, blob_id, face_index, px_size, variations)
    }

    #[cfg(test)]
    pub(super) fn get_or_build_outline_for_test(
        &mut self,
        fonts: &FontSet,
        instance_id: u32,
        glyph_id: u32,
    ) -> Result<Option<&Path>, F10Error> {
        self.get_or_build_outline(fonts, instance_id, glyph_id)
    }

    fn resolve_instance(
        &mut self,
        fonts: &FontSet,
        blob_id: FontBlobId,
        face_index: u32,
        px_size: f32,
        variations: &[FontVariationCoord],
    ) -> Result<u32, F10Error> {
        let normalized_px = if px_size == 0.0 { 0.0 } else { px_size };
        let px_size_bits = normalized_px.to_bits();
        let lookup = GlyphInstanceLookup {
            blob_id,
            face_index,
            px_size_bits,
            variations,
        };
        if let Some(entry) = self.instances.get(&lookup) {
            return Ok(entry.id);
        }

        let Some(bytes) = fonts.blob_bytes(blob_id) else {
            return Err(F10Error::RasterEmitFailed {
                reason: format!("missing font blob {blob_id} during rasterization"),
            });
        };
        let font_ref =
            FontRef::from_index(bytes, face_index).map_err(|err| F10Error::RasterEmitFailed {
                reason: format!("failed to parse font blob {blob_id} face {face_index}: {err}"),
            })?;

        let location = if variations.is_empty() {
            Location::default()
        } else {
            font_ref.axes().location(
                variations
                    .iter()
                    .map(|coord| (Tag::new(&coord.tag), coord.value())),
            )
        };

        let outlines = font_ref.outline_glyphs();
        let hinting = HintingInstance::new(
            &outlines,
            Size::new(normalized_px),
            &location,
            HintingOptions {
                engine: Engine::AutoFallback,
                target: Target::Smooth {
                    mode: SmoothMode::Light,
                    symmetric_rendering: true,
                    preserve_linear_metrics: true,
                },
            },
        )
        .ok();

        let id = u32::try_from(self.instances.len()).map_err(|_| F10Error::RasterEmitFailed {
            reason: "glyph instance cache capacity exceeded".to_owned(),
        })?;
        self.instances.insert(
            GlyphInstanceKey {
                blob_id,
                face_index,
                px_size_bits,
                variations: variations.to_vec(),
            },
            CachedGlyphInstance {
                id,
                px_size: normalized_px,
                location,
                hinting,
            },
        );
        Ok(id)
    }

    fn get_or_build_outline(
        &mut self,
        fonts: &FontSet,
        instance_id: u32,
        glyph_id: u32,
    ) -> Result<Option<&Path>, F10Error> {
        let key = (instance_id, glyph_id);
        if self.outlines.contains_key(&key) {
            return Ok(self.outlines.get(&key).and_then(Option::as_ref));
        }

        let Some((inst_key, inst)) = self.instances.get_index(instance_id as usize) else {
            return Err(F10Error::RasterEmitFailed {
                reason: format!("missing cached glyph instance {instance_id}"),
            });
        };
        let Some(bytes) = fonts.blob_bytes(inst_key.blob_id) else {
            return Err(F10Error::RasterEmitFailed {
                reason: format!(
                    "missing font blob {} during glyph extraction",
                    inst_key.blob_id
                ),
            });
        };
        let font_ref = FontRef::from_index(bytes, inst_key.face_index).map_err(|err| {
            F10Error::RasterEmitFailed {
                reason: format!(
                    "failed to parse font blob {} face {}: {err}",
                    inst_key.blob_id, inst_key.face_index
                ),
            }
        })?;

        let outlines = font_ref.outline_glyphs();
        let path = if let Some(glyph) = outlines.get(GlyphId::new(glyph_id)) {
            let hinted_path = if let Some(hinting) = &inst.hinting {
                let mut pen = SkiaPen::new();
                if glyph
                    .draw(DrawSettings::hinted(hinting, false), &mut pen)
                    .is_ok()
                {
                    Some(pen.finish())
                } else {
                    None
                }
            } else {
                None
            };
            if let Some(path) = hinted_path {
                path
            } else {
                let mut pen = SkiaPen::new();
                glyph
                    .draw(
                        DrawSettings::unhinted(Size::new(inst.px_size), &inst.location),
                        &mut pen,
                    )
                    .map_err(|err| F10Error::RasterEmitFailed {
                        reason: format!(
                            "failed to extract glyph {glyph_id} outline from font blob {} face {}: {err}",
                            inst_key.blob_id, inst_key.face_index
                        ),
                    })?;
                pen.finish()
            }
        } else {
            None
        };

        self.outlines.insert(key, path);
        Ok(self.outlines.get(&key).and_then(Option::as_ref))
    }
}

/// Paints a single `ShapedGlyphRun` at page-space `(origin_x, origin_y)` with baseline Y snapped
/// to nearest integer pixel, returning the snapped `base_y_px` for aligned underline positioning.
pub(super) fn draw_shaped_glyph_run(
    target: &mut RenderTarget<'_>,
    fonts: &FontSet,
    glyph_cache: &mut GlyphOutlineCache,
    glyph_run: &ShapedGlyphRun,
    origin_x: f32,
    origin_y: f32,
    color: Rgba,
) -> Result<f32, F10Error> {
    let sx = target.scale;
    let sy = target.scale;
    let base_y_px = (target.offset_y + origin_y * sy).round();

    if glyph_run.glyphs.is_empty() || !glyph_run.font_size.is_positive() {
        return Ok(base_y_px);
    }

    let px_size = glyph_run.font_size.get() * sy;
    if !px_size.is_finite() || px_size <= 0.0 || !origin_x.is_finite() || !origin_y.is_finite() {
        return Err(F10Error::RasterEmitFailed {
            reason: format!("invalid glyph run geometry ({origin_x}, {origin_y}, px={px_size})"),
        });
    }

    let instance_id = glyph_cache.resolve_instance(
        fonts,
        glyph_run.blob_id,
        glyph_run.face_index,
        px_size,
        &glyph_run.variations,
    )?;

    let paint = solid_paint(color);
    let mut cur_x = origin_x;
    for g in &glyph_run.glyphs {
        let gx_px = target.offset_x + (cur_x + g.x_offset.get()) * sx;
        let gy_px = base_y_px + g.y_offset.get() * sy;
        if let Some(path) = glyph_cache.get_or_build_outline(fonts, instance_id, g.id)? {
            target.pixmap.fill_path(
                path,
                &paint,
                FillRule::Winding,
                Transform::from_translate(gx_px, gy_px),
                target.clips.active(),
            );
        }
        cur_x += g.x_advance.get();
    }

    Ok(base_y_px)
}

fn draw_pixel_underline(
    target: &mut RenderTarget<'_>,
    x1_px: f32,
    x2_px: f32,
    y_px: f32,
    thickness_px: f32,
    color: Rgba,
) {
    if !x1_px.is_finite()
        || !x2_px.is_finite()
        || !y_px.is_finite()
        || !thickness_px.is_finite()
        || thickness_px <= 0.0
        || x2_px <= x1_px
    {
        return;
    }
    let mut pb = PathBuilder::new();
    pb.move_to(x1_px, y_px);
    pb.line_to(x2_px, y_px);
    let Some(path) = pb.finish() else {
        return;
    };
    let stroke = Stroke {
        width: thickness_px,
        miter_limit: 10.0,
        line_cap: LineCap::Butt,
        line_join: LineJoin::Miter,
        dash: None,
    };
    let paint = solid_paint(color);
    target.pixmap.stroke_path(
        &path,
        &paint,
        &stroke,
        Transform::identity(),
        target.clips.active(),
    );
}

/// Paints a `ShapedParagraph` at page-space `(node_x, node_y)` with exact `emit_pdf` underline
/// and `line.link_spans` clipping parity.
pub(super) fn paint_paragraph<F>(
    target: &mut RenderTarget<'_>,
    fonts: &FontSet,
    glyph_cache: &mut GlyphOutlineCache,
    paragraph: &ShapedParagraph,
    node_x: f32,
    node_y: f32,
    resolve_run: F,
) -> Result<(), F10Error>
where
    F: Fn(usize) -> Result<(BoundRunStyle, Option<usize>), F10Error>,
{
    let sx = target.scale;
    let sy = target.scale;

    for line in &paragraph.lines {
        for glyph_run in &line.glyph_runs {
            if glyph_run.glyphs.is_empty() || !glyph_run.font_size.is_positive() {
                continue;
            }

            let run_idx =
                usize::try_from(glyph_run.run_index).map_err(|_| F10Error::RasterEmitFailed {
                    reason: format!("glyph run index {} exceeds usize", glyph_run.run_index),
                })?;
            let (run_style, run_link_index) = resolve_run(run_idx)?;

            let origin_x = node_x + glyph_run.x.get();
            let origin_y = node_y + glyph_run.baseline_y.get();
            let base_y_px = draw_shaped_glyph_run(
                target,
                fonts,
                glyph_cache,
                glyph_run,
                origin_x,
                origin_y,
                run_style.color,
            )?;

            if run_style.underline && glyph_run.underline_thickness.is_positive() {
                let underline_y_px = base_y_px + glyph_run.underline_offset.get() * sy;
                let thickness_px = glyph_run.underline_thickness.get() * sy;
                let run_start = glyph_run.x.get();
                let run_end = run_start + glyph_run.advance.get();
                if let Some(link_idx) = run_link_index {
                    for span in &line.link_spans {
                        if usize::try_from(span.link_index).ok() != Some(link_idx) {
                            continue;
                        }
                        let span_start = span.rect.x().get();
                        let span_end = span_start + span.rect.width().get();
                        let seg_start = run_start.max(span_start);
                        let seg_end = run_end.min(span_end);
                        if seg_end > seg_start {
                            draw_pixel_underline(
                                target,
                                target.offset_x + (node_x + seg_start) * sx,
                                target.offset_x + (node_x + seg_end) * sx,
                                underline_y_px,
                                thickness_px,
                                run_style.color,
                            );
                        }
                    }
                } else if run_end > run_start {
                    draw_pixel_underline(
                        target,
                        target.offset_x + (node_x + run_start) * sx,
                        target.offset_x + (node_x + run_end) * sx,
                        underline_y_px,
                        thickness_px,
                        run_style.color,
                    );
                }
            }
        }
    }

    Ok(())
}
