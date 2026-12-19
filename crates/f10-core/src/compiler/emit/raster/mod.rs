//! Pass 4 pure-Rust animated & static rasterizer (`RasterSession`, viewport mapping,
//! 12-node traversal with per-target overrides, `EmphasisBox`, burned-in captions,
//! cross-page transitions, and deterministic RGBA8 / PNG emission).

mod chart;
mod paint;
mod stroke;
mod text;

#[cfg(test)]
mod tests;

use std::num::NonZeroU32;
use std::sync::Arc;

use indexmap::IndexMap;
use tiny_skia::{
    BlendMode, Color, FillRule, FilterQuality, Paint, Pixmap, PixmapPaint, Rect as SkiaRect,
    Shader, Transform,
};

use crate::charts::ChartRenderSpec;
use crate::compiler::CompiledInner;
use crate::compiler::bind::table::{BoundTable, BoundTableBorder};
use crate::compiler::bind::{
    BoundBox, BoundBusConnector, BoundConnector, BoundDiagram, BoundDocument, BoundImage,
    BoundList, BoundListMarker, BoundNode, BoundRule, BoundStrokeSide, BoundText, ImageAssetId,
};
use crate::compiler::caption::{
    self, CaptionOverlay, LaidOutCaption, LaidOutCaptionGeometry, OUTER_BAR_HAIRLINE_PT,
};
use crate::compiler::emit::common::{
    clamp_radius, collect_bound_list_items, validate_document_pages, validate_table_shape,
};
use crate::compiler::emit::frame::{
    ClipOverride, FrameState, ResolvedTarget, SlideDirection, Transform2D, TransitionKind,
    TransitionSpec, ValidatedEmphasisBox, ValidatedEmphasisRegion, ValidatedFrameState,
    ValidatedTableOverrides, ValidatedTargetOverride, WipeDirection, validate_frame_state,
};
use crate::compiler::emit::raster::chart::{
    ChartEmphasisFilter, ChartRasterContext, PreShapedChartText, ensure_chart_preshaped,
    include_chart_bounds, paint_chart_scene, resolve_chart_emphasis_bbox,
};
use crate::compiler::emit::raster::paint::{
    MaskPool, OverrideScope, RasterImageDrawRequest, RenderTarget, arrow_extent_pad,
    build_transform_2d, circle_path, draw_arrowed_segment, draw_line_segment, make_skia_stroke,
    paint_box_stroke, paint_connector_polyline, paint_page_fill, paint_raster_image,
    paint_rect_fill, resolve_anchor_point, rounded_rect_path, solid_paint, transform_bbox_corners,
    with_override_scope,
};
#[cfg(feature = "svg")]
use crate::compiler::emit::raster::paint::{SvgImageDrawRequest, paint_svg_image};
use crate::compiler::emit::raster::stroke::{
    ArrowedSegmentRevealArgs, BusConnectorDrawArgs, DashedPathCache, draw_revealed_arrowed_segment,
    draw_revealed_connector_polyline, paint_bus_connector_animated, scale_rgba_alpha,
};
use crate::compiler::emit::raster::text::{
    GlyphOutlineCache, ParagraphDrawRequest, draw_shaped_glyph_run, paint_paragraph,
    paint_paragraph_with_reveal,
};
use crate::compiler::emit::{
    MAX_RASTER_CANVAS_BYTES, MAX_RASTER_EDGE_PX, MAX_RASTER_SCALE, RasterFrame, RasterOptions,
    RasterSize,
};
use crate::compiler::ingest::ValidatedGridItems;
use crate::compiler::inspect::{PageSelector, resolve_page_selector};
use crate::compiler::layout::table::{LaidOutTable, LaidOutTableRow};
use crate::compiler::layout::{
    LaidOutConnector, LaidOutDiagram, LaidOutDocument, LaidOutList, LaidOutListMarker,
    LaidOutNodeKind,
};
use crate::error::{EmitTarget, F10Error};
use crate::fonts::FontSet;
use crate::geometry::{Pt, Rect, Size};
use crate::id::NodeId;
use crate::images::DecodedImagePayload;
use crate::spec::{ArrowHead, Direction, ImageFit, StrokeStyle};
use crate::text::{ShapedParagraph, TextShaper};

/// Validated `RasterOptions` produced once when constructing a `RasterSession`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct ValidatedRasterOptions {
    pub(crate) size: RasterSize,
}

/// Destination pixel viewport rect `(x, y, width, height)` inside a target `Pixmap`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct DestViewport {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

/// Resolved page-to-pixel placement geometry within a `DestViewport`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct ResolvedPageViewport {
    pub scale: f32,
    pub offset_x: f32,
    pub offset_y: f32,
    pub placed_w: f32,
    pub placed_h: f32,
    pub needs_mediabox_clip: bool,
}

/// Key for single-entry caption layout caching across static-hold / multi-frame beats.
#[derive(Debug, Clone, PartialEq)]
struct CaptionCacheKey {
    canvas_width: u32,
    canvas_height: u32,
    overlay: CaptionOverlay,
}

/// Per-session mutable caches split from scratch pixmaps to avoid borrow conflicts across frames
/// and multi-buffer transitions.
#[derive(Debug, Default)]
pub(crate) struct RasterCaches {
    glyph_cache: GlyphOutlineCache,
    raster_images: IndexMap<ImageAssetId, Option<Pixmap>>,
    chart_texts: IndexMap<NodeId, Vec<Option<PreShapedChartText>>>,
    dashed_paths: DashedPathCache,
    last_caption: Option<(CaptionCacheKey, LaidOutCaption)>,
    mask_pool: MaskPool,
}

impl RasterCaches {
    fn new() -> Self {
        Self {
            glyph_cache: GlyphOutlineCache::new(),
            raster_images: IndexMap::new(),
            chart_texts: IndexMap::new(),
            dashed_paths: DashedPathCache::new(),
            last_caption: None,
            mask_pool: MaskPool::new(),
        }
    }
}

/// Owned `'static + Send + Sync` stateful rasterizer session sharing compiled document state
/// in `O(1)` via `Arc` and reusing glyph, chart-text, image, dashed-path, caption, pixmap,
/// transition-buffer, and clip-mask caches.
#[derive(Debug)]
pub struct RasterSession {
    inner: Arc<CompiledInner>,
    options: ValidatedRasterOptions,
    caches: RasterCaches,
    scratch_pixmap: Option<Pixmap>,
    transition_from_pixmap: Option<Pixmap>,
    transition_to_pixmap: Option<Pixmap>,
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

    /// Renders `page` with optional animated `FrameState` overrides, `EmphasisBox`es, and captions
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

    /// Renders a cross-page composited transition (`fade` or `slide`) between `from_page` and
    /// `to_page` with stationary `outerBar` / `safeZone` caption chrome into an opaque RGBA8 frame.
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

        // Validate FrameState and caption upfront BEFORE any pixel mutation.
        let validated_state = match state {
            Some(st) => Some(validate_frame_state(&self.inner.doc, page_idx, st)?),
            None => None,
        };
        let laid_out_caption = match state.and_then(|st| st.caption.as_ref()) {
            Some(overlay) => Some(resolve_cached_caption(
                &self.inner,
                &mut self.caches,
                target_w,
                target_h,
                overlay,
            )?),
            None => None,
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

        let outer_bar_h = laid_out_caption
            .as_ref()
            .and_then(LaidOutCaption::outer_bar_height_px);
        let inner_h = target_h.saturating_sub(outer_bar_h.unwrap_or(0));
        let dest_viewport = DestViewport {
            x: 0.0,
            y: 0.0,
            width: target_w as f32,
            height: inner_h as f32,
        };

        let active_frame = validated_state
            .as_ref()
            .filter(|fs| !fs.is_resting_fast_path());
        paint_page_params(
            &self.inner,
            &mut self.caches,
            pixmap,
            PagePaintParams {
                page_idx,
                dest_viewport,
                size_mode: self.options.size,
                force_contain: outer_bar_h.is_some(),
                frame: active_frame,
            },
        )?;

        if let Some(caption) = laid_out_caption.as_ref() {
            paint_caption_overlay(pixmap, &self.inner.fonts, &mut self.caches, caption)?;
        }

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
        if transition
            .from_state
            .as_ref()
            .is_some_and(|st| st.caption.is_some())
        {
            return Err(F10Error::InvalidFrameState {
                reason: "transition.fromState.caption must be omitted; set caption on TransitionSpec.caption".to_owned(),
            });
        }
        if transition
            .to_state
            .as_ref()
            .is_some_and(|st| st.caption.is_some())
        {
            return Err(F10Error::InvalidFrameState {
                reason: "transition.toState.caption must be omitted; set caption on TransitionSpec.caption".to_owned(),
            });
        }

        let validated_from = match transition.from_state.as_ref() {
            Some(st) => Some(validate_frame_state(&self.inner.doc, from_idx, st)?),
            None => None,
        };
        let validated_to = match transition.to_state.as_ref() {
            Some(st) => Some(validate_frame_state(&self.inner.doc, to_idx, st)?),
            None => None,
        };

        let from_size = self.laid_out_page(from_idx)?.size;
        let to_size = self.laid_out_page(to_idx)?.size;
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
        let laid_out_caption = match transition.caption.as_ref() {
            Some(overlay) => Some(resolve_cached_caption(
                &self.inner,
                &mut self.caches,
                target_w,
                target_h,
                overlay,
            )?),
            None => None,
        };

        let outer_bar_h = laid_out_caption
            .as_ref()
            .and_then(LaidOutCaption::outer_bar_height_px);
        let inner_h = target_h.saturating_sub(outer_bar_h.unwrap_or(0));

        ensure_pixmap_size(
            &mut self.scratch_pixmap,
            target_w,
            target_h,
            "raster canvas",
        )?;

        // Boundary exactness fast paths: render only the active endpoint page directly into scratch_pixmap.
        if transition.progress == 0.0 || transition.progress == 1.0 {
            let (active_idx, active_validated) = if transition.progress == 0.0 {
                (from_idx, validated_from.as_ref())
            } else {
                (to_idx, validated_to.as_ref())
            };
            let Some(pixmap) = self.scratch_pixmap.as_mut() else {
                return Err(F10Error::RasterEmitFailed {
                    reason: "missing raster scratch pixmap".to_owned(),
                });
            };
            let dest_viewport = DestViewport {
                x: 0.0,
                y: 0.0,
                width: target_w as f32,
                height: inner_h as f32,
            };
            let active_frame = active_validated.filter(|fs| !fs.is_resting_fast_path());
            paint_page_params(
                &self.inner,
                &mut self.caches,
                pixmap,
                PagePaintParams {
                    page_idx: active_idx,
                    dest_viewport,
                    size_mode: self.options.size,
                    force_contain: outer_bar_h.is_some(),
                    frame: active_frame,
                },
            )?;
            if let Some(caption) = laid_out_caption.as_ref() {
                paint_caption_overlay(pixmap, &self.inner.fonts, &mut self.caches, caption)?;
            }
            return Ok((w_from, h_from));
        }

        // Intermediate transition (`0 < p < 1`): render both pages into reused `(W, inner_h)` pixmaps.
        ensure_pixmap_size(
            &mut self.transition_from_pixmap,
            target_w,
            inner_h,
            "transition from pixmap",
        )?;
        ensure_pixmap_size(
            &mut self.transition_to_pixmap,
            target_w,
            inner_h,
            "transition to pixmap",
        )?;

        let inner_vp = DestViewport {
            x: 0.0,
            y: 0.0,
            width: target_w as f32,
            height: inner_h as f32,
        };
        let force_contain = outer_bar_h.is_some();

        {
            let Some(from_pm) = self.transition_from_pixmap.as_mut() else {
                return Err(F10Error::RasterEmitFailed {
                    reason: "missing transition from pixmap".to_owned(),
                });
            };
            let active_from = validated_from
                .as_ref()
                .filter(|fs| !fs.is_resting_fast_path());
            paint_page_params(
                &self.inner,
                &mut self.caches,
                from_pm,
                PagePaintParams {
                    page_idx: from_idx,
                    dest_viewport: inner_vp,
                    size_mode: self.options.size,
                    force_contain,
                    frame: active_from,
                },
            )?;
        }
        {
            let Some(to_pm) = self.transition_to_pixmap.as_mut() else {
                return Err(F10Error::RasterEmitFailed {
                    reason: "missing transition to pixmap".to_owned(),
                });
            };
            let active_to = validated_to
                .as_ref()
                .filter(|fs| !fs.is_resting_fast_path());
            paint_page_params(
                &self.inner,
                &mut self.caches,
                to_pm,
                PagePaintParams {
                    page_idx: to_idx,
                    dest_viewport: inner_vp,
                    size_mode: self.options.size,
                    force_contain,
                    frame: active_to,
                },
            )?;
        }

        let (Some(dst), Some(from_pm), Some(to_pm)) = (
            self.scratch_pixmap.as_mut(),
            self.transition_from_pixmap.as_ref(),
            self.transition_to_pixmap.as_ref(),
        ) else {
            return Err(F10Error::RasterEmitFailed {
                reason: "missing transition compositing pixmaps".to_owned(),
            });
        };

        composite_transition_inner(
            dst,
            from_pm,
            to_pm,
            transition.kind,
            transition.progress,
            target_w,
            inner_h,
        );

        if let Some(caption) = laid_out_caption.as_ref() {
            paint_caption_overlay(dst, &self.inner.fonts, &mut self.caches, caption)?;
        }

        Ok((w_from, h_from))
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
    pub(crate) fn layout(&self) -> &LaidOutDocument {
        &self.inner.layout
    }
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
    kind: TransitionKind,
    progress: f32,
    width: u32,
    inner_h: u32,
) {
    let src_copy = PixmapPaint {
        opacity: 1.0,
        blend_mode: BlendMode::Source,
        quality: FilterQuality::Nearest,
    };

    match kind {
        TransitionKind::Fade {} => {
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
        TransitionKind::Slide { direction } => match direction {
            SlideDirection::Left => {
                let w_i32 = width as i32;
                let offset = (f64::from(width) * f64::from(progress)).round() as i32;
                if offset < w_i32 {
                    dst.draw_pixmap(
                        -offset,
                        0,
                        from_pm.as_ref(),
                        &src_copy,
                        Transform::identity(),
                        None,
                    );
                }
                if offset > 0 {
                    dst.draw_pixmap(
                        w_i32 - offset,
                        0,
                        to_pm.as_ref(),
                        &src_copy,
                        Transform::identity(),
                        None,
                    );
                }
            }
            SlideDirection::Right => {
                let w_i32 = width as i32;
                let offset = (f64::from(width) * f64::from(progress)).round() as i32;
                if offset < w_i32 {
                    dst.draw_pixmap(
                        offset,
                        0,
                        from_pm.as_ref(),
                        &src_copy,
                        Transform::identity(),
                        None,
                    );
                }
                if offset > 0 {
                    dst.draw_pixmap(
                        offset - w_i32,
                        0,
                        to_pm.as_ref(),
                        &src_copy,
                        Transform::identity(),
                        None,
                    );
                }
            }
            SlideDirection::Up => {
                let h_i32 = inner_h as i32;
                let offset = (f64::from(inner_h) * f64::from(progress)).round() as i32;
                if offset < h_i32 {
                    dst.draw_pixmap(
                        0,
                        -offset,
                        from_pm.as_ref(),
                        &src_copy,
                        Transform::identity(),
                        None,
                    );
                }
                if offset > 0 {
                    dst.draw_pixmap(
                        0,
                        h_i32 - offset,
                        to_pm.as_ref(),
                        &src_copy,
                        Transform::identity(),
                        None,
                    );
                }
            }
            SlideDirection::Down => {
                let h_i32 = inner_h as i32;
                let offset = (f64::from(inner_h) * f64::from(progress)).round() as i32;
                if offset < h_i32 {
                    dst.draw_pixmap(
                        0,
                        offset,
                        from_pm.as_ref(),
                        &src_copy,
                        Transform::identity(),
                        None,
                    );
                }
                if offset > 0 {
                    dst.draw_pixmap(
                        0,
                        offset - h_i32,
                        to_pm.as_ref(),
                        &src_copy,
                        Transform::identity(),
                        None,
                    );
                }
            }
        },
    }
}

fn resolve_cached_caption(
    inner: &CompiledInner,
    caches: &mut RasterCaches,
    canvas_width: u32,
    canvas_height: u32,
    overlay: &CaptionOverlay,
) -> Result<LaidOutCaption, F10Error> {
    if let Some((cached_key, cached_layout)) = &caches.last_caption
        && cached_key.canvas_width == canvas_width
        && cached_key.canvas_height == canvas_height
        && cached_key.overlay == *overlay
    {
        return Ok(cached_layout.clone());
    }

    let shaper = TextShaper::new(&inner.fonts);
    let laid_out = caption::layout_caption(
        &inner.doc,
        &inner.fonts,
        &shaper,
        canvas_width,
        canvas_height,
        overlay,
    )?;
    caches.last_caption = Some((
        CaptionCacheKey {
            canvas_width,
            canvas_height,
            overlay: overlay.clone(),
        },
        laid_out.clone(),
    ));
    Ok(laid_out)
}

fn paint_caption_overlay(
    pixmap: &mut Pixmap,
    fonts: &FontSet,
    caches: &mut RasterCaches,
    caption: &LaidOutCaption,
) -> Result<(), F10Error> {
    match &caption.geometry {
        LaidOutCaptionGeometry::None => Ok(()),
        LaidOutCaptionGeometry::OuterBar {
            bar_y_px,
            bar_h_px,
            text_x_ref,
            text_y_ref,
            shaped,
            ..
        } => {
            let w_f32 = caption.canvas_width as f32;
            let bar_y_f32 = *bar_y_px as f32;
            let bar_h_f32 = *bar_h_px as f32;

            if let Some(bar_rect) = SkiaRect::from_xywh(0.0, bar_y_f32, w_f32, bar_h_f32) {
                // Opaque `#FFFFFF` `Source` base guarantees `alpha == 255` and erases Slide spill.
                let white_base = Paint {
                    shader: Shader::SolidColor(Color::WHITE),
                    blend_mode: BlendMode::Source,
                    anti_alias: false,
                    ..Paint::default()
                };
                pixmap.fill_rect(bar_rect, &white_base, Transform::identity(), None);

                let mut bg_paint = solid_paint(caption.background_color);
                bg_paint.anti_alias = false;
                pixmap.fill_rect(bar_rect, &bg_paint, Transform::identity(), None);

                let hairline_px = (OUTER_BAR_HAIRLINE_PT * caption.ref_scale).max(0.5);
                if let Some(line_rect) =
                    SkiaRect::from_xywh(0.0, bar_y_f32, w_f32, hairline_px.min(bar_h_f32))
                {
                    let mut border_paint = solid_paint(caption.border_color);
                    border_paint.anti_alias = false;
                    pixmap.fill_rect(line_rect, &border_paint, Transform::identity(), None);
                }
            }

            if let Some(para) = shaped {
                let mut target =
                    RenderTarget::new(pixmap, &mut caches.mask_pool, caption.ref_scale, 0.0, 0.0);
                let result = if let Some(clip_path) =
                    rounded_rect_path(0.0, bar_y_f32, w_f32, bar_h_f32, 0.0)
                {
                    target.with_clip_path(
                        &clip_path,
                        FillRule::Winding,
                        Transform::identity(),
                        |t| {
                            paint_caption_paragraph(
                                t,
                                fonts,
                                &mut caches.glyph_cache,
                                para,
                                *text_x_ref,
                                *text_y_ref,
                                caption.text_color,
                            )
                        },
                    )
                } else {
                    Ok(())
                };
                target.finish();
                result?;
            }
            Ok(())
        }
        LaidOutCaptionGeometry::SafeZone {
            pill_rect_ref,
            pill_radius_ref,
            text_x_ref,
            text_y_ref,
            shaped,
            ..
        } => {
            let (Some([px, py, pw, ph]), Some(para)) = (pill_rect_ref, shaped) else {
                return Ok(());
            };
            let mut target =
                RenderTarget::new(pixmap, &mut caches.mask_pool, caption.ref_scale, 0.0, 0.0);
            let radius = clamp_radius(*pill_radius_ref, *pw, *ph);
            let result = if let Some(pill_path) = rounded_rect_path(*px, *py, *pw, *ph, radius) {
                let bg_paint = solid_paint(caption.background_color);
                target.fill_path_in_page(&pill_path, &bg_paint, FillRule::Winding);
                let page_ts = target.page_transform();
                target.with_clip_path(&pill_path, FillRule::Winding, page_ts, |t| {
                    paint_caption_paragraph(
                        t,
                        fonts,
                        &mut caches.glyph_cache,
                        para,
                        *text_x_ref,
                        *text_y_ref,
                        caption.text_color,
                    )
                })
            } else {
                Ok(())
            };
            target.finish();
            result
        }
    }
}

fn paint_caption_paragraph(
    target: &mut RenderTarget<'_>,
    fonts: &FontSet,
    glyph_cache: &mut GlyphOutlineCache,
    paragraph: &ShapedParagraph,
    origin_x: f32,
    origin_y: f32,
    color: crate::spec::Rgba,
) -> Result<(), F10Error> {
    for line in &paragraph.lines {
        for glyph_run in &line.glyph_runs {
            if glyph_run.glyphs.is_empty() || !glyph_run.font_size.is_positive() {
                continue;
            }
            let _ = draw_shaped_glyph_run(
                target,
                fonts,
                glyph_cache,
                glyph_run,
                origin_x + glyph_run.x.get(),
                origin_y + glyph_run.baseline_y.get(),
                color,
            )?;
        }
    }
    Ok(())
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
/// inside `dest_viewport` on a pixmap of size `pixmap_size`.
///
/// When `force_contain` is `true` (active `CaptionMode::OuterBar`), centered uniform `contain`
/// scaling with `Page.fill`-matched side mattes is used under both `Scale` and `Canvas`.
pub(crate) fn resolve_page_viewport(
    page_size: Size,
    dest_viewport: DestViewport,
    pixmap_size: (u32, u32),
    size_mode: RasterSize,
    force_contain: bool,
) -> Result<ResolvedPageViewport, F10Error> {
    let page_w = page_size.width().get();
    let page_h = page_size.height().get();
    if !page_w.is_finite()
        || !page_h.is_finite()
        || page_w <= 0.0
        || page_h <= 0.0
        || !dest_viewport.x.is_finite()
        || !dest_viewport.y.is_finite()
        || !dest_viewport.width.is_finite()
        || !dest_viewport.height.is_finite()
        || dest_viewport.width <= 0.0
        || dest_viewport.height <= 0.0
    {
        return Err(F10Error::RasterEmitFailed {
            reason: format!(
                "invalid page ({page_w}x{page_h}) or destination viewport ({}, {}, {}x{})",
                dest_viewport.x, dest_viewport.y, dest_viewport.width, dest_viewport.height
            ),
        });
    }

    let is_sub_viewport = dest_viewport.x != 0.0
        || dest_viewport.y != 0.0
        || dest_viewport.width != (pixmap_size.0 as f32)
        || dest_viewport.height != (pixmap_size.1 as f32);

    let use_contain = force_contain || matches!(size_mode, RasterSize::Canvas { .. });
    if use_contain {
        let placed_scale = (f64::from(dest_viewport.width) / f64::from(page_w))
            .min(f64::from(dest_viewport.height) / f64::from(page_h))
            as f32;
        let placed_w = page_w * placed_scale;
        let placed_h = page_h * placed_scale;
        let offset_x = dest_viewport.x + (dest_viewport.width - placed_w) * 0.5;
        let offset_y = dest_viewport.y + (dest_viewport.height - placed_h) * 0.5;
        let is_matted = offset_x != dest_viewport.x
            || offset_y != dest_viewport.y
            || placed_w != dest_viewport.width
            || placed_h != dest_viewport.height;
        Ok(ResolvedPageViewport {
            scale: placed_scale,
            offset_x,
            offset_y,
            placed_w,
            placed_h,
            needs_mediabox_clip: is_sub_viewport || is_matted || force_contain,
        })
    } else {
        let RasterSize::Scale { scale } = size_mode else {
            return Err(F10Error::RasterEmitFailed {
                reason: "expected RasterSize::Scale in non-contain branch".to_owned(),
            });
        };
        let placed_w = page_w * scale;
        let placed_h = page_h * scale;
        Ok(ResolvedPageViewport {
            scale,
            offset_x: dest_viewport.x,
            offset_y: dest_viewport.y,
            placed_w,
            placed_h,
            needs_mediabox_clip: is_sub_viewport,
        })
    }
}

struct PagePaintParams<'a> {
    page_idx: usize,
    dest_viewport: DestViewport,
    size_mode: RasterSize,
    force_contain: bool,
    frame: Option<&'a ValidatedFrameState>,
}

/// Paints page `params.page_idx` into `pixmap` within `params.dest_viewport` using opaque `#FFFFFF`
/// base, `Page.fill` matte fill, optional MediaBox clipping, exact `emit_pdf` z-order, optional
/// `ValidatedFrameState` overrides, and post-page `EmphasisBox` overlays.
fn paint_page_params(
    inner: &CompiledInner,
    caches: &mut RasterCaches,
    pixmap: &mut Pixmap,
    params: PagePaintParams<'_>,
) -> Result<(), F10Error> {
    let page_idx = params.page_idx;
    let dest_viewport = params.dest_viewport;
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
    let vp = resolve_page_viewport(
        laid_out_page.size,
        dest_viewport,
        pixmap_size,
        params.size_mode,
        params.force_contain,
    )?;
    let Some(dest_rect) = SkiaRect::from_xywh(
        dest_viewport.x,
        dest_viewport.y,
        dest_viewport.width,
        dest_viewport.height,
    ) else {
        return Err(F10Error::RasterEmitFailed {
            reason: format!(
                "invalid destination viewport rect ({}, {}, {}x{})",
                dest_viewport.x, dest_viewport.y, dest_viewport.width, dest_viewport.height
            ),
        });
    };

    // Initialize opaque `#FFFFFF` base across the destination viewport.
    if dest_viewport.x == 0.0
        && dest_viewport.y == 0.0
        && dest_viewport.width == (pixmap_size.0 as f32)
        && dest_viewport.height == (pixmap_size.1 as f32)
    {
        pixmap.fill(Color::WHITE);
    } else {
        let white_paint = Paint {
            shader: Shader::SolidColor(Color::WHITE),
            blend_mode: BlendMode::Source,
            anti_alias: false,
            ..Paint::default()
        };
        pixmap.fill_rect(dest_rect, &white_paint, Transform::identity(), None);
    }

    // Paint optional `Page.fill` across the entire destination viewport (matte-matched).
    if let Some(fill) = &bound_page.fill {
        paint_page_fill(
            pixmap,
            dest_rect,
            [vp.offset_x, vp.offset_y, vp.placed_w, vp.placed_h],
            fill,
        );
    }

    let has_emphasis = params.frame.is_some_and(|fs| !fs.emphasis_boxes.is_empty());
    if laid_out_page.root.is_none() && !has_emphasis {
        return Ok(());
    }

    let mut target = RenderTarget::new(
        pixmap,
        &mut caches.mask_pool,
        vp.scale,
        vp.offset_x,
        vp.offset_y,
    );
    let paint_result = {
        let mut ctx = RasterContext {
            inner,
            glyph_cache: &mut caches.glyph_cache,
            raster_images: &mut caches.raster_images,
            chart_texts: &mut caches.chart_texts,
            dashed_paths: &mut caches.dashed_paths,
            frame: params.frame,
        };
        let mut paint_page_body = |t: &mut RenderTarget<'_>| -> Result<(), F10Error> {
            if let Some(root_id) = laid_out_page.root {
                ctx.paint_node(t, root_id)?;
            }
            if let Some(fs) = params.frame
                && !fs.emphasis_boxes.is_empty()
            {
                ctx.paint_emphasis_boxes(t, &fs.emphasis_boxes)?;
            }
            Ok(())
        };

        if vp.needs_mediabox_clip {
            if let Some(clip_path) =
                rounded_rect_path(vp.offset_x, vp.offset_y, vp.placed_w, vp.placed_h, 0.0)
            {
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

struct RasterContext<'a> {
    inner: &'a CompiledInner,
    glyph_cache: &'a mut GlyphOutlineCache,
    raster_images: &'a mut IndexMap<ImageAssetId, Option<Pixmap>>,
    chart_texts: &'a mut IndexMap<NodeId, Vec<Option<PreShapedChartText>>>,
    dashed_paths: &'a mut DashedPathCache,
    frame: Option<&'a ValidatedFrameState>,
}

fn rect_to_bbox(rect: Rect) -> [f32; 4] {
    let x = rect.x().get();
    let y = rect.y().get();
    [x, y, x + rect.width().get(), y + rect.height().get()]
}

impl RasterContext<'_> {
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

        let node_ov = self.node_override(node_id).cloned();

        // `Box` folds static `box.opacity * ov.opacity` into one single isolated opacity layer.
        if let BoundNode::Box(bound_box) = &bound_node.kind {
            return self.paint_box(
                target,
                node_id,
                bound_box,
                laid_out_node.rect,
                node_ov.as_ref(),
            );
        }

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
        if op <= 0.0
            || ov.transform.is_some_and(|t| t.is_singular())
            || ov.clip.is_some_and(|c| c.is_empty())
        {
            return Ok(());
        }

        let rect_bbox = rect_to_bbox(laid_out_node.rect);
        let layer_bbox = if op < 1.0 {
            compute_subtree_bounds(&self.inner.doc, &self.inner.layout, node_id, self.frame)
                .unwrap_or(rect_bbox)
        } else {
            rect_bbox
        };

        with_override_scope(
            target,
            OverrideScope {
                opacity: op,
                transform: ov.transform,
                clip: ov.clip,
                anchor_and_wipe_bbox: rect_bbox,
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
                LaidOutNodeKind::Text(paragraph) => self.paint_text(
                    target,
                    bound_text,
                    paragraph,
                    laid_out_node.rect,
                    ov.and_then(|o| o.text_reveal),
                ),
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
                    ov.and_then(|o| o.image_transform),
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
    ) -> Result<(), F10Error> {
        let box_opacity = if box_node.opacity.is_finite() {
            box_node.opacity.clamp(0.0, 1.0)
        } else {
            1.0
        };
        let ov_opacity = ov.and_then(|o| o.opacity).unwrap_or(1.0);
        let opacity = box_opacity * ov_opacity;
        if opacity <= 0.0
            || ov.is_some_and(|o| o.transform.is_some_and(|t| t.is_singular()))
            || ov.is_some_and(|o| o.clip.is_some_and(|c| c.is_empty()))
        {
            return Ok(());
        }

        let x = rect.x().get();
        let y = rect.y().get();
        let w = rect.width().get();
        let h = rect.height().get();
        let rect_bbox = [x, y, x + w, y + h];

        let layer_bbox = if opacity < 1.0 {
            if box_node.clip {
                if w <= 0.0 || h <= 0.0 {
                    return Ok(());
                }
                rect_bbox
            } else {
                let Some(bbox) = compute_subtree_bounds(
                    &self.inner.doc,
                    &self.inner.layout,
                    node_id,
                    self.frame,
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
                return self.paint_box_contents(target, box_node, rect);
            }
            return target.with_opacity_layer(opacity, layer_bbox, |layer_target| {
                self.paint_box_contents(layer_target, box_node, rect)
            });
        };

        with_override_scope(
            target,
            OverrideScope {
                opacity,
                transform: ov.transform,
                clip: ov.clip,
                anchor_and_wipe_bbox: rect_bbox,
                layer_bbox,
            },
            |t| self.paint_box_contents(t, box_node, rect),
        )
    }

    fn paint_box_contents(
        &mut self,
        target: &mut RenderTarget<'_>,
        box_node: &BoundBox,
        rect: Rect,
    ) -> Result<(), F10Error> {
        let x = rect.x().get();
        let y = rect.y().get();
        let w = rect.width().get();
        let h = rect.height().get();
        let clamped_radius = clamp_radius(box_node.radius.get(), w, h);

        // Paint order: opacity -> fill -> optional rounded clip -> child -> pop clip -> stroke -> pop opacity.
        if let Some(fill) = &box_node.fill {
            paint_rect_fill(target, x, y, w, h, clamped_radius, fill);
        }

        if let Some(child_id) = box_node.child {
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

        if let Some(stroke) = &box_node.stroke {
            paint_box_stroke(target, x, y, w, h, clamped_radius, stroke)?;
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

        let diag_ov = self
            .frame
            .and_then(|fs| fs.diagram_overrides.get(&node_id))
            .filter(|ov| ov.has_active);
        let empty_branch_map: IndexMap<(usize, usize), ValidatedTargetOverride> = IndexMap::new();

        for (conn_idx, (bound_conn, laid_out_conn)) in bound_diagram
            .connectors
            .iter()
            .zip(&laid_out_diagram.connectors)
            .enumerate()
        {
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
                                self.dashed_paths,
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
                        let pad = arrow_extent_pad(
                            edge.stroke.weight.get(),
                            edge.start_arrow,
                            edge.end_arrow,
                        );
                        if let Some(bbox) = connector_points_bbox(render_points, pad) {
                            with_override_scope(
                                target,
                                OverrideScope::uniform(
                                    ov.opacity.unwrap_or(1.0),
                                    ov.transform,
                                    ov.clip,
                                    bbox,
                                ),
                                draw_edge,
                            )?;
                        }
                    } else {
                        draw_edge(target)?;
                    }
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
                            self.dashed_paths,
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
                                    clip: ov.clip,
                                    anchor_and_wipe_bbox: resting_bbox,
                                    layer_bbox: local_layer_bbox,
                                },
                                draw_bus,
                            )?;
                        }
                    } else {
                        draw_bus(target)?;
                    }
                }
                (BoundConnector::Edge(_), LaidOutConnector::Bus { .. })
                | (BoundConnector::Bus(_), LaidOutConnector::Edge { .. }) => {
                    return Err(F10Error::RasterEmitFailed {
                        reason: format!("diagram connector kind mismatch for node {node_id}"),
                    });
                }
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
        text_reveal: Option<crate::compiler::emit::frame::ValidatedTextReveal>,
    ) -> Result<(), F10Error> {
        paint_paragraph_with_reveal(
            target,
            self.glyph_cache,
            ParagraphDrawRequest {
                fonts: &self.inner.fonts,
                paragraph,
                node_x: rect.x().get(),
                node_y: rect.y().get(),
                text_reveal,
            },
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

            let mut paint_item_inner = |t: &mut RenderTarget<'_>,
                                        text_reveal: Option<
                crate::compiler::emit::frame::ValidatedTextReveal,
            >|
             -> Result<(), F10Error> {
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

                paint_paragraph_with_reveal(
                    t,
                    self.glyph_cache,
                    ParagraphDrawRequest {
                        fonts: &self.inner.fonts,
                        paragraph: &laid_out_item.paragraph,
                        node_x: node_x + laid_out_item.text_origin.x.get(),
                        node_y: node_y + laid_out_item.text_origin.y.get(),
                        text_reveal,
                    },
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
                if let Some(bbox) = list_item_bbox(node_x, node_y, laid_out_item) {
                    let tr_opt = ov.text_reveal;
                    with_override_scope(
                        target,
                        OverrideScope::uniform(
                            ov.opacity.unwrap_or(1.0),
                            ov.transform,
                            ov.clip,
                            bbox,
                        ),
                        |t| paint_item_inner(t, tr_opt),
                    )?;
                }
            } else {
                paint_item_inner(target, None)?;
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
                    if o.transform.is_some_and(|t| t.is_singular())
                        || o.clip.is_some_and(|c| c.is_empty())
                    {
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
            // `row_rect_bbox` as `row_ov`'s resting anchor & wipe bbox.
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

            with_override_scope(
                target,
                OverrideScope {
                    opacity: row_op,
                    transform: row_ov.and_then(|o| o.transform),
                    clip: row_ov.and_then(|o| o.clip),
                    anchor_and_wipe_bbox: row_rect_bbox,
                    layer_bbox: row_layer_bbox,
                },
                |row_t| {
                    // 1. Cell fills (with column overrides).
                    for (bound_cell, laid_out_cell) in
                        bound_row.cells.iter().zip(&laid_out_row.cells)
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
                        paint_with_table_col_override(
                            row_t,
                            table_ov,
                            &col_ops,
                            TableColCellScope {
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
                        let left_op = col_ops.get(vrule.col_after).copied().unwrap_or(1.0);
                        let right_op = col_ops.get(vrule.col_after + 1).copied().unwrap_or(1.0);
                        let col_scale = left_op.max(right_op);
                        if col_scale <= 0.0 {
                            continue;
                        }
                        let scaled_border = scale_table_border_alpha(vrule.border, col_scale);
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

                    // 4. Cell text (with column overrides).
                    for (bound_cell, laid_out_cell) in
                        bound_row.cells.iter().zip(&laid_out_row.cells)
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
                        paint_with_table_col_override(
                            row_t,
                            table_ov,
                            &col_ops,
                            TableColCellScope {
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
        image_transform: Option<crate::compiler::emit::frame::ImageTransform>,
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
            DecodedImagePayload::Raster { orientation, .. } => paint_raster_image(
                target,
                self.raster_images,
                RasterImageDrawRequest {
                    asset_id: bound_image.asset_id,
                    asset,
                    orientation: *orientation,
                    fit: bound_image.fit,
                    slot_rect: [rx, ry, rw, rh],
                    draw_rect: [dx, dy, dw, dh],
                    image_transform,
                },
            ),
            #[cfg(feature = "svg")]
            DecodedImagePayload::Svg {
                tree,
                has_visible_content,
                ..
            } => paint_svg_image(
                target,
                SvgImageDrawRequest {
                    asset_key: asset.key.as_str(),
                    tree,
                    has_visible_content: *has_visible_content,
                    fit: bound_image.fit,
                    slot_rect: [rx, ry, rw, rh],
                    draw_rect: [dx, dy, dw, dh],
                    image_transform,
                },
            ),
        }
    }

    fn paint_emphasis_boxes(
        &mut self,
        target: &mut RenderTarget<'_>,
        boxes: &[ValidatedEmphasisBox],
    ) -> Result<(), F10Error> {
        for eb in boxes {
            if eb.opacity <= 0.0 {
                continue;
            }
            let Some([x0, y0, x1, y1]) = self.resolve_emphasis_region_bbox(&eb.region) else {
                continue;
            };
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

            let radius = clamp_radius(eb.radius, ew, eh);
            let Some(path) = rounded_rect_path(ex, ey, ew, eh, radius) else {
                continue;
            };
            let weight_pt =
                Pt::positive("emphasis.strokeWidth", eb.stroke_width).map_err(|err| {
                    F10Error::RasterEmitFailed {
                        reason: format!("invalid emphasis stroke width: {err}"),
                    }
                })?;
            let skia_stroke = make_skia_stroke(BoundStrokeSide {
                weight: weight_pt,
                color: eb.stroke_color,
                style: eb.stroke_style,
            })?;

            let draw_eb = |t: &mut RenderTarget<'_>| -> Result<(), F10Error> {
                if let Some(fill) = eb.fill_color {
                    let fill_paint = solid_paint(fill);
                    t.fill_path_in_page(&path, &fill_paint, FillRule::Winding);
                }
                let stroke_paint = solid_paint(eb.stroke_color);
                t.stroke_path_in_page(&path, &stroke_paint, &skia_stroke);
                Ok(())
            };

            let half_sw = eb.stroke_width * 0.5;
            let stroke_bbox = [
                ex - half_sw,
                ey - half_sw,
                ex + ew + half_sw,
                ey + eh + half_sw,
            ];
            let scale_tr = if eb.scale != 1.0 {
                Some(Transform2D {
                    scale_x: eb.scale,
                    scale_y: eb.scale,
                    ..Transform2D::default()
                })
            } else {
                None
            };

            with_override_scope(
                target,
                OverrideScope {
                    opacity: eb.opacity,
                    transform: scale_tr,
                    clip: None,
                    anchor_and_wipe_bbox: [ex, ey, ex + ew, ey + eh],
                    layer_bbox: stroke_bbox,
                },
                draw_eb,
            )?;
        }
        Ok(())
    }

    fn resolve_emphasis_region_bbox(
        &mut self,
        region: &ValidatedEmphasisRegion,
    ) -> Option<[f32; 4]> {
        match region {
            ValidatedEmphasisRegion::Rect([x, y, w, h]) => Some([*x, *y, *x + *w, *y + *h]),
            ValidatedEmphasisRegion::Target(resolved) => match resolved {
                ResolvedTarget::Node(node_id) => {
                    let node = self.inner.layout.node(*node_id)?;
                    let r = rect_to_bbox(node.rect);
                    if r[2] > r[0] && r[3] > r[1] {
                        Some(r)
                    } else {
                        compute_subtree_bounds(&self.inner.doc, &self.inner.layout, *node_id, None)
                    }
                }
                ResolvedTarget::ChartRole { node_id, role } => self
                    .resolve_chart_emphasis_bbox_for_node(
                        *node_id,
                        &ChartEmphasisFilter::Role(*role),
                    ),
                ResolvedTarget::Chart {
                    node_id,
                    target,
                    part,
                } => self.resolve_chart_emphasis_bbox_for_node(
                    *node_id,
                    &ChartEmphasisFilter::Target {
                        target,
                        part: *part,
                    },
                ),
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
                    Some([x, y, x + tbl.tracks_total_width.get(), y + row.height.get()])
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
                    Some([tx + col_start, ty, tx + col_end, ty + th])
                }
                ResolvedTarget::ListItem {
                    node_id,
                    item_index,
                } => {
                    let laid_out = self.inner.layout.node(*node_id)?;
                    let LaidOutNodeKind::List(list) = &laid_out.kind else {
                        return None;
                    };
                    let item = list.items.get(*item_index)?;
                    list_item_bbox(laid_out.rect.x().get(), laid_out.rect.y().get(), item)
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
                            connector_points_bbox(render_points, pad)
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
                            bus_connector_bbox(*trunk, *crossbar, drops, pad)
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
                    Some([
                        a.x.get().min(b.x.get()) - pad,
                        a.y.get().min(b.y.get()) - pad,
                        a.x.get().max(b.x.get()) + pad,
                        a.y.get().max(b.y.get()) + pad,
                    ])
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

        let mut sankey_map = IndexMap::new();
        if let Some(bound_node) = self.inner.doc.node(node_id)
            && let BoundNode::Chart(chart) = &bound_node.kind
            && let ChartRenderSpec::Sankey(sankey) = &chart.spec
        {
            for (stage_idx, stage) in sankey.stages.iter().enumerate() {
                for n in &stage.nodes {
                    sankey_map.insert(n.id.clone(), stage_idx);
                }
            }
        }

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

struct TableColCellScope {
    col_start: usize,
    col_span: usize,
    rect_bbox: [f32; 4],
    layer_bbox: [f32; 4],
}

fn paint_with_table_col_override<F>(
    target: &mut RenderTarget<'_>,
    table_ov: &ValidatedTableOverrides,
    col_ops: &[f32],
    cell: TableColCellScope,
    draw: F,
) -> Result<(), F10Error>
where
    F: FnOnce(&mut RenderTarget<'_>) -> Result<(), F10Error>,
{
    if cell.col_span <= 1 {
        let Some(col_ov) = table_ov
            .col_overrides
            .get(&cell.col_start)
            .filter(|ov| !ov.is_resting_identity())
        else {
            return draw(target);
        };
        with_override_scope(
            target,
            OverrideScope {
                opacity: col_ov.opacity.unwrap_or(1.0),
                transform: col_ov.transform,
                clip: col_ov.clip,
                anchor_and_wipe_bbox: cell.rect_bbox,
                layer_bbox: cell.layer_bbox,
            },
            draw,
        )
    } else {
        // Spanning cell (`colSpan > 1`): apply max opacity across spanned columns, ignore transform/clip.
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
        if max_op < 1.0 {
            target.with_opacity_layer(max_op, cell.layer_bbox, draw)
        } else {
            draw(target)
        }
    }
}

/// Returns `true` when adjacent table rows `a` and `b` share identical resolved page-space
/// transforms (accounting for identity normalization and each row's resolved `TransformAnchor`)
/// and compatible split-boundary clips so interior vertical `colRule` splits bridge and snap
/// seamlessly without false matches across rows with distinct `Center` pivots.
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
    if resolved_ts(row_a, row_a_bbox) != resolved_ts(row_b, row_b_bbox) {
        return false;
    }

    let ca = table_ov
        .row_overrides
        .get(&row_a)
        .and_then(|o| o.clip)
        .filter(|c| !c.is_identity());
    let cb = table_ov
        .row_overrides
        .get(&row_b)
        .and_then(|o| o.clip)
        .filter(|c| !c.is_identity());
    match (ca, cb) {
        (None, None) => true,
        (
            Some(ClipOverride::Wipe {
                direction: d1,
                progress: p1,
            }),
            Some(ClipOverride::Wipe {
                direction: d2,
                progress: p2,
            }),
        ) => {
            d1 == d2
                && p1 == p2
                && matches!(d1, WipeDirection::LeftToRight | WipeDirection::RightToLeft)
        }
        (Some(c1 @ ClipOverride::Rect { .. }), Some(c2 @ ClipOverride::Rect { .. })) => c1 == c2,
        (Some(ClipOverride::Rect { .. }), Some(ClipOverride::Wipe { .. }) | None)
        | (Some(ClipOverride::Wipe { .. }), Some(ClipOverride::Rect { .. }) | None)
        | (None, Some(_)) => false,
    }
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

fn list_item_bbox(
    rx: f32,
    ry: f32,
    item: &crate::compiler::layout::LaidOutListItem,
) -> Option<[f32; 4]> {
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

struct SubtreeBoundsCtx<'a> {
    doc: &'a BoundDocument,
    layout: &'a LaidOutDocument,
    root_id: NodeId,
    frame: Option<&'a ValidatedFrameState>,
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
    let ctx = SubtreeBoundsCtx {
        doc,
        layout,
        root_id,
        frame,
    };
    let mut bounds = SubtreeBounds::new();
    collect_subtree_bounds(&ctx, root_id, &mut bounds);
    bounds.finish()
}

/// Returns `(resting_bbox, local_layer_bbox)` for a `Bus` connector, where `local_layer_bbox`
/// unions `resting_bbox` with any `DiagramBusBranch`-transformed drop segments in connector-local
/// page space. Shared by `paint_diagram` and `collect_subtree_bounds_inner`.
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

/// Unions resting cell rects, shaped cell paragraphs, and any single-column `TableColumn`
/// transform-expanded cell bounds for one table row into `row_bounds`.
/// Shared by `paint_table_animated` and `collect_subtree_bounds_inner`.
fn include_table_row_cells_bounds(
    table_x: f32,
    table_y: f32,
    laid_out_row: &LaidOutTableRow,
    table_ov: Option<&ValidatedTableOverrides>,
    row_bounds: &mut SubtreeBounds,
) {
    for cell in &laid_out_row.cells {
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
        if cell.col_span.get() == 1
            && let Some(col_tr) = table_ov
                .and_then(|t| t.col_overrides.get(&cell.col_start))
                .and_then(|ov| ov.transform)
                .filter(|tr| !tr.is_identity() && !tr.is_singular())
        {
            row_bounds.include_bbox(expand_bbox_by_transform(
                cell_local_bbox,
                cell_rect_bbox,
                col_tr,
            ));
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
        BoundNode::List(_) => {
            if let LaidOutNodeKind::List(laid_out_list) = &laid_out_node.kind {
                let item_ovs = ctx.frame.and_then(|fs| fs.list_overrides.get(&node_id));
                for (item_idx, item) in laid_out_list.items.iter().enumerate() {
                    if let Some(ib) = list_item_bbox(rx, ry, item) {
                        bounds.include_bbox(ib);
                        if let Some(tr) = item_ovs
                            .and_then(|m| m.get(&item_idx))
                            .and_then(|ov| ov.transform)
                        {
                            bounds.include_bbox(expand_bbox_by_transform(ib, ib, tr));
                        }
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
                    include_table_row_cells_bounds(rx, ry, row, table_ov, &mut row_bounds);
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
