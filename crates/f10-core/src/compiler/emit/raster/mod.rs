//! Pass 4 resting-state pure-Rust rasterizer (`RasterSession`, viewport mapping,
//! 12-node traversal, and deterministic RGBA8 / PNG emission).

mod chart;
mod paint;
mod text;

#[cfg(test)]
mod tests;

use std::num::NonZeroU32;
use std::sync::Arc;

use indexmap::IndexMap;
use tiny_skia::{BlendMode, Color, FillRule, Paint, Pixmap, Rect as SkiaRect, Shader, Transform};

use crate::compiler::CompiledInner;
use crate::compiler::bind::table::{BoundTable, BoundTableBorder};
use crate::compiler::bind::{
    BoundBox, BoundConnector, BoundDiagram, BoundDocument, BoundImage, BoundList, BoundListMarker,
    BoundNode, BoundRule, BoundStrokeSide, BoundText, ImageAssetId,
};
use crate::compiler::emit::common::{
    clamp_radius, collect_bound_list_items, validate_document_pages, validate_table_shape,
};
use crate::compiler::emit::raster::chart::{
    ChartRasterContext, PreShapedChartText, include_chart_bounds, paint_chart_scene,
};
use crate::compiler::emit::raster::paint::{
    MaskPool, RasterImageDrawRequest, RenderTarget, circle_path, draw_arrowed_segment,
    draw_line_segment, paint_box_stroke, paint_connector_polyline, paint_page_fill,
    paint_raster_image, paint_rect_fill, rounded_rect_path, solid_paint,
};
#[cfg(feature = "svg")]
use crate::compiler::emit::raster::paint::{SvgImageDrawRequest, paint_svg_image};
use crate::compiler::emit::raster::text::{GlyphOutlineCache, paint_paragraph};
use crate::compiler::emit::{
    MAX_RASTER_CANVAS_BYTES, MAX_RASTER_EDGE_PX, MAX_RASTER_SCALE, RasterFrame, RasterOptions,
    RasterSize,
};
use crate::compiler::ingest::ValidatedGridItems;
use crate::compiler::inspect::{PageSelector, resolve_page_selector};
use crate::compiler::layout::table::LaidOutTable;
use crate::compiler::layout::{
    LaidOutConnector, LaidOutDiagram, LaidOutDocument, LaidOutList, LaidOutListMarker,
    LaidOutNodeKind,
};
use crate::error::{EmitTarget, F10Error};
use crate::geometry::{Rect, Size};
use crate::id::NodeId;
use crate::images::DecodedImagePayload;
use crate::spec::{ArrowHead, Direction, ImageFit, StrokeStyle};
use crate::text::ShapedParagraph;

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

/// Per-session mutable caches split from `scratch_pixmap` to avoid borrow conflicts across frames
/// and future multi-buffer transitions.
#[derive(Debug, Default)]
pub(crate) struct RasterCaches {
    glyph_cache: GlyphOutlineCache,
    raster_images: IndexMap<ImageAssetId, Option<Pixmap>>,
    chart_texts: IndexMap<NodeId, Vec<Option<PreShapedChartText>>>,
    mask_pool: MaskPool,
}

impl RasterCaches {
    fn new() -> Self {
        Self {
            glyph_cache: GlyphOutlineCache::new(),
            raster_images: IndexMap::new(),
            chart_texts: IndexMap::new(),
            mask_pool: MaskPool::new(),
        }
    }
}

/// Owned `'static + Send + Sync` stateful resting-state rasterizer session sharing compiled
/// document state in `O(1)` via `Arc` and reusing glyph, chart-text, image, pixmap, and mask caches.
#[derive(Debug)]
pub struct RasterSession {
    inner: Arc<CompiledInner>,
    options: ValidatedRasterOptions,
    caches: RasterCaches,
    scratch_pixmap: Option<Pixmap>,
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

    /// Renders `page` into an opaque straight-RGBA8 `RasterFrame` (`alpha == 255` everywhere).
    pub fn render_frame(&mut self, page: &PageSelector) -> Result<RasterFrame, F10Error> {
        let page_idx = resolve_page_selector(&self.inner.doc, page)?;
        let (w, h) = self.paint_page_to_scratch(page_idx)?;
        let Some(pixmap) = self.scratch_pixmap.as_ref() else {
            return Err(F10Error::RasterEmitFailed {
                reason: "missing raster scratch pixmap after render".to_owned(),
            });
        };
        Ok(RasterFrame::new(w, h, pixmap.data().to_vec()))
    }

    /// Renders `page` into deterministic PNG bytes (`ColorType::Rgba`, `BitDepth::Eight`, opaque).
    pub fn render_png(&mut self, page: &PageSelector) -> Result<Vec<u8>, F10Error> {
        let page_idx = resolve_page_selector(&self.inner.doc, page)?;
        let (w, h) = self.paint_page_to_scratch(page_idx)?;
        let Some(pixmap) = self.scratch_pixmap.as_ref() else {
            return Err(F10Error::RasterEmitFailed {
                reason: "missing raster scratch pixmap after render".to_owned(),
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
    ) -> Result<(NonZeroU32, NonZeroU32), F10Error> {
        let page_size = self.laid_out_page(page_idx)?.size;
        let (w, h) = resolve_canvas_dimensions(page_size, self.options.size)?;
        let target_w = w.get();
        let target_h = h.get();

        let needs_alloc = self
            .scratch_pixmap
            .as_ref()
            .is_none_or(|pm| pm.width() != target_w || pm.height() != target_h);
        if needs_alloc {
            let fresh =
                Pixmap::new(target_w, target_h).ok_or_else(|| F10Error::RasterEmitFailed {
                    reason: format!("failed to allocate raster canvas ({target_w}x{target_h})"),
                })?;
            self.scratch_pixmap = Some(fresh);
        }

        let Some(pixmap) = self.scratch_pixmap.as_mut() else {
            return Err(F10Error::RasterEmitFailed {
                reason: "missing raster scratch pixmap".to_owned(),
            });
        };

        let dest_viewport = DestViewport {
            x: 0.0,
            y: 0.0,
            width: target_w as f32,
            height: target_h as f32,
        };
        paint_page_into(
            &self.inner,
            &mut self.caches,
            page_idx,
            pixmap,
            dest_viewport,
            self.options.size,
        )?;
        Ok((w, h))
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
    pub(crate) fn layout(&self) -> &LaidOutDocument {
        &self.inner.layout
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
/// inside `dest_viewport` on a pixmap of size `pixmap_size`.
pub(crate) fn resolve_page_viewport(
    page_size: Size,
    dest_viewport: DestViewport,
    pixmap_size: (u32, u32),
    size_mode: RasterSize,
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

    match size_mode {
        RasterSize::Scale { scale } => {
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
        RasterSize::Canvas { .. } => {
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
                needs_mediabox_clip: is_sub_viewport || is_matted,
            })
        }
    }
}

/// Paints page `page_idx` into `pixmap` within `dest_viewport` using opaque `#FFFFFF` base,
/// `Page.fill` matte fill, optional MediaBox clipping, and exact `emit_pdf` z-order.
pub(crate) fn paint_page_into(
    inner: &CompiledInner,
    caches: &mut RasterCaches,
    page_idx: usize,
    pixmap: &mut Pixmap,
    dest_viewport: DestViewport,
    size_mode: RasterSize,
) -> Result<(), F10Error> {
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
    let vp = resolve_page_viewport(laid_out_page.size, dest_viewport, pixmap_size, size_mode)?;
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

    let Some(root_id) = laid_out_page.root else {
        return Ok(());
    };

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
        };
        if vp.needs_mediabox_clip {
            if let Some(clip_path) =
                rounded_rect_path(vp.offset_x, vp.offset_y, vp.placed_w, vp.placed_h, 0.0)
            {
                target.with_clip_path(&clip_path, FillRule::Winding, Transform::identity(), |t| {
                    ctx.paint_node(t, root_id)
                })
            } else {
                Ok(())
            }
        } else {
            ctx.paint_node(&mut target, root_id)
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
}

impl RasterContext<'_> {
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

        match &bound_node.kind {
            BoundNode::Box(bound_box) => {
                self.paint_box(target, node_id, bound_box, laid_out_node.rect)
            }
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
                LaidOutNodeKind::Image { draw_rect } => {
                    self.paint_image(target, node_id, bound_image, laid_out_node.rect, *draw_rect)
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
                | LaidOutNodeKind::Chart(_)
                | LaidOutNodeKind::Rule => Err(F10Error::RasterEmitFailed {
                    reason: format!("layout kind mismatch for image node {node_id}"),
                }),
            },
            BoundNode::Chart(_) => match &laid_out_node.kind {
                LaidOutNodeKind::Chart(scene) => {
                    let mut chart_ctx = ChartRasterContext {
                        fonts: &self.inner.fonts,
                        glyph_cache: self.glyph_cache,
                        chart_texts: self.chart_texts,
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
            BoundNode::Rule(bound_rule) => paint_rule(target, bound_rule, laid_out_node.rect),
        }
    }

    fn paint_box(
        &mut self,
        target: &mut RenderTarget<'_>,
        node_id: NodeId,
        box_node: &BoundBox,
        rect: Rect,
    ) -> Result<(), F10Error> {
        let opacity = if box_node.opacity.is_finite() {
            box_node.opacity.clamp(0.0, 1.0)
        } else {
            1.0
        };
        if opacity <= 0.0 {
            return Ok(());
        }
        if opacity >= 1.0 {
            return self.paint_box_contents(target, box_node, rect);
        }

        let x = rect.x().get();
        let y = rect.y().get();
        let w = rect.width().get();
        let h = rect.height().get();
        let page_bbox = if box_node.clip {
            if w <= 0.0 || h <= 0.0 {
                return Ok(());
            }
            [x, y, x + w, y + h]
        } else {
            let Some(bbox) = compute_subtree_bounds(&self.inner.doc, &self.inner.layout, node_id)
            else {
                return Ok(());
            };
            bbox
        };

        target.with_opacity_layer(opacity, page_bbox, |layer_target| {
            self.paint_box_contents(layer_target, box_node, rect)
        })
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

        for (bound_conn, laid_out_conn) in bound_diagram
            .connectors
            .iter()
            .zip(&laid_out_diagram.connectors)
        {
            match (bound_conn, laid_out_conn) {
                (BoundConnector::Edge(edge), LaidOutConnector::Edge { render_points, .. }) => {
                    paint_connector_polyline(
                        target,
                        render_points,
                        edge.stroke,
                        edge.start_arrow,
                        edge.end_arrow,
                    )?;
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
                    if let Some((a, b)) = *trunk {
                        draw_arrowed_segment(
                            target,
                            (a.x.get(), a.y.get()),
                            (b.x.get(), b.y.get()),
                            bus.stroke,
                            bus.start_arrow,
                            ArrowHead::None,
                        )?;
                    }
                    if let Some((a, b)) = *crossbar {
                        draw_arrowed_segment(
                            target,
                            (a.x.get(), a.y.get()),
                            (b.x.get(), b.y.get()),
                            bus.stroke,
                            ArrowHead::None,
                            ArrowHead::None,
                        )?;
                    }
                    for &(a, b) in drops.iter().flatten() {
                        draw_arrowed_segment(
                            target,
                            (a.x.get(), a.y.get()),
                            (b.x.get(), b.y.get()),
                            bus.stroke,
                            ArrowHead::None,
                            bus.end_arrow,
                        )?;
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

        for (bound_item, laid_out_item) in bound_items.into_iter().zip(&laid_out_list.items) {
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
                            reason: format!("non-finite disc marker geometry ({cx}, {cy}, d={d})"),
                        });
                    }
                    if d > 0.0
                        && let Some(path) = circle_path(cx, cy, d * 0.5)
                    {
                        let paint = solid_paint(*color);
                        target.fill_path_in_page(&path, &paint, FillRule::Winding);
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
                    if !mx.is_finite() || !my.is_finite() || !mw.is_finite() || !mh.is_finite() {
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
                        target.fill_path_in_page(&path, &paint, FillRule::Winding);
                    }
                }
                (
                    BoundListMarker::Number { style, .. },
                    LaidOutListMarker::Number { origin, paragraph },
                ) => {
                    paint_paragraph(
                        target,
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
                target,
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
            )?;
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

    fn paint_image(
        &mut self,
        target: &mut RenderTarget<'_>,
        node_id: NodeId,
        bound_image: &BoundImage,
        rect: Rect,
        draw_rect: Rect,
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
                },
            ),
        }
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

fn paint_rule(target: &mut RenderTarget<'_>, rule: &BoundRule, rect: Rect) -> Result<(), F10Error> {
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
    match rule.direction {
        Direction::Horizontal => {
            if w > 0.0 {
                let y_mid = y + h * 0.5;
                draw_arrowed_segment(
                    target,
                    (x, y_mid),
                    (x + w, y_mid),
                    side,
                    rule.start_arrow,
                    rule.end_arrow,
                )?;
            }
        }
        Direction::Vertical => {
            if h > 0.0 {
                let x_mid = x + w * 0.5;
                draw_arrowed_segment(
                    target,
                    (x_mid, y),
                    (x_mid, y + h),
                    side,
                    rule.start_arrow,
                    rule.end_arrow,
                )?;
            }
        }
    }
    Ok(())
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

/// Computes conservative recursive page-space bounds `[min_x, min_y, max_x, max_y]` for a subtree
/// rooted at `node_id` (used when `box` has `0 < opacity < 1` and `clip == false`).
fn compute_subtree_bounds(
    doc: &BoundDocument,
    layout: &LaidOutDocument,
    root_id: NodeId,
) -> Option<[f32; 4]> {
    let mut bounds = SubtreeBounds::new();
    collect_subtree_bounds(doc, layout, root_id, &mut bounds);
    bounds.finish()
}

fn arrow_extent_pad(weight: f32, start_arrow: ArrowHead, end_arrow: ArrowHead) -> f32 {
    let w64 = f64::from(weight.max(0.0));
    let mut pad = w64 * 0.5;
    for head in [start_arrow, end_arrow] {
        if let Some(dims) = head.dimensions(w64) {
            pad = pad.max(dims.width * 0.5).max(dims.length);
        }
    }
    pad as f32
}

fn collect_subtree_bounds(
    doc: &BoundDocument,
    layout: &LaidOutDocument,
    node_id: NodeId,
    bounds: &mut SubtreeBounds,
) {
    let (Some(bound_node), Some(laid_out_node)) = (doc.node(node_id), layout.node(node_id)) else {
        return;
    };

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
                collect_subtree_bounds(doc, layout, child_id, bounds);
            }
        }
        BoundNode::Stack(stack) => {
            for item in &stack.children {
                collect_subtree_bounds(doc, layout, item.node, bounds);
            }
        }
        BoundNode::Row(row) => {
            for item in &row.children {
                collect_subtree_bounds(doc, layout, item.node, bounds);
            }
        }
        BoundNode::Grid(grid) => match &grid.items {
            ValidatedGridItems::Pinned(items) => {
                for item in items {
                    collect_subtree_bounds(doc, layout, item.node, bounds);
                }
            }
            ValidatedGridItems::Auto(items) => {
                for item in items {
                    collect_subtree_bounds(doc, layout, item.node, bounds);
                }
            }
        },
        BoundNode::Layer(layer) => {
            for item in &layer.children {
                collect_subtree_bounds(doc, layout, item.node, bounds);
            }
        }
        BoundNode::Diagram(bound_diagram) => {
            collect_subtree_bounds(doc, layout, bound_diagram.child, bounds);
            if let LaidOutNodeKind::Diagram(laid_out_diagram) = &laid_out_node.kind {
                for (bound_conn, laid_out_conn) in bound_diagram
                    .connectors
                    .iter()
                    .zip(&laid_out_diagram.connectors)
                {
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
                            for pt in render_points {
                                bounds.include_point_pad(pt.x.get(), pt.y.get(), pad);
                            }
                            for &label_node in label_nodes {
                                collect_subtree_bounds(doc, layout, label_node, bounds);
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
                            let pad = arrow_extent_pad(
                                bus.stroke.weight.get(),
                                bus.start_arrow,
                                bus.end_arrow,
                            );
                            for seg in trunk
                                .iter()
                                .chain(crossbar.iter())
                                .chain(drops.iter().flatten())
                            {
                                bounds.include_point_pad(seg.0.x.get(), seg.0.y.get(), pad);
                                bounds.include_point_pad(seg.1.x.get(), seg.1.y.get(), pad);
                            }
                            for &label_node in trunk_label_nodes {
                                collect_subtree_bounds(doc, layout, label_node, bounds);
                            }
                            for branch_labels in branch_label_nodes {
                                for &label_node in branch_labels {
                                    collect_subtree_bounds(doc, layout, label_node, bounds);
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
                for item in &laid_out_list.items {
                    match &item.marker {
                        LaidOutListMarker::Disc { center, diameter } => {
                            let r = diameter.get() * 0.5;
                            bounds.include_point_pad(rx + center.x.get(), ry + center.y.get(), r);
                        }
                        LaidOutListMarker::Square { rect: mr }
                        | LaidOutListMarker::Dash { rect: mr } => {
                            bounds.include_rect(
                                rx + mr.x().get(),
                                ry + mr.y().get(),
                                mr.width().get(),
                                mr.height().get(),
                            );
                        }
                        LaidOutListMarker::Number { origin, paragraph } => {
                            bounds.include_paragraph(
                                rx + origin.x.get(),
                                ry + origin.y.get(),
                                paragraph,
                            );
                        }
                    }
                    bounds.include_paragraph(
                        rx + item.text_origin.x.get(),
                        ry + item.text_origin.y.get(),
                        &item.paragraph,
                    );
                }
            }
        }
        BoundNode::Table(_) => {
            if let LaidOutNodeKind::Table(laid_out_table) = &laid_out_node.kind {
                for row in &laid_out_table.rows {
                    for cell in &row.cells {
                        bounds.include_rect(
                            rx + cell.rect.x().get(),
                            ry + cell.rect.y().get(),
                            cell.rect.width().get(),
                            cell.rect.height().get(),
                        );
                        bounds.include_paragraph(
                            rx + cell.text_origin.x.get(),
                            ry + cell.text_origin.y.get(),
                            &cell.paragraph,
                        );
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
                    ImageFit::Cover => {
                        // `cover` clips to `slot_rect` (already included via `rect`).
                    }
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
                include_chart_bounds(rx, ry, scene, &mut |x, y, w, h| {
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
