//! Pass 4 pure-Rust animated & static rasterizer (`RasterSession`, viewport mapping,
//! 12-node traversal with per-target overrides, `SpotlightSpec`, `EmphasisBox`,
//! single-pass vector `CameraSpec`, cross-page transitions, and deterministic RGBA8 / PNG emission).

mod chart;
mod contour;
mod morph;
mod morph_chart;
mod morph_chart_split;
mod morph_diagram;
mod paint;
mod stroke;
#[cfg(feature = "svg")]
mod svg;
mod text;

#[cfg(test)]
mod tests;

use std::hash::{Hash, Hasher};
use std::num::NonZeroU32;
use std::sync::Arc;

use indexmap::{Equivalent, IndexMap, IndexSet};
use tiny_skia::{
    BlendMode, Color, FillRule, FilterQuality, Mask, Paint, PathBuilder, Pixmap, PixmapPaint,
    Rect as SkiaRect, Shader, Transform,
};

use crate::compiler::CompiledInner;
use crate::compiler::bind::table::{BoundTable, BoundTableBorder};
use crate::compiler::bind::{
    BoundBox, BoundBusConnector, BoundConnector, BoundDiagram, BoundDocument, BoundFill,
    BoundImage, BoundList, BoundListMarker, BoundNode, BoundRule, BoundStrokeSide, BoundText,
    ImageAssetId,
};
use crate::compiler::emit::common::{
    clamp_radius, collect_bound_list_items, validate_document_pages, validate_table_shape,
};
use crate::compiler::emit::frame::{
    EmphasisStyle, FrameState, ResolvedTarget, SlideDirection, StrokeReveal, Transform2D,
    TransitionKind, TransitionSpec, ValidatedCamera, ValidatedDiagramOverrides,
    ValidatedEmphasisBox, ValidatedEmphasisRegion, ValidatedFrameState, ValidatedMorphOverrides,
    ValidatedSpotlight, ValidatedTableOverrides, ValidatedTargetOverride, validate_frame_state,
    validate_morph_overrides,
};
use crate::compiler::emit::raster::chart::{
    ChartRasterContext, ensure_chart_preshaped, include_chart_bounds, paint_chart_scene,
};
use crate::compiler::emit::raster::paint::{
    MaskPool, OverrideScope, RasterImageDrawRequest, RenderTarget, arrow_extent_pad,
    build_transform_2d, circle_path, draw_arrowed_segment, draw_line_segment,
    make_effective_page_fill_paint, paint_box_stroke, paint_connector_polyline, paint_page_fill,
    paint_raster_image, paint_rect_fill, premultiply_u8, push_rounded_rect, resolve_anchor_point,
    resolve_emphasis_fill_blend, rounded_rect_path, solid_paint, transform_bbox_corners,
    with_override_scope,
};
#[cfg(feature = "svg")]
use crate::compiler::emit::raster::paint::{SvgImageDrawRequest, paint_svg_image};
use crate::compiler::emit::raster::stroke::{
    ArrowedSegmentRevealArgs, BusConnectorDrawArgs, DashedPathCache, bus_branch_effective_opacity,
    bus_trunk_opacity, draw_revealed_arrowed_segment, draw_revealed_connector_polyline,
    paint_bus_connector_animated, scale_rgba_alpha, stroke_path_with_reveal,
};
#[cfg(feature = "svg")]
use crate::compiler::emit::raster::svg::{AnimatedSvgDrawRequest, paint_animated_svg_image};
use crate::compiler::emit::raster::text::{GlyphOutlineCache, paint_paragraph};
use crate::compiler::emit::{
    MAX_RASTER_CANVAS_BYTES, MAX_RASTER_EDGE_PX, MAX_RASTER_SCALE, RasterFrame, RasterOptions,
    RasterSize,
};
use crate::compiler::ingest::ValidatedGridItems;
use crate::compiler::inspect::chart::{
    ChartEmphasisFilter, PreShapedChartText, resolve_chart_emphasis_bbox, sankey_node_stage_map,
};
use crate::compiler::inspect::{
    PageSelector, list_item_page_rect, resolve_bound_span_paragraph, resolve_page_selector,
};
use crate::compiler::layout::table::{LaidOutTable, LaidOutTableRow};
use crate::compiler::layout::{
    LaidOutConnector, LaidOutDiagram, LaidOutDocument, LaidOutList, LaidOutListItem,
    LaidOutListMarker, LaidOutNodeKind,
};
use crate::error::{EmitTarget, F10Error};
use crate::geometry::{Point, Pt, Rect, Size};
use crate::id::NodeId;
use crate::images::DecodedImagePayload;
#[cfg(feature = "svg")]
use crate::images::{index_svg_elements, svg_element_page_rect};
use crate::spec::{ArrowHead, Direction, ImageFit, StrokeStyle, TextAlign};
use crate::text::{
    OwnedTextShaper, ParagraphSpec, ShapedParagraph, ShapingRun, ShapingRunStyle,
    TextWidthConstraint, extract_span_rects,
};

/// Validated `RasterOptions` produced once when constructing a `RasterSession`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct ValidatedRasterOptions {
    pub(crate) size: RasterSize,
}

/// Resolved page-to-pixel placement geometry within a target `Pixmap`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct ResolvedPageViewport {
    pub scale: f32,
    pub offset_x: f32,
    pub offset_y: f32,
    pub placed_w: f32,
    pub placed_h: f32,
    pub needs_mediabox_clip: bool,
}

/// Maximum number of shaped live-ticking chart label strings retained per `RasterSession`.
pub(super) const MAX_TICK_TEXT_CACHE_ENTRIES: usize = 512;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct TickTextCacheKey {
    pub(super) content: String,
    pub(super) families: Vec<String>,
    pub(super) size_bits: u32,
    pub(super) weight: u16,
    pub(super) italic: bool,
    pub(super) tnum: bool,
}

impl Hash for TickTextCacheKey {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.content.as_str().hash(state);
        self.families.as_slice().hash(state);
        self.size_bits.hash(state);
        self.weight.hash(state);
        self.italic.hash(state);
        self.tnum.hash(state);
    }
}

pub(super) struct TickTextCacheLookup<'a> {
    pub(super) content: &'a str,
    pub(super) families: &'a [String],
    pub(super) size_bits: u32,
    pub(super) weight: u16,
    pub(super) italic: bool,
    pub(super) tnum: bool,
}

impl Hash for TickTextCacheLookup<'_> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.content.hash(state);
        self.families.hash(state);
        self.size_bits.hash(state);
        self.weight.hash(state);
        self.italic.hash(state);
        self.tnum.hash(state);
    }
}

impl Equivalent<TickTextCacheKey> for TickTextCacheLookup<'_> {
    fn equivalent(&self, key: &TickTextCacheKey) -> bool {
        self.content == key.content
            && self.families == key.families.as_slice()
            && self.size_bits == key.size_bits
            && self.weight == key.weight
            && self.italic == key.italic
            && self.tnum == key.tnum
    }
}

/// Position-independent shaped paragraph and first-line baseline cached for live numeric ticking.
#[derive(Debug, Clone)]
pub(super) struct ShapedChartLabel {
    pub(super) shaped: ShapedParagraph,
    pub(super) first_baseline: f64,
}

/// Borrowed style and content query for `TickTextCache::get_or_shape`.
#[derive(Debug, Clone, Copy)]
pub(super) struct TickTextRequest<'a> {
    pub(super) content: &'a str,
    pub(super) families: &'a [String],
    pub(super) size: Pt,
    pub(super) weight: u16,
    pub(super) italic: bool,
    pub(super) tnum: bool,
}

/// Bounded 512-entry FIFO cache of live-ticking chart label shapes (`None` caches missing-glyph aborts).
#[derive(Debug, Default)]
pub(super) struct TickTextCache {
    entries: IndexMap<TickTextCacheKey, Option<Arc<ShapedChartLabel>>>,
}

impl TickTextCache {
    pub(super) fn new() -> Self {
        Self {
            entries: IndexMap::new(),
        }
    }

    #[cfg(test)]
    pub(super) fn len(&self) -> usize {
        self.entries.len()
    }

    #[cfg(test)]
    pub(super) fn contains_none_for(&self, req: TickTextRequest<'_>) -> bool {
        let lookup = TickTextCacheLookup {
            content: req.content,
            families: req.families,
            size_bits: req.size.get().to_bits(),
            weight: req.weight,
            italic: req.italic,
            tnum: req.tnum,
        };
        matches!(self.entries.get(&lookup), Some(None))
    }

    pub(super) fn get_or_shape(
        &mut self,
        shaper_slot: &mut Option<OwnedTextShaper>,
        fonts: &crate::fonts::FontSet,
        req: TickTextRequest<'_>,
    ) -> Option<Arc<ShapedChartLabel>> {
        if req.content.is_empty() || !req.size.is_positive() {
            return None;
        }
        let size_bits = req.size.get().to_bits();
        let lookup = TickTextCacheLookup {
            content: req.content,
            families: req.families,
            size_bits,
            weight: req.weight,
            italic: req.italic,
            tnum: req.tnum,
        };
        if let Some(cached) = self.entries.get(&lookup) {
            return cached.clone();
        }

        let shaper = shaper_slot.get_or_insert_with(|| OwnedTextShaper::new(fonts));
        let family_refs: Vec<&str> = req.families.iter().map(String::as_str).collect();
        let run_style = ShapingRunStyle {
            families: &family_refs,
            size: req.size,
            weight: req.weight,
            italic: req.italic,
            letter_spacing: Pt::ZERO,
            tnum: req.tnum,
            superscript: false,
        };
        let runs = [ShapingRun {
            text: req.content,
            style: run_style,
            run_index: 0,
            link_index: None,
        }];
        let spec = ParagraphSpec {
            base_style: run_style,
            leading: req.size,
            align: TextAlign::Start,
            runs: &runs,
        };
        let shaped = shaper.shape_paragraph(fonts, &spec, TextWidthConstraint::Unbounded);
        let value = if !shaped.missing_glyphs.is_empty() {
            None
        } else {
            let first_baseline = shaped
                .first_baseline()
                .map_or(0.0_f64, |b| f64::from(b.get()));
            Some(Arc::new(ShapedChartLabel {
                shaped,
                first_baseline,
            }))
        };

        if self.entries.len() >= MAX_TICK_TEXT_CACHE_ENTRIES {
            self.entries.shift_remove_index(0);
        }
        self.entries.insert(
            TickTextCacheKey {
                content: req.content.to_owned(),
                families: req.families.to_vec(),
                size_bits,
                weight: req.weight,
                italic: req.italic,
                tnum: req.tnum,
            },
            value.clone(),
        );
        value
    }
}

/// Per-session mutable caches split from scratch pixmaps to avoid borrow conflicts across frames
/// and multi-buffer transitions.
#[derive(Debug, Default)]
pub(crate) struct RasterCaches {
    glyph_cache: GlyphOutlineCache,
    raster_images: IndexMap<ImageAssetId, Option<Pixmap>>,
    chart_texts: IndexMap<NodeId, Vec<Option<PreShapedChartText>>>,
    dashed_paths: DashedPathCache,
    mask_pool: MaskPool,
    tick_shaper: Option<OwnedTextShaper>,
    tick_texts: TickTextCache,
}

impl RasterCaches {
    fn new() -> Self {
        Self {
            glyph_cache: GlyphOutlineCache::new(),
            raster_images: IndexMap::new(),
            chart_texts: IndexMap::new(),
            dashed_paths: DashedPathCache::new(),
            mask_pool: MaskPool::new(),
            tick_shaper: None,
            tick_texts: TickTextCache::new(),
        }
    }
}

/// Owned `'static + Send + Sync` stateful rasterizer session sharing compiled document state
/// in `O(1)` via `Arc` and reusing glyph, chart-text, image, dashed-path, pixmap,
/// transition-buffer, morph-topology, and clip-mask caches.
#[derive(Debug)]
pub struct RasterSession {
    inner: Arc<CompiledInner>,
    options: ValidatedRasterOptions,
    caches: RasterCaches,
    scratch_pixmap: Option<Pixmap>,
    transition_from_pixmap: Option<Pixmap>,
    transition_to_pixmap: Option<Pixmap>,
    morph_topologies: IndexMap<morph::MorphTopologyKey, morph::MorphTopology>,
}

/// Validates `RasterOptions` domain bounds before checking document Pass 3 diagnostics.
pub(crate) fn validate_raster_options(
    options: &RasterOptions,
) -> Result<ValidatedRasterOptions, F10Error> {
    match options.size {
        RasterSize::Scale { scale } => {
            if !scale.is_finite() || scale <= 0.0 || scale > MAX_RASTER_SCALE {
                return Err(F10Error::InvalidRasterOptions {
                    reason: format!(
                        "scale ({scale}) must be finite and within (0, {MAX_RASTER_SCALE}]"
                    ),
                });
            }
        }
        RasterSize::Canvas { width, height } => {
            if width == 0 || height == 0 {
                return Err(F10Error::InvalidRasterOptions {
                    reason: format!("canvas dimensions ({width}x{height}) must both be positive"),
                });
            }
            if width > MAX_RASTER_EDGE_PX || height > MAX_RASTER_EDGE_PX {
                return Err(F10Error::InvalidRasterOptions {
                    reason: format!(
                        "canvas dimensions ({width}x{height}) exceed maximum edge {MAX_RASTER_EDGE_PX}px"
                    ),
                });
            }
            let total_bytes = u64::from(width)
                .checked_mul(u64::from(height))
                .and_then(|px| px.checked_mul(4));
            if total_bytes.is_none_or(|bytes| bytes > MAX_RASTER_CANVAS_BYTES as u64) {
                return Err(F10Error::InvalidRasterOptions {
                    reason: format!(
                        "canvas ({width}x{height}) exceeds maximum RGBA8 budget ({MAX_RASTER_CANVAS_BYTES} bytes)"
                    ),
                });
            }
        }
    }

    Ok(ValidatedRasterOptions { size: options.size })
}

/// Constructs a `RasterSession` from `Arc<CompiledInner>` and pre-validated `RasterOptions`.
pub(crate) fn create_raster_session(
    inner: Arc<CompiledInner>,
    options: ValidatedRasterOptions,
) -> Result<RasterSession, F10Error> {
    validate_document_pages(&inner.doc, &inner.layout, EmitTarget::Raster)?;
    Ok(RasterSession {
        inner,
        options,
        caches: RasterCaches::new(),
        scratch_pixmap: None,
        transition_from_pixmap: None,
        transition_to_pixmap: None,
        morph_topologies: IndexMap::new(),
    })
}

impl RasterSession {
    /// Returns the resolved `(width, height)` pixel dimensions for `page` under this session's `RasterOptions`.
    pub fn page_pixel_size(&self, page: &PageSelector) -> Result<(u32, u32), F10Error> {
        let page_idx = resolve_page_selector(&self.inner.doc, page)?;
        let laid_out_page = self.laid_out_page(page_idx)?;
        let (w, h) = resolve_canvas_dimensions(laid_out_page.size, self.options.size)?;
        Ok((w.get(), h.get()))
    }

    /// Renders `page` with optional animated `FrameState` overrides and `EmphasisBox`es
    /// into an opaque straight-RGBA8 `RasterFrame` (`alpha == 255` everywhere).
    pub fn render_frame(
        &mut self,
        page: &PageSelector,
        state: Option<&FrameState>,
    ) -> Result<RasterFrame, F10Error> {
        let page_idx = resolve_page_selector(&self.inner.doc, page)?;
        let (w, h) = self.paint_page_to_scratch(page_idx, state)?;
        let Some(pixmap) = self.scratch_pixmap.as_ref() else {
            return Err(F10Error::RasterEmitFailed {
                reason: "missing raster scratch pixmap after render".to_owned(),
            });
        };
        Ok(RasterFrame::new(w, h, pixmap.data().to_vec()))
    }

    /// Renders `page` with optional `FrameState` into deterministic PNG bytes (`ColorType::Rgba`,
    /// `BitDepth::Eight`, opaque).
    pub fn render_png(
        &mut self,
        page: &PageSelector,
        state: Option<&FrameState>,
    ) -> Result<Vec<u8>, F10Error> {
        let page_idx = resolve_page_selector(&self.inner.doc, page)?;
        let (w, h) = self.paint_page_to_scratch(page_idx, state)?;
        let Some(pixmap) = self.scratch_pixmap.as_ref() else {
            return Err(F10Error::RasterEmitFailed {
                reason: "missing raster scratch pixmap after render".to_owned(),
            });
        };
        encode_rgba_png(w.get(), h.get(), pixmap.data())
    }

    /// Renders a cross-page composited transition (`fade`, `slide`, or `morph`) between `from_page`
    /// and `to_page` into an opaque RGBA8 frame.
    pub fn render_transition(
        &mut self,
        from_page: &PageSelector,
        to_page: &PageSelector,
        transition: &TransitionSpec,
    ) -> Result<RasterFrame, F10Error> {
        let (w, h) = self.paint_transition_to_scratch(from_page, to_page, transition)?;
        let Some(pixmap) = self.scratch_pixmap.as_ref() else {
            return Err(F10Error::RasterEmitFailed {
                reason: "missing raster scratch pixmap after transition".to_owned(),
            });
        };
        Ok(RasterFrame::new(w, h, pixmap.data().to_vec()))
    }

    /// Renders a cross-page composited transition into deterministic PNG bytes.
    pub fn render_transition_png(
        &mut self,
        from_page: &PageSelector,
        to_page: &PageSelector,
        transition: &TransitionSpec,
    ) -> Result<Vec<u8>, F10Error> {
        let (w, h) = self.paint_transition_to_scratch(from_page, to_page, transition)?;
        let Some(pixmap) = self.scratch_pixmap.as_ref() else {
            return Err(F10Error::RasterEmitFailed {
                reason: "missing raster scratch pixmap after transition".to_owned(),
            });
        };
        encode_rgba_png(w.get(), h.get(), pixmap.data())
    }

    fn laid_out_page(
        &self,
        page_idx: usize,
    ) -> Result<&crate::compiler::layout::LaidOutPage, F10Error> {
        self.inner
            .layout
            .pages
            .get(page_idx)
            .ok_or_else(|| F10Error::RasterEmitFailed {
                reason: format!("missing laid-out page at index {page_idx}"),
            })
    }

    fn paint_page_to_scratch(
        &mut self,
        page_idx: usize,
        state: Option<&FrameState>,
    ) -> Result<(NonZeroU32, NonZeroU32), F10Error> {
        let page_size = self.laid_out_page(page_idx)?.size;
        let (w, h) = resolve_canvas_dimensions(page_size, self.options.size)?;
        let target_w = w.get();
        let target_h = h.get();

        // Validate FrameState upfront BEFORE any pixel mutation.
        let viewport_px = camera_viewport_px_for_page(page_size, self.options.size);
        let validated_state = match state {
            Some(st) => Some(validate_frame_state(
                &self.inner.doc,
                page_idx,
                viewport_px,
                st,
            )?),
            None => None,
        };
        let active_frame = validated_state
            .as_ref()
            .filter(|fs| !fs.is_resting_fast_path());

        ensure_pixmap_size(
            &mut self.scratch_pixmap,
            target_w,
            target_h,
            "raster canvas",
        )?;
        let Some(pixmap) = self.scratch_pixmap.as_mut() else {
            return Err(F10Error::RasterEmitFailed {
                reason: "missing raster scratch pixmap".to_owned(),
            });
        };

        paint_page_params(
            &self.inner,
            &mut self.caches,
            pixmap,
            PagePaintParams {
                page_idx,
                size_mode: self.options.size,
                frame: active_frame,
            },
        )?;

        Ok((w, h))
    }

    fn paint_transition_to_scratch(
        &mut self,
        from_page: &PageSelector,
        to_page: &PageSelector,
        transition: &TransitionSpec,
    ) -> Result<(NonZeroU32, NonZeroU32), F10Error> {
        // Upfront validation BEFORE taking boundary fast paths.
        let from_idx = resolve_page_selector(&self.inner.doc, from_page)?;
        let to_idx = resolve_page_selector(&self.inner.doc, to_page)?;

        if !transition.progress.is_finite() || !(0.0..=1.0).contains(&transition.progress) {
            return Err(F10Error::InvalidFrameState {
                reason: format!(
                    "transition.progress ({}) must be finite and within [0.0, 1.0]",
                    transition.progress
                ),
            });
        }

        let from_size = self.laid_out_page(from_idx)?.size;
        let to_size = self.laid_out_page(to_idx)?.size;
        let from_viewport_px = camera_viewport_px_for_page(from_size, self.options.size);
        let to_viewport_px = camera_viewport_px_for_page(to_size, self.options.size);

        let validated_from = match transition.from_state.as_ref() {
            Some(st) => Some(validate_frame_state(
                &self.inner.doc,
                from_idx,
                from_viewport_px,
                st,
            )?),
            None => None,
        };
        let validated_to = match transition.to_state.as_ref() {
            Some(st) => Some(validate_frame_state(
                &self.inner.doc,
                to_idx,
                to_viewport_px,
                st,
            )?),
            None => None,
        };

        let validated_kind = match &transition.kind {
            TransitionKind::Fade {} => ValidatedTransitionKind::Fade,
            TransitionKind::Slide { direction } => ValidatedTransitionKind::Slide(*direction),
            TransitionKind::Morph { exclude, pairs } => ValidatedTransitionKind::Morph(
                validate_morph_overrides(&self.inner.doc, from_idx, to_idx, exclude, pairs)?,
            ),
        };

        let (w_from, h_from) = resolve_canvas_dimensions(from_size, self.options.size)?;
        let (w_to, h_to) = resolve_canvas_dimensions(to_size, self.options.size)?;
        if w_from != w_to || h_from != h_to {
            return Err(F10Error::RasterEmitFailed {
                reason: format!(
                    "render_transition requires matching resolved page pixel dimensions ({}x{} vs {}x{})",
                    w_from, h_from, w_to, h_to
                ),
            });
        }

        let target_w = w_from.get();
        let target_h = h_from.get();
        let active_from = validated_from
            .as_ref()
            .filter(|fs| !fs.is_resting_fast_path());
        let active_to = validated_to
            .as_ref()
            .filter(|fs| !fs.is_resting_fast_path());

        // Boundary exactness fast paths: render only the active endpoint page directly into scratch_pixmap.
        if transition.progress == 0.0 || transition.progress == 1.0 {
            let (active_idx, active_frame) = if transition.progress == 0.0 {
                (from_idx, active_from)
            } else {
                (to_idx, active_to)
            };
            ensure_pixmap_size(
                &mut self.scratch_pixmap,
                target_w,
                target_h,
                "raster canvas",
            )?;
            let Some(pixmap) = self.scratch_pixmap.as_mut() else {
                return Err(F10Error::RasterEmitFailed {
                    reason: "missing raster scratch pixmap".to_owned(),
                });
            };
            paint_page_params(
                &self.inner,
                &mut self.caches,
                pixmap,
                PagePaintParams {
                    page_idx: active_idx,
                    size_mode: self.options.size,
                    frame: active_frame,
                },
            )?;
            return Ok((w_from, h_from));
        }

        match validated_kind {
            ValidatedTransitionKind::Fade => {
                paint_full_canvas_transition(
                    &self.inner,
                    &mut self.caches,
                    &mut self.scratch_pixmap,
                    &mut self.transition_from_pixmap,
                    &mut self.transition_to_pixmap,
                    FullCanvasTransitionParams {
                        from_idx,
                        to_idx,
                        size_mode: self.options.size,
                        active_from,
                        active_to,
                        mode: FullCanvasTransition::Fade,
                        progress: transition.progress,
                        target_w,
                        target_h,
                    },
                )?;
            }
            ValidatedTransitionKind::Slide(direction) => {
                paint_full_canvas_transition(
                    &self.inner,
                    &mut self.caches,
                    &mut self.scratch_pixmap,
                    &mut self.transition_from_pixmap,
                    &mut self.transition_to_pixmap,
                    FullCanvasTransitionParams {
                        from_idx,
                        to_idx,
                        size_mode: self.options.size,
                        active_from,
                        active_to,
                        mode: FullCanvasTransition::Slide(direction),
                        progress: transition.progress,
                        target_w,
                        target_h,
                    },
                )?;
            }
            ValidatedTransitionKind::Morph(overrides) => {
                let key = morph::MorphTopologyKey {
                    from_idx,
                    to_idx,
                    overrides,
                };
                let topo_idx = if let Some(idx) = self.morph_topologies.get_index_of(&key) {
                    idx
                } else {
                    if self.morph_topologies.len() >= morph::MAX_MORPH_TOPOLOGY_CACHE_ENTRIES {
                        self.morph_topologies.shift_remove_index(0);
                    }
                    let topology = morph::MorphTopology::build(
                        &self.inner.doc,
                        from_idx,
                        to_idx,
                        &key.overrides,
                    );
                    let (idx, _) = self.morph_topologies.insert_full(key, topology);
                    idx
                };
                let Some((_, topology)) = self.morph_topologies.get_index(topo_idx) else {
                    return Err(F10Error::RasterEmitFailed {
                        reason: format!("missing cached morph topology for ({from_idx}, {to_idx})"),
                    });
                };
                morph::paint_morph_transition(morph::MorphTransitionCtx {
                    inner: &self.inner,
                    caches: &mut self.caches,
                    scratch_pixmap: &mut self.scratch_pixmap,
                    transition_from_pixmap: &mut self.transition_from_pixmap,
                    transition_to_pixmap: &mut self.transition_to_pixmap,
                    topology,
                    from_idx,
                    to_idx,
                    size_mode: self.options.size,
                    active_from,
                    active_to,
                    progress: transition.progress,
                    target_w,
                    target_h,
                })?;
            }
        }

        Ok((w_from, h_from))
    }

    #[cfg(test)]
    pub(crate) fn morph_topology_cache_len(&self) -> usize {
        self.morph_topologies.len()
    }

    #[cfg(test)]
    pub(crate) fn transition_scratch_allocated(&self) -> (bool, bool) {
        (
            self.transition_from_pixmap.is_some(),
            self.transition_to_pixmap.is_some(),
        )
    }

    #[cfg(test)]
    pub(crate) fn cache_stats(&self) -> (usize, usize, usize, usize) {
        (
            self.caches.glyph_cache.instance_count(),
            self.caches.glyph_cache.outline_count(),
            self.caches.raster_images.len(),
            self.caches.chart_texts.len(),
        )
    }

    #[cfg(test)]
    pub(crate) fn dashed_cache_stats(&self) -> (usize, usize) {
        (
            self.caches.dashed_paths.len(),
            self.caches.dashed_paths.hit_count(),
        )
    }

    #[cfg(test)]
    pub(crate) fn tick_cache_stats(&self) -> (bool, usize) {
        (
            self.caches.tick_shaper.is_some(),
            self.caches.tick_texts.len(),
        )
    }

    #[cfg(test)]
    pub(super) fn tick_cache_contains_none(&self, req: TickTextRequest<'_>) -> bool {
        self.caches.tick_texts.contains_none_for(req)
    }

    #[cfg(test)]
    pub(crate) fn mask_pool_len(&self) -> usize {
        self.caches.mask_pool.pooled_sizes().len()
    }

    #[cfg(test)]
    pub(crate) fn layout(&self) -> &LaidOutDocument {
        &self.inner.layout
    }
}

enum ValidatedTransitionKind {
    Fade,
    Slide(SlideDirection),
    Morph(ValidatedMorphOverrides),
}

enum FullCanvasTransition {
    Fade,
    Slide(SlideDirection),
}

struct FullCanvasTransitionParams<'a> {
    from_idx: usize,
    to_idx: usize,
    size_mode: RasterSize,
    active_from: Option<&'a ValidatedFrameState>,
    active_to: Option<&'a ValidatedFrameState>,
    mode: FullCanvasTransition,
    progress: f32,
    target_w: u32,
    target_h: u32,
}

fn paint_full_canvas_transition(
    inner: &CompiledInner,
    caches: &mut RasterCaches,
    scratch_pixmap: &mut Option<Pixmap>,
    transition_from_pixmap: &mut Option<Pixmap>,
    transition_to_pixmap: &mut Option<Pixmap>,
    params: FullCanvasTransitionParams<'_>,
) -> Result<(), F10Error> {
    ensure_pixmap_size(
        scratch_pixmap,
        params.target_w,
        params.target_h,
        "raster canvas",
    )?;
    ensure_pixmap_size(
        transition_from_pixmap,
        params.target_w,
        params.target_h,
        "transition from pixmap",
    )?;
    ensure_pixmap_size(
        transition_to_pixmap,
        params.target_w,
        params.target_h,
        "transition to pixmap",
    )?;

    {
        let Some(from_pm) = transition_from_pixmap.as_mut() else {
            return Err(F10Error::RasterEmitFailed {
                reason: "missing transition from pixmap".to_owned(),
            });
        };
        paint_page_params(
            inner,
            caches,
            from_pm,
            PagePaintParams {
                page_idx: params.from_idx,
                size_mode: params.size_mode,
                frame: params.active_from,
            },
        )?;
    }
    {
        let Some(to_pm) = transition_to_pixmap.as_mut() else {
            return Err(F10Error::RasterEmitFailed {
                reason: "missing transition to pixmap".to_owned(),
            });
        };
        paint_page_params(
            inner,
            caches,
            to_pm,
            PagePaintParams {
                page_idx: params.to_idx,
                size_mode: params.size_mode,
                frame: params.active_to,
            },
        )?;
    }

    let (Some(dst), Some(from_pm), Some(to_pm)) = (
        scratch_pixmap.as_mut(),
        transition_from_pixmap.as_ref(),
        transition_to_pixmap.as_ref(),
    ) else {
        return Err(F10Error::RasterEmitFailed {
            reason: "missing transition compositing pixmaps".to_owned(),
        });
    };

    composite_transition_inner(
        dst,
        from_pm,
        to_pm,
        params.mode,
        params.progress,
        params.target_w,
        params.target_h,
    );
    Ok(())
}

fn ensure_pixmap_size(
    slot: &mut Option<Pixmap>,
    width: u32,
    height: u32,
    label: &str,
) -> Result<(), F10Error> {
    let needs_alloc = slot
        .as_ref()
        .is_none_or(|pm| pm.width() != width || pm.height() != height);
    if needs_alloc {
        let fresh = Pixmap::new(width, height).ok_or_else(|| F10Error::RasterEmitFailed {
            reason: format!("failed to allocate {label} ({width}x{height})"),
        })?;
        *slot = Some(fresh);
    }
    Ok(())
}

fn composite_transition_inner(
    dst: &mut Pixmap,
    from_pm: &Pixmap,
    to_pm: &Pixmap,
    mode: FullCanvasTransition,
    progress: f32,
    width: u32,
    inner_h: u32,
) {
    let src_copy = PixmapPaint {
        opacity: 1.0,
        blend_mode: BlendMode::Source,
        quality: FilterQuality::Nearest,
    };

    match mode {
        FullCanvasTransition::Fade => {
            dst.draw_pixmap(
                0,
                0,
                from_pm.as_ref(),
                &src_copy,
                Transform::identity(),
                None,
            );
            let fade_paint = PixmapPaint {
                opacity: progress,
                blend_mode: BlendMode::SourceOver,
                quality: FilterQuality::Nearest,
            };
            dst.draw_pixmap(
                0,
                0,
                to_pm.as_ref(),
                &fade_paint,
                Transform::identity(),
                None,
            );
        }
        FullCanvasTransition::Slide(direction) => {
            let (axis_len, dx, dy) = match direction {
                SlideDirection::Left => (width, -1_i32, 0_i32),
                SlideDirection::Right => (width, 1_i32, 0_i32),
                SlideDirection::Up => (inner_h, 0_i32, -1_i32),
                SlideDirection::Down => (inner_h, 0_i32, 1_i32),
            };
            let len_i32 = axis_len as i32;
            let offset = (f64::from(axis_len) * f64::from(progress)).round() as i32;
            if offset < len_i32 {
                dst.draw_pixmap(
                    dx * offset,
                    dy * offset,
                    from_pm.as_ref(),
                    &src_copy,
                    Transform::identity(),
                    None,
                );
            }
            if offset > 0 {
                let to_offset = offset - len_i32;
                dst.draw_pixmap(
                    dx * to_offset,
                    dy * to_offset,
                    to_pm.as_ref(),
                    &src_copy,
                    Transform::identity(),
                    None,
                );
            }
        }
    }
}

/// Resolves target camera viewport pixel dimensions `(vp_w, vp_h)` for `page_size` and `size_mode`.
fn camera_viewport_px_for_page(page_size: Size, size_mode: RasterSize) -> (f64, f64) {
    match size_mode {
        RasterSize::Canvas { width, height } => (f64::from(width), f64::from(height)),
        RasterSize::Scale { scale } => (
            f64::from(page_size.width().get()) * f64::from(scale),
            f64::from(page_size.height().get()) * f64::from(scale),
        ),
    }
}

/// Resolves target canvas pixel dimensions for `page_size` under `size_mode`, enforcing resource caps.
pub(crate) fn resolve_canvas_dimensions(
    page_size: Size,
    size_mode: RasterSize,
) -> Result<(NonZeroU32, NonZeroU32), F10Error> {
    match size_mode {
        RasterSize::Scale { scale } => {
            let page_w = page_size.width().get();
            let page_h = page_size.height().get();
            if !page_w.is_finite() || !page_h.is_finite() || page_w <= 0.0 || page_h <= 0.0 {
                return Err(F10Error::RasterEmitFailed {
                    reason: format!("invalid page dimensions ({page_w}pt x {page_h}pt)"),
                });
            }
            let px_w_f64 = (f64::from(page_w) * f64::from(scale)).round().max(1.0);
            let px_h_f64 = (f64::from(page_h) * f64::from(scale)).round().max(1.0);
            if !px_w_f64.is_finite()
                || !px_h_f64.is_finite()
                || px_w_f64 > f64::from(MAX_RASTER_EDGE_PX)
                || px_h_f64 > f64::from(MAX_RASTER_EDGE_PX)
            {
                return Err(F10Error::RasterEmitFailed {
                    reason: format!(
                        "resolved raster dimensions ({px_w_f64}x{px_h_f64}) exceed maximum edge {MAX_RASTER_EDGE_PX}px"
                    ),
                });
            }
            let px_w = px_w_f64 as u32;
            let px_h = px_h_f64 as u32;
            let total_bytes = u64::from(px_w)
                .checked_mul(u64::from(px_h))
                .and_then(|px| px.checked_mul(4));
            if total_bytes.is_none_or(|bytes| bytes > MAX_RASTER_CANVAS_BYTES as u64) {
                return Err(F10Error::RasterEmitFailed {
                    reason: format!(
                        "resolved raster canvas ({px_w}x{px_h}) exceeds maximum RGBA8 budget ({MAX_RASTER_CANVAS_BYTES} bytes)"
                    ),
                });
            }
            let (Some(nw), Some(nh)) = (NonZeroU32::new(px_w), NonZeroU32::new(px_h)) else {
                return Err(F10Error::RasterEmitFailed {
                    reason: format!("resolved non-positive raster dimensions ({px_w}x{px_h})"),
                });
            };
            Ok((nw, nh))
        }
        RasterSize::Canvas { width, height } => {
            let (Some(nw), Some(nh)) = (NonZeroU32::new(width), NonZeroU32::new(height)) else {
                return Err(F10Error::RasterEmitFailed {
                    reason: format!("invalid canvas dimensions ({width}x{height})"),
                });
            };
            Ok((nw, nh))
        }
    }
}

/// Resolves page-to-pixel placement (`scale`, `offset_x`, `offset_y`, `placed_w`, `placed_h`)
/// across a full target pixmap of size `pixmap_size`.
pub(crate) fn resolve_page_viewport(
    page_size: Size,
    pixmap_size: (u32, u32),
    size_mode: RasterSize,
) -> Result<ResolvedPageViewport, F10Error> {
    let page_w = page_size.width().get();
    let page_h = page_size.height().get();
    let canvas_w = pixmap_size.0 as f32;
    let canvas_h = pixmap_size.1 as f32;
    if !page_w.is_finite()
        || !page_h.is_finite()
        || page_w <= 0.0
        || page_h <= 0.0
        || pixmap_size.0 == 0
        || pixmap_size.1 == 0
    {
        return Err(F10Error::RasterEmitFailed {
            reason: format!(
                "invalid page ({page_w}x{page_h}) or canvas dimensions ({}x{})",
                pixmap_size.0, pixmap_size.1
            ),
        });
    }

    match size_mode {
        RasterSize::Canvas { .. } => {
            let placed_scale = (f64::from(canvas_w) / f64::from(page_w))
                .min(f64::from(canvas_h) / f64::from(page_h)) as f32;
            let placed_w = page_w * placed_scale;
            let placed_h = page_h * placed_scale;
            let offset_x = (canvas_w - placed_w) * 0.5;
            let offset_y = (canvas_h - placed_h) * 0.5;
            let is_matted =
                offset_x != 0.0 || offset_y != 0.0 || placed_w != canvas_w || placed_h != canvas_h;
            Ok(ResolvedPageViewport {
                scale: placed_scale,
                offset_x,
                offset_y,
                placed_w,
                placed_h,
                needs_mediabox_clip: is_matted,
            })
        }
        RasterSize::Scale { scale } => {
            let placed_w = page_w * scale;
            let placed_h = page_h * scale;
            Ok(ResolvedPageViewport {
                scale,
                offset_x: 0.0,
                offset_y: 0.0,
                placed_w,
                placed_h,
                needs_mediabox_clip: false,
            })
        }
    }
}

/// Shared camera projection derived from page size, resting viewport, canvas size, and optional
/// active `ValidatedCamera`. Consumed by both `paint_page_params` and `morph.rs`.
#[derive(Clone, Copy)]
struct ResolvedCameraProjection {
    pass1_ts: Transform,
    resting_placed_rect: [f32; 4],
    cam_placed_rect: Option<[f32; 4]>,
    mediabox_clip_rect: Option<[f32; 4]>,
    wash_placed_rect: [f32; 4],
    has_camera_zoom: bool,
}

fn resolve_camera_projection(
    page_size: Size,
    vp: ResolvedPageViewport,
    pixmap_size: (u32, u32),
    size_mode: RasterSize,
    active_camera: Option<&ValidatedCamera>,
) -> Result<ResolvedCameraProjection, F10Error> {
    let has_camera_zoom = active_camera.is_some_and(|cam| !cam.is_identity_view);
    let canvas_w = pixmap_size.0 as f32;
    let canvas_h = pixmap_size.1 as f32;
    let base_ts = Transform::from_row(vp.scale, 0.0, 0.0, vp.scale, vp.offset_x, vp.offset_y);
    let resting_placed_rect = [vp.offset_x, vp.offset_y, vp.placed_w, vp.placed_h];

    let (pass1_ts, cam_placed_rect, mediabox_clip_rect) = if let Some(cam) = active_camera
        && !cam.is_identity_view
    {
        let eff_scale_f64 = cam.eff_scale;
        let page_w_f64 = f64::from(page_size.width().get());
        let page_h_f64 = f64::from(page_size.height().get());
        let cam_x0_f64 = -cam.view_x * eff_scale_f64;
        let cam_y0_f64 = -cam.view_y * eff_scale_f64;
        let cam_x1_f64 = (page_w_f64 - cam.view_x) * eff_scale_f64;
        let cam_y1_f64 = (page_h_f64 - cam.view_y) * eff_scale_f64;
        let eff_scale = eff_scale_f64 as f32;
        let eff_tx = cam_x0_f64 as f32;
        let eff_ty = cam_y0_f64 as f32;
        let cam_w = (page_w_f64 * eff_scale_f64) as f32;
        let cam_h = (page_h_f64 * eff_scale_f64) as f32;
        let cam_ts = Transform::from_row(eff_scale, 0.0, 0.0, eff_scale, eff_tx, eff_ty);
        if !cam_ts.is_finite() || !cam_w.is_finite() || !cam_h.is_finite() {
            return Err(F10Error::RasterEmitFailed {
                reason: format!(
                    "camera transform overflows coordinate space (zoom={}, view=({}, {}))",
                    cam.zoom, cam.view_x, cam.view_y
                ),
            });
        }

        let (frame_w_f64, frame_h_f64) = match size_mode {
            RasterSize::Canvas { .. } => (f64::from(canvas_w), f64::from(canvas_h)),
            RasterSize::Scale { .. } => (f64::from(vp.placed_w), f64::from(vp.placed_h)),
        };
        let clip_x0 = cam_x0_f64.max(0.0);
        let clip_y0 = cam_y0_f64.max(0.0);
        let clip_x1 = cam_x1_f64.min(frame_w_f64);
        let clip_y1 = cam_y1_f64.min(frame_h_f64);
        let covers_canvas = clip_x0 <= 1e-6
            && clip_y0 <= 1e-6
            && clip_x1 >= f64::from(canvas_w) - 1e-6
            && clip_y1 >= f64::from(canvas_h) - 1e-6;
        let clip_rect = if covers_canvas {
            None
        } else {
            Some([
                clip_x0 as f32,
                clip_y0 as f32,
                (clip_x1 - clip_x0).max(0.0) as f32,
                (clip_y1 - clip_y0).max(0.0) as f32,
            ])
        };

        (cam_ts, Some([eff_tx, eff_ty, cam_w, cam_h]), clip_rect)
    } else {
        let clip_rect = if vp.needs_mediabox_clip {
            Some(resting_placed_rect)
        } else {
            None
        };
        (base_ts, None, clip_rect)
    };

    let wash_placed_rect = cam_placed_rect.unwrap_or(resting_placed_rect);
    Ok(ResolvedCameraProjection {
        pass1_ts,
        resting_placed_rect,
        cam_placed_rect,
        mediabox_clip_rect,
        wash_placed_rect,
        has_camera_zoom,
    })
}

/// Paints opaque `#FFFFFF` base, resting mattes, and optional `Page.fill` (including two-region
/// clipped zoomed `LinearGradient` with white reset for semi-transparent stops).
fn paint_page_shell(
    pixmap: &mut Pixmap,
    mask_pool: &mut MaskPool,
    dest_rect: SkiaRect,
    page_fill: Option<&BoundFill>,
    proj: &ResolvedCameraProjection,
) -> Result<(), F10Error> {
    pixmap.fill(Color::WHITE);

    let Some(fill) = page_fill else {
        return Ok(());
    };
    match fill {
        BoundFill::Solid(_) => {
            paint_page_fill(pixmap, dest_rect, proj.resting_placed_rect, fill, None);
        }
        BoundFill::LinearGradient { stops, .. } => {
            if let Some(cam_rect) = proj.cam_placed_rect {
                if let Some([cx, cy, cw, ch]) = proj.mediabox_clip_rect {
                    paint_page_fill(pixmap, dest_rect, proj.resting_placed_rect, fill, None);
                    if let Some(clip_path) = rounded_rect_path(cx, cy, cw, ch, 0.0) {
                        let mut mask = mask_pool.acquire(pixmap.width(), pixmap.height())?;
                        mask.fill_path(&clip_path, FillRule::Winding, true, Transform::identity());
                        if stops.iter().any(|stop| stop.color.a < 255) {
                            let white_paint = Paint {
                                shader: Shader::SolidColor(Color::WHITE),
                                blend_mode: BlendMode::SourceOver,
                                anti_alias: false,
                                ..Paint::default()
                            };
                            pixmap.fill_rect(
                                dest_rect,
                                &white_paint,
                                Transform::identity(),
                                Some(&mask),
                            );
                        }
                        paint_page_fill(pixmap, dest_rect, cam_rect, fill, Some(&mask));
                        mask_pool.release(mask);
                    }
                } else {
                    paint_page_fill(pixmap, dest_rect, cam_rect, fill, None);
                }
            } else {
                paint_page_fill(pixmap, dest_rect, proj.resting_placed_rect, fill, None);
            }
        }
    }
    Ok(())
}

struct PagePaintParams<'a> {
    page_idx: usize,
    size_mode: RasterSize,
    frame: Option<&'a ValidatedFrameState>,
}

/// Paints page `params.page_idx` into `pixmap` using opaque `#FFFFFF` base, `Page.fill` matte
/// fill, optional MediaBox clipping, exact `emit_pdf` z-order, optional `ValidatedFrameState`
/// overrides, and post-page `EmphasisBox` overlays.
fn paint_page_params(
    inner: &CompiledInner,
    caches: &mut RasterCaches,
    pixmap: &mut Pixmap,
    params: PagePaintParams<'_>,
) -> Result<(), F10Error> {
    let page_idx = params.page_idx;
    let Some(bound_page) = inner.doc.pages.get(page_idx) else {
        return Err(F10Error::RasterEmitFailed {
            reason: format!("missing bound page at index {page_idx}"),
        });
    };
    let Some(laid_out_page) = inner.layout.pages.get(page_idx) else {
        return Err(F10Error::RasterEmitFailed {
            reason: format!("missing laid-out page at index {page_idx}"),
        });
    };

    let pixmap_size = (pixmap.width(), pixmap.height());
    let vp = resolve_page_viewport(laid_out_page.size, pixmap_size, params.size_mode)?;
    let Some(dest_rect) = SkiaRect::from_xywh(0.0, 0.0, pixmap_size.0 as f32, pixmap_size.1 as f32)
    else {
        return Err(F10Error::RasterEmitFailed {
            reason: format!("invalid canvas rect ({}x{})", pixmap_size.0, pixmap_size.1),
        });
    };

    let active_camera = params.frame.and_then(|fs| fs.camera.as_ref());
    let proj = resolve_camera_projection(
        laid_out_page.size,
        vp,
        pixmap_size,
        params.size_mode,
        active_camera,
    )?;

    paint_page_shell(
        pixmap,
        &mut caches.mask_pool,
        dest_rect,
        bound_page.fill.as_ref(),
        &proj,
    )?;

    let has_emphasis = params.frame.is_some_and(|fs| !fs.emphasis_boxes.is_empty());
    let has_spotlight = params
        .frame
        .and_then(|fs| fs.spotlight.as_ref())
        .is_some_and(|s| !s.is_resting_identity());
    if laid_out_page.root.is_none() && !has_emphasis && !has_spotlight {
        return Ok(());
    }

    let mut target = RenderTarget::with_transform(
        pixmap,
        &mut caches.mask_pool,
        vp.scale,
        proj.pass1_ts,
        !proj.has_camera_zoom,
    );
    let paint_result = {
        let mut ctx = RasterContext {
            inner,
            page_idx,
            glyph_cache: &mut caches.glyph_cache,
            raster_images: &mut caches.raster_images,
            chart_texts: &mut caches.chart_texts,
            dashed_paths: &mut caches.dashed_paths,
            frame: params.frame,
            morph_paint: None,
            morph_in_foreground: false,
        };
        let mut paint_page_body = |t: &mut RenderTarget<'_>| -> Result<(), F10Error> {
            // Pass 1 camera space: page root -> spotlight wash -> EmphasisBox borders.
            if let Some(root_id) = laid_out_page.root {
                ctx.paint_node(t, root_id)?;
            }
            if let Some(fs) = params.frame
                && let Some(spotlight) = &fs.spotlight
                && !spotlight.is_resting_identity()
            {
                ctx.paint_spotlight(
                    t,
                    spotlight,
                    bound_page.fill.as_ref(),
                    dest_rect,
                    proj.wash_placed_rect,
                    1.0,
                )?;
            }
            if let Some(fs) = params.frame
                && !fs.emphasis_boxes.is_empty()
            {
                ctx.paint_emphasis_boxes(t, &fs.emphasis_boxes, bound_page.fill.as_ref(), 1.0)?;
            }
            Ok(())
        };

        if let Some([cx, cy, cw, ch]) = proj.mediabox_clip_rect {
            if let Some(clip_path) = rounded_rect_path(cx, cy, cw, ch, 0.0) {
                target.with_clip_path(&clip_path, FillRule::Winding, Transform::identity(), |t| {
                    paint_page_body(t)
                })
            } else {
                Ok(())
            }
        } else {
            paint_page_body(&mut target)
        }
    };
    target.finish();
    paint_result
}

fn encode_rgba_png(width: u32, height: u32, rgba: &[u8]) -> Result<Vec<u8>, F10Error> {
    let mut out = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut out, width, height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder
            .write_header()
            .map_err(|err| F10Error::RasterEmitFailed {
                reason: format!("PNG header encode failed: {err}"),
            })?;
        writer
            .write_image_data(rgba)
            .map_err(|err| F10Error::RasterEmitFailed {
                reason: format!("PNG body encode failed: {err}"),
            })?;
    }
    Ok(out)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum UnmatchedPass {
    Behind,
    Foreground,
}

struct UnmatchedPassFilter<'a> {
    pass: UnmatchedPass,
    excluded: &'a IndexSet<NodeId>,
    foreground_roots: &'a IndexSet<NodeId>,
    foreground_ancestors: &'a IndexSet<NodeId>,
    foreground_diagram_connectors: &'a IndexSet<NodeId>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BoxPaintPart {
    Full,
    PreDescendant,
    StrokeOnly,
}

struct ActorRenderFilter<'a> {
    actor_root: NodeId,
    excluded: &'a IndexSet<NodeId>,
    root_box_part: BoxPaintPart,
}

enum MorphPaintMode<'a> {
    Unmatched(UnmatchedPassFilter<'a>),
    Actor(ActorRenderFilter<'a>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BoxRenderMode {
    Full,
    PreDescendant,
    StrokeOnly,
    DescendantOnly,
}

impl From<BoxPaintPart> for BoxRenderMode {
    fn from(part: BoxPaintPart) -> Self {
        match part {
            BoxPaintPart::Full => Self::Full,
            BoxPaintPart::PreDescendant => Self::PreDescendant,
            BoxPaintPart::StrokeOnly => Self::StrokeOnly,
        }
    }
}

struct RasterContext<'a> {
    inner: &'a CompiledInner,
    page_idx: usize,
    glyph_cache: &'a mut GlyphOutlineCache,
    raster_images: &'a mut IndexMap<ImageAssetId, Option<Pixmap>>,
    chart_texts: &'a mut IndexMap<NodeId, Vec<Option<PreShapedChartText>>>,
    dashed_paths: &'a mut DashedPathCache,
    frame: Option<&'a ValidatedFrameState>,
    morph_paint: Option<MorphPaintMode<'a>>,
    morph_in_foreground: bool,
}

struct ResolvedEmphasisRegion {
    rects: Vec<[f32; 4]>,
    is_rtl: bool,
}

struct LabelKnockoutShape {
    path: tiny_skia::Path,
    transform: Transform,
    weight_u8: u8,
}

fn is_opaque_fill(fill: &BoundFill) -> bool {
    match fill {
        BoundFill::Solid(rgba) => rgba.a == 255,
        BoundFill::LinearGradient { stops, .. } => {
            !stops.is_empty() && stops.iter().all(|s| s.color.a == 255)
        }
    }
}

fn connector_effective_opacity(ov: Option<&ValidatedTargetOverride>) -> f32 {
    let Some(ov) = ov else {
        return 1.0;
    };
    if ov.transform.is_some_and(|t| t.is_singular()) {
        return 0.0;
    }
    ov.opacity.unwrap_or(1.0).clamp(0.0, 1.0)
}

#[inline]
fn union_coverage_u8(a: u8, b: u8) -> u8 {
    255_u8 - premultiply_u8(255_u8 - a, 255_u8 - b)
}

fn paint_multi_rect_emphasis_fill(
    target: &mut RenderTarget<'_>,
    padded_rects: &[[f32; 4]],
    radius: f32,
    progress: f32,
    is_rtl: bool,
    fill_paint: &Paint<'_>,
) -> Result<(), F10Error> {
    let width = target.pixmap.width();
    let height = target.pixmap.height();
    let Some(full_rect) = SkiaRect::from_xywh(0.0, 0.0, width as f32, height as f32) else {
        return Ok(());
    };
    let page_ts = target.page_transform();

    let total_w: f64 = padded_rects.iter().map(|r| f64::from(r[2])).sum();
    if !total_w.is_finite() || total_w <= 0.0 {
        return Ok(());
    }
    let mut remaining_w = if progress >= 1.0 {
        f64::INFINITY
    } else {
        total_w * f64::from(progress)
    };

    let mut full_pb = PathBuilder::new();
    let mut has_full = false;
    let mut partial: Option<([f32; 4], f32)> = None;

    for &[ex, ey, ew, eh] in padded_rects {
        if remaining_w <= 0.0 {
            break;
        }
        let ew_f64 = f64::from(ew);
        if remaining_w >= ew_f64 {
            let r = clamp_radius(radius, ew, eh);
            if push_rounded_rect(&mut full_pb, ex, ey, ew, eh, r) {
                has_full = true;
            }
            if remaining_w.is_finite() {
                remaining_w = (remaining_w - ew_f64).max(0.0);
            }
        } else {
            partial = Some(([ex, ey, ew, eh], remaining_w as f32));
            break;
        }
    }

    if !has_full && partial.is_none() {
        return Ok(());
    }

    let mut union_mask = target.mask_pool.acquire(width, height)?;

    if has_full && let Some(full_path) = full_pb.finish() {
        union_mask.fill_path(&full_path, FillRule::Winding, true, page_ts);
    }

    if let Some(([ex, ey, ew, eh], clip_w)) = partial
        && clip_w > 0.0
    {
        let r = clamp_radius(radius, ew, eh);
        let clip_x = if is_rtl { ex + ew - clip_w } else { ex };
        if let (Some(rect_path), Some(clip_path)) = (
            rounded_rect_path(ex, ey, ew, eh, r),
            rounded_rect_path(clip_x, ey, clip_w, eh, 0.0),
        ) {
            let mut clip_mask = match target.mask_pool.acquire(width, height) {
                Ok(mask) => mask,
                Err(err) => {
                    target.mask_pool.release(union_mask);
                    return Err(err);
                }
            };
            clip_mask.fill_path(&clip_path, FillRule::Winding, true, page_ts);

            if !has_full {
                union_mask.fill_path(&rect_path, FillRule::Winding, true, page_ts);
                for (dst, &clip_a) in union_mask
                    .data_mut()
                    .iter_mut()
                    .zip(clip_mask.data().iter())
                {
                    *dst = premultiply_u8(*dst, clip_a);
                }
            } else {
                let mut part_mask = match target.mask_pool.acquire(width, height) {
                    Ok(mask) => mask,
                    Err(err) => {
                        target.mask_pool.release(clip_mask);
                        target.mask_pool.release(union_mask);
                        return Err(err);
                    }
                };
                part_mask.fill_path(&rect_path, FillRule::Winding, true, page_ts);
                for ((dst, &part_a), &clip_a) in union_mask
                    .data_mut()
                    .iter_mut()
                    .zip(part_mask.data().iter())
                    .zip(clip_mask.data().iter())
                {
                    let clipped = premultiply_u8(part_a, clip_a);
                    *dst = union_coverage_u8(*dst, clipped);
                }
                target.mask_pool.release(part_mask);
            }

            target.mask_pool.release(clip_mask);
        }
    }

    if let Some(active_clip) = target.clips.active() {
        for (dst, &clip_a) in union_mask
            .data_mut()
            .iter_mut()
            .zip(active_clip.data().iter())
        {
            *dst = premultiply_u8(*dst, clip_a);
        }
    }

    target.pixmap.fill_rect(
        full_rect,
        fill_paint,
        Transform::identity(),
        Some(&union_mask),
    );
    target.mask_pool.release(union_mask);
    Ok(())
}

fn rect_to_bbox(rect: Rect) -> [f32; 4] {
    let x = rect.x().get();
    let y = rect.y().get();
    [x, y, x + rect.width().get(), y + rect.height().get()]
}

impl<'a> RasterContext<'a> {
    fn active_excluded(&self) -> Option<&'a IndexSet<NodeId>> {
        match &self.morph_paint {
            None => None,
            Some(MorphPaintMode::Unmatched(filter)) => Some(filter.excluded),
            Some(MorphPaintMode::Actor(filter)) => Some(filter.excluded),
        }
    }

    fn node_override(&self, node_id: NodeId) -> Option<&ValidatedTargetOverride> {
        self.frame
            .and_then(|fs| fs.node_overrides.get(&node_id))
            .filter(|ov| !ov.is_resting_identity())
    }

    fn paint_node(
        &mut self,
        target: &mut RenderTarget<'_>,
        node_id: NodeId,
    ) -> Result<(), F10Error> {
        let box_mode = match &self.morph_paint {
            None => BoxRenderMode::Full,
            Some(MorphPaintMode::Unmatched(filter)) => match filter.pass {
                UnmatchedPass::Behind => {
                    if filter.excluded.contains(&node_id)
                        || filter.foreground_roots.contains(&node_id)
                    {
                        return Ok(());
                    }
                    BoxRenderMode::Full
                }
                UnmatchedPass::Foreground => {
                    if self.morph_in_foreground {
                        BoxRenderMode::Full
                    } else if filter.foreground_roots.contains(&node_id) {
                        let prev = self.morph_in_foreground;
                        self.morph_in_foreground = true;
                        let res = self.paint_node_inner(target, node_id, BoxRenderMode::Full);
                        self.morph_in_foreground = prev;
                        return res;
                    } else if filter.foreground_ancestors.contains(&node_id)
                        || filter.foreground_diagram_connectors.contains(&node_id)
                    {
                        BoxRenderMode::DescendantOnly
                    } else {
                        return Ok(());
                    }
                }
            },
            Some(MorphPaintMode::Actor(filter)) => {
                if node_id != filter.actor_root && filter.excluded.contains(&node_id) {
                    return Ok(());
                }
                if node_id == filter.actor_root {
                    BoxRenderMode::from(filter.root_box_part)
                } else {
                    BoxRenderMode::Full
                }
            }
        };

        self.paint_node_inner(target, node_id, box_mode)
    }

    fn paint_node_inner(
        &mut self,
        target: &mut RenderTarget<'_>,
        node_id: NodeId,
        box_mode: BoxRenderMode,
    ) -> Result<(), F10Error> {
        let Some(bound_node) = self.inner.doc.node(node_id) else {
            return Err(F10Error::RasterEmitFailed {
                reason: format!("missing bound node {node_id} during rasterization"),
            });
        };
        let Some(laid_out_node) = self.inner.layout.node(node_id) else {
            return Err(F10Error::RasterEmitFailed {
                reason: format!("missing laid-out node {node_id} during rasterization"),
            });
        };

        // `Box` folds static `box.opacity * ov.opacity` into one single isolated opacity layer.
        if let BoundNode::Box(bound_box) = &bound_node.kind {
            if box_mode == BoxRenderMode::StrokeOnly && bound_box.stroke.is_none() {
                return Ok(());
            }
            let node_ov = self.node_override(node_id).cloned();
            return self.paint_box(
                target,
                node_id,
                bound_box,
                laid_out_node.rect,
                node_ov.as_ref(),
                box_mode,
            );
        }

        match box_mode {
            BoxRenderMode::StrokeOnly => return Ok(()),
            BoxRenderMode::DescendantOnly => match &bound_node.kind {
                BoundNode::Stack(_)
                | BoundNode::Row(_)
                | BoundNode::Grid(_)
                | BoundNode::Layer(_)
                | BoundNode::Diagram(_) => {}
                BoundNode::Box(_)
                | BoundNode::Text(_)
                | BoundNode::List(_)
                | BoundNode::Table(_)
                | BoundNode::Image(_)
                | BoundNode::Chart(_)
                | BoundNode::Rule(_) => return Ok(()),
            },
            BoxRenderMode::Full | BoxRenderMode::PreDescendant => {}
        }

        let node_ov = self.node_override(node_id).cloned();
        let Some(ov) = node_ov else {
            return self.paint_non_box_inner(
                target,
                node_id,
                &bound_node.kind,
                laid_out_node,
                None,
            );
        };

        let op = ov.opacity.unwrap_or(1.0);
        if op <= 0.0 || ov.transform.is_some_and(|t| t.is_singular()) {
            return Ok(());
        }

        let rect_bbox = rect_to_bbox(laid_out_node.rect);
        let layer_bbox = if op < 1.0 {
            compute_subtree_bounds_excluding(
                &self.inner.doc,
                &self.inner.layout,
                node_id,
                self.frame,
                self.active_excluded(),
            )
            .unwrap_or(rect_bbox)
        } else {
            rect_bbox
        };

        with_override_scope(
            target,
            OverrideScope {
                opacity: op,
                transform: ov.transform,
                anchor_bbox: rect_bbox,
                layer_bbox,
            },
            |t| self.paint_non_box_inner(t, node_id, &bound_node.kind, laid_out_node, Some(&ov)),
        )
    }

    fn paint_non_box_inner(
        &mut self,
        target: &mut RenderTarget<'_>,
        node_id: NodeId,
        bound_kind: &BoundNode,
        laid_out_node: &crate::compiler::layout::LaidOutNode,
        ov: Option<&ValidatedTargetOverride>,
    ) -> Result<(), F10Error> {
        match bound_kind {
            BoundNode::Box(_) => Ok(()),
            BoundNode::Stack(stack) => {
                for item in &stack.children {
                    self.paint_node(target, item.node)?;
                }
                Ok(())
            }
            BoundNode::Row(row) => {
                for item in &row.children {
                    self.paint_node(target, item.node)?;
                }
                Ok(())
            }
            BoundNode::Grid(grid) => {
                match &grid.items {
                    ValidatedGridItems::Pinned(items) => {
                        for item in items {
                            self.paint_node(target, item.node)?;
                        }
                    }
                    ValidatedGridItems::Auto(items) => {
                        for item in items {
                            self.paint_node(target, item.node)?;
                        }
                    }
                }
                Ok(())
            }
            BoundNode::Layer(layer) => {
                for item in &layer.children {
                    self.paint_node(target, item.node)?;
                }
                Ok(())
            }
            BoundNode::Diagram(bound_diagram) => match &laid_out_node.kind {
                LaidOutNodeKind::Diagram(laid_out_diagram) => {
                    self.paint_diagram(target, node_id, bound_diagram, laid_out_diagram)
                }
                LaidOutNodeKind::Box { .. }
                | LaidOutNodeKind::Stack
                | LaidOutNodeKind::Row
                | LaidOutNodeKind::Grid(_)
                | LaidOutNodeKind::Layer
                | LaidOutNodeKind::Text(_)
                | LaidOutNodeKind::List(_)
                | LaidOutNodeKind::Table(_)
                | LaidOutNodeKind::Image { .. }
                | LaidOutNodeKind::Chart(_)
                | LaidOutNodeKind::Rule => Err(F10Error::RasterEmitFailed {
                    reason: format!("layout kind mismatch for diagram node {node_id}"),
                }),
            },
            BoundNode::Text(bound_text) => match &laid_out_node.kind {
                LaidOutNodeKind::Text(paragraph) => {
                    self.paint_text(target, bound_text, paragraph, laid_out_node.rect)
                }
                LaidOutNodeKind::Box { .. }
                | LaidOutNodeKind::Stack
                | LaidOutNodeKind::Row
                | LaidOutNodeKind::Grid(_)
                | LaidOutNodeKind::Layer
                | LaidOutNodeKind::Diagram(_)
                | LaidOutNodeKind::List(_)
                | LaidOutNodeKind::Table(_)
                | LaidOutNodeKind::Image { .. }
                | LaidOutNodeKind::Chart(_)
                | LaidOutNodeKind::Rule => Err(F10Error::RasterEmitFailed {
                    reason: format!("layout kind mismatch for text node {node_id}"),
                }),
            },
            BoundNode::List(bound_list) => match &laid_out_node.kind {
                LaidOutNodeKind::List(laid_out_list) => self.paint_list(
                    target,
                    node_id,
                    bound_list,
                    laid_out_list,
                    laid_out_node.rect,
                ),
                LaidOutNodeKind::Box { .. }
                | LaidOutNodeKind::Stack
                | LaidOutNodeKind::Row
                | LaidOutNodeKind::Grid(_)
                | LaidOutNodeKind::Layer
                | LaidOutNodeKind::Diagram(_)
                | LaidOutNodeKind::Text(_)
                | LaidOutNodeKind::Table(_)
                | LaidOutNodeKind::Image { .. }
                | LaidOutNodeKind::Chart(_)
                | LaidOutNodeKind::Rule => Err(F10Error::RasterEmitFailed {
                    reason: format!("layout kind mismatch for list node {node_id}"),
                }),
            },
            BoundNode::Table(bound_table) => match &laid_out_node.kind {
                LaidOutNodeKind::Table(laid_out_table) => self.paint_table(
                    target,
                    node_id,
                    bound_table,
                    laid_out_table,
                    laid_out_node.rect,
                ),
                LaidOutNodeKind::Box { .. }
                | LaidOutNodeKind::Stack
                | LaidOutNodeKind::Row
                | LaidOutNodeKind::Grid(_)
                | LaidOutNodeKind::Layer
                | LaidOutNodeKind::Diagram(_)
                | LaidOutNodeKind::Text(_)
                | LaidOutNodeKind::List(_)
                | LaidOutNodeKind::Image { .. }
                | LaidOutNodeKind::Chart(_)
                | LaidOutNodeKind::Rule => Err(F10Error::RasterEmitFailed {
                    reason: format!("layout kind mismatch for table node {node_id}"),
                }),
            },
            BoundNode::Image(bound_image) => match &laid_out_node.kind {
                LaidOutNodeKind::Image { draw_rect } => self.paint_image(
                    target,
                    node_id,
                    bound_image,
                    laid_out_node.rect,
                    *draw_rect,
                    ov.and_then(|o| o.stroke_reveal),
                ),
                LaidOutNodeKind::Box { .. }
                | LaidOutNodeKind::Stack
                | LaidOutNodeKind::Row
                | LaidOutNodeKind::Grid(_)
                | LaidOutNodeKind::Layer
                | LaidOutNodeKind::Diagram(_)
                | LaidOutNodeKind::Text(_)
                | LaidOutNodeKind::List(_)
                | LaidOutNodeKind::Table(_)
                | LaidOutNodeKind::Chart(_)
                | LaidOutNodeKind::Rule => Err(F10Error::RasterEmitFailed {
                    reason: format!("layout kind mismatch for image node {node_id}"),
                }),
            },
            BoundNode::Chart(_) => match &laid_out_node.kind {
                LaidOutNodeKind::Chart(scene) => {
                    let chart_ov = self.frame.and_then(|fs| fs.chart_overrides.get(&node_id));
                    let mut chart_ctx = ChartRasterContext {
                        fonts: &self.inner.fonts,
                        glyph_cache: self.glyph_cache,
                        chart_texts: self.chart_texts,
                        dashed_paths: self.dashed_paths,
                        overrides: chart_ov,
                    };
                    paint_chart_scene(
                        target,
                        &mut chart_ctx,
                        node_id,
                        laid_out_node.rect.x().get(),
                        laid_out_node.rect.y().get(),
                        scene,
                    )
                }
                LaidOutNodeKind::Box { .. }
                | LaidOutNodeKind::Stack
                | LaidOutNodeKind::Row
                | LaidOutNodeKind::Grid(_)
                | LaidOutNodeKind::Layer
                | LaidOutNodeKind::Diagram(_)
                | LaidOutNodeKind::Text(_)
                | LaidOutNodeKind::List(_)
                | LaidOutNodeKind::Table(_)
                | LaidOutNodeKind::Image { .. }
                | LaidOutNodeKind::Rule => Err(F10Error::RasterEmitFailed {
                    reason: format!("layout kind mismatch for chart node {node_id}"),
                }),
            },
            BoundNode::Rule(bound_rule) => paint_rule(
                target,
                self.dashed_paths,
                bound_rule,
                laid_out_node.rect,
                ov.and_then(|o| o.stroke_reveal),
            ),
        }
    }

    fn paint_box(
        &mut self,
        target: &mut RenderTarget<'_>,
        node_id: NodeId,
        box_node: &BoundBox,
        rect: Rect,
        ov: Option<&ValidatedTargetOverride>,
        box_mode: BoxRenderMode,
    ) -> Result<(), F10Error> {
        let box_opacity = if box_node.opacity.is_finite() {
            box_node.opacity.clamp(0.0, 1.0)
        } else {
            1.0
        };
        let ov_opacity = ov.and_then(|o| o.opacity).unwrap_or(1.0);
        let opacity = box_opacity * ov_opacity;
        if opacity <= 0.0 || ov.is_some_and(|o| o.transform.is_some_and(|t| t.is_singular())) {
            return Ok(());
        }

        let x = rect.x().get();
        let y = rect.y().get();
        let w = rect.width().get();
        let h = rect.height().get();
        let rect_bbox = [x, y, x + w, y + h];

        let layer_bbox = if opacity < 1.0 {
            if box_mode == BoxRenderMode::StrokeOnly {
                rect_bbox
            } else if box_node.clip {
                if w <= 0.0 || h <= 0.0 {
                    return Ok(());
                }
                rect_bbox
            } else {
                let Some(bbox) = compute_subtree_bounds_excluding(
                    &self.inner.doc,
                    &self.inner.layout,
                    node_id,
                    self.frame,
                    self.active_excluded(),
                ) else {
                    return Ok(());
                };
                bbox
            }
        } else {
            rect_bbox
        };

        let Some(ov) = ov else {
            if opacity >= 1.0 {
                return self.paint_box_contents(target, box_node, rect, box_mode);
            }
            return target.with_opacity_layer(opacity, layer_bbox, |layer_target| {
                self.paint_box_contents(layer_target, box_node, rect, box_mode)
            });
        };

        with_override_scope(
            target,
            OverrideScope {
                opacity,
                transform: ov.transform,
                anchor_bbox: rect_bbox,
                layer_bbox,
            },
            |t| self.paint_box_contents(t, box_node, rect, box_mode),
        )
    }

    fn paint_box_contents(
        &mut self,
        target: &mut RenderTarget<'_>,
        box_node: &BoundBox,
        rect: Rect,
        box_mode: BoxRenderMode,
    ) -> Result<(), F10Error> {
        let x = rect.x().get();
        let y = rect.y().get();
        let w = rect.width().get();
        let h = rect.height().get();
        let clamped_radius = clamp_radius(box_node.radius.get(), w, h);

        let (paint_fill, paint_child, paint_stroke) = match box_mode {
            BoxRenderMode::Full => (true, true, true),
            BoxRenderMode::PreDescendant => (true, true, false),
            BoxRenderMode::StrokeOnly => (false, false, true),
            BoxRenderMode::DescendantOnly => (false, true, false),
        };

        // Paint order: opacity -> fill -> optional rounded clip -> child -> pop clip -> stroke -> pop opacity.
        if paint_fill && let Some(fill) = &box_node.fill {
            paint_rect_fill(target, x, y, w, h, clamped_radius, fill);
        }

        if paint_child && let Some(child_id) = box_node.child {
            if box_node.clip {
                if w > 0.0
                    && h > 0.0
                    && let Some(clip_path) = rounded_rect_path(x, y, w, h, clamped_radius)
                {
                    let page_ts = target.page_transform();
                    target.with_clip_path(&clip_path, FillRule::Winding, page_ts, |t| {
                        self.paint_node(t, child_id)
                    })?;
                }
            } else {
                self.paint_node(target, child_id)?;
            }
        }

        if paint_stroke && let Some(stroke) = &box_node.stroke {
            paint_box_stroke(target, x, y, w, h, clamped_radius, stroke)?;
        }

        Ok(())
    }

    fn collect_label_knockouts(
        &self,
        node_id: NodeId,
        inherited_ov_op: f32,
        inherited_ts: Transform,
        owner_op: f32,
        out: &mut Vec<LabelKnockoutShape>,
    ) {
        if self
            .active_excluded()
            .is_some_and(|ex| ex.contains(&node_id))
        {
            return;
        }
        let (Some(bound_node), Some(laid_out_node)) = (
            self.inner.doc.node(node_id),
            self.inner.layout.node(node_id),
        ) else {
            return;
        };

        let node_ov = self.node_override(node_id);
        if node_ov.is_some_and(|o| o.transform.is_some_and(|t| t.is_singular())) {
            return;
        }
        let ov_op = inherited_ov_op * node_ov.and_then(|o| o.opacity).unwrap_or(1.0);
        if !ov_op.is_finite() || ov_op <= 0.0 {
            return;
        }

        let rect_bbox = rect_to_bbox(laid_out_node.rect);
        let ts = if let Some(tr) = node_ov.and_then(|o| o.transform)
            && let Some(local) =
                build_transform_2d(tr, resolve_anchor_point(tr.anchor, rect_bbox, None))
        {
            inherited_ts.pre_concat(local)
        } else {
            inherited_ts
        };

        match &bound_node.kind {
            BoundNode::Box(bound_box) => {
                let box_opacity = if bound_box.opacity.is_finite() {
                    bound_box.opacity.clamp(0.0, 1.0)
                } else {
                    1.0
                };
                if box_opacity < 1.0 {
                    return;
                }
                if bound_box.fill.as_ref().is_some_and(is_opaque_fill) {
                    if ov_op < 1.0 {
                        let rect = laid_out_node.rect;
                        let x = rect.x().get();
                        let y = rect.y().get();
                        let w = rect.width().get();
                        let h = rect.height().get();
                        if w > 0.0 && h > 0.0 {
                            let r = clamp_radius(bound_box.radius.get(), w, h);
                            if let Some(path) = rounded_rect_path(x, y, w, h, r) {
                                let k = if owner_op <= 0.0 {
                                    1.0
                                } else {
                                    (ov_op / owner_op).clamp(0.0, 1.0)
                                };
                                let weight_u8 =
                                    (f64::from(k) * 255.0).round().clamp(0.0, 255.0) as u8;
                                if weight_u8 > 0 {
                                    out.push(LabelKnockoutShape {
                                        path,
                                        transform: ts,
                                        weight_u8,
                                    });
                                }
                            }
                        }
                    }
                    return;
                }
                if let Some(child_id) = bound_box.child
                    && (!bound_box.clip
                        || (laid_out_node.rect.width().get() > 0.0
                            && laid_out_node.rect.height().get() > 0.0))
                {
                    self.collect_label_knockouts(child_id, ov_op, ts, owner_op, out);
                }
            }
            BoundNode::Stack(stack) => {
                for item in &stack.children {
                    self.collect_label_knockouts(item.node, ov_op, ts, owner_op, out);
                }
            }
            BoundNode::Row(row) => {
                for item in &row.children {
                    self.collect_label_knockouts(item.node, ov_op, ts, owner_op, out);
                }
            }
            BoundNode::Grid(grid) => match &grid.items {
                ValidatedGridItems::Pinned(items) => {
                    for item in items {
                        self.collect_label_knockouts(item.node, ov_op, ts, owner_op, out);
                    }
                }
                ValidatedGridItems::Auto(items) => {
                    for item in items {
                        self.collect_label_knockouts(item.node, ov_op, ts, owner_op, out);
                    }
                }
            },
            BoundNode::Layer(layer) => {
                for item in &layer.children {
                    self.collect_label_knockouts(item.node, ov_op, ts, owner_op, out);
                }
            }
            BoundNode::Diagram(_)
            | BoundNode::Text(_)
            | BoundNode::List(_)
            | BoundNode::Table(_)
            | BoundNode::Image(_)
            | BoundNode::Chart(_)
            | BoundNode::Rule(_) => {}
        }
    }

    /// Builds an inverted allow-mask knocking out diagram connector strokes beneath dimmed opaque
    /// connector label pills (`0 < ov_op < 1`), preserving exact resting pixels when no pill is dimmed.
    fn build_diagram_label_knockout_mask(
        &self,
        target: &mut RenderTarget<'_>,
        laid_out_diagram: &LaidOutDiagram,
        diag_ov: Option<&ValidatedDiagramOverrides>,
    ) -> Result<Option<Mask>, F10Error> {
        if self.frame.is_none_or(|fs| !fs.has_active_overrides) {
            return Ok(None);
        }

        let empty_branch_map: IndexMap<(usize, usize), ValidatedTargetOverride> = IndexMap::new();
        let branch_overrides = diag_ov
            .map(|d| &d.bus_branch_overrides)
            .unwrap_or(&empty_branch_map);

        let mut shapes: Vec<LabelKnockoutShape> = Vec::new();
        for (conn_idx, laid_out_conn) in laid_out_diagram.connectors.iter().enumerate() {
            let conn_ov = diag_ov
                .and_then(|d| d.connector_overrides.get(&conn_idx))
                .filter(|ov| !ov.is_resting_identity());
            let conn_op = connector_effective_opacity(conn_ov);

            match laid_out_conn {
                LaidOutConnector::Edge { label_nodes, .. } => {
                    for &label_node in label_nodes {
                        self.collect_label_knockouts(
                            label_node,
                            1.0,
                            Transform::identity(),
                            conn_op,
                            &mut shapes,
                        );
                    }
                }
                LaidOutConnector::Bus {
                    drops,
                    trunk_label_nodes,
                    branch_label_nodes,
                    ..
                } => {
                    let trunk_op =
                        conn_op * bus_trunk_opacity(drops.len(), conn_idx, branch_overrides);
                    for &label_node in trunk_label_nodes {
                        self.collect_label_knockouts(
                            label_node,
                            1.0,
                            Transform::identity(),
                            trunk_op,
                            &mut shapes,
                        );
                    }
                    for (b_idx, branch_labels) in branch_label_nodes.iter().enumerate() {
                        let branch_op = conn_op
                            * bus_branch_effective_opacity(
                                branch_overrides.get(&(conn_idx, b_idx)),
                            );
                        for &label_node in branch_labels {
                            self.collect_label_knockouts(
                                label_node,
                                1.0,
                                Transform::identity(),
                                branch_op,
                                &mut shapes,
                            );
                        }
                    }
                }
            }
        }

        if shapes.is_empty() {
            return Ok(None);
        }

        let width = target.pixmap.width();
        let height = target.pixmap.height();
        let page_ts = target.page_transform();
        let mut accum_mask = target.mask_pool.acquire(width, height)?;
        let mut scratch_mask: Option<Mask> = None;

        for (idx, shape) in shapes.iter().enumerate() {
            let full_ts = page_ts.pre_concat(shape.transform);
            if idx == 0 {
                accum_mask.fill_path(&shape.path, FillRule::Winding, true, full_ts);
                if shape.weight_u8 < 255 {
                    for dst in accum_mask.data_mut().iter_mut() {
                        *dst = premultiply_u8(*dst, shape.weight_u8);
                    }
                }
            } else {
                let scratch = match scratch_mask.as_mut() {
                    Some(mask) => {
                        mask.clear();
                        mask
                    }
                    None => match target.mask_pool.acquire(width, height) {
                        Ok(mask) => scratch_mask.insert(mask),
                        Err(err) => {
                            target.mask_pool.release(accum_mask);
                            return Err(err);
                        }
                    },
                };
                scratch.fill_path(&shape.path, FillRule::Winding, true, full_ts);
                for (dst, &cov) in accum_mask.data_mut().iter_mut().zip(scratch.data().iter()) {
                    let contrib = if shape.weight_u8 == 255 {
                        cov
                    } else {
                        premultiply_u8(cov, shape.weight_u8)
                    };
                    *dst = union_coverage_u8(*dst, contrib);
                }
            }
        }

        if let Some(scratch) = scratch_mask {
            target.mask_pool.release(scratch);
        }

        if let Some(parent) = target.clips.active() {
            for (dst, &parent_a) in accum_mask.data_mut().iter_mut().zip(parent.data().iter()) {
                *dst = premultiply_u8(255_u8.saturating_sub(*dst), parent_a);
            }
        } else {
            for dst in accum_mask.data_mut().iter_mut() {
                *dst = 255_u8.saturating_sub(*dst);
            }
        }

        Ok(Some(accum_mask))
    }

    fn paint_diagram_connectors(
        &mut self,
        target: &mut RenderTarget<'_>,
        node_id: NodeId,
        bound_diagram: &BoundDiagram,
        laid_out_diagram: &LaidOutDiagram,
        diag_ov: Option<&ValidatedDiagramOverrides>,
    ) -> Result<(), F10Error> {
        for (conn_idx, (bound_conn, laid_out_conn)) in bound_diagram
            .connectors
            .iter()
            .zip(&laid_out_diagram.connectors)
            .enumerate()
        {
            paint_single_diagram_connector(
                target,
                self.dashed_paths,
                node_id,
                conn_idx,
                bound_conn,
                laid_out_conn,
                diag_ov,
            )?;
        }

        Ok(())
    }

    fn paint_diagram(
        &mut self,
        target: &mut RenderTarget<'_>,
        node_id: NodeId,
        bound_diagram: &BoundDiagram,
        laid_out_diagram: &LaidOutDiagram,
    ) -> Result<(), F10Error> {
        if bound_diagram.connectors.len() != laid_out_diagram.connectors.len() {
            return Err(F10Error::RasterEmitFailed {
                reason: format!(
                    "diagram connector count mismatch for node {node_id}: bound has {}, layout has {}",
                    bound_diagram.connectors.len(),
                    laid_out_diagram.connectors.len()
                ),
            });
        }

        // Uniform paint z-order: child -> all connector strokes/arrowheads -> all connector labels.
        self.paint_node(target, bound_diagram.child)?;

        let paint_connectors = match &self.morph_paint {
            None | Some(MorphPaintMode::Actor(_)) => true,
            Some(MorphPaintMode::Unmatched(filter)) => match filter.pass {
                UnmatchedPass::Behind => !filter.foreground_diagram_connectors.contains(&node_id),
                UnmatchedPass::Foreground => {
                    self.morph_in_foreground
                        || filter.foreground_diagram_connectors.contains(&node_id)
                }
            },
        };

        if paint_connectors {
            let diag_ov = self
                .frame
                .and_then(|fs| fs.diagram_overrides.get(&node_id))
                .filter(|ov| ov.has_active);

            if let Some(knockout_mask) =
                self.build_diagram_label_knockout_mask(target, laid_out_diagram, diag_ov)?
            {
                target.with_clip_mask(knockout_mask, |t| {
                    self.paint_diagram_connectors(
                        t,
                        node_id,
                        bound_diagram,
                        laid_out_diagram,
                        diag_ov,
                    )
                })?;
            } else {
                self.paint_diagram_connectors(
                    target,
                    node_id,
                    bound_diagram,
                    laid_out_diagram,
                    diag_ov,
                )?;
            }
        }

        // Connector labels lowered directly into `node_overrides` paint cleanly in z-order.
        for laid_out_conn in &laid_out_diagram.connectors {
            match laid_out_conn {
                LaidOutConnector::Edge { label_nodes, .. } => {
                    for &label_node in label_nodes {
                        self.paint_node(target, label_node)?;
                    }
                }
                LaidOutConnector::Bus {
                    trunk_label_nodes,
                    branch_label_nodes,
                    ..
                } => {
                    for &label_node in trunk_label_nodes {
                        self.paint_node(target, label_node)?;
                    }
                    for branch_labels in branch_label_nodes {
                        for &label_node in branch_labels {
                            self.paint_node(target, label_node)?;
                        }
                    }
                }
            }
        }

        Ok(())
    }

    fn paint_text(
        &mut self,
        target: &mut RenderTarget<'_>,
        text_node: &BoundText,
        paragraph: &ShapedParagraph,
        rect: Rect,
    ) -> Result<(), F10Error> {
        paint_paragraph(
            target,
            &self.inner.fonts,
            self.glyph_cache,
            paragraph,
            rect.x().get(),
            rect.y().get(),
            |run_idx| {
                text_node
                    .runs
                    .get(run_idx)
                    .map(|run| (run.style, run.link_index))
                    .ok_or_else(|| F10Error::RasterEmitFailed {
                        reason: format!(
                            "glyph run index {run_idx} out of bounds for {} bound runs",
                            text_node.runs.len()
                        ),
                    })
            },
        )
    }

    fn paint_list(
        &mut self,
        target: &mut RenderTarget<'_>,
        node_id: NodeId,
        bound_list: &BoundList,
        laid_out_list: &LaidOutList,
        rect: Rect,
    ) -> Result<(), F10Error> {
        let mut bound_items = Vec::new();
        collect_bound_list_items(&bound_list.items, &mut bound_items);
        if bound_items.len() != laid_out_list.items.len() {
            return Err(F10Error::RasterEmitFailed {
                reason: format!(
                    "list item count mismatch for node {node_id}: bound has {} items, layout has {}",
                    bound_items.len(),
                    laid_out_list.items.len()
                ),
            });
        }

        let node_x = rect.x().get();
        let node_y = rect.y().get();
        let item_overrides = self
            .frame
            .and_then(|fs| fs.list_overrides.get(&node_id))
            .filter(|m| m.values().any(|ov| !ov.is_resting_identity()));

        for (item_idx, (bound_item, laid_out_item)) in bound_items
            .into_iter()
            .zip(&laid_out_list.items)
            .enumerate()
        {
            let item_ov = item_overrides
                .and_then(|m| m.get(&item_idx))
                .filter(|ov| !ov.is_resting_identity());

            let mut paint_item_inner = |t: &mut RenderTarget<'_>| -> Result<(), F10Error> {
                match (&bound_list.marker, &laid_out_item.marker) {
                    (
                        BoundListMarker::Disc { color, .. },
                        LaidOutListMarker::Disc { center, diameter },
                    ) => {
                        let cx = node_x + center.x.get();
                        let cy = node_y + center.y.get();
                        let d = diameter.get();
                        if !cx.is_finite() || !cy.is_finite() || !d.is_finite() {
                            return Err(F10Error::RasterEmitFailed {
                                reason: format!(
                                    "non-finite disc marker geometry ({cx}, {cy}, d={d})"
                                ),
                            });
                        }
                        if d > 0.0
                            && let Some(path) = circle_path(cx, cy, d * 0.5)
                        {
                            let paint = solid_paint(*color);
                            t.fill_path_in_page(&path, &paint, FillRule::Winding);
                        }
                    }
                    (
                        BoundListMarker::Square { color, .. },
                        LaidOutListMarker::Square { rect: marker_rect },
                    )
                    | (
                        BoundListMarker::Dash { color, .. },
                        LaidOutListMarker::Dash { rect: marker_rect },
                    ) => {
                        let mx = node_x + marker_rect.x().get();
                        let my = node_y + marker_rect.y().get();
                        let mw = marker_rect.width().get();
                        let mh = marker_rect.height().get();
                        if !mx.is_finite() || !my.is_finite() || !mw.is_finite() || !mh.is_finite()
                        {
                            return Err(F10Error::RasterEmitFailed {
                                reason: format!(
                                    "non-finite rect marker geometry ({mx}, {my}, {mw} x {mh})"
                                ),
                            });
                        }
                        if mw > 0.0
                            && mh > 0.0
                            && let Some(path) = rounded_rect_path(mx, my, mw, mh, 0.0)
                        {
                            let paint = solid_paint(*color);
                            t.fill_path_in_page(&path, &paint, FillRule::Winding);
                        }
                    }
                    (
                        BoundListMarker::Number { style, .. },
                        LaidOutListMarker::Number { origin, paragraph },
                    ) => {
                        paint_paragraph(
                            t,
                            &self.inner.fonts,
                            self.glyph_cache,
                            paragraph,
                            node_x + origin.x.get(),
                            node_y + origin.y.get(),
                            |run_idx| {
                                if run_idx == 0 {
                                    Ok((*style, None))
                                } else {
                                    Err(F10Error::RasterEmitFailed {
                                        reason: format!(
                                            "number marker glyph run index {run_idx} out of bounds for 1 marker run"
                                        ),
                                    })
                                }
                            },
                        )?;
                    }
                    (
                        BoundListMarker::Disc { .. },
                        LaidOutListMarker::Square { .. }
                        | LaidOutListMarker::Dash { .. }
                        | LaidOutListMarker::Number { .. },
                    )
                    | (
                        BoundListMarker::Square { .. },
                        LaidOutListMarker::Disc { .. }
                        | LaidOutListMarker::Dash { .. }
                        | LaidOutListMarker::Number { .. },
                    )
                    | (
                        BoundListMarker::Dash { .. },
                        LaidOutListMarker::Disc { .. }
                        | LaidOutListMarker::Square { .. }
                        | LaidOutListMarker::Number { .. },
                    )
                    | (
                        BoundListMarker::Number { .. },
                        LaidOutListMarker::Disc { .. }
                        | LaidOutListMarker::Square { .. }
                        | LaidOutListMarker::Dash { .. },
                    ) => {
                        return Err(F10Error::RasterEmitFailed {
                            reason: format!("list marker kind mismatch for node {node_id}"),
                        });
                    }
                }

                paint_paragraph(
                    t,
                    &self.inner.fonts,
                    self.glyph_cache,
                    &laid_out_item.paragraph,
                    node_x + laid_out_item.text_origin.x.get(),
                    node_y + laid_out_item.text_origin.y.get(),
                    |run_idx| {
                        bound_item
                            .runs
                            .get(run_idx)
                            .map(|run| (run.style, run.link_index))
                            .ok_or_else(|| F10Error::RasterEmitFailed {
                                reason: format!(
                                    "glyph run index {run_idx} out of bounds for {} bound runs",
                                    bound_item.runs.len()
                                ),
                            })
                    },
                )
            };

            if let Some(ov) = item_ov {
                let (anchor_bbox, layer_bbox) =
                    list_item_override_bboxes(rect.origin(), bound_list.leading, laid_out_item);
                with_override_scope(
                    target,
                    OverrideScope {
                        opacity: ov.opacity.unwrap_or(1.0),
                        transform: ov.transform,
                        anchor_bbox,
                        layer_bbox,
                    },
                    paint_item_inner,
                )?;
            } else {
                paint_item_inner(target)?;
            }
        }

        Ok(())
    }

    fn paint_table(
        &mut self,
        target: &mut RenderTarget<'_>,
        node_id: NodeId,
        bound_table: &BoundTable,
        laid_out_table: &LaidOutTable,
        rect: Rect,
    ) -> Result<(), F10Error> {
        validate_table_shape(node_id, bound_table, laid_out_table, EmitTarget::Raster)?;

        let table_x = rect.x().get();
        let table_y = rect.y().get();
        if !table_x.is_finite() || !table_y.is_finite() {
            return Err(F10Error::RasterEmitFailed {
                reason: format!(
                    "non-finite table origin ({table_x}, {table_y}) for node {node_id}"
                ),
            });
        }

        if let Some(table_ov) = self
            .frame
            .and_then(|fs| fs.table_overrides.get(&node_id))
            .filter(|ov| ov.has_active)
        {
            return self.paint_table_animated(
                target,
                node_id,
                bound_table,
                laid_out_table,
                rect,
                table_ov,
            );
        }

        // Exact Increment 2 resting fast path.
        let table_x_f64 = f64::from(table_x);
        let table_y_f64 = f64::from(table_y);

        // Layer 1: cell fills (solid or cell-local linear gradient).
        for (bound_row, laid_out_row) in bound_table.rows.iter().zip(&laid_out_table.rows) {
            for (bound_cell, laid_out_cell) in bound_row.cells.iter().zip(&laid_out_row.cells) {
                let Some(fill) = &bound_cell.fill else {
                    continue;
                };
                let cx = (table_x_f64 + f64::from(laid_out_cell.rect.x().get())) as f32;
                let cy = (table_y_f64 + f64::from(laid_out_cell.rect.y().get())) as f32;
                let cw = laid_out_cell.rect.width().get();
                let ch = laid_out_cell.rect.height().get();
                if !cx.is_finite() || !cy.is_finite() || !cw.is_finite() || !ch.is_finite() {
                    return Err(F10Error::RasterEmitFailed {
                        reason: format!(
                            "table cell fill rect ({cx}, {cy}, {cw} x {ch}) for node {node_id} overflows coordinate space"
                        ),
                    });
                }
                if cw <= 0.0 || ch <= 0.0 {
                    continue;
                }
                paint_rect_fill(target, cx, cy, cw, ch, 0.0, fill);
            }
        }

        // Layer 2: segmented interior vertical `colRule`s (painted beneath horizontal rules).
        for vrule in &laid_out_table.vertical_rules {
            let y1_f64 = table_y_f64 + f64::from(vrule.y_start.get());
            let y2_f64 = table_y_f64 + f64::from(vrule.y_end.get());
            let span_len = y2_f64 - y1_f64;
            if span_len > 0.0 && vrule.border.thickness_f64() > 0.0 {
                paint_table_border_band(
                    target,
                    Direction::Vertical,
                    table_x_f64 + f64::from(vrule.x.get()),
                    y1_f64 as f32,
                    y2_f64 as f32,
                    vrule.border,
                )?;
            }
        }

        // Layer 3: collapsed horizontal rules (painted over vertical `colRule`s).
        for hrule in &laid_out_table.horizontal_rules {
            let seg_w_f64 = f64::from(hrule.width.get());
            if seg_w_f64 > 0.0 && hrule.border.thickness_f64() > 0.0 {
                paint_table_border_band(
                    target,
                    Direction::Horizontal,
                    table_y_f64 + f64::from(hrule.y.get()),
                    table_x_f64 as f32,
                    (table_x_f64 + seg_w_f64) as f32,
                    hrule.border,
                )?;
            }
        }

        // Layer 4: cell text.
        for (bound_row, laid_out_row) in bound_table.rows.iter().zip(&laid_out_table.rows) {
            for (bound_cell, laid_out_cell) in bound_row.cells.iter().zip(&laid_out_row.cells) {
                let text_x = (table_x_f64 + f64::from(laid_out_cell.text_origin.x.get())) as f32;
                let text_y = (table_y_f64 + f64::from(laid_out_cell.text_origin.y.get())) as f32;
                if !text_x.is_finite() || !text_y.is_finite() {
                    return Err(F10Error::RasterEmitFailed {
                        reason: format!(
                            "table cell text origin ({text_x}, {text_y}) for node {node_id} overflows coordinate space"
                        ),
                    });
                }
                paint_paragraph(
                    target,
                    &self.inner.fonts,
                    self.glyph_cache,
                    &laid_out_cell.paragraph,
                    text_x,
                    text_y,
                    |run_idx| {
                        bound_cell
                            .runs
                            .get(run_idx)
                            .map(|run| (run.style, run.link_index))
                            .ok_or_else(|| F10Error::RasterEmitFailed {
                                reason: format!(
                                    "glyph run index {run_idx} out of bounds for {} bound table cell runs",
                                    bound_cell.runs.len()
                                ),
                            })
                    },
                )?;
            }
        }

        Ok(())
    }

    fn paint_table_animated(
        &mut self,
        target: &mut RenderTarget<'_>,
        node_id: NodeId,
        bound_table: &BoundTable,
        laid_out_table: &LaidOutTable,
        rect: Rect,
        table_ov: &ValidatedTableOverrides,
    ) -> Result<(), F10Error> {
        let row_count = bound_table.rows.len();
        let col_count = bound_table.columns.len();
        if row_count == 0 {
            return Ok(());
        }

        let table_x_f64 = f64::from(rect.x().get());
        let table_y_f64 = f64::from(rect.y().get());
        let table_x = rect.x().get();
        let table_y = rect.y().get();
        let tracks_w = laid_out_table.tracks_total_width.get();

        let effective_op = |ov: Option<&ValidatedTargetOverride>| -> f32 {
            match ov {
                None => 1.0,
                Some(o) => {
                    if o.transform.is_some_and(|t| t.is_singular()) {
                        0.0
                    } else {
                        o.opacity.unwrap_or(1.0)
                    }
                }
            }
        };

        let row_ops: Vec<f32> = (0..row_count)
            .map(|r| effective_op(table_ov.row_overrides.get(&r)))
            .collect();
        let col_ops: Vec<f32> = (0..col_count)
            .map(|c| effective_op(table_ov.col_overrides.get(&c)))
            .collect();

        // Horizontal rule ownership: boundary 0 -> row 0, boundary R -> row R-1,
        // interior boundary b -> row b if row_op[b] > row_op[b-1] else row b-1.
        let boundary_owner = |b: usize| -> usize {
            if b == 0 {
                0
            } else if b >= row_count {
                row_count - 1
            } else if row_ops[b] > row_ops[b - 1] {
                b
            } else {
                b - 1
            }
        };

        let row_rect_bbox_of = |r: usize| -> [f32; 4] {
            let row = &laid_out_table.rows[r];
            let top = table_y_f64 + f64::from(row.y.get());
            let bot = top + f64::from(row.height.get());
            [table_x, top as f32, table_x + tracks_w, bot as f32]
        };

        let row_transform_eq = |a: usize, b: usize| -> bool {
            table_rows_share_split_transform(
                table_ov,
                a,
                row_rect_bbox_of(a),
                b,
                row_rect_bbox_of(b),
            )
        };

        for r in 0..row_count {
            let row_op = row_ops[r];
            if row_op <= 0.0 {
                continue;
            }
            let row_ov = table_ov.row_overrides.get(&r);
            let bound_row = &bound_table.rows[r];
            let laid_out_row = &laid_out_table.rows[r];

            let row_top_f64 = table_y_f64 + f64::from(laid_out_row.y.get());
            let row_bot_f64 = row_top_f64 + f64::from(laid_out_row.height.get());

            // Compute row Y-band for vertical rules, bridging outer rules for first/last rows
            // and interior gaps uniquely by owner(b).
            let mut band_top_f64 = if r == 0 { table_y_f64 } else { row_top_f64 };
            let mut band_bot_f64 = if r + 1 == row_count {
                table_y_f64 + f64::from(rect.height().get())
            } else {
                row_bot_f64
            };
            if r > 0 && boundary_owner(r) == r && row_ops[r - 1] > 0.0 && row_transform_eq(r - 1, r)
            {
                let prev_end = table_y_f64
                    + f64::from(laid_out_table.rows[r - 1].y.get())
                    + f64::from(laid_out_table.rows[r - 1].height.get());
                band_top_f64 = band_top_f64.min(prev_end);
            }
            if r + 1 < row_count
                && boundary_owner(r + 1) == r
                && row_ops[r + 1] > 0.0
                && row_transform_eq(r, r + 1)
            {
                let next_start = table_y_f64 + f64::from(laid_out_table.rows[r + 1].y.get());
                band_bot_f64 = band_bot_f64.max(next_start);
            }

            // Compute row opacity-layer bbox covering cells (expanded by any single-column
            // `TableColumn` transform), paragraphs, and owned horizontal rules, while keeping
            // `row_rect_bbox` as `row_ov`'s resting anchor bbox.
            let mut row_bounds = SubtreeBounds::new();
            row_bounds.include_rect(
                table_x,
                band_top_f64 as f32,
                tracks_w,
                (band_bot_f64 - band_top_f64).max(0.0) as f32,
            );
            include_table_row_cells_bounds(
                table_x,
                table_y,
                r,
                laid_out_row,
                Some(table_ov),
                &mut row_bounds,
            );
            for hrule in &laid_out_table.horizontal_rules {
                if boundary_owner(hrule.boundary_index) == r {
                    let t = hrule.border.thickness_f64() as f32;
                    row_bounds.include_rect(table_x, table_y + hrule.y.get(), hrule.width.get(), t);
                }
            }
            let row_rect_bbox = row_rect_bbox_of(r);
            let row_layer_bbox = row_bounds.finish().unwrap_or(row_rect_bbox);

            let mut row_col_eff_ops = col_ops.clone();
            for (cell_idx, bound_cell) in bound_row.cells.iter().enumerate() {
                let cell_op = effective_op(table_ov.cell_overrides.get(&(r, cell_idx)));
                let col_span = bound_cell.col_span.get() as usize;
                let end_col = bound_cell.col_start.saturating_add(col_span).min(col_count);
                let cell_col_op = if col_span <= 1 {
                    col_ops.get(bound_cell.col_start).copied().unwrap_or(1.0)
                } else {
                    col_ops
                        .get(bound_cell.col_start..end_col)
                        .filter(|s| !s.is_empty())
                        .map_or(1.0, |slice| slice.iter().copied().fold(0.0_f32, f32::max))
                };
                let eff_cell_op = cell_col_op * cell_op;
                for slot in row_col_eff_ops
                    .get_mut(bound_cell.col_start..end_col)
                    .into_iter()
                    .flatten()
                {
                    *slot = eff_cell_op;
                }
            }

            with_override_scope(
                target,
                OverrideScope {
                    opacity: row_op,
                    transform: row_ov.and_then(|o| o.transform),
                    anchor_bbox: row_rect_bbox,
                    layer_bbox: row_layer_bbox,
                },
                |row_t| {
                    // 1. Cell fills (with column + cell overrides).
                    for (cell_idx, (bound_cell, laid_out_cell)) in
                        bound_row.cells.iter().zip(&laid_out_row.cells).enumerate()
                    {
                        let Some(fill) = &bound_cell.fill else {
                            continue;
                        };
                        let cx = (table_x_f64 + f64::from(laid_out_cell.rect.x().get())) as f32;
                        let cy = (table_y_f64 + f64::from(laid_out_cell.rect.y().get())) as f32;
                        let cw = laid_out_cell.rect.width().get();
                        let ch = laid_out_cell.rect.height().get();
                        if cw <= 0.0 || ch <= 0.0 {
                            continue;
                        }
                        let cell_rect_bbox = [cx, cy, cx + cw, cy + ch];
                        paint_with_table_cell_override(
                            row_t,
                            table_ov,
                            &col_ops,
                            TableCellScope {
                                raw_row_index: r,
                                cell_index: cell_idx,
                                col_start: bound_cell.col_start,
                                col_span: bound_cell.col_span.get() as usize,
                                rect_bbox: cell_rect_bbox,
                                layer_bbox: cell_rect_bbox,
                            },
                            |ct| {
                                paint_rect_fill(ct, cx, cy, cw, ch, 0.0, fill);
                                Ok(())
                            },
                        )?;
                    }

                    // 2. Row-clipped vertical rule slices (dash-phase preserving for Dashed/Dotted).
                    for vrule in &laid_out_table.vertical_rules {
                        let vy_start_f64 = table_y_f64 + f64::from(vrule.y_start.get());
                        let vy_end_f64 = table_y_f64 + f64::from(vrule.y_end.get());
                        let slice_top = band_top_f64.max(vy_start_f64);
                        let slice_bot = band_bot_f64.min(vy_end_f64);
                        if slice_bot <= slice_top || vrule.border.thickness_f64() <= 0.0 {
                            continue;
                        }
                        let left_eff_op =
                            row_col_eff_ops.get(vrule.col_after).copied().unwrap_or(1.0);
                        let right_eff_op = row_col_eff_ops
                            .get(vrule.col_after + 1)
                            .copied()
                            .unwrap_or(1.0);
                        let rule_scale = left_eff_op.max(right_eff_op);
                        if rule_scale <= 0.0 {
                            continue;
                        }
                        let scaled_border = scale_table_border_alpha(vrule.border, rule_scale);
                        let vx_f64 = table_x_f64 + f64::from(vrule.x.get());
                        match scaled_border {
                            BoundTableBorder::Solid { .. } | BoundTableBorder::Double { .. } => {
                                paint_table_border_band(
                                    row_t,
                                    Direction::Vertical,
                                    vx_f64,
                                    slice_top as f32,
                                    slice_bot as f32,
                                    scaled_border,
                                )?;
                            }
                            BoundTableBorder::Dashed { .. } | BoundTableBorder::Dotted { .. } => {
                                let thickness = scaled_border.thickness_f64() as f32;
                                let clip_pad = thickness.max(1.0) * 2.0;
                                // Avoid double-antialiasing at the rule's true start/end edges (`vy_start`/`vy_end`)
                                // by padding past the natural endpoints, and snap interior shared row-split edges to
                                // integer device-pixel boundaries when adjacent rows share transform/clip so adjacent
                                // row slices cover 100% of every pixel without a 0.75-alpha seam.
                                let page_ts = row_t.page_transform();
                                let snap_y = |slice: f64| -> f32 {
                                    if page_ts.kx == 0.0 && page_ts.ky == 0.0 && page_ts.sy > 0.0 {
                                        let sy = f64::from(page_ts.sy);
                                        let ty = f64::from(page_ts.ty);
                                        (((ty + slice * sy).round() - ty) / sy) as f32
                                    } else {
                                        slice as f32
                                    }
                                };
                                let clip_top = if slice_top <= vy_start_f64 + 1e-6 {
                                    (vy_start_f64 as f32) - clip_pad
                                } else if r > 0
                                    && row_ops[r - 1] > 0.0
                                    && row_transform_eq(r - 1, r)
                                {
                                    snap_y(slice_top)
                                } else {
                                    slice_top as f32
                                };
                                let clip_bot = if slice_bot >= vy_end_f64 - 1e-6 {
                                    (vy_end_f64 as f32) + clip_pad
                                } else if r + 1 < row_count
                                    && row_ops[r + 1] > 0.0
                                    && row_transform_eq(r, r + 1)
                                {
                                    snap_y(slice_bot)
                                } else {
                                    slice_bot as f32
                                };
                                if clip_bot > clip_top
                                    && let Some(clip_path) = rounded_rect_path(
                                        (vx_f64 as f32) - clip_pad,
                                        clip_top,
                                        thickness + clip_pad * 2.0,
                                        clip_bot - clip_top,
                                        0.0,
                                    )
                                {
                                    row_t.with_clip_path(
                                        &clip_path,
                                        FillRule::Winding,
                                        page_ts,
                                        |ct| {
                                            paint_table_border_band(
                                                ct,
                                                Direction::Vertical,
                                                vx_f64,
                                                vy_start_f64 as f32,
                                                vy_end_f64 as f32,
                                                scaled_border,
                                            )
                                        },
                                    )?;
                                }
                            }
                        }
                    }

                    // 3. Owned horizontal rules (painted over vertical rules).
                    for hrule in &laid_out_table.horizontal_rules {
                        if boundary_owner(hrule.boundary_index) != r {
                            continue;
                        }
                        let seg_w_f64 = f64::from(hrule.width.get());
                        if seg_w_f64 > 0.0 && hrule.border.thickness_f64() > 0.0 {
                            paint_table_border_band(
                                row_t,
                                Direction::Horizontal,
                                table_y_f64 + f64::from(hrule.y.get()),
                                table_x_f64 as f32,
                                (table_x_f64 + seg_w_f64) as f32,
                                hrule.border,
                            )?;
                        }
                    }

                    // 4. Cell text (with column + cell overrides).
                    for (cell_idx, (bound_cell, laid_out_cell)) in
                        bound_row.cells.iter().zip(&laid_out_row.cells).enumerate()
                    {
                        let text_x =
                            (table_x_f64 + f64::from(laid_out_cell.text_origin.x.get())) as f32;
                        let text_y =
                            (table_y_f64 + f64::from(laid_out_cell.text_origin.y.get())) as f32;
                        let cx = table_x + laid_out_cell.rect.x().get();
                        let cy = table_y + laid_out_cell.rect.y().get();
                        let cw = laid_out_cell.rect.width().get();
                        let ch = laid_out_cell.rect.height().get();
                        let cell_rect_bbox = [cx, cy, cx + cw, cy + ch];
                        let mut cell_b = SubtreeBounds::new();
                        cell_b.include_bbox(cell_rect_bbox);
                        cell_b.include_paragraph(text_x, text_y, &laid_out_cell.paragraph);
                        let cell_layer_bbox = cell_b.finish().unwrap_or(cell_rect_bbox);
                        paint_with_table_cell_override(
                            row_t,
                            table_ov,
                            &col_ops,
                            TableCellScope {
                                raw_row_index: r,
                                cell_index: cell_idx,
                                col_start: bound_cell.col_start,
                                col_span: bound_cell.col_span.get() as usize,
                                rect_bbox: cell_rect_bbox,
                                layer_bbox: cell_layer_bbox,
                            },
                            |ct| {
                                paint_paragraph(
                                    ct,
                                    &self.inner.fonts,
                                    self.glyph_cache,
                                    &laid_out_cell.paragraph,
                                    text_x,
                                    text_y,
                                    |run_idx| {
                                        bound_cell
                                            .runs
                                            .get(run_idx)
                                            .map(|run| (run.style, run.link_index))
                                            .ok_or_else(|| F10Error::RasterEmitFailed {
                                                reason: format!(
                                                    "glyph run index {run_idx} out of bounds for {} bound table cell runs",
                                                    bound_cell.runs.len()
                                                ),
                                            })
                                    },
                                )
                            },
                        )?;
                    }

                    Ok(())
                },
            )?;
        }

        let _ = node_id;
        Ok(())
    }

    fn paint_image(
        &mut self,
        target: &mut RenderTarget<'_>,
        node_id: NodeId,
        bound_image: &BoundImage,
        rect: Rect,
        draw_rect: Rect,
        node_stroke_reveal: Option<StrokeReveal>,
    ) -> Result<(), F10Error> {
        let Some(asset) = self.inner.doc.image(bound_image.asset_id) else {
            return Err(F10Error::RasterEmitFailed {
                reason: format!(
                    "missing bound image asset {} for node {node_id}",
                    bound_image.asset_id.as_usize()
                ),
            });
        };

        let rx = rect.x().get();
        let ry = rect.y().get();
        let rw = rect.width().get();
        let rh = rect.height().get();
        let dx = draw_rect.x().get();
        let dy = draw_rect.y().get();
        let dw = draw_rect.width().get();
        let dh = draw_rect.height().get();

        if !rx.is_finite()
            || !ry.is_finite()
            || !rw.is_finite()
            || !rh.is_finite()
            || !dx.is_finite()
            || !dy.is_finite()
            || !dw.is_finite()
            || !dh.is_finite()
        {
            return Err(F10Error::RasterEmitFailed {
                reason: format!("non-finite image geometry for node {node_id}"),
            });
        }

        if rw <= 0.0 || rh <= 0.0 || dw <= 0.0 || dh <= 0.0 {
            return Ok(());
        }

        match &asset.payload {
            DecodedImagePayload::Raster { orientation, .. } => {
                let _ = node_stroke_reveal;
                paint_raster_image(
                    target,
                    self.raster_images,
                    RasterImageDrawRequest {
                        asset_id: bound_image.asset_id,
                        asset,
                        orientation: *orientation,
                        fit: bound_image.fit,
                        slot_rect: [rx, ry, rw, rh],
                        draw_rect: [dx, dy, dw, dh],
                    },
                )
            }
            #[cfg(feature = "svg")]
            DecodedImagePayload::Svg {
                tree,
                has_visible_content,
                ..
            } => {
                let svg_ov = self
                    .frame
                    .and_then(|fs| fs.svg_overrides.get(&node_id))
                    .filter(|ov| ov.has_active);
                let has_active_node_reveal =
                    node_stroke_reveal.is_some_and(|sr| !sr.is_resting_identity());
                if !has_active_node_reveal && svg_ov.is_none() {
                    paint_svg_image(
                        target,
                        SvgImageDrawRequest {
                            asset_key: asset.key.as_str(),
                            tree,
                            has_visible_content: *has_visible_content,
                            fit: bound_image.fit,
                            slot_rect: [rx, ry, rw, rh],
                            draw_rect: [dx, dy, dw, dh],
                        },
                    )
                } else {
                    paint_animated_svg_image(
                        target,
                        self.dashed_paths,
                        AnimatedSvgDrawRequest {
                            asset_key: asset.key.as_str(),
                            tree,
                            has_visible_content: *has_visible_content,
                            fit: bound_image.fit,
                            slot_rect: rect,
                            draw_rect,
                            node_stroke_reveal,
                            svg_overrides: svg_ov,
                        },
                    )
                }
            }
        }
    }

    fn paint_spotlight(
        &mut self,
        target: &mut RenderTarget<'_>,
        spotlight: &ValidatedSpotlight,
        page_fill: Option<&BoundFill>,
        dest_rect: SkiaRect,
        wash_placed_rect: [f32; 4],
        opacity_scale: f32,
    ) -> Result<(), F10Error> {
        if opacity_scale <= 0.0 {
            return Ok(());
        }
        let eff_opacity = if opacity_scale == 1.0 {
            f64::from(spotlight.opacity)
        } else {
            f64::from(spotlight.opacity) * f64::from(opacity_scale.clamp(0.0, 1.0))
        };
        let wash_alpha = (eff_opacity * (1.0 - f64::from(spotlight.dim_opacity))).clamp(0.0, 1.0);
        let base_wash_u8 = (wash_alpha * 255.0).round() as u8;
        if base_wash_u8 == 0 {
            return Ok(());
        }

        let width = target.pixmap.width();
        let height = target.pixmap.height();
        let page_ts = target.page_transform();
        let mut accum_mask = target.mask_pool.acquire(width, height)?;
        let mut scratch_mask: Option<Mask> = None;
        let mut applied_cutouts = 0_usize;

        for cutout in &spotlight.cutouts {
            let w_u8 = (f64::from(cutout.weight).clamp(0.0, 1.0) * 255.0).round() as u8;
            if w_u8 == 0 {
                continue;
            }
            let Some(resolved) = self.resolve_emphasis_region_rects(&cutout.region) else {
                continue;
            };
            let mut pb = PathBuilder::new();
            let mut any_rect = false;
            for [x0, y0, x1, y1] in resolved.rects {
                let cx = x0 - cutout.padding;
                let cy = y0 - cutout.padding;
                let cw = (x1 - x0) + cutout.padding * 2.0;
                let ch = (y1 - y0) + cutout.padding * 2.0;
                if !cx.is_finite()
                    || !cy.is_finite()
                    || !cw.is_finite()
                    || !ch.is_finite()
                    || cw <= 0.0
                    || ch <= 0.0
                {
                    continue;
                }
                let radius = clamp_radius(cutout.radius, cw, ch);
                if push_rounded_rect(&mut pb, cx, cy, cw, ch, radius) {
                    any_rect = true;
                }
            }
            if !any_rect {
                continue;
            }
            let Some(path) = pb.finish() else {
                continue;
            };

            if applied_cutouts == 0 {
                accum_mask.fill_path(&path, FillRule::Winding, true, page_ts);
                if w_u8 < 255 {
                    for dst in accum_mask.data_mut().iter_mut() {
                        *dst = premultiply_u8(*dst, w_u8);
                    }
                }
            } else {
                let scratch = match scratch_mask.as_mut() {
                    Some(mask) => {
                        mask.clear();
                        mask
                    }
                    None => match target.mask_pool.acquire(width, height) {
                        Ok(mask) => scratch_mask.insert(mask),
                        Err(err) => {
                            target.mask_pool.release(accum_mask);
                            return Err(err);
                        }
                    },
                };
                scratch.fill_path(&path, FillRule::Winding, true, page_ts);
                for (dst, &cut) in accum_mask.data_mut().iter_mut().zip(scratch.data().iter()) {
                    let contrib = if w_u8 == 255 {
                        cut
                    } else {
                        premultiply_u8(cut, w_u8)
                    };
                    *dst = dst.saturating_add(contrib);
                }
            }
            applied_cutouts += 1;
        }

        if let Some(clip) = target.clips.active() {
            for (dst, &clip_a) in accum_mask.data_mut().iter_mut().zip(clip.data().iter()) {
                let inv = 255_u8.saturating_sub(*dst);
                let wash = premultiply_u8(inv, base_wash_u8);
                *dst = premultiply_u8(wash, clip_a);
            }
        } else {
            for dst in accum_mask.data_mut().iter_mut() {
                let inv = 255_u8.saturating_sub(*dst);
                *dst = premultiply_u8(inv, base_wash_u8);
            }
        }

        let wash_paint = make_effective_page_fill_paint(page_fill, wash_placed_rect);
        target.pixmap.fill_rect(
            dest_rect,
            &wash_paint,
            Transform::identity(),
            Some(&accum_mask),
        );

        if let Some(scratch) = scratch_mask {
            target.mask_pool.release(scratch);
        }
        target.mask_pool.release(accum_mask);
        Ok(())
    }

    fn paint_emphasis_boxes(
        &mut self,
        target: &mut RenderTarget<'_>,
        boxes: &[ValidatedEmphasisBox],
        page_fill: Option<&BoundFill>,
        opacity_scale: f32,
    ) -> Result<(), F10Error> {
        if opacity_scale <= 0.0 {
            return Ok(());
        }
        let scale_clamped = opacity_scale.clamp(0.0, 1.0);
        for eb in boxes {
            let eff_opacity = if opacity_scale == 1.0 {
                eb.opacity
            } else {
                (f64::from(eb.opacity) * f64::from(scale_clamped)) as f32
            };
            if eff_opacity <= 0.0 || eb.progress <= 0.0 {
                continue;
            }
            let Some(resolved) = self.resolve_emphasis_region_rects(&eb.region) else {
                continue;
            };
            let mut padded_rects: Vec<[f32; 4]> = Vec::with_capacity(resolved.rects.len());
            for [x0, y0, x1, y1] in resolved.rects {
                let ex = x0 - eb.padding;
                let ey = y0 - eb.padding;
                let ew = (x1 - x0) + eb.padding * 2.0;
                let eh = (y1 - y0) + eb.padding * 2.0;
                if !ex.is_finite()
                    || !ey.is_finite()
                    || !ew.is_finite()
                    || !eh.is_finite()
                    || ew <= 0.0
                    || eh <= 0.0
                {
                    continue;
                }
                padded_rects.push([ex, ey, ew, eh]);
            }
            if padded_rects.is_empty() {
                continue;
            }

            // 1. Optional fill pass (`Wash` or `Box` with `fill_color`): painted directly onto
            //    `target.pixmap` with `scale_rgba_alpha(fill_color, eff_opacity)` so `Multiply`
            //    and `Screen` blend against opaque page pixels and keep `alpha == 255`.
            if let Some(fill_color) = eb.fill_color {
                let scaled_fill = scale_rgba_alpha(fill_color, eff_opacity);
                if scaled_fill.a > 0 {
                    let mut fill_paint = solid_paint(scaled_fill);
                    fill_paint.blend_mode = resolve_emphasis_fill_blend(eb.fill_blend, page_fill);
                    if padded_rects.len() == 1 {
                        let [ex, ey, ew, eh] = padded_rects[0];
                        let radius = clamp_radius(eb.radius, ew, eh);
                        if let Some(fill_path) = rounded_rect_path(ex, ey, ew, eh, radius) {
                            if eb.progress >= 1.0 {
                                target.fill_path_in_page(
                                    &fill_path,
                                    &fill_paint,
                                    FillRule::Winding,
                                );
                            } else {
                                let clip_w = ew * eb.progress;
                                let clip_x = if resolved.is_rtl {
                                    ex + ew - clip_w
                                } else {
                                    ex
                                };
                                if clip_w > 0.0
                                    && let Some(clip_path) =
                                        rounded_rect_path(clip_x, ey, clip_w, eh, 0.0)
                                {
                                    let page_ts = target.page_transform();
                                    target.with_clip_path(
                                        &clip_path,
                                        FillRule::Winding,
                                        page_ts,
                                        |t| {
                                            t.fill_path_in_page(
                                                &fill_path,
                                                &fill_paint,
                                                FillRule::Winding,
                                            );
                                            Ok(())
                                        },
                                    )?;
                                }
                            }
                        }
                    } else {
                        paint_multi_rect_emphasis_fill(
                            target,
                            &padded_rects,
                            eb.radius,
                            eb.progress,
                            resolved.is_rtl,
                            &fill_paint,
                        )?;
                    }
                }
            }

            // 2. Stroke pass (`Box` rounded rects or `Underline` bottom edges) via `stroke_path_with_reveal`.
            let stroke_geom = match (eb.style, eb.stroke_color) {
                (EmphasisStyle::Box, Some(stroke_color)) => {
                    let half_sw = eb.stroke_width * 0.5;
                    let mut pb = PathBuilder::new();
                    let mut bounds = SubtreeBounds::new();
                    let mut any = false;
                    for &[ex, ey, ew, eh] in &padded_rects {
                        let radius = clamp_radius(eb.radius, ew, eh);
                        if push_rounded_rect(&mut pb, ex, ey, ew, eh, radius) {
                            any = true;
                            bounds.include_rect(
                                ex - half_sw,
                                ey - half_sw,
                                ew + half_sw * 2.0,
                                eh + half_sw * 2.0,
                            );
                        }
                    }
                    if any {
                        pb.finish()
                            .zip(bounds.finish())
                            .map(|(path, bbox)| (stroke_color, path, bbox))
                    } else {
                        None
                    }
                }
                (EmphasisStyle::Underline, Some(stroke_color)) => {
                    let half_sw = eb.stroke_width * 0.5;
                    let mut pb = PathBuilder::new();
                    let mut bounds = SubtreeBounds::new();
                    for &[ex, ey, ew, eh] in &padded_rects {
                        let y_edge = ey + eh;
                        if resolved.is_rtl {
                            pb.move_to(ex + ew, y_edge);
                            pb.line_to(ex, y_edge);
                        } else {
                            pb.move_to(ex, y_edge);
                            pb.line_to(ex + ew, y_edge);
                        }
                        bounds.include_rect(
                            ex - half_sw,
                            y_edge - half_sw,
                            ew + half_sw * 2.0,
                            half_sw * 2.0,
                        );
                    }
                    pb.finish()
                        .zip(bounds.finish())
                        .map(|(path, bbox)| (stroke_color, path, bbox))
                }
                (EmphasisStyle::Wash, _)
                | (EmphasisStyle::Box | EmphasisStyle::Underline, None) => None,
            };

            if let Some((stroke_color, path, stroke_bbox)) = stroke_geom {
                let weight_pt =
                    Pt::positive("emphasis.strokeWidth", eb.stroke_width).map_err(|err| {
                        F10Error::RasterEmitFailed {
                            reason: format!("invalid emphasis stroke width: {err}"),
                        }
                    })?;
                let side = BoundStrokeSide {
                    weight: weight_pt,
                    color: stroke_color,
                    style: StrokeStyle::Solid,
                };
                let reveal = StrokeReveal {
                    progress: eb.progress,
                    fill_mode: None,
                    order: None,
                };
                if eff_opacity < 1.0 {
                    target.with_opacity_layer(eff_opacity, stroke_bbox, |t| {
                        stroke_path_with_reveal(t, self.dashed_paths, &path, side, reveal)
                    })?;
                } else {
                    stroke_path_with_reveal(target, self.dashed_paths, &path, side, reveal)?;
                }
            }
        }
        Ok(())
    }

    fn resolve_emphasis_region_rects(
        &mut self,
        region: &ValidatedEmphasisRegion,
    ) -> Option<ResolvedEmphasisRegion> {
        let single = |bbox: [f32; 4]| ResolvedEmphasisRegion {
            rects: vec![bbox],
            is_rtl: false,
        };
        match region {
            ValidatedEmphasisRegion::Rect([x, y, w, h]) => Some(single([*x, *y, *x + *w, *y + *h])),
            ValidatedEmphasisRegion::Target(resolved) => match resolved {
                ResolvedTarget::Span { span_index } => {
                    let bound_span = self
                        .inner
                        .doc
                        .pages
                        .get(self.page_idx)?
                        .spans
                        .get(*span_index)?;
                    let (paragraph, origin) =
                        resolve_bound_span_paragraph(&self.inner.layout, bound_span.owner)?;
                    let span_rects = extract_span_rects(
                        paragraph,
                        origin,
                        bound_span.byte_start,
                        bound_span.byte_end,
                    );
                    if span_rects.is_empty() {
                        return None;
                    }
                    Some(ResolvedEmphasisRegion {
                        rects: span_rects.into_iter().map(rect_to_bbox).collect(),
                        is_rtl: paragraph.is_rtl,
                    })
                }
                ResolvedTarget::Node(node_id) => {
                    let node = self.inner.layout.node(*node_id)?;
                    let r = rect_to_bbox(node.rect);
                    if r[2] > r[0] && r[3] > r[1] {
                        Some(single(r))
                    } else {
                        compute_subtree_bounds(
                            &self.inner.doc,
                            &self.inner.layout,
                            *node_id,
                            self.frame,
                        )
                        .map(single)
                    }
                }
                ResolvedTarget::ChartRole { node_id, role } => self
                    .resolve_chart_emphasis_bbox_for_node(
                        *node_id,
                        &ChartEmphasisFilter::Role(*role),
                    )
                    .map(single),
                ResolvedTarget::Chart {
                    node_id,
                    target,
                    part,
                } => self
                    .resolve_chart_emphasis_bbox_for_node(
                        *node_id,
                        &ChartEmphasisFilter::Target {
                            target,
                            part: *part,
                        },
                    )
                    .map(single),
                ResolvedTarget::TableRow {
                    node_id,
                    raw_row_index,
                } => {
                    let laid_out = self.inner.layout.node(*node_id)?;
                    let LaidOutNodeKind::Table(tbl) = &laid_out.kind else {
                        return None;
                    };
                    let row = tbl.rows.get(*raw_row_index)?;
                    let x = laid_out.rect.x().get();
                    let y = laid_out.rect.y().get() + row.y.get();
                    Some(single([
                        x,
                        y,
                        x + tbl.tracks_total_width.get(),
                        y + row.height.get(),
                    ]))
                }
                ResolvedTarget::TableColumn { node_id, col_index } => {
                    let laid_out = self.inner.layout.node(*node_id)?;
                    let LaidOutNodeKind::Table(tbl) = &laid_out.kind else {
                        return None;
                    };
                    let col_start = tbl.col_starts.get(*col_index)?.get();
                    let col_end = tbl.col_ends.get(*col_index)?.get();
                    let tx = laid_out.rect.x().get();
                    let ty = laid_out.rect.y().get();
                    let th = laid_out.rect.height().get();
                    Some(single([tx + col_start, ty, tx + col_end, ty + th]))
                }
                ResolvedTarget::TableCell {
                    node_id,
                    raw_row_index,
                    cell_index,
                } => {
                    let laid_out = self.inner.layout.node(*node_id)?;
                    let LaidOutNodeKind::Table(tbl) = &laid_out.kind else {
                        return None;
                    };
                    let row = tbl.rows.get(*raw_row_index)?;
                    let cell = row.cells.get(*cell_index)?;
                    let x = laid_out.rect.x().get() + cell.rect.x().get();
                    let y = laid_out.rect.y().get() + cell.rect.y().get();
                    Some(single([
                        x,
                        y,
                        x + cell.rect.width().get(),
                        y + cell.rect.height().get(),
                    ]))
                }
                ResolvedTarget::ListItem {
                    node_id,
                    item_index,
                } => {
                    let bound = self.inner.doc.node(*node_id)?;
                    let laid_out = self.inner.layout.node(*node_id)?;
                    let (BoundNode::List(bound_list), LaidOutNodeKind::List(list)) =
                        (&bound.kind, &laid_out.kind)
                    else {
                        return None;
                    };
                    let item = list.items.get(*item_index)?;
                    let r = list_item_page_rect(laid_out.rect.origin(), bound_list.leading, item);
                    let x = r.x().get();
                    let y = r.y().get();
                    Some(single([x, y, x + r.width().get(), y + r.height().get()]))
                }
                ResolvedTarget::DiagramConnector {
                    node_id,
                    connector_index,
                } => {
                    let bound = self.inner.doc.node(*node_id)?;
                    let laid_out = self.inner.layout.node(*node_id)?;
                    let (BoundNode::Diagram(bd), LaidOutNodeKind::Diagram(ld)) =
                        (&bound.kind, &laid_out.kind)
                    else {
                        return None;
                    };
                    let bc = bd.connectors.get(*connector_index)?;
                    let lc = ld.connectors.get(*connector_index)?;
                    match (bc, lc) {
                        (
                            BoundConnector::Edge(edge),
                            LaidOutConnector::Edge { render_points, .. },
                        ) => {
                            let pad = arrow_extent_pad(
                                edge.stroke.weight.get(),
                                edge.start_arrow,
                                edge.end_arrow,
                            );
                            connector_points_bbox(render_points, pad).map(single)
                        }
                        (
                            BoundConnector::Bus(bus),
                            LaidOutConnector::Bus {
                                trunk,
                                crossbar,
                                drops,
                                ..
                            },
                        ) => {
                            let pad = arrow_extent_pad(
                                bus.stroke.weight.get(),
                                bus.start_arrow,
                                bus.end_arrow,
                            );
                            bus_connector_bbox(*trunk, *crossbar, drops, pad).map(single)
                        }
                        (BoundConnector::Edge(_), LaidOutConnector::Bus { .. })
                        | (BoundConnector::Bus(_), LaidOutConnector::Edge { .. }) => None,
                    }
                }
                ResolvedTarget::DiagramBusBranch {
                    node_id,
                    connector_index,
                    branch_index,
                } => {
                    let bound = self.inner.doc.node(*node_id)?;
                    let laid_out = self.inner.layout.node(*node_id)?;
                    let (BoundNode::Diagram(bd), LaidOutNodeKind::Diagram(ld)) =
                        (&bound.kind, &laid_out.kind)
                    else {
                        return None;
                    };
                    let BoundConnector::Bus(bus) = bd.connectors.get(*connector_index)? else {
                        return None;
                    };
                    let LaidOutConnector::Bus { drops, .. } =
                        ld.connectors.get(*connector_index)?
                    else {
                        return None;
                    };
                    let (a, b) = drops.get(*branch_index).copied().flatten()?;
                    let pad =
                        arrow_extent_pad(bus.stroke.weight.get(), ArrowHead::None, bus.end_arrow);
                    Some(single([
                        a.x.get().min(b.x.get()) - pad,
                        a.y.get().min(b.y.get()) - pad,
                        a.x.get().max(b.x.get()) + pad,
                        a.y.get().max(b.y.get()) + pad,
                    ]))
                }
                #[cfg(feature = "svg")]
                ResolvedTarget::SvgElement {
                    node_id,
                    element_id,
                } => {
                    let bound = self.inner.doc.node(*node_id)?;
                    let BoundNode::Image(bound_image) = &bound.kind else {
                        return None;
                    };
                    let asset = self.inner.doc.image(bound_image.asset_id)?;
                    let DecodedImagePayload::Svg { tree, .. } = &asset.payload else {
                        return None;
                    };
                    let laid_out = self.inner.layout.node(*node_id)?;
                    let LaidOutNodeKind::Image { draw_rect } = &laid_out.kind else {
                        return None;
                    };
                    let indexed = index_svg_elements(tree);
                    let elem = indexed
                        .elements
                        .iter()
                        .find(|el| el.id == element_id.as_str())?;
                    let rect = svg_element_page_rect(
                        tree,
                        elem.node,
                        bound_image.fit,
                        laid_out.rect,
                        *draw_rect,
                    );
                    if !rect.width().is_positive() || !rect.height().is_positive() {
                        return None;
                    }
                    Some(single(rect_to_bbox(rect)))
                }
            },
        }
    }

    fn resolve_chart_emphasis_bbox_for_node(
        &mut self,
        node_id: NodeId,
        filter: &ChartEmphasisFilter<'_>,
    ) -> Option<[f32; 4]> {
        let laid_out = self.inner.layout.node(node_id)?;
        let LaidOutNodeKind::Chart(scene) = &laid_out.kind else {
            return None;
        };
        ensure_chart_preshaped(self.chart_texts, node_id, scene, &self.inner.fonts);
        let pre_shaped = self
            .chart_texts
            .get(&node_id)
            .map(Vec::as_slice)
            .unwrap_or(&[]);

        let sankey_map = if let Some(bound_node) = self.inner.doc.node(node_id)
            && let BoundNode::Chart(chart) = &bound_node.kind
        {
            sankey_node_stage_map(&chart.spec)
        } else {
            IndexMap::new()
        };

        resolve_chart_emphasis_bbox(
            laid_out.rect.x().get(),
            laid_out.rect.y().get(),
            scene,
            pre_shaped,
            &sankey_map,
            filter,
        )
    }
}

struct TableCellScope {
    raw_row_index: usize,
    cell_index: usize,
    col_start: usize,
    col_span: usize,
    rect_bbox: [f32; 4],
    layer_bbox: [f32; 4],
}

fn paint_with_table_cell_override<F>(
    target: &mut RenderTarget<'_>,
    table_ov: &ValidatedTableOverrides,
    col_ops: &[f32],
    cell: TableCellScope,
    draw: F,
) -> Result<(), F10Error>
where
    F: FnOnce(&mut RenderTarget<'_>) -> Result<(), F10Error>,
{
    let cell_ov = table_ov
        .cell_overrides
        .get(&(cell.raw_row_index, cell.cell_index))
        .filter(|ov| !ov.is_resting_identity());
    let cell_op = cell_ov.and_then(|o| o.opacity).unwrap_or(1.0);
    let cell_tr = cell_ov.and_then(|o| o.transform);
    if cell_op <= 0.0 || cell_tr.is_some_and(|t| t.is_singular()) {
        return Ok(());
    }

    let (col_op, col_tr) = if cell.col_span <= 1 {
        let col_ov = table_ov
            .col_overrides
            .get(&cell.col_start)
            .filter(|ov| !ov.is_resting_identity());
        let op = col_ov.and_then(|o| o.opacity).unwrap_or(1.0);
        let tr = col_ov.and_then(|o| o.transform);
        if op <= 0.0 || tr.is_some_and(|t| t.is_singular()) {
            return Ok(());
        }
        (op, tr)
    } else {
        // Spanning cell (`colSpan > 1`): max opacity across spanned columns multiplies `cell_ov.opacity`;
        // `col_ov.transform` does not apply, while `cell_ov.transform` does apply.
        let end = cell
            .col_start
            .saturating_add(cell.col_span)
            .min(col_ops.len());
        let max_op = col_ops
            .get(cell.col_start..end)
            .filter(|s| !s.is_empty())
            .map_or(1.0, |slice| slice.iter().copied().fold(0.0_f32, f32::max));
        if max_op <= 0.0 {
            return Ok(());
        }
        (max_op, None)
    };

    let combined_op = col_op * cell_op;
    if combined_op <= 0.0 {
        return Ok(());
    }

    let apply_cell = |t: &mut RenderTarget<'_>| -> Result<(), F10Error> {
        with_override_scope(
            t,
            OverrideScope {
                opacity: combined_op,
                transform: cell_tr,
                anchor_bbox: cell.rect_bbox,
                layer_bbox: cell.layer_bbox,
            },
            draw,
        )
    };

    if let Some(tr) = col_tr {
        let anchor_pt = resolve_anchor_point(tr.anchor, cell.rect_bbox, None);
        if let Some(local_ts) = build_transform_2d(tr, anchor_pt) {
            return target.with_page_transform(local_ts, tr.unsnaps_baseline_y(), apply_cell);
        }
    }
    apply_cell(target)
}

/// Returns `true` when adjacent table rows `a` and `b` share identical resolved page-space
/// transforms (accounting for identity normalization and each row's resolved `TransformAnchor`)
/// so interior vertical `colRule` splits bridge and snap seamlessly without false matches across
/// rows with distinct `Center` pivots.
fn table_rows_share_split_transform(
    table_ov: &ValidatedTableOverrides,
    row_a: usize,
    row_a_bbox: [f32; 4],
    row_b: usize,
    row_b_bbox: [f32; 4],
) -> bool {
    let resolved_ts = |row_idx: usize, row_bbox: [f32; 4]| -> Option<Transform> {
        let tr = table_ov
            .row_overrides
            .get(&row_idx)
            .and_then(|o| o.transform)
            .filter(|t| !t.is_identity())?;
        let anchor = resolve_anchor_point(tr.anchor, row_bbox, None);
        build_transform_2d(tr, anchor)
    };
    resolved_ts(row_a, row_a_bbox) == resolved_ts(row_b, row_b_bbox)
}

fn scale_table_border_alpha(border: BoundTableBorder, factor: f32) -> BoundTableBorder {
    if factor >= 1.0 {
        return border;
    }
    match border {
        BoundTableBorder::Solid { weight, color } => BoundTableBorder::Solid {
            weight,
            color: scale_rgba_alpha(color, factor),
        },
        BoundTableBorder::Dashed { weight, color } => BoundTableBorder::Dashed {
            weight,
            color: scale_rgba_alpha(color, factor),
        },
        BoundTableBorder::Dotted { weight, color } => BoundTableBorder::Dotted {
            weight,
            color: scale_rgba_alpha(color, factor),
        },
        BoundTableBorder::Double { weight, gap, color } => BoundTableBorder::Double {
            weight,
            gap,
            color: scale_rgba_alpha(color, factor),
        },
    }
}

fn paint_table_border_band(
    target: &mut RenderTarget<'_>,
    direction: Direction,
    band_origin_f64: f64,
    span_start: f32,
    span_end: f32,
    border: BoundTableBorder,
) -> Result<(), F10Error> {
    let mut draw_at = |center_f64: f64, side: BoundStrokeSide| -> Result<(), F10Error> {
        let center = center_f64 as f32;
        if !center.is_finite() {
            return Err(F10Error::RasterEmitFailed {
                reason: format!("table border center coordinate ({center_f64}) overflows f32"),
            });
        }
        let (start, end) = match direction {
            Direction::Horizontal => ((span_start, center), (span_end, center)),
            Direction::Vertical => ((center, span_start), (center, span_end)),
        };
        draw_line_segment(target, start, end, side)
    };

    match border {
        BoundTableBorder::Solid { weight, color } => draw_at(
            band_origin_f64 + 0.5 * f64::from(weight.get()),
            BoundStrokeSide {
                weight,
                color,
                style: StrokeStyle::Solid,
            },
        ),
        BoundTableBorder::Dashed { weight, color } => draw_at(
            band_origin_f64 + 0.5 * f64::from(weight.get()),
            BoundStrokeSide {
                weight,
                color,
                style: StrokeStyle::Dashed,
            },
        ),
        BoundTableBorder::Dotted { weight, color } => draw_at(
            band_origin_f64 + 0.5 * f64::from(weight.get()),
            BoundStrokeSide {
                weight,
                color,
                style: StrokeStyle::Dotted,
            },
        ),
        BoundTableBorder::Double { weight, gap, color } => {
            let w_f64 = f64::from(weight.get());
            let g_f64 = f64::from(gap.get());
            let side = BoundStrokeSide {
                weight,
                color,
                style: StrokeStyle::Solid,
            };
            draw_at(band_origin_f64 + 0.5 * w_f64, side)?;
            draw_at(band_origin_f64 + 1.5 * w_f64 + g_f64, side)
        }
    }
}

fn paint_rule(
    target: &mut RenderTarget<'_>,
    dashed_paths: &mut DashedPathCache,
    rule: &BoundRule,
    rect: Rect,
    stroke_reveal: Option<crate::compiler::emit::frame::StrokeReveal>,
) -> Result<(), F10Error> {
    let x = rect.x().get();
    let y = rect.y().get();
    let w = rect.width().get();
    let h = rect.height().get();
    if !rule.weight.is_positive() {
        return Ok(());
    }

    let side = BoundStrokeSide {
        weight: rule.weight,
        color: rule.color,
        style: rule.style,
    };
    let (start, end) = match rule.direction {
        Direction::Horizontal => {
            if w <= 0.0 {
                return Ok(());
            }
            let y_mid = y + h * 0.5;
            ((x, y_mid), (x + w, y_mid))
        }
        Direction::Vertical => {
            if h <= 0.0 {
                return Ok(());
            }
            let x_mid = x + w * 0.5;
            ((x_mid, y), (x_mid, y + h))
        }
    };

    if let Some(sr) = stroke_reveal.filter(|sr| !sr.is_resting_identity()) {
        draw_revealed_arrowed_segment(
            target,
            dashed_paths,
            ArrowedSegmentRevealArgs {
                start,
                end,
                side,
                start_arrow: rule.start_arrow,
                end_arrow: rule.end_arrow,
                reveal: sr,
            },
        )
    } else {
        draw_arrowed_segment(target, start, end, side, rule.start_arrow, rule.end_arrow)
    }
}

/// Paints a single `BoundConnector` / `LaidOutConnector` pair with any active
/// `ValidatedDiagramOverrides` (`connector_overrides` and `bus_branch_overrides`).
/// Shared between resting/animated `paint_diagram_connectors` and `morph_diagram.rs`.
fn paint_single_diagram_connector(
    target: &mut RenderTarget<'_>,
    dashed_paths: &mut DashedPathCache,
    node_id: NodeId,
    conn_idx: usize,
    bound_conn: &BoundConnector,
    laid_out_conn: &LaidOutConnector,
    diag_ov: Option<&ValidatedDiagramOverrides>,
) -> Result<(), F10Error> {
    let empty_branch_map: IndexMap<(usize, usize), ValidatedTargetOverride> = IndexMap::new();
    let conn_ov = diag_ov
        .and_then(|d| d.connector_overrides.get(&conn_idx))
        .filter(|ov| !ov.is_resting_identity());

    match (bound_conn, laid_out_conn) {
        (BoundConnector::Edge(edge), LaidOutConnector::Edge { render_points, .. }) => {
            let mut draw_edge = |t: &mut RenderTarget<'_>| -> Result<(), F10Error> {
                if let Some(sr) = conn_ov
                    .and_then(|o| o.stroke_reveal)
                    .filter(|sr| !sr.is_resting_identity())
                {
                    draw_revealed_connector_polyline(
                        t,
                        dashed_paths,
                        render_points,
                        edge.stroke,
                        edge.start_arrow,
                        edge.end_arrow,
                        sr,
                    )
                } else {
                    paint_connector_polyline(
                        t,
                        render_points,
                        edge.stroke,
                        edge.start_arrow,
                        edge.end_arrow,
                    )
                }
            };

            if let Some(ov) = conn_ov {
                let pad =
                    arrow_extent_pad(edge.stroke.weight.get(), edge.start_arrow, edge.end_arrow);
                if let Some(bbox) = connector_points_bbox(render_points, pad) {
                    with_override_scope(
                        target,
                        OverrideScope::uniform(ov.opacity.unwrap_or(1.0), ov.transform, bbox),
                        draw_edge,
                    )?;
                }
            } else {
                draw_edge(target)?;
            }
            Ok(())
        }
        (
            BoundConnector::Bus(bus),
            LaidOutConnector::Bus {
                from_point,
                branch_points,
                bar_coord,
                trunk,
                crossbar,
                drops,
                ..
            },
        ) => {
            let branch_overrides = diag_ov
                .map(|d| &d.bus_branch_overrides)
                .unwrap_or(&empty_branch_map);
            let conn_sr = conn_ov.and_then(|o| o.stroke_reveal);

            let mut draw_bus = |t: &mut RenderTarget<'_>| -> Result<(), F10Error> {
                paint_bus_connector_animated(
                    t,
                    dashed_paths,
                    BusConnectorDrawArgs {
                        bus,
                        from_point: *from_point,
                        branch_points,
                        bar_coord: *bar_coord,
                        trunk: *trunk,
                        crossbar: *crossbar,
                        drops,
                        connector_reveal: conn_sr,
                        branch_overrides,
                        connector_index: conn_idx,
                    },
                )
            };

            if let Some(ov) = conn_ov {
                if let Some((resting_bbox, local_layer_bbox)) = bus_connector_bboxes(
                    bus,
                    *trunk,
                    *crossbar,
                    drops,
                    conn_idx,
                    Some(branch_overrides),
                ) {
                    with_override_scope(
                        target,
                        OverrideScope {
                            opacity: ov.opacity.unwrap_or(1.0),
                            transform: ov.transform,
                            anchor_bbox: resting_bbox,
                            layer_bbox: local_layer_bbox,
                        },
                        draw_bus,
                    )?;
                }
            } else {
                draw_bus(target)?;
            }
            Ok(())
        }
        (BoundConnector::Edge(_), LaidOutConnector::Bus { .. })
        | (BoundConnector::Bus(_), LaidOutConnector::Edge { .. }) => {
            Err(F10Error::RasterEmitFailed {
                reason: format!("diagram connector kind mismatch for node {node_id}"),
            })
        }
    }
}

fn connector_points_bbox(points: &[crate::geometry::Point], pad: f32) -> Option<[f32; 4]> {
    let mut b = SubtreeBounds::new();
    for pt in points {
        b.include_point_pad(pt.x.get(), pt.y.get(), pad);
    }
    b.finish()
}

fn bus_connector_bbox(
    trunk: Option<(crate::geometry::Point, crate::geometry::Point)>,
    crossbar: Option<(crate::geometry::Point, crate::geometry::Point)>,
    drops: &[Option<(crate::geometry::Point, crate::geometry::Point)>],
    pad: f32,
) -> Option<[f32; 4]> {
    let mut b = SubtreeBounds::new();
    for seg in trunk
        .iter()
        .chain(crossbar.iter())
        .chain(drops.iter().flatten())
    {
        b.include_point_pad(seg.0.x.get(), seg.0.y.get(), pad);
        b.include_point_pad(seg.1.x.get(), seg.1.y.get(), pad);
    }
    b.finish()
}

fn list_item_override_bboxes(
    list_origin: Point,
    leading: Pt,
    item: &LaidOutListItem,
) -> ([f32; 4], [f32; 4]) {
    let item_rect = list_item_page_rect(list_origin, leading, item);
    let anchor_bbox = [
        item_rect.x().get(),
        item_rect.y().get(),
        item_rect.x().get() + item_rect.width().get(),
        item_rect.y().get() + item_rect.height().get(),
    ];
    let layer_bbox = match list_item_bbox(list_origin.x.get(), list_origin.y.get(), item) {
        Some(pb) => [
            anchor_bbox[0].min(pb[0]),
            anchor_bbox[1].min(pb[1]),
            anchor_bbox[2].max(pb[2]),
            anchor_bbox[3].max(pb[3]),
        ],
        None => anchor_bbox,
    };
    (anchor_bbox, layer_bbox)
}

fn list_item_bbox(rx: f32, ry: f32, item: &LaidOutListItem) -> Option<[f32; 4]> {
    let mut bounds = SubtreeBounds::new();
    match &item.marker {
        LaidOutListMarker::Disc { center, diameter } => {
            let r = diameter.get() * 0.5;
            bounds.include_point_pad(rx + center.x.get(), ry + center.y.get(), r);
        }
        LaidOutListMarker::Square { rect: mr } | LaidOutListMarker::Dash { rect: mr } => {
            bounds.include_rect(
                rx + mr.x().get(),
                ry + mr.y().get(),
                mr.width().get(),
                mr.height().get(),
            );
        }
        LaidOutListMarker::Number { origin, paragraph } => {
            bounds.include_paragraph(rx + origin.x.get(), ry + origin.y.get(), paragraph);
        }
    }
    bounds.include_paragraph(
        rx + item.text_origin.x.get(),
        ry + item.text_origin.y.get(),
        &item.paragraph,
    );
    bounds.finish()
}

struct SubtreeBounds {
    min_x: f32,
    min_y: f32,
    max_x: f32,
    max_y: f32,
    any: bool,
}

impl SubtreeBounds {
    const fn new() -> Self {
        Self {
            min_x: f32::INFINITY,
            min_y: f32::INFINITY,
            max_x: f32::NEG_INFINITY,
            max_y: f32::NEG_INFINITY,
            any: false,
        }
    }

    fn include_rect(&mut self, x: f32, y: f32, w: f32, h: f32) {
        if !x.is_finite() || !y.is_finite() || !w.is_finite() || !h.is_finite() {
            return;
        }
        let x2 = x + w.max(0.0);
        let y2 = y + h.max(0.0);
        if !x2.is_finite() || !y2.is_finite() {
            return;
        }
        self.min_x = self.min_x.min(x);
        self.min_y = self.min_y.min(y);
        self.max_x = self.max_x.max(x2);
        self.max_y = self.max_y.max(y2);
        self.any = true;
    }

    fn include_bbox(&mut self, bbox: [f32; 4]) {
        self.include_rect(bbox[0], bbox[1], bbox[2] - bbox[0], bbox[3] - bbox[1]);
    }

    fn include_point_pad(&mut self, x: f32, y: f32, pad: f32) {
        let p = if pad.is_finite() { pad.max(0.0) } else { 0.0 };
        self.include_rect(x - p, y - p, p * 2.0, p * 2.0);
    }

    fn include_paragraph(&mut self, origin_x: f32, origin_y: f32, paragraph: &ShapedParagraph) {
        for line in &paragraph.lines {
            for run in &line.glyph_runs {
                let sz = run.font_size.get().max(1.0);
                let rx = origin_x + run.x.get();
                let by = origin_y + run.baseline_y.get();
                let adv = run.advance.get().max(0.0);
                let underline_ext =
                    run.underline_offset.get().abs() + run.underline_thickness.get();
                self.include_rect(
                    rx - sz * 0.5,
                    by - sz * 1.25,
                    adv + sz,
                    sz * 1.75 + underline_ext,
                );
            }
        }
    }

    const fn finish(self) -> Option<[f32; 4]> {
        if self.any {
            Some([self.min_x, self.min_y, self.max_x, self.max_y])
        } else {
            None
        }
    }
}

/// Computes conservative page-space paint bounds `[min_x, min_y, max_x, max_y]` for a shaped
/// paragraph placed at `(origin_x, origin_y)`.
pub(super) fn paragraph_paint_bounds(
    origin_x: f32,
    origin_y: f32,
    paragraph: &ShapedParagraph,
) -> Option<[f32; 4]> {
    let mut bounds = SubtreeBounds::new();
    bounds.include_paragraph(origin_x, origin_y, paragraph);
    bounds.finish()
}

struct SubtreeBoundsCtx<'a> {
    doc: &'a BoundDocument,
    layout: &'a LaidOutDocument,
    root_id: NodeId,
    frame: Option<&'a ValidatedFrameState>,
    excluded: Option<&'a IndexSet<NodeId>>,
}

/// Computes conservative recursive page-space bounds `[min_x, min_y, max_x, max_y]` for a subtree
/// rooted at `root_id`, expanding transformed descendants and sub-targets by their `Transform2D`
/// overrides so unclipped semi-transparent parent containers never clip animated children.
fn compute_subtree_bounds(
    doc: &BoundDocument,
    layout: &LaidOutDocument,
    root_id: NodeId,
    frame: Option<&ValidatedFrameState>,
) -> Option<[f32; 4]> {
    compute_subtree_bounds_excluding(doc, layout, root_id, frame, None)
}

/// Same as `compute_subtree_bounds`, skipping strict descendants present in `excluded` (while
/// never skipping `root_id` itself).
fn compute_subtree_bounds_excluding(
    doc: &BoundDocument,
    layout: &LaidOutDocument,
    root_id: NodeId,
    frame: Option<&ValidatedFrameState>,
    excluded: Option<&IndexSet<NodeId>>,
) -> Option<[f32; 4]> {
    let ctx = SubtreeBoundsCtx {
        doc,
        layout,
        root_id,
        frame,
        excluded,
    };
    let mut bounds = SubtreeBounds::new();
    collect_subtree_bounds(&ctx, root_id, &mut bounds);
    bounds.finish()
}

/// Returns `(resting_bbox, local_layer_bbox)` for a `Bus` connector, where `local_layer_bbox`
/// unions `resting_bbox` with any `DiagramBusBranch`-transformed drop segments in connector-local
/// page space. Shared by `paint_single_diagram_connector`, `collect_subtree_bounds_inner`,
/// and `morph_diagram.rs`.
fn bus_connector_bboxes(
    bus: &BoundBusConnector,
    trunk: Option<(crate::geometry::Point, crate::geometry::Point)>,
    crossbar: Option<(crate::geometry::Point, crate::geometry::Point)>,
    drops: &[Option<(crate::geometry::Point, crate::geometry::Point)>],
    conn_idx: usize,
    branch_overrides: Option<&IndexMap<(usize, usize), ValidatedTargetOverride>>,
) -> Option<([f32; 4], [f32; 4])> {
    let pad = arrow_extent_pad(bus.stroke.weight.get(), bus.start_arrow, bus.end_arrow);
    let resting_bbox = bus_connector_bbox(trunk, crossbar, drops, pad)?;
    let mut layer_bounds = SubtreeBounds::new();
    layer_bounds.include_bbox(resting_bbox);

    if let Some(branch_ovs) = branch_overrides {
        let drop_pad = bus.stroke.weight.get().max(1.0) * 4.0;
        let ext_pad = pad.max(drop_pad);
        for (b_idx, drop_opt) in drops.iter().enumerate() {
            let Some((a, b)) = *drop_opt else {
                continue;
            };
            let Some(branch_tr) = branch_ovs
                .get(&(conn_idx, b_idx))
                .and_then(|ov| ov.transform)
                .filter(|tr| !tr.is_identity() && !tr.is_singular())
            else {
                continue;
            };
            let drop_anchor_bbox = [
                a.x.get().min(b.x.get()) - drop_pad,
                a.y.get().min(b.y.get()) - drop_pad,
                a.x.get().max(b.x.get()) + drop_pad,
                a.y.get().max(b.y.get()) + drop_pad,
            ];
            let drop_ext_bbox = [
                a.x.get().min(b.x.get()) - ext_pad,
                a.y.get().min(b.y.get()) - ext_pad,
                a.x.get().max(b.x.get()) + ext_pad,
                a.y.get().max(b.y.get()) + ext_pad,
            ];
            layer_bounds.include_bbox(expand_bbox_by_transform(
                drop_ext_bbox,
                drop_anchor_bbox,
                branch_tr,
            ));
        }
    }

    let local_layer_bbox = layer_bounds.finish().unwrap_or(resting_bbox);
    Some((resting_bbox, local_layer_bbox))
}

/// Unions resting cell rects, shaped cell paragraphs, and any `TableColumn` / `TableCell`
/// transform-expanded cell bounds for one table row into `row_bounds`.
/// Shared by `paint_table_animated` and `collect_subtree_bounds_inner`.
fn include_table_row_cells_bounds(
    table_x: f32,
    table_y: f32,
    raw_row_index: usize,
    laid_out_row: &LaidOutTableRow,
    table_ov: Option<&ValidatedTableOverrides>,
    row_bounds: &mut SubtreeBounds,
) {
    for (cell_idx, cell) in laid_out_row.cells.iter().enumerate() {
        let cx = table_x + cell.rect.x().get();
        let cy = table_y + cell.rect.y().get();
        let cw = cell.rect.width().get();
        let ch = cell.rect.height().get();
        let cell_rect_bbox = [cx, cy, cx + cw, cy + ch];
        let mut cell_bounds = SubtreeBounds::new();
        cell_bounds.include_bbox(cell_rect_bbox);
        cell_bounds.include_paragraph(
            table_x + cell.text_origin.x.get(),
            table_y + cell.text_origin.y.get(),
            &cell.paragraph,
        );
        let cell_local_bbox = cell_bounds.finish().unwrap_or(cell_rect_bbox);
        row_bounds.include_bbox(cell_local_bbox);
        let col_tr = if cell.col_span.get() == 1 {
            table_ov
                .and_then(|t| t.col_overrides.get(&cell.col_start))
                .and_then(|ov| ov.transform)
                .filter(|tr| !tr.is_identity() && !tr.is_singular())
        } else {
            None
        };
        let cell_tr = table_ov
            .and_then(|t| t.cell_overrides.get(&(raw_row_index, cell_idx)))
            .and_then(|ov| ov.transform)
            .filter(|tr| !tr.is_identity() && !tr.is_singular());
        match (col_tr, cell_tr) {
            (Some(ctr), Some(xtr)) => {
                let after_cell = expand_bbox_by_transform(cell_local_bbox, cell_rect_bbox, xtr);
                row_bounds.include_bbox(expand_bbox_by_transform(after_cell, cell_rect_bbox, ctr));
            }
            (Some(ctr), None) => {
                row_bounds.include_bbox(expand_bbox_by_transform(
                    cell_local_bbox,
                    cell_rect_bbox,
                    ctr,
                ));
            }
            (None, Some(xtr)) => {
                row_bounds.include_bbox(expand_bbox_by_transform(
                    cell_local_bbox,
                    cell_rect_bbox,
                    xtr,
                ));
            }
            (None, None) => {}
        }
    }
}

fn expand_bbox_by_transform(bbox: [f32; 4], anchor_bbox: [f32; 4], tr: Transform2D) -> [f32; 4] {
    if tr.is_identity() || tr.is_singular() {
        return bbox;
    }
    let anchor = resolve_anchor_point(tr.anchor, anchor_bbox, None);
    if let Some(ts) = build_transform_2d(tr, anchor)
        && let Some(mapped) = transform_bbox_corners(ts, bbox)
    {
        mapped
    } else {
        bbox
    }
}

fn collect_subtree_bounds(ctx: &SubtreeBoundsCtx<'_>, node_id: NodeId, bounds: &mut SubtreeBounds) {
    if node_id != ctx.root_id && ctx.excluded.is_some_and(|ex| ex.contains(&node_id)) {
        return;
    }
    let (Some(bound_node), Some(laid_out_node)) = (ctx.doc.node(node_id), ctx.layout.node(node_id))
    else {
        return;
    };

    // Expand strict descendants by their own `Transform2D` override (root's own transform is
    // already on `target.page_transform()` when `with_opacity_layer` transforms corners).
    let descendant_tr = if node_id != ctx.root_id {
        ctx.frame
            .and_then(|fs| fs.node_overrides.get(&node_id))
            .and_then(|ov| ov.transform)
            .filter(|tr| !tr.is_identity() && !tr.is_singular())
    } else {
        None
    };

    if let Some(tr) = descendant_tr {
        let mut child_bounds = SubtreeBounds::new();
        collect_subtree_bounds_inner(ctx, node_id, bound_node, laid_out_node, &mut child_bounds);
        if let Some(cb) = child_bounds.finish() {
            let rect_bbox = rect_to_bbox(laid_out_node.rect);
            bounds.include_bbox(expand_bbox_by_transform(cb, rect_bbox, tr));
        }
    } else {
        collect_subtree_bounds_inner(ctx, node_id, bound_node, laid_out_node, bounds);
    }
}

fn collect_subtree_bounds_inner(
    ctx: &SubtreeBoundsCtx<'_>,
    node_id: NodeId,
    bound_node: &crate::compiler::bind::BoundIndexedNode,
    laid_out_node: &crate::compiler::layout::LaidOutNode,
    bounds: &mut SubtreeBounds,
) {
    let rect = laid_out_node.rect;
    let rx = rect.x().get();
    let ry = rect.y().get();
    let rw = rect.width().get();
    let rh = rect.height().get();
    bounds.include_rect(rx, ry, rw, rh);

    match &bound_node.kind {
        BoundNode::Box(bound_box) => {
            if !bound_box.clip
                && let Some(child_id) = bound_box.child
            {
                collect_subtree_bounds(ctx, child_id, bounds);
            }
        }
        BoundNode::Stack(stack) => {
            for item in &stack.children {
                collect_subtree_bounds(ctx, item.node, bounds);
            }
        }
        BoundNode::Row(row) => {
            for item in &row.children {
                collect_subtree_bounds(ctx, item.node, bounds);
            }
        }
        BoundNode::Grid(grid) => match &grid.items {
            ValidatedGridItems::Pinned(items) => {
                for item in items {
                    collect_subtree_bounds(ctx, item.node, bounds);
                }
            }
            ValidatedGridItems::Auto(items) => {
                for item in items {
                    collect_subtree_bounds(ctx, item.node, bounds);
                }
            }
        },
        BoundNode::Layer(layer) => {
            for item in &layer.children {
                collect_subtree_bounds(ctx, item.node, bounds);
            }
        }
        BoundNode::Diagram(bound_diagram) => {
            collect_subtree_bounds(ctx, bound_diagram.child, bounds);
            if let LaidOutNodeKind::Diagram(laid_out_diagram) = &laid_out_node.kind {
                let diag_ov = ctx
                    .frame
                    .and_then(|fs| fs.diagram_overrides.get(&node_id))
                    .filter(|ov| ov.has_active);
                for (conn_idx, (bound_conn, laid_out_conn)) in bound_diagram
                    .connectors
                    .iter()
                    .zip(&laid_out_diagram.connectors)
                    .enumerate()
                {
                    let conn_tr = diag_ov
                        .and_then(|d| d.connector_overrides.get(&conn_idx))
                        .and_then(|ov| ov.transform);
                    match (bound_conn, laid_out_conn) {
                        (
                            BoundConnector::Edge(edge),
                            LaidOutConnector::Edge {
                                render_points,
                                label_nodes,
                                ..
                            },
                        ) => {
                            let pad = arrow_extent_pad(
                                edge.stroke.weight.get(),
                                edge.start_arrow,
                                edge.end_arrow,
                            );
                            if let Some(edge_bbox) = connector_points_bbox(render_points, pad) {
                                bounds.include_bbox(edge_bbox);
                                if let Some(tr) = conn_tr {
                                    bounds.include_bbox(expand_bbox_by_transform(
                                        edge_bbox, edge_bbox, tr,
                                    ));
                                }
                            }
                            for &label_node in label_nodes {
                                collect_subtree_bounds(ctx, label_node, bounds);
                            }
                        }
                        (
                            BoundConnector::Bus(bus),
                            LaidOutConnector::Bus {
                                trunk,
                                crossbar,
                                drops,
                                trunk_label_nodes,
                                branch_label_nodes,
                                ..
                            },
                        ) => {
                            if let Some((resting_bbox, local_layer_bbox)) = bus_connector_bboxes(
                                bus,
                                *trunk,
                                *crossbar,
                                drops,
                                conn_idx,
                                diag_ov.map(|d| &d.bus_branch_overrides),
                            ) {
                                bounds.include_bbox(local_layer_bbox);
                                if let Some(tr) = conn_tr {
                                    bounds.include_bbox(expand_bbox_by_transform(
                                        local_layer_bbox,
                                        resting_bbox,
                                        tr,
                                    ));
                                }
                            }
                            for &label_node in trunk_label_nodes {
                                collect_subtree_bounds(ctx, label_node, bounds);
                            }
                            for branch_labels in branch_label_nodes {
                                for &label_node in branch_labels {
                                    collect_subtree_bounds(ctx, label_node, bounds);
                                }
                            }
                        }
                        (BoundConnector::Edge(_), LaidOutConnector::Bus { .. })
                        | (BoundConnector::Bus(_), LaidOutConnector::Edge { .. }) => {}
                    }
                }
            }
        }
        BoundNode::Text(_) => {
            if let LaidOutNodeKind::Text(paragraph) = &laid_out_node.kind {
                bounds.include_paragraph(rx, ry, paragraph);
            }
        }
        BoundNode::List(bound_list) => {
            if let LaidOutNodeKind::List(laid_out_list) = &laid_out_node.kind {
                let item_ovs = ctx.frame.and_then(|fs| fs.list_overrides.get(&node_id));
                let list_origin = laid_out_node.rect.origin();
                for (item_idx, item) in laid_out_list.items.iter().enumerate() {
                    let (anchor_bbox, layer_bbox) =
                        list_item_override_bboxes(list_origin, bound_list.leading, item);
                    bounds.include_bbox(layer_bbox);
                    if let Some(tr) = item_ovs
                        .and_then(|m| m.get(&item_idx))
                        .and_then(|ov| ov.transform)
                    {
                        bounds.include_bbox(expand_bbox_by_transform(layer_bbox, anchor_bbox, tr));
                    }
                }
            }
        }
        BoundNode::Table(_) => {
            if let LaidOutNodeKind::Table(laid_out_table) = &laid_out_node.kind {
                let table_ov = ctx.frame.and_then(|fs| fs.table_overrides.get(&node_id));
                let tracks_w = laid_out_table.tracks_total_width.get();
                for (row_idx, row) in laid_out_table.rows.iter().enumerate() {
                    let row_rect_bbox = [
                        rx,
                        ry + row.y.get(),
                        rx + tracks_w,
                        ry + row.y.get() + row.height.get(),
                    ];
                    let mut row_bounds = SubtreeBounds::new();
                    row_bounds.include_bbox(row_rect_bbox);
                    include_table_row_cells_bounds(rx, ry, row_idx, row, table_ov, &mut row_bounds);
                    for hrule in &laid_out_table.horizontal_rules {
                        if hrule.boundary_index == row_idx || hrule.boundary_index == row_idx + 1 {
                            let t = hrule.border.thickness_f64() as f32;
                            row_bounds.include_rect(rx, ry + hrule.y.get(), hrule.width.get(), t);
                        }
                    }
                    if let Some(rb) = row_bounds.finish() {
                        bounds.include_bbox(rb);
                        if let Some(row_tr) = table_ov
                            .and_then(|t| t.row_overrides.get(&row_idx))
                            .and_then(|ov| ov.transform)
                        {
                            bounds.include_bbox(expand_bbox_by_transform(
                                rb,
                                row_rect_bbox,
                                row_tr,
                            ));
                        }
                    }
                }
                for vrule in &laid_out_table.vertical_rules {
                    let t = vrule.border.thickness_f64() as f32;
                    bounds.include_rect(
                        rx + vrule.x.get(),
                        ry + vrule.y_start.get(),
                        t,
                        (vrule.y_end.get() - vrule.y_start.get()).max(0.0),
                    );
                }
                for hrule in &laid_out_table.horizontal_rules {
                    let t = hrule.border.thickness_f64() as f32;
                    bounds.include_rect(rx, ry + hrule.y.get(), hrule.width.get(), t);
                }
            }
        }
        BoundNode::Image(bound_image) => {
            if let LaidOutNodeKind::Image { draw_rect } = &laid_out_node.kind {
                match bound_image.fit {
                    ImageFit::Cover => {}
                    ImageFit::Contain | ImageFit::Fill => {
                        bounds.include_rect(
                            draw_rect.x().get(),
                            draw_rect.y().get(),
                            draw_rect.width().get(),
                            draw_rect.height().get(),
                        );
                    }
                }
            }
        }
        BoundNode::Chart(_) => {
            if let LaidOutNodeKind::Chart(scene) = &laid_out_node.kind {
                let chart_ov = ctx.frame.and_then(|fs| fs.chart_overrides.get(&node_id));
                include_chart_bounds(rx, ry, scene, chart_ov, &mut |x, y, w, h| {
                    bounds.include_rect(x, y, w, h);
                });
            }
        }
        BoundNode::Rule(rule) => {
            let pad = arrow_extent_pad(rule.weight.get(), rule.start_arrow, rule.end_arrow);
            bounds.include_rect(rx - pad, ry - pad, rw + pad * 2.0, rh + pad * 2.0);
        }
    }
}
