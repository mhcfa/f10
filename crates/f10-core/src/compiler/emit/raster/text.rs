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
use crate::compiler::emit::frame::{
    TextRevealCutoff, TextRevealUnit, ValidatedTextCursor, ValidatedTextReveal,
};
use crate::compiler::emit::raster::paint::{RenderTarget, rounded_rect_path, solid_paint};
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

/// Visual span and direction metadata for the logically latest revealed glyph cluster.
#[derive(Clone, Copy)]
struct RevealedClusterEdge {
    range_start: usize,
    range_end: usize,
    min_x: f32,
    max_x: f32,
    is_rtl: bool,
    baseline_y: f32,
    font_size: f32,
    line_top: f32,
    line_bot: f32,
    color: Rgba,
}

/// Optional `TextReveal` filter state passed into `draw_shaped_glyph_run_with_reveal`.
struct GlyphRunRevealContext<'a> {
    cutoff: usize,
    line_top: f32,
    line_bot: f32,
    revealed_intervals: &'a mut Vec<(f32, f32)>,
    latest_cluster: &'a mut Option<RevealedClusterEdge>,
}

/// Borrowed draw arguments for `draw_shaped_glyph_run_inner`.
struct GlyphRunDrawArgs<'a> {
    fonts: &'a FontSet,
    glyph_run: &'a ShapedGlyphRun,
    origin_x: f32,
    origin_y: f32,
    color: Rgba,
}

/// Paints a single `ShapedGlyphRun` at page-space `(origin_x, origin_y)`, always keying
/// `GlyphOutlineCache` at resting `font_size * target.base_scale` to avoid cache churn under scale.
///
/// Returns `Some(base_y_px)` on the axis-aligned unscaled fast path (for pixel-aligned underlines)
/// or `None` when scaled/rotated (caller strokes underlines in page-`pt` space through `page_transform`).
pub(super) fn draw_shaped_glyph_run(
    target: &mut RenderTarget<'_>,
    fonts: &FontSet,
    glyph_cache: &mut GlyphOutlineCache,
    glyph_run: &ShapedGlyphRun,
    origin_x: f32,
    origin_y: f32,
    color: Rgba,
) -> Result<Option<f32>, F10Error> {
    draw_shaped_glyph_run_inner(
        target,
        glyph_cache,
        GlyphRunDrawArgs {
            fonts,
            glyph_run,
            origin_x,
            origin_y,
            color,
        },
        None,
    )
}

fn draw_shaped_glyph_run_inner(
    target: &mut RenderTarget<'_>,
    glyph_cache: &mut GlyphOutlineCache,
    args: GlyphRunDrawArgs<'_>,
    mut reveal: Option<GlyphRunRevealContext<'_>>,
) -> Result<Option<f32>, F10Error> {
    let GlyphRunDrawArgs {
        fonts,
        glyph_run,
        origin_x,
        origin_y,
        color,
    } = args;
    let axis_aligned_unscaled = target.is_axis_aligned_unscaled();
    let ts = target.page_transform();
    let base_scale = target.base_scale;

    let fast_base_y_px = if axis_aligned_unscaled {
        let raw_y = ts.ty + origin_y * base_scale;
        Some(if target.snap_baseline_y {
            raw_y.round()
        } else {
            raw_y
        })
    } else {
        None
    };

    if glyph_run.glyphs.is_empty() || !glyph_run.font_size.is_positive() {
        return Ok(fast_base_y_px);
    }

    let px_size = glyph_run.font_size.get() * base_scale;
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
    let inv_base = 1.0 / base_scale;
    let mut cur_x = origin_x;
    let mut local_x = glyph_run.x.get();

    for g in &glyph_run.glyphs {
        let adv = g.x_advance.get();
        let revealed = match reveal.as_ref() {
            Some(ctx) => g.text_range.start < ctx.cutoff,
            None => true,
        };

        if revealed {
            if let Some(path) = glyph_cache.get_or_build_outline(fonts, instance_id, g.id)? {
                let glyph_ts = if let Some(base_y_px) = fast_base_y_px {
                    let gx_px = ts.tx + (cur_x + g.x_offset.get()) * base_scale;
                    let gy_px = base_y_px + g.y_offset.get() * base_scale;
                    Transform::from_translate(gx_px, gy_px)
                } else {
                    ts.pre_translate(cur_x + g.x_offset.get(), origin_y + g.y_offset.get())
                        .pre_scale(inv_base, inv_base)
                };
                target.pixmap.fill_path(
                    path,
                    &paint,
                    FillRule::Winding,
                    glyph_ts,
                    target.clips.active(),
                );
            }

            if let Some(ctx) = reveal.as_mut() {
                if adv > 0.0 {
                    ctx.revealed_intervals.push((local_x, local_x + adv));
                }
                if g.text_range.end > g.text_range.start {
                    let g_min_x = cur_x.min(cur_x + adv);
                    let g_max_x = cur_x.max(cur_x + adv);
                    match ctx.latest_cluster.as_mut() {
                        Some(best)
                            if best.range_start == g.text_range.start
                                && best.range_end == g.text_range.end
                                && best.is_rtl == glyph_run.is_rtl =>
                        {
                            best.min_x = best.min_x.min(g_min_x);
                            best.max_x = best.max_x.max(g_max_x);
                        }
                        Some(best)
                            if g.text_range.end > best.range_end
                                || (g.text_range.end == best.range_end
                                    && g.text_range.start > best.range_start) =>
                        {
                            *best = RevealedClusterEdge {
                                range_start: g.text_range.start,
                                range_end: g.text_range.end,
                                min_x: g_min_x,
                                max_x: g_max_x,
                                is_rtl: glyph_run.is_rtl,
                                baseline_y: origin_y,
                                font_size: glyph_run.font_size.get(),
                                line_top: ctx.line_top,
                                line_bot: ctx.line_bot,
                                color,
                            };
                        }
                        Some(_) => {}
                        None => {
                            *ctx.latest_cluster = Some(RevealedClusterEdge {
                                range_start: g.text_range.start,
                                range_end: g.text_range.end,
                                min_x: g_min_x,
                                max_x: g_max_x,
                                is_rtl: glyph_run.is_rtl,
                                baseline_y: origin_y,
                                font_size: glyph_run.font_size.get(),
                                line_top: ctx.line_top,
                                line_bot: ctx.line_bot,
                                color,
                            });
                        }
                    }
                }
            }
        }

        cur_x += adv;
        local_x += adv;
    }

    Ok(fast_base_y_px)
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

fn draw_page_underline(
    target: &mut RenderTarget<'_>,
    x1_pt: f32,
    x2_pt: f32,
    y_pt: f32,
    thickness_pt: f32,
    color: Rgba,
) {
    if !x1_pt.is_finite()
        || !x2_pt.is_finite()
        || !y_pt.is_finite()
        || !thickness_pt.is_finite()
        || thickness_pt <= 0.0
        || x2_pt <= x1_pt
    {
        return;
    }
    let mut pb = PathBuilder::new();
    pb.move_to(x1_pt, y_pt);
    pb.line_to(x2_pt, y_pt);
    let Some(path) = pb.finish() else {
        return;
    };
    let stroke = Stroke {
        width: thickness_pt,
        miter_limit: 10.0,
        line_cap: LineCap::Butt,
        line_join: LineJoin::Miter,
        dash: None,
    };
    let paint = solid_paint(color);
    target.stroke_path_in_page(&path, &paint, &stroke);
}

/// Borrowed underline placement arguments for `draw_underline_segment`.
struct UnderlineDrawArgs<'a> {
    fast_base_y_px: Option<f32>,
    node_x: f32,
    seg_start: f32,
    seg_end: f32,
    origin_y: f32,
    glyph_run: &'a ShapedGlyphRun,
    color: Rgba,
}

fn draw_underline_segment(target: &mut RenderTarget<'_>, args: UnderlineDrawArgs<'_>) {
    let UnderlineDrawArgs {
        fast_base_y_px,
        node_x,
        seg_start,
        seg_end,
        origin_y,
        glyph_run,
        color,
    } = args;
    if seg_end <= seg_start {
        return;
    }
    if let Some(base_y_px) = fast_base_y_px {
        let ts = target.page_transform();
        let scale = target.base_scale;
        draw_pixel_underline(
            target,
            ts.tx + (node_x + seg_start) * scale,
            ts.tx + (node_x + seg_end) * scale,
            base_y_px + glyph_run.underline_offset.get() * scale,
            glyph_run.underline_thickness.get() * scale,
            color,
        );
    } else {
        draw_page_underline(
            target,
            node_x + seg_start,
            node_x + seg_end,
            origin_y + glyph_run.underline_offset.get(),
            glyph_run.underline_thickness.get(),
            color,
        );
    }
}

/// Borrowed request for painting a `ShapedParagraph` with optional `TextReveal`.
pub(super) struct ParagraphDrawRequest<'a> {
    pub fonts: &'a FontSet,
    pub paragraph: &'a ShapedParagraph,
    pub node_x: f32,
    pub node_y: f32,
    pub text_reveal: Option<ValidatedTextReveal>,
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
    paint_paragraph_with_reveal(
        target,
        glyph_cache,
        ParagraphDrawRequest {
            fonts,
            paragraph,
            node_x,
            node_y,
            text_reveal: None,
        },
        resolve_run,
    )
}

pub(super) fn paint_paragraph_with_reveal<F>(
    target: &mut RenderTarget<'_>,
    glyph_cache: &mut GlyphOutlineCache,
    req: ParagraphDrawRequest<'_>,
    resolve_run: F,
) -> Result<(), F10Error>
where
    F: Fn(usize) -> Result<(BoundRunStyle, Option<usize>), F10Error>,
{
    let ParagraphDrawRequest {
        fonts,
        paragraph,
        node_x,
        node_y,
        text_reveal,
    } = req;
    let active_reveal = text_reveal.filter(|tr| !tr.is_resting_identity());
    let resolved_cutoff = active_reveal.map(|tr| resolve_text_reveal_cutoff(paragraph, tr.cutoff));
    let use_reveal_path = match (active_reveal, resolved_cutoff) {
        (Some(tr), Some(cutoff)) => cutoff < paragraph.text.len() || tr.cursor.is_some(),
        _ => false,
    };

    if !use_reveal_path {
        for line in &paragraph.lines {
            for glyph_run in &line.glyph_runs {
                if glyph_run.glyphs.is_empty() || !glyph_run.font_size.is_positive() {
                    continue;
                }

                let run_idx = usize::try_from(glyph_run.run_index).map_err(|_| {
                    F10Error::RasterEmitFailed {
                        reason: format!("glyph run index {} exceeds usize", glyph_run.run_index),
                    }
                })?;
                let (run_style, run_link_index) = resolve_run(run_idx)?;

                let origin_x = node_x + glyph_run.x.get();
                let origin_y = node_y + glyph_run.baseline_y.get();
                let fast_base_y_px = draw_shaped_glyph_run(
                    target,
                    fonts,
                    glyph_cache,
                    glyph_run,
                    origin_x,
                    origin_y,
                    run_style.color,
                )?;

                if run_style.underline && glyph_run.underline_thickness.is_positive() {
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
                            draw_underline_segment(
                                target,
                                UnderlineDrawArgs {
                                    fast_base_y_px,
                                    node_x,
                                    seg_start,
                                    seg_end,
                                    origin_y,
                                    glyph_run,
                                    color: run_style.color,
                                },
                            );
                        }
                    } else {
                        draw_underline_segment(
                            target,
                            UnderlineDrawArgs {
                                fast_base_y_px,
                                node_x,
                                seg_start: run_start,
                                seg_end: run_end,
                                origin_y,
                                glyph_run,
                                color: run_style.color,
                            },
                        );
                    }
                }
            }
        }
        return Ok(());
    }

    let cutoff = resolved_cutoff.unwrap_or(paragraph.text.len());
    let mut latest_cluster: Option<RevealedClusterEdge> = None;
    let mut revealed_intervals: Vec<(f32, f32)> = Vec::new();
    let mut first_run_info: Option<(f32, Rgba)> = None;

    for line in &paragraph.lines {
        let line_top = node_y + line.top.get();
        let line_bot = line_top + line.height.get();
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
            if first_run_info.is_none() {
                first_run_info = Some((glyph_run.font_size.get(), run_style.color));
            }

            revealed_intervals.clear();
            let fast_base_y_px = draw_shaped_glyph_run_inner(
                target,
                glyph_cache,
                GlyphRunDrawArgs {
                    fonts,
                    glyph_run,
                    origin_x,
                    origin_y,
                    color: run_style.color,
                },
                Some(GlyphRunRevealContext {
                    cutoff,
                    line_top,
                    line_bot,
                    revealed_intervals: &mut revealed_intervals,
                    latest_cluster: &mut latest_cluster,
                }),
            )?;

            if run_style.underline
                && glyph_run.underline_thickness.is_positive()
                && !revealed_intervals.is_empty()
            {
                let coalesced = coalesce_intervals(&mut revealed_intervals);
                if let Some(link_idx) = run_link_index {
                    for span in &line.link_spans {
                        if usize::try_from(span.link_index).ok() != Some(link_idx) {
                            continue;
                        }
                        let span_start = span.rect.x().get();
                        let span_end = span_start + span.rect.width().get();
                        for &(seg_a, seg_b) in &coalesced {
                            let seg_start = seg_a.max(span_start);
                            let seg_end = seg_b.min(span_end);
                            draw_underline_segment(
                                target,
                                UnderlineDrawArgs {
                                    fast_base_y_px,
                                    node_x,
                                    seg_start,
                                    seg_end,
                                    origin_y,
                                    glyph_run,
                                    color: run_style.color,
                                },
                            );
                        }
                    }
                } else {
                    for &(seg_start, seg_end) in &coalesced {
                        draw_underline_segment(
                            target,
                            UnderlineDrawArgs {
                                fast_base_y_px,
                                node_x,
                                seg_start,
                                seg_end,
                                origin_y,
                                glyph_run,
                                color: run_style.color,
                            },
                        );
                    }
                }
            }
        }
    }

    if let Some(tr) = active_reveal
        && let Some(cursor) = tr.cursor
    {
        paint_text_cursor(
            target,
            paragraph,
            node_x,
            node_y,
            cursor,
            latest_cluster,
            first_run_info,
        );
    }

    Ok(())
}

fn paint_text_cursor(
    target: &mut RenderTarget<'_>,
    paragraph: &ShapedParagraph,
    node_x: f32,
    node_y: f32,
    cursor: ValidatedTextCursor,
    latest_cluster: Option<RevealedClusterEdge>,
    first_run_info: Option<(f32, Rgba)>,
) {
    if cursor.opacity <= 0.0 || paragraph.lines.is_empty() || paragraph.text.is_empty() {
        return;
    }

    let w = cursor.width;
    let (cx, baseline_y, run_size, line_top, line_bot, default_color) =
        if let Some(edge) = latest_cluster {
            let x = if edge.is_rtl {
                edge.min_x - w
            } else {
                edge.max_x
            };
            (
                x,
                edge.baseline_y,
                edge.font_size,
                edge.line_top,
                edge.line_bot,
                edge.color,
            )
        } else {
            let Some(line0) = paragraph.lines.first() else {
                return;
            };
            let line_top = node_y + line0.top.get();
            let line_bot = line_top + line0.height.get();
            let baseline_y = node_y + line0.baseline.get();
            let (run_size, default_color) = first_run_info.unwrap_or((
                line0.height.get() * 0.75,
                Rgba {
                    r: 0,
                    g: 0,
                    b: 0,
                    a: 255,
                },
            ));
            let x = if paragraph.is_rtl {
                node_x + line0.offset_x.get() + line0.advance.get() - w
            } else {
                node_x + line0.offset_x.get()
            };
            (x, baseline_y, run_size, line_top, line_bot, default_color)
        };

    let y0 = (baseline_y - run_size * 0.85).clamp(line_top, line_bot);
    let y1 = (baseline_y + run_size * 0.2).clamp(line_top, line_bot);
    let ch = y1 - y0;
    if ch <= 0.0 {
        return;
    }

    let base_color = cursor.color.unwrap_or(default_color);
    let alpha = (f32::from(base_color.a) * cursor.opacity)
        .round()
        .clamp(0.0, 255.0) as u8;
    if alpha == 0 {
        return;
    }
    let cursor_rgba = Rgba {
        r: base_color.r,
        g: base_color.g,
        b: base_color.b,
        a: alpha,
    };
    if let Some(path) = rounded_rect_path(cx, y0, w, ch, 0.0) {
        let paint = solid_paint(cursor_rgba);
        target.fill_path_in_page(&path, &paint, FillRule::Winding);
    }
}

fn coalesce_intervals(raw: &mut [(f32, f32)]) -> Vec<(f32, f32)> {
    raw.sort_by(|a, b| a.0.total_cmp(&b.0).then_with(|| a.1.total_cmp(&b.1)));
    let mut merged: Vec<(f32, f32)> = Vec::with_capacity(raw.len());
    for &(a, b) in raw.iter() {
        if b <= a {
            continue;
        }
        if let Some(last) = merged.last_mut()
            && a <= last.1 + 1e-3
        {
            last.1 = last.1.max(b);
        } else {
            merged.push((a, b));
        }
    }
    merged
}

/// Resolves `TextRevealCutoff` to a logical UTF-8 byte cutoff aligned to cluster boundaries.
pub(super) fn resolve_text_reveal_cutoff(
    paragraph: &ShapedParagraph,
    cutoff: TextRevealCutoff,
) -> usize {
    let text_len = paragraph.text.len();
    if text_len == 0 {
        return 0;
    }

    let mut clusters: Vec<(usize, usize)> = Vec::new();
    for line in &paragraph.lines {
        for run in &line.glyph_runs {
            for g in &run.glyphs {
                if g.text_range.end > g.text_range.start {
                    clusters.push((g.text_range.start, g.text_range.end));
                }
            }
        }
    }
    clusters.sort_unstable();
    clusters.dedup();

    let raw_cutoff = match cutoff {
        TextRevealCutoff::ByteOffset { bytes } => bytes.min(text_len),
        TextRevealCutoff::Progress { progress, unit } => {
            if progress <= 0.0 {
                return 0;
            }
            if progress >= 1.0 {
                return text_len;
            }
            match unit {
                TextRevealUnit::Char => {
                    let n = clusters.len();
                    if n == 0 {
                        0
                    } else {
                        let k = ((f64::from(progress) * (n as f64)).floor() as usize).min(n);
                        if k == 0 { 0 } else { clusters[k - 1].1 }
                    }
                }
                TextRevealUnit::Word => {
                    let word_ends = compute_word_end_offsets(&paragraph.text);
                    let n = word_ends.len();
                    if n == 0 {
                        0
                    } else {
                        let k = ((f64::from(progress) * (n as f64)).floor() as usize).min(n);
                        if k == 0 { 0 } else { word_ends[k - 1] }
                    }
                }
                TextRevealUnit::Line => {
                    let n = paragraph.lines.len();
                    if n == 0 {
                        0
                    } else {
                        let k = ((f64::from(progress) * (n as f64)).floor() as usize).min(n);
                        if k == 0 {
                            0
                        } else {
                            paragraph.lines[k - 1].text_range.end
                        }
                    }
                }
            }
        }
    };

    snap_cutoff_to_cluster(&paragraph.text, &clusters, raw_cutoff)
}

fn snap_cutoff_to_cluster(text: &str, clusters: &[(usize, usize)], raw: usize) -> usize {
    if raw == 0 || raw >= text.len() {
        return raw.min(text.len());
    }
    let mut snapped = raw;
    for &(c_start, c_end) in clusters {
        if c_start < snapped && snapped < c_end {
            snapped = snapped.max(c_end);
        }
    }
    while snapped < text.len() && !text.is_char_boundary(snapped) {
        snapped += 1;
    }
    snapped.min(text.len())
}

fn compute_word_end_offsets(text: &str) -> Vec<usize> {
    let mut ends = Vec::new();
    let mut in_word = false;
    for (idx, ch) in text.char_indices() {
        let end = idx + ch.len_utf8();
        if ch.is_whitespace() {
            if in_word {
                ends.push(idx);
                in_word = false;
            }
        } else if is_cjk_or_kana_or_hangul(ch) {
            if in_word {
                ends.push(idx);
                in_word = false;
            }
            ends.push(end);
        } else {
            in_word = true;
        }
    }
    if in_word {
        ends.push(text.len());
    }
    ends
}

fn is_cjk_or_kana_or_hangul(ch: char) -> bool {
    let cp = u32::from(ch);
    matches!(
        cp,
        0x4E00..=0x9FFF
            | 0x3400..=0x4DBF
            | 0xF900..=0xFAFF
            | 0x20000..=0x2FA1F
            | 0x3040..=0x309F
            | 0x30A0..=0x30FF
            | 0x1100..=0x11FF
            | 0xAC00..=0xD7AF
    )
}
