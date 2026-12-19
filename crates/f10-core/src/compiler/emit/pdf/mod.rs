//! Pure in-memory `krilla 0.8` PDF renderer.

mod chart;
pub(in crate::compiler::emit) mod debug;
#[cfg(feature = "svg")]
mod svg;

use std::f32::consts::SQRT_2;

use indexmap::{Equivalent, IndexMap};
use krilla::action::LinkAction;
use krilla::annotation::{LinkAnnotation, Target};
use krilla::color::rgb;
use krilla::destination::{NamedDestination, XyzDestination};
use krilla::geom::{Path, PathBuilder, Point, Rect as KrillaRect, Size as KrillaSize, Transform};
#[cfg(feature = "svg")]
use krilla::graphic::Graphic;
use krilla::metadata::Metadata;
use krilla::num::NormalizedF32;
use krilla::outline::{Outline, OutlineNode};
use krilla::page::{PageLabel, PageSettings};
use krilla::paint::{
    Fill, FillRule, LineCap, LineJoin, LinearGradient, SpreadMethod, Stop, Stroke, StrokeDash,
};
use krilla::surface::Surface;
use krilla::text::{Font as KrillaFont, GlyphId, KrillaGlyph, Tag as KrillaTag};
use krilla::{Document, SerializeSettings};

#[cfg(feature = "svg")]
use crate::compiler::bind::ImageAssetId;
use crate::compiler::bind::table::{BoundTable, BoundTableBorder};
use crate::compiler::bind::{
    BoundBox, BoundBoxStroke, BoundConnector, BoundDiagram, BoundDocument, BoundFill, BoundImage,
    BoundList, BoundListMarker, BoundNode, BoundPage, BoundRule, BoundRunStyle, BoundStrokeSide,
    BoundText,
};
use crate::compiler::emit::common::{
    ClassifiedFill, SharedTextShaper, clamp_radius, classify_fill, collect_bound_list_items,
    is_degenerate_uniform_stroke, validate_document_pages, validate_internal_link_target,
    validate_table_shape,
};
use crate::compiler::emit::pdf::chart::{ChartDrawContext, paint_chart_scene};
#[cfg(feature = "svg")]
use crate::compiler::emit::pdf::svg::{SvgDrawRequest, paint_svg_image};
use crate::compiler::ingest::{ValidatedGridItems, ValidatedLinkTarget, ValidatedMetadata};
use crate::compiler::layout::table::LaidOutTable;
use crate::compiler::layout::{
    LaidOutConnector, LaidOutDiagram, LaidOutDocument, LaidOutList, LaidOutListMarker,
    LaidOutNodeKind, LaidOutPage,
};
use crate::error::{EmitTarget, F10Error};
use crate::fonts::{FontSet, FontVariationCoord};
use crate::geometry::Rect;
use crate::id::{FontBlobId, NodeId};
use crate::images::{DecodedImagePayload, ExifOrientation};
use crate::spec::{ArrowDimensions, ArrowHead, Direction, ImageFit, Rgba, StrokeStyle};
use crate::text::{ShapedGlyphRun, ShapedParagraph, TextShaper};

/// Quarter-circle cubic Bézier control-point ratio: `4 * (sqrt(2) - 1) / 3`.
const KAPPA: f32 = 4.0 * (SQRT_2 - 1.0) / 3.0;

#[derive(Debug, Clone, Copy)]
enum ClipBounds {
    Unclipped,
    Rect {
        left: f32,
        top: f32,
        right: f32,
        bottom: f32,
    },
    Empty,
}

impl ClipBounds {
    fn intersect_rect(self, x: f32, y: f32, w: f32, h: f32) -> Self {
        if !x.is_finite()
            || !y.is_finite()
            || !w.is_finite()
            || !h.is_finite()
            || w <= 0.0
            || h <= 0.0
        {
            return Self::Empty;
        }
        let r = x + w;
        let b = y + h;
        if !r.is_finite() || !b.is_finite() {
            return Self::Empty;
        }
        match self {
            Self::Unclipped => Self::Rect {
                left: x,
                top: y,
                right: r,
                bottom: b,
            },
            Self::Empty => Self::Empty,
            Self::Rect {
                left,
                top,
                right,
                bottom,
            } => {
                let nl = left.max(x);
                let nt = top.max(y);
                let nr = right.min(r);
                let nb = bottom.min(b);
                if nr > nl && nb > nt {
                    Self::Rect {
                        left: nl,
                        top: nt,
                        right: nr,
                        bottom: nb,
                    }
                } else {
                    Self::Empty
                }
            }
        }
    }

    fn clip_rect(self, x: f32, y: f32, w: f32, h: f32) -> Option<KrillaRect> {
        match self.intersect_rect(x, y, w, h) {
            Self::Rect {
                left,
                top,
                right,
                bottom,
            } => KrillaRect::from_ltrb(left, top, right, bottom),
            Self::Empty | Self::Unclipped => None,
        }
    }
}

struct TableBorderBand {
    direction: Direction,
    origin_f64: f64,
    span_start_f64: f64,
    span_end_f64: f64,
    span_len_f64: f64,
    border: BoundTableBorder,
}

/// Per-emit cache of non-default variable `krilla::text::Font` instances keyed by canonical coordinates.
type VariableFontCache = IndexMap<(FontBlobId, u32, Vec<FontVariationCoord>), KrillaFont>;

#[derive(Hash)]
struct VariableFontLookupKey<'a>(FontBlobId, u32, &'a [FontVariationCoord]);

impl Equivalent<(FontBlobId, u32, Vec<FontVariationCoord>)> for VariableFontLookupKey<'_> {
    fn equivalent(&self, key: &(FontBlobId, u32, Vec<FontVariationCoord>)) -> bool {
        self.0 == key.0 && self.1 == key.1 && self.2 == key.2.as_slice()
    }
}

struct PreparedPdfDocument {
    pub pdf_doc: Document,
    pub page_index_map: IndexMap<usize, usize>,
    pub has_custom_page_labels: bool,
}

struct PageBodyEmitArgs<'f, 'a, 'b, 's> {
    pub doc: &'a BoundDocument,
    pub layout: &'a LaidOutDocument,
    pub fonts: &'f FontSet,
    pub shaper: SharedTextShaper<'f, 'b>,
    pub bound_page: &'a BoundPage,
    pub laid_out_page: &'a LaidOutPage,
    pub surface: &'a mut Surface<'s>,
    pub links: &'a mut Vec<LinkAnnotation>,
    pub variable_fonts: &'a mut VariableFontCache,
    #[cfg(feature = "svg")]
    pub svg_graphics: &'a mut IndexMap<ImageAssetId, Option<Graphic>>,
    pub offset_x: f32,
    pub offset_y: f32,
    pub emitted_page_height: f32,
    pub initial_page_bbox: KrillaRect,
    pub page_index_map: Option<&'a IndexMap<usize, usize>>,
}

struct EmitContext<'f, 'a, 'b, 's> {
    doc: &'a BoundDocument,
    layout: &'a LaidOutDocument,
    fonts: &'f FontSet,
    shaper: SharedTextShaper<'f, 'b>,
    surface: &'a mut Surface<'s>,
    links: &'a mut Vec<LinkAnnotation>,
    variable_fonts: &'a mut VariableFontCache,
    #[cfg(feature = "svg")]
    svg_graphics: &'a mut IndexMap<ImageAssetId, Option<Graphic>>,
    page_bbox: KrillaRect,
    page_height: f32,
    offset_x: f32,
    offset_y: f32,
    page_index_map: Option<&'a IndexMap<usize, usize>>,
}

fn prepare_pdf_document(
    doc: &BoundDocument,
    selected_pages: &[usize],
) -> Result<PreparedPdfDocument, F10Error> {
    let settings = SerializeSettings {
        enable_tagging: false,
        ..SerializeSettings::default()
    };
    let mut pdf_doc = Document::new_with(settings);
    pdf_doc.set_metadata(build_metadata(&doc.metadata));

    let mut page_index_map = IndexMap::with_capacity(selected_pages.len());
    for (emitted_idx, &orig_page_idx) in selected_pages.iter().enumerate() {
        page_index_map.insert(orig_page_idx, emitted_idx);
        let Some(bound_page) = doc.pages.get(orig_page_idx) else {
            return Err(F10Error::PdfEmitFailed {
                reason: format!(
                    "selected page index {orig_page_idx} out of bounds for {} pages",
                    doc.pages.len()
                ),
            });
        };
        if let Some(page_id) = &bound_page.id {
            let dest = NamedDestination::new(
                page_id.as_str().to_owned(),
                XyzDestination::new(emitted_idx, Point::from_xy(0.0, 0.0)),
            );
            if pdf_doc.register_named_destination(dest).is_none() {
                return Err(F10Error::PdfEmitFailed {
                    reason: format!(
                        "duplicate named destination `{}` while registering page {}",
                        page_id.as_str(),
                        orig_page_idx + 1
                    ),
                });
            }
        }
    }

    let mut outline = Outline::new();
    let mut has_bookmarks = false;
    for (emitted_idx, &orig_page_idx) in selected_pages.iter().enumerate() {
        if let Some(bound_page) = doc.pages.get(orig_page_idx)
            && let Some(title) = &bound_page.bookmark
        {
            outline.push_child(OutlineNode::new(
                title.clone(),
                XyzDestination::new(emitted_idx, Point::from_xy(0.0, 0.0)),
            ));
            has_bookmarks = true;
        }
    }
    if has_bookmarks {
        pdf_doc.set_outline(outline);
    }

    let has_custom_page_labels =
        selected_pages
            .iter()
            .enumerate()
            .any(|(emitted_idx, &orig_page_idx)| {
                doc.pages
                    .get(orig_page_idx)
                    .is_some_and(|page| page.page_number != (emitted_idx + 1).to_string())
            });

    Ok(PreparedPdfDocument {
        pdf_doc,
        page_index_map,
        has_custom_page_labels,
    })
}

fn paint_page_body(args: PageBodyEmitArgs<'_, '_, '_, '_>) -> Result<(), F10Error> {
    let PageBodyEmitArgs {
        doc,
        layout,
        fonts,
        shaper,
        bound_page,
        laid_out_page,
        surface,
        links,
        variable_fonts,
        #[cfg(feature = "svg")]
        svg_graphics,
        offset_x,
        offset_y,
        emitted_page_height,
        initial_page_bbox,
        page_index_map,
    } = args;

    let page_w = laid_out_page.size.width().get();
    let page_h = laid_out_page.size.height().get();
    let has_offset = offset_x != 0.0 || offset_y != 0.0;
    if has_offset {
        surface.push_transform(&Transform::from_translate(offset_x, offset_y));
    }

    let result = (|| -> Result<(), F10Error> {
        if let Some(fill) = &bound_page.fill {
            paint_rect_fill(surface, 0.0, 0.0, page_w, page_h, 0.0, fill);
        }
        if let Some(root_id) = laid_out_page.root {
            let mut ctx = EmitContext {
                doc,
                layout,
                fonts,
                shaper,
                surface,
                links,
                variable_fonts,
                #[cfg(feature = "svg")]
                svg_graphics,
                page_bbox: initial_page_bbox,
                page_height: emitted_page_height,
                offset_x,
                offset_y,
                page_index_map,
            };
            ctx.paint_node(root_id, ClipBounds::Unclipped)?;
        }
        Ok(())
    })();

    if has_offset {
        surface.pop();
    }
    result
}

pub(in crate::compiler::emit) fn emit_pdf(
    doc: &BoundDocument,
    layout: &LaidOutDocument,
    fonts: &FontSet,
) -> Result<Vec<u8>, F10Error> {
    validate_document_pages(doc, layout, EmitTarget::Pdf)?;

    let all_pages: Vec<usize> = (0..doc.pages.len()).collect();
    let PreparedPdfDocument {
        mut pdf_doc,
        page_index_map: _,
        has_custom_page_labels,
    } = prepare_pdf_document(doc, &all_pages)?;

    let mut variable_fonts = VariableFontCache::new();
    #[cfg(feature = "svg")]
    let mut svg_graphics: IndexMap<ImageAssetId, Option<Graphic>> =
        IndexMap::with_capacity(doc.images().len());
    let mut chart_shaper: Option<TextShaper<'_>> = None;

    for (page_idx, (bound_page, laid_out_page)) in doc.pages.iter().zip(&layout.pages).enumerate() {
        let page_w = laid_out_page.size.width().get();
        let page_h = laid_out_page.size.height().get();
        let Some((initial_page_bbox, mut page_settings)) =
            KrillaRect::from_xywh(0.0, 0.0, page_w, page_h).and_then(|rect| {
                rect.transform(Transform::from_row(1.0, 0.0, 0.0, -1.0, 0.0, page_h))?;
                Some((rect, PageSettings::from_wh(page_w, page_h)?))
            })
        else {
            return Err(F10Error::PdfEmitFailed {
                reason: format!(
                    "invalid page dimensions ({page_w}pt x {page_h}pt) on page {}",
                    page_idx + 1
                ),
            });
        };

        if has_custom_page_labels {
            page_settings = page_settings.with_page_label(PageLabel::new(
                None,
                Some(bound_page.page_number.clone()),
                None,
            ));
        }

        let mut page = pdf_doc.start_page_with(page_settings);
        let mut page_links = Vec::new();

        {
            let mut surface = page.surface();
            paint_page_body(PageBodyEmitArgs {
                doc,
                layout,
                fonts,
                shaper: SharedTextShaper::Lazy(&mut chart_shaper),
                bound_page,
                laid_out_page,
                surface: &mut surface,
                links: &mut page_links,
                variable_fonts: &mut variable_fonts,
                #[cfg(feature = "svg")]
                svg_graphics: &mut svg_graphics,
                offset_x: 0.0,
                offset_y: 0.0,
                emitted_page_height: page_h,
                initial_page_bbox,
                page_index_map: None,
            })?;
            surface.finish();
        }

        for link in page_links {
            page.add_annotation(link.into());
        }
        page.finish();
    }

    pdf_doc.finish().map_err(|err| F10Error::PdfEmitFailed {
        reason: err.to_string(),
    })
}

fn build_metadata(meta: &ValidatedMetadata) -> Metadata {
    let mut out = Metadata::new()
        .producer("f10".to_owned())
        .creator("f10".to_owned());
    if let Some(title) = &meta.title {
        out = out.title(title.clone());
    }
    if let Some(author) = &meta.author {
        out = out.authors(vec![author.clone()]);
    }
    if let Some(subject) = &meta.subject {
        out = out.description(subject.clone());
    }
    if !meta.keywords.is_empty() {
        out = out.keywords(meta.keywords.clone());
    }
    out
}

impl EmitContext<'_, '_, '_, '_> {
    fn paint_node(&mut self, node_id: NodeId, clip_bounds: ClipBounds) -> Result<(), F10Error> {
        let Some(bound_node) = self.doc.node(node_id) else {
            return Err(F10Error::PdfEmitFailed {
                reason: format!("missing bound node {node_id} during PDF emission"),
            });
        };
        let Some(laid_out_node) = self.layout.node(node_id) else {
            return Err(F10Error::PdfEmitFailed {
                reason: format!("missing laid-out node {node_id} during PDF emission"),
            });
        };

        match &bound_node.kind {
            BoundNode::Box(bound_box) => self.paint_box(bound_box, laid_out_node.rect, clip_bounds),
            BoundNode::Stack(stack) => {
                for item in &stack.children {
                    self.paint_node(item.node, clip_bounds)?;
                }
                Ok(())
            }
            BoundNode::Row(row) => {
                for item in &row.children {
                    self.paint_node(item.node, clip_bounds)?;
                }
                Ok(())
            }
            BoundNode::Grid(grid) => {
                match &grid.items {
                    ValidatedGridItems::Pinned(items) => {
                        for item in items {
                            self.paint_node(item.node, clip_bounds)?;
                        }
                    }
                    ValidatedGridItems::Auto(items) => {
                        for item in items {
                            self.paint_node(item.node, clip_bounds)?;
                        }
                    }
                }
                Ok(())
            }
            BoundNode::Layer(layer) => {
                for item in &layer.children {
                    self.paint_node(item.node, clip_bounds)?;
                }
                Ok(())
            }
            BoundNode::Diagram(bound_diagram) => match &laid_out_node.kind {
                LaidOutNodeKind::Diagram(laid_out_diagram) => {
                    self.paint_diagram(node_id, bound_diagram, laid_out_diagram, clip_bounds)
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
                | LaidOutNodeKind::Rule => Err(F10Error::PdfEmitFailed {
                    reason: format!("layout kind mismatch for diagram node {node_id}"),
                }),
            },
            BoundNode::Text(bound_text) => match &laid_out_node.kind {
                LaidOutNodeKind::Text(paragraph) => {
                    self.paint_text(bound_text, paragraph, laid_out_node.rect, clip_bounds)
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
                | LaidOutNodeKind::Rule => Err(F10Error::PdfEmitFailed {
                    reason: format!("layout kind mismatch for text node {node_id}"),
                }),
            },
            BoundNode::List(bound_list) => match &laid_out_node.kind {
                LaidOutNodeKind::List(laid_out_list) => self.paint_list(
                    node_id,
                    bound_list,
                    laid_out_list,
                    laid_out_node.rect,
                    clip_bounds,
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
                | LaidOutNodeKind::Rule => Err(F10Error::PdfEmitFailed {
                    reason: format!("layout kind mismatch for list node {node_id}"),
                }),
            },
            BoundNode::Table(bound_table) => match &laid_out_node.kind {
                LaidOutNodeKind::Table(laid_out_table) => self.paint_table(
                    node_id,
                    bound_table,
                    laid_out_table,
                    laid_out_node.rect,
                    clip_bounds,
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
                | LaidOutNodeKind::Rule => Err(F10Error::PdfEmitFailed {
                    reason: format!("layout kind mismatch for table node {node_id}"),
                }),
            },
            BoundNode::Image(bound_image) => match &laid_out_node.kind {
                LaidOutNodeKind::Image { draw_rect } => {
                    self.paint_image(node_id, bound_image, laid_out_node.rect, *draw_rect)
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
                | LaidOutNodeKind::Rule => Err(F10Error::PdfEmitFailed {
                    reason: format!("layout kind mismatch for image node {node_id}"),
                }),
            },
            BoundNode::Chart(_) => match &laid_out_node.kind {
                LaidOutNodeKind::Chart(scene) => {
                    let page_flip = Transform::from_row(1.0, 0.0, 0.0, -1.0, 0.0, self.page_height);
                    let shaper = self.shaper.get_or_init(self.fonts);
                    let mut chart_ctx = ChartDrawContext {
                        surface: self.surface,
                        fonts: self.fonts,
                        shaper,
                        variable_fonts: self.variable_fonts,
                        page_bbox: &mut self.page_bbox,
                        page_flip,
                        offset_x: self.offset_x,
                        offset_y: self.offset_y,
                    };
                    paint_chart_scene(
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
                | LaidOutNodeKind::Rule => Err(F10Error::PdfEmitFailed {
                    reason: format!("layout kind mismatch for chart node {node_id}"),
                }),
            },
            BoundNode::Rule(bound_rule) => paint_rule(self.surface, bound_rule, laid_out_node.rect),
        }
    }

    fn paint_diagram(
        &mut self,
        node_id: NodeId,
        bound_diagram: &BoundDiagram,
        laid_out_diagram: &LaidOutDiagram,
        clip_bounds: ClipBounds,
    ) -> Result<(), F10Error> {
        if bound_diagram.connectors.len() != laid_out_diagram.connectors.len() {
            return Err(F10Error::PdfEmitFailed {
                reason: format!(
                    "diagram connector count mismatch for node {node_id}: bound has {}, layout has {}",
                    bound_diagram.connectors.len(),
                    laid_out_diagram.connectors.len()
                ),
            });
        }

        // Uniform paint z-order: child -> all connector strokes/arrowheads -> all connector labels.
        self.paint_node(bound_diagram.child, clip_bounds)?;

        for (bound_conn, laid_out_conn) in bound_diagram
            .connectors
            .iter()
            .zip(&laid_out_diagram.connectors)
        {
            match (bound_conn, laid_out_conn) {
                (BoundConnector::Edge(edge), LaidOutConnector::Edge { render_points, .. }) => {
                    paint_connector_polyline(
                        self.surface,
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
                            self.surface,
                            (a.x.get(), a.y.get()),
                            (b.x.get(), b.y.get()),
                            bus.stroke,
                            bus.start_arrow,
                            ArrowHead::None,
                        )?;
                    }
                    if let Some((a, b)) = *crossbar {
                        draw_arrowed_segment(
                            self.surface,
                            (a.x.get(), a.y.get()),
                            (b.x.get(), b.y.get()),
                            bus.stroke,
                            ArrowHead::None,
                            ArrowHead::None,
                        )?;
                    }
                    for &(a, b) in drops.iter().flatten() {
                        draw_arrowed_segment(
                            self.surface,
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
                    return Err(F10Error::PdfEmitFailed {
                        reason: format!("diagram connector kind mismatch for node {node_id}"),
                    });
                }
            }
        }

        for laid_out_conn in &laid_out_diagram.connectors {
            match laid_out_conn {
                LaidOutConnector::Edge { label_nodes, .. } => {
                    for &label_node in label_nodes {
                        self.paint_node(label_node, clip_bounds)?;
                    }
                }
                LaidOutConnector::Bus {
                    trunk_label_nodes,
                    branch_label_nodes,
                    ..
                } => {
                    for &label_node in trunk_label_nodes {
                        self.paint_node(label_node, clip_bounds)?;
                    }
                    for branch_labels in branch_label_nodes {
                        for &label_node in branch_labels {
                            self.paint_node(label_node, clip_bounds)?;
                        }
                    }
                }
            }
        }

        Ok(())
    }

    fn paint_box(
        &mut self,
        box_node: &BoundBox,
        rect: Rect,
        clip_bounds: ClipBounds,
    ) -> Result<(), F10Error> {
        let opacity = normalized_f32(box_node.opacity);
        let pushed_opacity = opacity != NormalizedF32::ONE;
        if pushed_opacity {
            self.surface.push_opacity(opacity);
        }

        let result = self.paint_box_contents(box_node, rect, clip_bounds);

        if pushed_opacity {
            self.surface.pop();
        }
        result
    }

    fn paint_box_contents(
        &mut self,
        box_node: &BoundBox,
        rect: Rect,
        clip_bounds: ClipBounds,
    ) -> Result<(), F10Error> {
        let x = rect.x().get();
        let y = rect.y().get();
        let w = rect.width().get();
        let h = rect.height().get();
        let clamped_radius = clamp_radius(box_node.radius.get(), w, h);

        // Paint order: opacity -> fill -> optional rounded clip -> child -> pop clip -> stroke -> pop opacity.
        if let Some(fill) = &box_node.fill {
            paint_rect_fill(self.surface, x, y, w, h, clamped_radius, fill);
        }

        if let Some(child_id) = box_node.child {
            if box_node.clip {
                if w > 0.0
                    && h > 0.0
                    && let Some(clip_path) = rounded_rect_path(x, y, w, h, clamped_radius)
                {
                    let page_flip = Transform::from_row(1.0, 0.0, 0.0, -1.0, 0.0, self.page_height);
                    if offset_krilla_rect(x, y, w, h, self.offset_x, self.offset_y)
                        .and_then(|r| r.transform(page_flip))
                        .is_none()
                    {
                        return Err(F10Error::PdfEmitFailed {
                            reason: format!(
                                "clip rect ({x}, {y}, {w} x {h}) overflows PDF coordinate space"
                            ),
                        });
                    }
                    self.surface.push_clip_path(&clip_path, &FillRule::NonZero);
                    let child_clip = clip_bounds.intersect_rect(x, y, w, h);
                    let child_result = self.paint_node(child_id, child_clip);
                    self.surface.pop();
                    child_result?;
                }
            } else {
                self.paint_node(child_id, clip_bounds)?;
            }
        }

        if let Some(stroke) = &box_node.stroke {
            paint_box_stroke(self.surface, x, y, w, h, clamped_radius, stroke)?;
        }

        Ok(())
    }

    fn paint_text(
        &mut self,
        text_node: &BoundText,
        paragraph: &ShapedParagraph,
        rect: Rect,
        clip_bounds: ClipBounds,
    ) -> Result<(), F10Error> {
        self.paint_paragraph(
            paragraph,
            rect.x().get(),
            rect.y().get(),
            &text_node.links,
            clip_bounds,
            |run_idx| {
                text_node
                    .runs
                    .get(run_idx)
                    .map(|run| (run.style, run.link_index))
                    .ok_or_else(|| F10Error::PdfEmitFailed {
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
        node_id: NodeId,
        bound_list: &BoundList,
        laid_out_list: &LaidOutList,
        rect: Rect,
        clip_bounds: ClipBounds,
    ) -> Result<(), F10Error> {
        let mut bound_items = Vec::new();
        collect_bound_list_items(&bound_list.items, &mut bound_items);
        if bound_items.len() != laid_out_list.items.len() {
            return Err(F10Error::PdfEmitFailed {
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
                    paint_disc_marker(
                        self.surface,
                        self.page_height,
                        (self.offset_x, self.offset_y),
                        node_x + center.x.get(),
                        node_y + center.y.get(),
                        diameter.get(),
                        *color,
                    )?;
                }
                (
                    BoundListMarker::Square { color, .. },
                    LaidOutListMarker::Square { rect: marker_rect },
                ) => {
                    paint_rect_marker(
                        self.surface,
                        self.page_height,
                        (self.offset_x, self.offset_y),
                        [
                            node_x + marker_rect.x().get(),
                            node_y + marker_rect.y().get(),
                            marker_rect.width().get(),
                            marker_rect.height().get(),
                        ],
                        *color,
                    )?;
                }
                (
                    BoundListMarker::Dash { color, .. },
                    LaidOutListMarker::Dash { rect: marker_rect },
                ) => {
                    paint_rect_marker(
                        self.surface,
                        self.page_height,
                        (self.offset_x, self.offset_y),
                        [
                            node_x + marker_rect.x().get(),
                            node_y + marker_rect.y().get(),
                            marker_rect.width().get(),
                            marker_rect.height().get(),
                        ],
                        *color,
                    )?;
                }
                (
                    BoundListMarker::Number { style, .. },
                    LaidOutListMarker::Number { origin, paragraph },
                ) => {
                    self.paint_paragraph(
                        paragraph,
                        node_x + origin.x.get(),
                        node_y + origin.y.get(),
                        &[],
                        clip_bounds,
                        |run_idx| {
                            if run_idx == 0 {
                                Ok((*style, None))
                            } else {
                                Err(F10Error::PdfEmitFailed {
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
                    return Err(F10Error::PdfEmitFailed {
                        reason: format!("list marker kind mismatch for node {node_id}"),
                    });
                }
            }

            self.paint_paragraph(
                &laid_out_item.paragraph,
                node_x + laid_out_item.text_origin.x.get(),
                node_y + laid_out_item.text_origin.y.get(),
                &bound_item.links,
                clip_bounds,
                |run_idx| {
                    bound_item
                        .runs
                        .get(run_idx)
                        .map(|run| (run.style, run.link_index))
                        .ok_or_else(|| F10Error::PdfEmitFailed {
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
        node_id: NodeId,
        bound_table: &BoundTable,
        laid_out_table: &LaidOutTable,
        rect: Rect,
        clip_bounds: ClipBounds,
    ) -> Result<(), F10Error> {
        validate_table_shape(node_id, bound_table, laid_out_table, EmitTarget::Pdf)?;

        let table_x = rect.x().get();
        let table_y = rect.y().get();
        if !table_x.is_finite() || !table_y.is_finite() {
            return Err(F10Error::PdfEmitFailed {
                reason: format!(
                    "non-finite table origin ({table_x}, {table_y}) for node {node_id}"
                ),
            });
        }
        let table_x_f64 = f64::from(table_x);
        let table_y_f64 = f64::from(table_y);
        let page_flip = Transform::from_row(1.0, 0.0, 0.0, -1.0, 0.0, self.page_height);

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
                    return Err(F10Error::PdfEmitFailed {
                        reason: format!(
                            "table cell fill rect ({cx}, {cy}, {cw} x {ch}) for node {node_id} overflows PDF coordinate space"
                        ),
                    });
                }
                if cw <= 0.0 || ch <= 0.0 {
                    continue;
                }
                let Some(krilla_rect) = KrillaRect::from_xywh(cx, cy, cw, ch) else {
                    return Err(F10Error::PdfEmitFailed {
                        reason: format!(
                            "table cell fill rect ({cx}, {cy}, {cw} x {ch}) for node {node_id} overflows PDF coordinate space"
                        ),
                    });
                };
                let Some(bbox_rect) =
                    offset_krilla_rect(cx, cy, cw, ch, self.offset_x, self.offset_y)
                        .filter(|r| r.transform(page_flip).is_some())
                else {
                    return Err(F10Error::PdfEmitFailed {
                        reason: format!(
                            "table cell fill rect ({cx}, {cy}, {cw} x {ch}) for node {node_id} overflows PDF coordinate space"
                        ),
                    });
                };
                self.page_bbox = union_page_bbox(
                    self.page_bbox,
                    bbox_rect,
                    page_flip,
                    &format!("table cell fill (node {node_id})"),
                )?;
                let mut pb = PathBuilder::new();
                pb.push_rect(krilla_rect);
                let Some(path) = pb.finish() else {
                    return Err(F10Error::PdfEmitFailed {
                        reason: format!(
                            "failed to build table cell fill path ({cx}, {cy}, {cw} x {ch}) for node {node_id}"
                        ),
                    });
                };
                let Some(krilla_fill) = make_fill(fill, cx, cy, cw, ch) else {
                    return Err(F10Error::PdfEmitFailed {
                        reason: format!(
                            "failed to build table cell fill paint ({cx}, {cy}, {cw} x {ch}) for node {node_id}"
                        ),
                    });
                };
                self.surface.set_stroke(None);
                self.surface.set_fill(Some(krilla_fill));
                self.surface.draw_path(&path);
            }
        }

        // Layer 2: segmented interior vertical `colRule`s (painted beneath horizontal rules).
        for vrule in &laid_out_table.vertical_rules {
            let y1_f64 = table_y_f64 + f64::from(vrule.y_start.get());
            let y2_f64 = table_y_f64 + f64::from(vrule.y_end.get());
            self.paint_checked_table_border_band(
                node_id,
                TableBorderBand {
                    direction: Direction::Vertical,
                    origin_f64: table_x_f64 + f64::from(vrule.x.get()),
                    span_start_f64: y1_f64,
                    span_end_f64: y2_f64,
                    span_len_f64: y2_f64 - y1_f64,
                    border: vrule.border,
                },
                page_flip,
            )?;
        }

        // Layer 3: collapsed horizontal rules (painted over vertical `colRule`s).
        for hrule in &laid_out_table.horizontal_rules {
            let seg_w_f64 = f64::from(hrule.width.get());
            self.paint_checked_table_border_band(
                node_id,
                TableBorderBand {
                    direction: Direction::Horizontal,
                    origin_f64: table_y_f64 + f64::from(hrule.y.get()),
                    span_start_f64: table_x_f64,
                    span_end_f64: table_x_f64 + seg_w_f64,
                    span_len_f64: seg_w_f64,
                    border: hrule.border,
                },
                page_flip,
            )?;
        }

        // Layer 4: cell text & links (propagating `clip_bounds`).
        for (bound_row, laid_out_row) in bound_table.rows.iter().zip(&laid_out_table.rows) {
            for (bound_cell, laid_out_cell) in bound_row.cells.iter().zip(&laid_out_row.cells) {
                let text_x = (table_x_f64 + f64::from(laid_out_cell.text_origin.x.get())) as f32;
                let text_y = (table_y_f64 + f64::from(laid_out_cell.text_origin.y.get())) as f32;
                if !text_x.is_finite() || !text_y.is_finite() {
                    return Err(F10Error::PdfEmitFailed {
                        reason: format!(
                            "table cell text origin ({text_x}, {text_y}) for node {node_id} overflows PDF coordinate space"
                        ),
                    });
                }
                self.paint_paragraph(
                    &laid_out_cell.paragraph,
                    text_x,
                    text_y,
                    &bound_cell.links,
                    clip_bounds,
                    |run_idx| {
                        bound_cell
                            .runs
                            .get(run_idx)
                            .map(|run| (run.style, run.link_index))
                            .ok_or_else(|| F10Error::PdfEmitFailed {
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

    fn paint_checked_table_border_band(
        &mut self,
        node_id: NodeId,
        band: TableBorderBand,
        page_flip: Transform,
    ) -> Result<(), F10Error> {
        let axis_name = match band.direction {
            Direction::Horizontal => "horizontal",
            Direction::Vertical => "vertical",
        };
        let thickness_f64 = band.border.thickness_f64();
        if !band.origin_f64.is_finite()
            || !band.span_start_f64.is_finite()
            || !band.span_end_f64.is_finite()
            || !band.span_len_f64.is_finite()
            || !thickness_f64.is_finite()
        {
            return Err(F10Error::PdfEmitFailed {
                reason: format!(
                    "table {axis_name} border for node {node_id} overflows PDF coordinate space"
                ),
            });
        }
        if band.span_len_f64 <= 0.0 || thickness_f64 <= 0.0 {
            return Ok(());
        }
        let (band_x, band_y, band_w, band_h) = match band.direction {
            Direction::Horizontal => (
                band.span_start_f64 as f32,
                band.origin_f64 as f32,
                band.span_len_f64 as f32,
                thickness_f64 as f32,
            ),
            Direction::Vertical => (
                band.origin_f64 as f32,
                band.span_start_f64 as f32,
                thickness_f64 as f32,
                band.span_len_f64 as f32,
            ),
        };
        let Some(band_rect) =
            offset_krilla_rect(band_x, band_y, band_w, band_h, self.offset_x, self.offset_y)
                .filter(|r| r.transform(page_flip).is_some())
        else {
            return Err(F10Error::PdfEmitFailed {
                reason: format!(
                    "table {axis_name} border band ({band_x}, {band_y}, {band_w} x {band_h}) for node {node_id} overflows PDF coordinate space"
                ),
            });
        };
        self.page_bbox = union_page_bbox(
            self.page_bbox,
            band_rect,
            page_flip,
            &format!("table {axis_name} border (node {node_id})"),
        )?;
        paint_table_border_band(
            self.surface,
            band.direction,
            band.origin_f64,
            band.span_start_f64 as f32,
            band.span_end_f64 as f32,
            band.border,
        )
    }

    fn paint_paragraph<F>(
        &mut self,
        paragraph: &ShapedParagraph,
        node_x: f32,
        node_y: f32,
        links: &[ValidatedLinkTarget],
        clip_bounds: ClipBounds,
        resolve_run: F,
    ) -> Result<(), F10Error>
    where
        F: Fn(usize) -> Result<(BoundRunStyle, Option<usize>), F10Error>,
    {
        let mut glyph_buf = Vec::new();

        for line in &paragraph.lines {
            for glyph_run in &line.glyph_runs {
                if glyph_run.glyphs.is_empty() || !glyph_run.font_size.is_positive() {
                    continue;
                }

                let run_idx =
                    usize::try_from(glyph_run.run_index).map_err(|_| F10Error::PdfEmitFailed {
                        reason: format!("glyph run index {} exceeds usize", glyph_run.run_index),
                    })?;
                let (run_style, run_link_index) = resolve_run(run_idx)?;

                let origin_x = node_x + glyph_run.x.get();
                let origin_y = node_y + glyph_run.baseline_y.get();
                draw_shaped_glyph_run(
                    self.surface,
                    GlyphRunDrawArgs {
                        fonts: self.fonts,
                        paragraph_text: &paragraph.text,
                        glyph_run,
                        origin_x,
                        origin_y,
                        offset_x: self.offset_x,
                        offset_y: self.offset_y,
                        color: run_style.color,
                    },
                    self.variable_fonts,
                    &mut glyph_buf,
                )?;

                if run_style.underline && glyph_run.underline_thickness.is_positive() {
                    let underline_y = origin_y + glyph_run.underline_offset.get();
                    let underline_stroke = BoundStrokeSide {
                        weight: glyph_run.underline_thickness,
                        color: run_style.color,
                        style: StrokeStyle::Solid,
                    };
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
                                draw_line_segment(
                                    self.surface,
                                    (node_x + seg_start, underline_y),
                                    (node_x + seg_end, underline_y),
                                    underline_stroke,
                                )?;
                            }
                        }
                    } else if run_end > run_start {
                        draw_line_segment(
                            self.surface,
                            (node_x + run_start, underline_y),
                            (node_x + run_end, underline_y),
                            underline_stroke,
                        )?;
                    }
                }
            }

            for span in &line.link_spans {
                let link_idx =
                    usize::try_from(span.link_index).map_err(|_| F10Error::PdfEmitFailed {
                        reason: format!("link index {} exceeds usize", span.link_index),
                    })?;
                let Some(target) = links.get(link_idx) else {
                    return Err(F10Error::PdfEmitFailed {
                        reason: format!(
                            "link index {link_idx} out of bounds for {} bound links",
                            links.len()
                        ),
                    });
                };

                let Some(krilla_target) =
                    resolve_link_target(self.doc, target, self.page_index_map)?
                else {
                    continue;
                };

                let Some(clipped_rect) = clip_bounds.clip_rect(
                    node_x + span.rect.x().get(),
                    node_y + span.rect.y().get(),
                    span.rect.width().get(),
                    span.rect.height().get(),
                ) else {
                    continue;
                };

                let Some(emitted_rect) = offset_ltrb_rect(
                    clipped_rect.left(),
                    clipped_rect.top(),
                    clipped_rect.right(),
                    clipped_rect.bottom(),
                    self.offset_x,
                    self.offset_y,
                ) else {
                    return Err(F10Error::PdfEmitFailed {
                        reason: "translated link annotation rect overflows PDF coordinate space"
                            .to_owned(),
                    });
                };

                self.links
                    .push(LinkAnnotation::new(emitted_rect, krilla_target));
            }
        }

        Ok(())
    }

    fn paint_image(
        &mut self,
        node_id: NodeId,
        bound_image: &BoundImage,
        rect: Rect,
        draw_rect: Rect,
    ) -> Result<(), F10Error> {
        let Some(asset) = self.doc.image(bound_image.asset_id) else {
            return Err(F10Error::PdfEmitFailed {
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
            return Err(F10Error::PdfEmitFailed {
                reason: format!("non-finite image geometry for node {node_id}"),
            });
        }

        if rw <= 0.0 || rh <= 0.0 || dw <= 0.0 || dh <= 0.0 {
            return Ok(());
        }

        let page_flip = Transform::from_row(1.0, 0.0, 0.0, -1.0, 0.0, self.page_height);
        let asset_label = format!("image `{}` ({:?})", asset.key, asset.format);
        if offset_krilla_rect(rx, ry, rw, rh, self.offset_x, self.offset_y)
            .and_then(|r| r.transform(page_flip))
            .is_none()
        {
            return Err(F10Error::PdfEmitFailed {
                reason: format!(
                    "{asset_label} slot rect ({rx}, {ry}, {rw} x {rh}) overflows PDF coordinate space"
                ),
            });
        }
        let Some(draw_krilla_rect) =
            offset_krilla_rect(dx, dy, dw, dh, self.offset_x, self.offset_y)
                .filter(|r| r.transform(page_flip).is_some())
        else {
            return Err(F10Error::PdfEmitFailed {
                reason: format!(
                    "{asset_label} draw rect ({dx}, {dy}, {dw} x {dh}) overflows PDF coordinate space"
                ),
            });
        };

        match &asset.payload {
            DecodedImagePayload::Raster { image, orientation } => {
                let (raw_w, raw_h, transform) = exif_image_transform(*orientation, dx, dy, dw, dh);
                if !transform.tx().is_finite() || !transform.ty().is_finite() {
                    return Err(F10Error::PdfEmitFailed {
                        reason: format!(
                            "{asset_label} transform ({dx}, {dy}, {dw} x {dh}) overflows PDF coordinate space"
                        ),
                    });
                }
                let Some(draw_size) = KrillaSize::from_wh(raw_w, raw_h) else {
                    return Err(F10Error::PdfEmitFailed {
                        reason: format!(
                            "{asset_label} invalid raster draw size ({raw_w} x {raw_h})"
                        ),
                    });
                };
                let next_page_bbox =
                    union_page_bbox(self.page_bbox, draw_krilla_rect, page_flip, &asset_label)?;

                let pushed_clip = push_cover_clip(self.surface, bound_image.fit, rx, ry, rw, rh)?;
                self.surface.push_transform(&transform);
                self.surface.draw_image(image.clone(), draw_size);
                self.surface.pop();
                if pushed_clip {
                    self.surface.pop();
                }
                self.page_bbox = next_page_bbox;
                Ok(())
            }
            #[cfg(feature = "svg")]
            DecodedImagePayload::Svg {
                tree,
                has_visible_content,
                content_bbox,
                ..
            } => {
                self.page_bbox = paint_svg_image(
                    self.surface,
                    self.svg_graphics,
                    SvgDrawRequest {
                        asset_id: bound_image.asset_id,
                        asset_label: &asset_label,
                        tree,
                        has_visible_content: *has_visible_content,
                        content_bbox: *content_bbox,
                        fit: bound_image.fit,
                        slot_rect: [rx, ry, rw, rh],
                        draw_rect: [dx, dy, dw, dh],
                        offset: (self.offset_x, self.offset_y),
                        page_flip,
                        page_bbox: self.page_bbox,
                    },
                )?;
                Ok(())
            }
        }
    }
}

struct GlyphRunDrawArgs<'a> {
    pub fonts: &'a FontSet,
    pub paragraph_text: &'a str,
    pub glyph_run: &'a ShapedGlyphRun,
    pub origin_x: f32,
    pub origin_y: f32,
    pub offset_x: f32,
    pub offset_y: f32,
    pub color: Rgba,
}

fn draw_shaped_glyph_run(
    surface: &mut Surface<'_>,
    args: GlyphRunDrawArgs<'_>,
    variable_fonts: &mut VariableFontCache,
    glyph_buf: &mut Vec<KrillaGlyph>,
) -> Result<(), F10Error> {
    let GlyphRunDrawArgs {
        fonts,
        paragraph_text,
        glyph_run,
        origin_x,
        origin_y,
        offset_x,
        offset_y,
        color,
    } = args;

    if glyph_run.glyphs.is_empty() || !glyph_run.font_size.is_positive() {
        return Ok(());
    }

    let font = resolve_krilla_font(
        fonts,
        variable_fonts,
        glyph_run.blob_id,
        glyph_run.face_index,
        &glyph_run.variations,
    )?;

    if !origin_x.is_finite()
        || !origin_y.is_finite()
        || offset_krilla_rect(origin_x, origin_y, 1.0, 1.0, offset_x, offset_y).is_none()
    {
        return Err(F10Error::PdfEmitFailed {
            reason: format!("text origin ({origin_x}, {origin_y}) overflows PDF coordinate space"),
        });
    }

    let font_size = glyph_run.font_size.get();
    let em_scale = font.units_per_em().max(1000.0);
    let mut cur_x = origin_x;
    let (mut bl, mut bt, mut br, mut bb) = (origin_x, origin_y, origin_x + 1.0, origin_y + 1.0);
    glyph_buf.clear();
    glyph_buf.reserve(glyph_run.glyphs.len());
    for g in &glyph_run.glyphs {
        if paragraph_text.get(g.text_range.clone()).is_none() {
            return Err(F10Error::PdfEmitFailed {
                reason: format!(
                    "invalid glyph cluster range {:?} for paragraph byte length {}",
                    g.text_range,
                    paragraph_text.len()
                ),
            });
        }
        let x_advance_norm = g.x_advance.get() / font_size;
        let x_offset_norm = g.x_offset.get() / font_size;
        let y_offset_norm = if g.y_offset.get() == 0.0 {
            0.0
        } else {
            -g.y_offset.get() / font_size
        };
        if !x_advance_norm.is_finite()
            || !x_offset_norm.is_finite()
            || !y_offset_norm.is_finite()
            || !((x_advance_norm.abs() + x_offset_norm.abs()) * em_scale * 2.0).is_finite()
        {
            return Err(F10Error::PdfEmitFailed {
                reason: format!("normalized glyph metrics overflow f32 at font size {font_size}pt"),
            });
        }
        let xa = x_advance_norm * font_size;
        let xo = x_offset_norm * font_size;
        let yo = y_offset_norm * font_size;
        cur_x += xa;
        let gx = cur_x + xo;
        let gy = origin_y - yo;
        if !cur_x.is_finite() || !gx.is_finite() || !gy.is_finite() {
            return Err(F10Error::PdfEmitFailed {
                reason: format!("glyph position overflows f32 at font size {font_size}pt"),
            });
        }
        bl = bl.min(gx);
        br = br.max(gx);
        bt = bt.min(gy);
        bb = bb.max(gy);
        glyph_buf.push(KrillaGlyph::new(
            GlyphId::new(g.id),
            x_advance_norm,
            x_offset_norm,
            y_offset_norm,
            0.0,
            g.text_range.clone(),
            None,
        ));
    }
    if offset_ltrb_rect(bl, bt, br, bb, offset_x, offset_y).is_none() {
        return Err(F10Error::PdfEmitFailed {
            reason: format!("glyph run bounds overflow f32 at font size {font_size}pt"),
        });
    }

    surface.set_stroke(None);
    surface.set_fill(Some(solid_fill(color)));
    surface.draw_glyphs(
        Point::from_xy(origin_x, origin_y),
        glyph_buf,
        font,
        paragraph_text,
        font_size,
        false,
    );
    Ok(())
}

fn resolve_krilla_font(
    fonts: &FontSet,
    variable_fonts: &mut VariableFontCache,
    blob_id: FontBlobId,
    face_index: u32,
    variations: &[FontVariationCoord],
) -> Result<KrillaFont, F10Error> {
    if variations.is_empty() {
        return fonts
            .krilla_font(blob_id, face_index)
            .cloned()
            .ok_or_else(|| F10Error::PdfEmitFailed {
                reason: format!("missing cached PDF font for blob {blob_id} face {face_index}"),
            });
    }

    let lookup = VariableFontLookupKey(blob_id, face_index, variations);
    if let Some(cached) = variable_fonts.get(&lookup) {
        return Ok(cached.clone());
    }

    let Some(shared) = fonts.shared_blob(blob_id) else {
        return Err(F10Error::PdfEmitFailed {
            reason: format!(
                "missing font blob {blob_id} while instancing variable face {face_index}"
            ),
        });
    };
    let krilla_coords: Vec<(KrillaTag, f32)> = variations
        .iter()
        .map(|coord| (KrillaTag::new(&coord.tag), coord.value()))
        .collect();
    let krilla_data = krilla::Data::from(shared);
    let Some(instanced) = KrillaFont::new_variable(krilla_data, face_index, &krilla_coords) else {
        return Err(F10Error::PdfEmitFailed {
            reason: format!(
                "failed to instantiate variable PDF font for blob {blob_id} face {face_index}"
            ),
        });
    };
    variable_fonts.insert(
        (blob_id, face_index, variations.to_vec()),
        instanced.clone(),
    );
    Ok(instanced)
}

fn offset_krilla_rect(x: f32, y: f32, w: f32, h: f32, ox: f32, oy: f32) -> Option<KrillaRect> {
    if ox == 0.0 && oy == 0.0 {
        KrillaRect::from_xywh(x, y, w, h)
    } else {
        KrillaRect::from_xywh(x + ox, y + oy, w, h)
    }
}

fn offset_ltrb_rect(l: f32, t: f32, r: f32, b: f32, ox: f32, oy: f32) -> Option<KrillaRect> {
    if ox == 0.0 && oy == 0.0 {
        KrillaRect::from_ltrb(l, t, r, b)
    } else {
        KrillaRect::from_ltrb(l + ox, t + oy, r + ox, b + oy)
    }
}

fn push_cover_clip(
    surface: &mut Surface<'_>,
    fit: ImageFit,
    rx: f32,
    ry: f32,
    rw: f32,
    rh: f32,
) -> Result<bool, F10Error> {
    match fit {
        ImageFit::Cover => {
            let Some(clip_path) = rounded_rect_path(rx, ry, rw, rh, 0.0) else {
                return Err(F10Error::PdfEmitFailed {
                    reason: format!("failed to build cover clip path ({rx}, {ry}, {rw} x {rh})"),
                });
            };
            surface.push_clip_path(&clip_path, &FillRule::NonZero);
            Ok(true)
        }
        ImageFit::Contain | ImageFit::Fill => Ok(false),
    }
}

fn exif_image_transform(
    orientation: ExifOrientation,
    dx: f32,
    dy: f32,
    dw: f32,
    dh: f32,
) -> (f32, f32, Transform) {
    match orientation {
        ExifOrientation::Normal => (dw, dh, Transform::from_row(1.0, 0.0, 0.0, 1.0, dx, dy)),
        ExifOrientation::FlipH => (
            dw,
            dh,
            Transform::from_row(-1.0, 0.0, 0.0, 1.0, dx + dw, dy),
        ),
        ExifOrientation::Rotate180 => (
            dw,
            dh,
            Transform::from_row(-1.0, 0.0, 0.0, -1.0, dx + dw, dy + dh),
        ),
        ExifOrientation::FlipV => (
            dw,
            dh,
            Transform::from_row(1.0, 0.0, 0.0, -1.0, dx, dy + dh),
        ),
        ExifOrientation::Transpose => (dh, dw, Transform::from_row(0.0, 1.0, 1.0, 0.0, dx, dy)),
        ExifOrientation::Rotate90Cw => (
            dh,
            dw,
            Transform::from_row(0.0, 1.0, -1.0, 0.0, dx + dw, dy),
        ),
        ExifOrientation::Transverse => (
            dh,
            dw,
            Transform::from_row(0.0, -1.0, -1.0, 0.0, dx + dw, dy + dh),
        ),
        ExifOrientation::Rotate270Cw => (
            dh,
            dw,
            Transform::from_row(0.0, -1.0, 1.0, 0.0, dx, dy + dh),
        ),
    }
}

fn union_page_bbox(
    current: KrillaRect,
    added: KrillaRect,
    page_flip: Transform,
    label: &str,
) -> Result<KrillaRect, F10Error> {
    let Some(merged) = KrillaRect::from_ltrb(
        current.left().min(added.left()),
        current.top().min(added.top()),
        current.right().max(added.right()),
        current.bottom().max(added.bottom()),
    ) else {
        return Err(F10Error::PdfEmitFailed {
            reason: format!("{label} overflows page bounding box"),
        });
    };
    let Some(flipped) = merged.transform(page_flip) else {
        return Err(F10Error::PdfEmitFailed {
            reason: format!("{label} overflows PDF page coordinate flip"),
        });
    };
    if !(flipped.left() + flipped.width()).is_finite()
        || !(flipped.top() + flipped.height()).is_finite()
    {
        return Err(F10Error::PdfEmitFailed {
            reason: format!("{label} overflows PDF rect serialization"),
        });
    }
    Ok(merged)
}

fn paint_disc_marker(
    surface: &mut Surface<'_>,
    page_height: f32,
    offset: (f32, f32),
    cx: f32,
    cy: f32,
    diameter: f32,
    color: Rgba,
) -> Result<(), F10Error> {
    if !cx.is_finite() || !cy.is_finite() || !diameter.is_finite() {
        return Err(F10Error::PdfEmitFailed {
            reason: format!("non-finite disc marker geometry ({cx}, {cy}, d={diameter})"),
        });
    }
    if diameter <= 0.0 {
        return Ok(());
    }
    let radius = diameter * 0.5;
    let page_flip = Transform::from_row(1.0, 0.0, 0.0, -1.0, 0.0, page_height);
    if offset_krilla_rect(
        cx - radius,
        cy - radius,
        diameter,
        diameter,
        offset.0,
        offset.1,
    )
    .and_then(|r| r.transform(page_flip))
    .is_none()
    {
        return Err(F10Error::PdfEmitFailed {
            reason: format!(
                "disc marker ({cx}, {cy}, d={diameter}) overflows PDF coordinate space"
            ),
        });
    }
    let Some(path) = circle_path(cx, cy, radius) else {
        return Err(F10Error::PdfEmitFailed {
            reason: format!("failed to build disc marker path ({cx}, {cy}, d={diameter})"),
        });
    };
    surface.set_stroke(None);
    surface.set_fill(Some(solid_fill(color)));
    surface.draw_path(&path);
    Ok(())
}

fn paint_rect_marker(
    surface: &mut Surface<'_>,
    page_height: f32,
    offset: (f32, f32),
    rect: [f32; 4],
    color: Rgba,
) -> Result<(), F10Error> {
    let [x, y, w, h] = rect;
    if !x.is_finite() || !y.is_finite() || !w.is_finite() || !h.is_finite() {
        return Err(F10Error::PdfEmitFailed {
            reason: format!("non-finite rect marker geometry ({x}, {y}, {w} x {h})"),
        });
    }
    if w <= 0.0 || h <= 0.0 {
        return Ok(());
    }
    let page_flip = Transform::from_row(1.0, 0.0, 0.0, -1.0, 0.0, page_height);
    let Some(krilla_rect) = KrillaRect::from_xywh(x, y, w, h) else {
        return Err(F10Error::PdfEmitFailed {
            reason: format!("rect marker ({x}, {y}, {w} x {h}) overflows PDF coordinate space"),
        });
    };
    if offset_krilla_rect(x, y, w, h, offset.0, offset.1)
        .and_then(|r| r.transform(page_flip))
        .is_none()
    {
        return Err(F10Error::PdfEmitFailed {
            reason: format!("rect marker ({x}, {y}, {w} x {h}) overflows PDF coordinate space"),
        });
    }
    let mut pb = PathBuilder::new();
    pb.push_rect(krilla_rect);
    let Some(path) = pb.finish() else {
        return Err(F10Error::PdfEmitFailed {
            reason: format!("failed to build rect marker path ({x}, {y}, {w} x {h})"),
        });
    };
    surface.set_stroke(None);
    surface.set_fill(Some(solid_fill(color)));
    surface.draw_path(&path);
    Ok(())
}

fn circle_path(cx: f32, cy: f32, radius: f32) -> Option<Path> {
    if !cx.is_finite() || !cy.is_finite() || !radius.is_finite() || radius <= 0.0 {
        return None;
    }
    let left = cx - radius;
    let right = cx + radius;
    let top = cy - radius;
    let bottom = cy + radius;
    let k = radius * KAPPA;
    if !left.is_finite()
        || !right.is_finite()
        || !top.is_finite()
        || !bottom.is_finite()
        || !k.is_finite()
        || !(cx + k).is_finite()
        || !(cx - k).is_finite()
        || !(cy + k).is_finite()
        || !(cy - k).is_finite()
    {
        return None;
    }
    let mut pb = PathBuilder::new();
    pb.move_to(cx, top);
    pb.cubic_to(cx + k, top, right, cy - k, right, cy);
    pb.cubic_to(right, cy + k, cx + k, bottom, cx, bottom);
    pb.cubic_to(cx - k, bottom, left, cy + k, left, cy);
    pb.cubic_to(left, cy - k, cx - k, top, cx, top);
    pb.close();
    pb.finish()
}

fn resolve_link_target(
    doc: &BoundDocument,
    target: &ValidatedLinkTarget,
    page_index_map: Option<&IndexMap<usize, usize>>,
) -> Result<Option<Target>, F10Error> {
    match target {
        ValidatedLinkTarget::External(href) => {
            Ok(Some(Target::Action(LinkAction::new(href.clone()).into())))
        }
        ValidatedLinkTarget::InternalPage {
            target_id,
            target_page_index,
        } => {
            validate_internal_link_target(doc, target_id, *target_page_index, EmitTarget::Pdf)?;
            let emitted_page_index = match page_index_map {
                Some(map) => match map.get(target_page_index) {
                    Some(&mapped) => mapped,
                    None => return Ok(None),
                },
                None => *target_page_index,
            };
            Ok(Some(Target::Destination(
                NamedDestination::new(
                    target_id.as_str().to_owned(),
                    XyzDestination::new(emitted_page_index, Point::from_xy(0.0, 0.0)),
                )
                .into(),
            )))
        }
    }
}

fn paint_table_border_band(
    surface: &mut Surface<'_>,
    direction: Direction,
    band_origin_f64: f64,
    span_start: f32,
    span_end: f32,
    border: BoundTableBorder,
) -> Result<(), F10Error> {
    let mut draw_at = |center_f64: f64, side: BoundStrokeSide| -> Result<(), F10Error> {
        let center = center_f64 as f32;
        if !center.is_finite() {
            return Err(F10Error::PdfEmitFailed {
                reason: format!("table border center coordinate ({center_f64}) overflows f32"),
            });
        }
        let (start, end) = match direction {
            Direction::Horizontal => ((span_start, center), (span_end, center)),
            Direction::Vertical => ((center, span_start), (center, span_end)),
        };
        draw_line_segment(surface, start, end, side)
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

fn paint_rule(surface: &mut Surface<'_>, rule: &BoundRule, rect: Rect) -> Result<(), F10Error> {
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
                    surface,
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
                    surface,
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

fn paint_rect_fill(
    surface: &mut Surface<'_>,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    clamped_radius: f32,
    fill: &BoundFill,
) {
    if w <= 0.0 || h <= 0.0 {
        return;
    }
    let Some(path) = rounded_rect_path(x, y, w, h, clamped_radius) else {
        return;
    };
    let Some(krilla_fill) = make_fill(fill, x, y, w, h) else {
        return;
    };
    surface.set_stroke(None);
    surface.set_fill(Some(krilla_fill));
    surface.draw_path(&path);
}

fn paint_box_stroke(
    surface: &mut Surface<'_>,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    clamped_radius: f32,
    stroke: &BoundBoxStroke,
) -> Result<(), F10Error> {
    match stroke {
        BoundBoxStroke::Uniform(side) => {
            let weight = side.weight.get();
            if !weight.is_finite() || weight <= 0.0 || w <= 0.0 || h <= 0.0 {
                return Ok(());
            }
            if is_degenerate_uniform_stroke(weight, w, h) {
                if let Some(outer_path) = rounded_rect_path(x, y, w, h, clamped_radius) {
                    surface.set_stroke(None);
                    surface.set_fill(Some(solid_fill(side.color)));
                    surface.draw_path(&outer_path);
                }
                return Ok(());
            }
            let half = weight * 0.5;
            let iw = w - weight;
            let ih = h - weight;
            let inner_radius = (clamped_radius - half).max(0.0);
            if let Some(inner_path) = rounded_rect_path(x + half, y + half, iw, ih, inner_radius) {
                let krilla_stroke = make_stroke(*side)?;
                surface.set_fill(None);
                surface.set_stroke(Some(krilla_stroke));
                surface.draw_path(&inner_path);
            }
            Ok(())
        }
        BoundBoxStroke::PerSide(sides) => {
            if let Some(top) = sides.top
                && w > 0.0
                && top.weight.is_positive()
            {
                let y_line = y + top.weight.get() * 0.5;
                draw_line_segment(surface, (x, y_line), (x + w, y_line), top)?;
            }
            if let Some(right) = sides.right
                && h > 0.0
                && right.weight.is_positive()
            {
                let x_line = x + w - right.weight.get() * 0.5;
                draw_line_segment(surface, (x_line, y), (x_line, y + h), right)?;
            }
            if let Some(bottom) = sides.bottom
                && w > 0.0
                && bottom.weight.is_positive()
            {
                let y_line = y + h - bottom.weight.get() * 0.5;
                draw_line_segment(surface, (x, y_line), (x + w, y_line), bottom)?;
            }
            if let Some(left) = sides.left
                && h > 0.0
                && left.weight.is_positive()
            {
                let x_line = x + left.weight.get() * 0.5;
                draw_line_segment(surface, (x_line, y), (x_line, y + h), left)?;
            }
            Ok(())
        }
    }
}

fn draw_line_segment(
    surface: &mut Surface<'_>,
    start: (f32, f32),
    end: (f32, f32),
    side: BoundStrokeSide,
) -> Result<(), F10Error> {
    let (x1, y1) = start;
    let (x2, y2) = end;
    if !side.weight.is_positive()
        || !x1.is_finite()
        || !y1.is_finite()
        || !x2.is_finite()
        || !y2.is_finite()
    {
        return Ok(());
    }
    if x1 == x2 && y1 == y2 {
        return Ok(());
    }
    let krilla_stroke = make_stroke(side)?;
    let mut pb = PathBuilder::new();
    pb.move_to(x1, y1);
    pb.line_to(x2, y2);
    let Some(path) = pb.finish() else {
        return Ok(());
    };
    surface.set_fill(None);
    surface.set_stroke(Some(krilla_stroke));
    surface.draw_path(&path);
    Ok(())
}

fn draw_arrowed_segment(
    surface: &mut Surface<'_>,
    start: (f32, f32),
    end: (f32, f32),
    side: BoundStrokeSide,
    start_arrow: ArrowHead,
    end_arrow: ArrowHead,
) -> Result<(), F10Error> {
    if start_arrow.is_none() && end_arrow.is_none() {
        return draw_line_segment(surface, start, end, side);
    }

    let (x1, y1) = start;
    let (x2, y2) = end;
    if !side.weight.is_positive() {
        return Ok(());
    }
    if !x1.is_finite() || !y1.is_finite() || !x2.is_finite() || !y2.is_finite() {
        return Err(F10Error::PdfEmitFailed {
            reason: format!("non-finite arrowed segment endpoints ({x1}, {y1}) -> ({x2}, {y2})"),
        });
    }

    let x1_f64 = f64::from(x1);
    let y1_f64 = f64::from(y1);
    let x2_f64 = f64::from(x2);
    let y2_f64 = f64::from(y2);
    let dx = x2_f64 - x1_f64;
    let dy = y2_f64 - y1_f64;
    let segment_len = dx.hypot(dy);
    if !segment_len.is_finite() {
        return Err(F10Error::PdfEmitFailed {
            reason: format!(
                "arrowed segment length overflows finite range ({x1}, {y1}) -> ({x2}, {y2})"
            ),
        });
    }
    if segment_len <= 0.0 {
        return Ok(());
    }

    let ux = dx / segment_len;
    let uy = dy / segment_len;
    let weight_f64 = f64::from(side.weight.get());
    let start_trim = start_arrow.dimensions(weight_f64).map_or(0.0, |d| d.length);
    let end_trim = end_arrow.dimensions(weight_f64).map_or(0.0, |d| d.length);
    if !start_trim.is_finite() || !end_trim.is_finite() {
        return Err(F10Error::PdfEmitFailed {
            reason: format!(
                "arrowhead dimensions overflow finite range for weight {}pt",
                side.weight.get()
            ),
        });
    }

    if segment_len > start_trim + end_trim {
        let sx1 = (x1_f64 + ux * start_trim) as f32;
        let sy1 = (y1_f64 + uy * start_trim) as f32;
        let sx2 = (x2_f64 - ux * end_trim) as f32;
        let sy2 = (y2_f64 - uy * end_trim) as f32;
        if !sx1.is_finite() || !sy1.is_finite() || !sx2.is_finite() || !sy2.is_finite() {
            return Err(F10Error::PdfEmitFailed {
                reason: format!(
                    "trimmed arrowed shaft coordinates overflow f32 ({sx1}, {sy1}) -> ({sx2}, {sy2})"
                ),
            });
        }
        draw_line_segment(surface, (sx1, sy1), (sx2, sy2), side)?;
    }

    draw_arrowhead(
        surface,
        start_arrow,
        (x1_f64, y1_f64),
        (-ux, -uy),
        weight_f64,
        side.color,
    )?;
    draw_arrowhead(
        surface,
        end_arrow,
        (x2_f64, y2_f64),
        (ux, uy),
        weight_f64,
        side.color,
    )?;
    Ok(())
}

fn paint_connector_polyline(
    surface: &mut Surface<'_>,
    render_points: &[crate::geometry::Point],
    side: BoundStrokeSide,
    start_arrow: ArrowHead,
    end_arrow: ArrowHead,
) -> Result<(), F10Error> {
    if !side.weight.is_positive() || render_points.len() < 2 {
        return Ok(());
    }
    if let [p0, p1] = render_points {
        return draw_arrowed_segment(
            surface,
            (p0.x.get(), p0.y.get()),
            (p1.x.get(), p1.y.get()),
            side,
            start_arrow,
            end_arrow,
        );
    }

    let mut pts: Vec<(f64, f64)> = Vec::with_capacity(render_points.len());
    for pt in render_points {
        let x = f64::from(pt.x.get());
        let y = f64::from(pt.y.get());
        if !x.is_finite() || !y.is_finite() {
            return Err(F10Error::PdfEmitFailed {
                reason: format!("non-finite diagram connector point ({x}, {y})"),
            });
        }
        pts.push((x, y));
    }

    let weight_f64 = f64::from(side.weight.get());
    let start_trim = start_arrow.dimensions(weight_f64).map_or(0.0, |d| d.length);
    let end_trim = end_arrow.dimensions(weight_f64).map_or(0.0, |d| d.length);
    if !start_trim.is_finite() || !end_trim.is_finite() {
        return Err(F10Error::PdfEmitFailed {
            reason: format!(
                "connector arrowhead dimensions overflow finite range for weight {}pt",
                side.weight.get()
            ),
        });
    }

    let [p0, p1, ..] = pts.as_slice() else {
        return Ok(());
    };
    let [.., pm, pn] = pts.as_slice() else {
        return Ok(());
    };
    let p0 = *p0;
    let p1 = *p1;
    let pm = *pm;
    let pn = *pn;

    let sdx = p1.0 - p0.0;
    let sdy = p1.1 - p0.1;
    let s_len = sdx.hypot(sdy);
    if !s_len.is_finite() {
        return Err(F10Error::PdfEmitFailed {
            reason: "connector start segment length overflows finite range".to_owned(),
        });
    }

    let edx = pn.0 - pm.0;
    let edy = pn.1 - pm.1;
    let e_len = edx.hypot(edy);
    if !e_len.is_finite() {
        return Err(F10Error::PdfEmitFailed {
            reason: "connector end segment length overflows finite range".to_owned(),
        });
    }

    let mut shaft = pts;
    if start_trim > 0.0 {
        if start_trim >= s_len {
            shaft.remove(0);
        } else if s_len > 0.0
            && let Some(first) = shaft.first_mut()
        {
            *first = (
                p0.0 + (sdx / s_len) * start_trim,
                p0.1 + (sdy / s_len) * start_trim,
            );
        }
    }
    if end_trim > 0.0 {
        if end_trim >= e_len {
            shaft.pop();
        } else if e_len > 0.0
            && let Some(last) = shaft.last_mut()
        {
            *last = (
                pn.0 - (edx / e_len) * end_trim,
                pn.1 - (edy / e_len) * end_trim,
            );
        }
    }

    let mut distinct_f32: Vec<(f32, f32)> = Vec::with_capacity(shaft.len());
    for (x, y) in shaft {
        let xf = x as f32;
        let yf = y as f32;
        if !xf.is_finite() || !yf.is_finite() {
            return Err(F10Error::PdfEmitFailed {
                reason: format!("diagram connector shaft coordinate ({xf}, {yf}) overflows f32"),
            });
        }
        if distinct_f32.last().copied() != Some((xf, yf)) {
            distinct_f32.push((xf, yf));
        }
    }

    if let [first, rest @ ..] = distinct_f32.as_slice()
        && !rest.is_empty()
    {
        let krilla_stroke = make_stroke(side)?;
        let mut pb = PathBuilder::new();
        pb.move_to(first.0, first.1);
        for &(x, y) in rest {
            pb.line_to(x, y);
        }
        if let Some(path) = pb.finish() {
            surface.set_fill(None);
            surface.set_stroke(Some(krilla_stroke));
            surface.draw_path(&path);
        }
    }

    if !start_arrow.is_none() && s_len > 0.0 {
        draw_arrowhead(
            surface,
            start_arrow,
            p0,
            (-sdx / s_len, -sdy / s_len),
            weight_f64,
            side.color,
        )?;
    }
    if !end_arrow.is_none() && e_len > 0.0 {
        draw_arrowhead(
            surface,
            end_arrow,
            pn,
            (edx / e_len, edy / e_len),
            weight_f64,
            side.color,
        )?;
    }

    Ok(())
}

fn draw_arrowhead(
    surface: &mut Surface<'_>,
    head: ArrowHead,
    tip: (f64, f64),
    dir: (f64, f64),
    weight_f64: f64,
    color: Rgba,
) -> Result<(), F10Error> {
    match head {
        ArrowHead::None => Ok(()),
        ArrowHead::Triangle => {
            let Some(dims) = head.dimensions(weight_f64) else {
                return Ok(());
            };
            draw_triangle_arrowhead(surface, tip, dir, dims, color)
        }
    }
}

fn draw_triangle_arrowhead(
    surface: &mut Surface<'_>,
    tip: (f64, f64),
    dir: (f64, f64),
    dims: ArrowDimensions,
    color: Rgba,
) -> Result<(), F10Error> {
    let (tx, ty) = tip;
    let (dx, dy) = dir;
    let half_w = dims.width * 0.5;
    let bx = tx - dx * dims.length;
    let by = ty - dy * dims.length;
    let px = -dy;
    let py = dx;

    let v0x = tx as f32;
    let v0y = ty as f32;
    let v1x = (bx + px * half_w) as f32;
    let v1y = (by + py * half_w) as f32;
    let v2x = (bx - px * half_w) as f32;
    let v2y = (by - py * half_w) as f32;

    if !v0x.is_finite()
        || !v0y.is_finite()
        || !v1x.is_finite()
        || !v1y.is_finite()
        || !v2x.is_finite()
        || !v2y.is_finite()
    {
        return Err(F10Error::PdfEmitFailed {
            reason: format!("arrowhead triangle coordinates overflow f32 at tip ({tx}, {ty})"),
        });
    }

    let mut pb = PathBuilder::new();
    pb.move_to(v0x, v0y);
    pb.line_to(v1x, v1y);
    pb.line_to(v2x, v2y);
    pb.close();
    let Some(path) = pb.finish() else {
        return Ok(());
    };
    surface.set_stroke(None);
    surface.set_fill(Some(solid_fill(color)));
    surface.draw_path(&path);
    Ok(())
}

fn make_fill(fill: &BoundFill, x: f32, y: f32, w: f32, h: f32) -> Option<Fill> {
    match classify_fill(fill, w, h) {
        ClassifiedFill::None => None,
        ClassifiedFill::Solid(rgba) => Some(solid_fill(rgba)),
        ClassifiedFill::LinearGradient { start, end, stops } => {
            let x1 = x + start.x * w;
            let y1 = y + start.y * h;
            let x2 = x + end.x * w;
            let y2 = y + end.y * h;
            if !x1.is_finite() || !y1.is_finite() || !x2.is_finite() || !y2.is_finite() {
                return None;
            }
            if x1 == x2 && y1 == y2 {
                return stops.last().map(|stop| solid_fill(stop.color));
            }
            let krilla_stops: Vec<Stop> = stops
                .iter()
                .map(|stop| Stop {
                    offset: normalized_f32(stop.offset),
                    color: rgb::Color::new(stop.color.r, stop.color.g, stop.color.b).into(),
                    opacity: alpha_to_normalized(stop.color.a),
                })
                .collect();
            let gradient = LinearGradient {
                x1,
                y1,
                x2,
                y2,
                transform: Transform::identity(),
                spread_method: SpreadMethod::Pad,
                stops: krilla_stops,
                anti_alias: false,
            };
            Some(Fill {
                paint: gradient.into(),
                opacity: NormalizedF32::ONE,
                rule: FillRule::NonZero,
            })
        }
    }
}

fn solid_fill(color: Rgba) -> Fill {
    Fill {
        paint: rgb::Color::new(color.r, color.g, color.b).into(),
        opacity: alpha_to_normalized(color.a),
        rule: FillRule::NonZero,
    }
}

fn make_stroke(side: BoundStrokeSide) -> Result<Stroke, F10Error> {
    let w = side.weight.get();
    if !w.is_finite() || w <= 0.0 {
        return Err(F10Error::PdfEmitFailed {
            reason: format!("invalid non-finite or non-positive stroke weight ({w})"),
        });
    }
    let dash = match side.style {
        StrokeStyle::Solid => None,
        StrokeStyle::Dashed => {
            let on = 4.0 * w;
            let off = 2.0 * w;
            if !on.is_finite() || !off.is_finite() {
                return Err(F10Error::PdfEmitFailed {
                    reason: format!("dashed stroke pattern overflows f32 for weight {w}pt"),
                });
            }
            Some(StrokeDash {
                array: vec![on, off],
                offset: 0.0,
            })
        }
        StrokeStyle::Dotted => {
            let off = 2.0 * w;
            if !off.is_finite() {
                return Err(F10Error::PdfEmitFailed {
                    reason: format!("dotted stroke pattern overflows f32 for weight {w}pt"),
                });
            }
            Some(StrokeDash {
                array: vec![w, off],
                offset: 0.0,
            })
        }
    };
    Ok(Stroke {
        paint: rgb::Color::new(side.color.r, side.color.g, side.color.b).into(),
        width: w,
        miter_limit: 10.0,
        line_cap: LineCap::Butt,
        line_join: LineJoin::Miter,
        opacity: alpha_to_normalized(side.color.a),
        dash,
    })
}

fn rounded_rect_path(x: f32, y: f32, w: f32, h: f32, radius: f32) -> Option<Path> {
    if !x.is_finite() || !y.is_finite() || !w.is_finite() || !h.is_finite() || w <= 0.0 || h <= 0.0
    {
        return None;
    }
    let r = clamp_radius(radius, w, h);
    let mut pb = PathBuilder::new();
    if r == 0.0 {
        let rect = KrillaRect::from_xywh(x, y, w, h)?;
        pb.push_rect(rect);
        return pb.finish();
    }

    let x0 = x;
    let y0 = y;
    let x1 = x + w;
    let y1 = y + h;
    if !x1.is_finite() || !y1.is_finite() {
        return None;
    }
    let k = r * KAPPA;

    pb.move_to(x0 + r, y0);
    if x1 - r > x0 + r {
        pb.line_to(x1 - r, y0);
    }
    pb.cubic_to(x1 - r + k, y0, x1, y0 + r - k, x1, y0 + r);
    if y1 - r > y0 + r {
        pb.line_to(x1, y1 - r);
    }
    pb.cubic_to(x1, y1 - r + k, x1 - r + k, y1, x1 - r, y1);
    if x1 - r > x0 + r {
        pb.line_to(x0 + r, y1);
    }
    pb.cubic_to(x0 + r - k, y1, x0, y1 - r + k, x0, y1 - r);
    if y1 - r > y0 + r {
        pb.line_to(x0, y0 + r);
    }
    pb.cubic_to(x0, y0 + r - k, x0 + r - k, y0, x0 + r, y0);
    pb.close();
    pb.finish()
}

fn normalized_f32(value: f32) -> NormalizedF32 {
    let clamped = if value.is_finite() {
        value.clamp(0.0, 1.0)
    } else {
        1.0
    };
    NormalizedF32::new(clamped).unwrap_or(NormalizedF32::ONE)
}

fn alpha_to_normalized(alpha: u8) -> NormalizedF32 {
    normalized_f32(f32::from(alpha) / 255.0)
}

#[cfg(test)]
mod tests {
    use f10_fonts::DEFAULT_LATIN_FONTS;
    use krilla::Document;

    use crate::compiler::bind::BoundStrokeSide;
    use crate::compiler::emit::pdf::{
        VariableFontCache, VariableFontLookupKey, draw_arrowed_segment, resolve_krilla_font,
    };
    use crate::error::ErrorCode;
    use crate::fonts::{FontSet, FontVariationCoord};
    use crate::geometry::Pt;
    use crate::spec::{ArrowHead, Rgba, StrokeStyle};
    use crate::test_support::font_fixtures::{
        VariableAxisSpec, VariableTtfSpec, build_variable_ttf,
    };

    #[test]
    fn variable_font_cache_borrowed_lookup_hits_without_duplicating_entries() {
        let var_ttf = build_variable_ttf(&VariableTtfSpec {
            base_bytes: DEFAULT_LATIN_FONTS[0].bytes,
            family: "Cache Test",
            postscript: "CacheTest-Regular",
            os2_weight: Some(400),
            axes: &[VariableAxisSpec {
                tag: *b"wght",
                min: 100.0,
                default: 400.0,
                max: 900.0,
            }],
            wght_advance_delta: 120,
            wght_outline_dx: 40,
            slant_shear_dx: 0,
            mvar_cpht_delta: None,
        });
        let mut fonts = FontSet::new();
        let added = fonts.register(var_ttf).unwrap();
        let blob_id = added[0].blob_id;
        let coords = [FontVariationCoord::from_canonical(*b"wght", 700.0)];

        let mut cache = VariableFontCache::new();
        let first = resolve_krilla_font(&fonts, &mut cache, blob_id, 0, &coords).unwrap();
        assert_eq!(cache.len(), 1);
        assert!(
            cache
                .get(&VariableFontLookupKey(blob_id, 0, &coords))
                .is_some()
        );

        let second = resolve_krilla_font(&fonts, &mut cache, blob_id, 0, &coords).unwrap();
        assert_eq!(cache.len(), 1);
        assert_eq!(first, second);

        // Default location (empty variations) bypasses VariableFontCache entirely.
        let default_font = resolve_krilla_font(&fonts, &mut cache, blob_id, 0, &[]).unwrap();
        assert_eq!(cache.len(), 1);
        assert_ne!(first, default_font);
    }

    #[test]
    fn draw_arrowed_segment_rejects_non_finite_endpoints_and_overflowing_arrow_coords() {
        let mut doc = Document::new();
        let mut page = doc.start_page();
        let mut surface = page.surface();

        let color = Rgba {
            r: 17,
            g: 24,
            b: 39,
            a: 255,
        };
        let normal_side = BoundStrokeSide {
            weight: Pt::new("w", 1.5).unwrap(),
            color,
            style: StrokeStyle::Solid,
        };

        // Non-finite endpoint returns PdfEmitFailed.
        let err = draw_arrowed_segment(
            &mut surface,
            (0.0, 0.0),
            (f32::INFINITY, 0.0),
            normal_side,
            ArrowHead::None,
            ArrowHead::Triangle,
        )
        .unwrap_err();
        assert_eq!(err.code(), ErrorCode::PdfEmitFailed);

        // Weight large enough to overflow scaled triangle vertex coords into f32::INFINITY returns PdfEmitFailed.
        let huge_side = BoundStrokeSide {
            weight: Pt::new("w", f32::MAX * 0.5).unwrap(),
            color,
            style: StrokeStyle::Solid,
        };
        let err = draw_arrowed_segment(
            &mut surface,
            (0.0, 0.0),
            (10.0, 0.0),
            huge_side,
            ArrowHead::None,
            ArrowHead::Triangle,
        )
        .unwrap_err();
        assert_eq!(err.code(), ErrorCode::PdfEmitFailed);

        // Zero-length arrowed segment returns Ok without error.
        draw_arrowed_segment(
            &mut surface,
            (10.0, 10.0),
            (10.0, 10.0),
            normal_side,
            ArrowHead::Triangle,
            ArrowHead::Triangle,
        )
        .unwrap();

        surface.finish();
        page.finish();
        let _ = doc.finish().unwrap();
    }
}
