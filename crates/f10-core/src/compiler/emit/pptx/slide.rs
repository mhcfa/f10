//! Layer 4 PPTX slide emitter: flat container traversal, boxes, `box -> text` merge,
//! rounded-clipped `box -> image`, rules, text, lists, images, tables, and grouped charts.

use std::f64::consts::FRAC_1_SQRT_2;

use crate::compiler::bind::{
    BoundBox, BoundBoxStroke, BoundConnector, BoundDiagram, BoundDocument, BoundFill, BoundImage,
    BoundList, BoundListMarker, BoundNode, BoundPage, BoundRule, BoundStrokeSide, BoundText,
};
use crate::compiler::emit::common::{
    SharedTextShaper, clamp_radius, collect_bound_list_items, is_degenerate_uniform_stroke,
};
use crate::compiler::emit::pptx::chart::{ChartEmitContext, emit_chart};
use crate::compiler::emit::pptx::context::{SlideContext, ValidatedFontMap};
use crate::compiler::emit::pptx::image::{ImageEmitRequest, MediaRegistry, emit_image};
use crate::compiler::emit::pptx::style::{
    CustomGeomFill, EmuPathCmd, StrokeAlign, resolve_stack_primary_family, write_cust_geom,
    write_emu_xfrm, write_fill, write_ln, write_ln_with_arrows, write_no_ln,
    write_rect_or_round_rect_geom, write_rect_xfrm, write_solid_fill, write_srgb_clr,
};
use crate::compiler::emit::pptx::table::emit_table;
use crate::compiler::emit::pptx::text::{
    NewlineMode, PrefixRun, RichTextContext, RichTextSpec, write_paragraphs_with_ppr,
    write_text_paragraphs,
};
use crate::compiler::emit::pptx::units::{Emu, HundredthsPt};
use crate::compiler::emit::pptx::xml::XmlWriter;
use crate::compiler::ingest::ValidatedGridItems;
use crate::compiler::layout::{
    LaidOutConnector, LaidOutDiagram, LaidOutDocument, LaidOutList, LaidOutListMarker,
    LaidOutNodeKind, LaidOutPage,
};
use crate::error::F10Error;
use crate::fonts::FontSet;
use crate::geometry::{Point, Pt, Rect};
use crate::id::NodeId;
use crate::spec::{Align, ArrowHead, Direction, ImageFit, Rgba, TextAlign};
use crate::text::{PhysicalTextAlign, ShapedParagraph, resolve_physical_align};

const XMLNS_A: &str = "http://schemas.openxmlformats.org/drawingml/2006/main";
const XMLNS_R: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const XMLNS_P: &str = "http://schemas.openxmlformats.org/presentationml/2006/main";

const ANTI_WRAP_MIN_SLACK_PT: f64 = 4.0;
const ANTI_WRAP_SLACK_RATIO: f64 = 0.08;
const STRETCH_WIDTH_EPS_PT: f32 = 1e-3;
const ROUNDED_IMAGE_RECT_EPS_PT: f32 = 1e-3;
const ROUND_RECT_PAD_EPS_PT: f64 = 1e-6;
const SYMMETRIC_PAD_EPS_PT: f64 = 1e-4;
const MAX_NATIVE_LIST_DEPTH: u32 = 8;
const MAX_NATIVE_START_AT: u32 = 32_767;

/// Serialized XML payloads for one slide (`slideK.xml` + mandatory `slideK.xml.rels`).
pub(super) struct EmittedSlide {
    pub slide_xml: Vec<u8>,
    pub rels_xml: Vec<u8>,
}

/// Inputs for emitting one PPTX slide (`ppt/slides/slideK.xml` + `slideK.xml.rels`).
pub(super) struct SlideEmitArgs<'a, 'm, 'sh> {
    pub doc: &'a BoundDocument,
    pub layout: &'a LaidOutDocument,
    pub fonts: &'a FontSet,
    pub font_map: &'a ValidatedFontMap,
    pub shaper: SharedTextShaper<'a, 'sh>,
    pub media: &'m mut MediaRegistry,
    pub bound_page: &'a BoundPage,
    pub laid_out_page: &'a LaidOutPage,
}

/// Emits one complete PPTX slide (`ppt/slides/slideK.xml` + `ppt/slides/_rels/slideK.xml.rels`).
pub(super) fn emit_slide(args: SlideEmitArgs<'_, '_, '_>) -> Result<EmittedSlide, F10Error> {
    let SlideEmitArgs {
        doc,
        layout,
        fonts,
        font_map,
        shaper,
        media,
        bound_page,
        laid_out_page,
    } = args;
    let mut slide_ctx = SlideContext::new();
    let mut w = XmlWriter::new();

    let page_w = laid_out_page.size.width().get();
    let page_h = laid_out_page.size.height().get();

    w.elem(
        "p:sld",
        &[
            ("xmlns:a", XMLNS_A),
            ("xmlns:r", XMLNS_R),
            ("xmlns:p", XMLNS_P),
        ],
        |w| {
            w.elem("p:cSld", &[], |w| {
                if let Some(fill) = &bound_page.fill {
                    w.elem("p:bg", &[], |w| {
                        w.elem("p:bgPr", &[], |w| {
                            write_fill(w, fill, page_w, page_h, 1.0)?;
                            w.empty("a:effectLst", &[])
                        })
                    })?;
                }

                w.elem("p:spTree", &[], |w| {
                    write_sp_tree_header(w)?;
                    if let Some(root_id) = laid_out_page.root {
                        let mut emitter = SlideEmitter {
                            doc,
                            layout,
                            fonts,
                            font_map,
                            shaper,
                            slide_ctx: &mut slide_ctx,
                            media,
                        };
                        emitter.emit_node(w, root_id, 1.0)?;
                    }
                    Ok(())
                })
            })?;
            w.elem("p:clrMapOvr", &[], |w| w.empty("a:masterClrMapping", &[]))
        },
    )?;

    Ok(EmittedSlide {
        slide_xml: w.finish()?,
        rels_xml: slide_ctx.write_rels_xml()?,
    })
}

fn write_sp_tree_header(w: &mut XmlWriter) -> Result<(), F10Error> {
    w.elem("p:nvGrpSpPr", &[], |w| {
        w.empty("p:cNvPr", &[("id", "1"), ("name", "")])?;
        w.empty("p:cNvGrpSpPr", &[])?;
        w.empty("p:nvPr", &[])
    })?;
    w.elem("p:grpSpPr", &[], |w| {
        w.elem("a:xfrm", &[], |w| {
            w.empty("a:off", &[("x", "0"), ("y", "0")])?;
            w.empty("a:ext", &[("cx", "0"), ("cy", "0")])?;
            w.empty("a:chOff", &[("x", "0"), ("y", "0")])?;
            w.empty("a:chExt", &[("cx", "0"), ("cy", "0")])
        })
    })
}

struct SlideEmitter<'a, 's, 'm, 'sh> {
    doc: &'a BoundDocument,
    layout: &'a LaidOutDocument,
    fonts: &'a FontSet,
    font_map: &'a ValidatedFontMap,
    shaper: SharedTextShaper<'a, 'sh>,
    slide_ctx: &'s mut SlideContext,
    media: &'m mut MediaRegistry,
}

struct RoundedBoxImage<'a> {
    active_stroke: Option<BoundStrokeSide>,
    child_id: NodeId,
    bound_image: &'a BoundImage,
    child_rect: Rect,
    draw_rect: Rect,
    inner_radius: f32,
}

struct MergedBoxText<'a> {
    uniform_stroke: Option<BoundStrokeSide>,
    bound_text: &'a BoundText,
    paragraph: &'a ShapedParagraph,
    anchor: &'static str,
    wrap: &'static str,
    l_ins_pt: f64,
    t_ins_pt: f64,
    r_ins_pt: f64,
    b_ins_pt: f64,
}

impl<'a> SlideEmitter<'a, '_, '_, '_> {
    fn emit_node(
        &mut self,
        w: &mut XmlWriter,
        node_id: NodeId,
        inherited_opacity: f64,
    ) -> Result<(), F10Error> {
        let Some(bound_node) = self.doc.node(node_id) else {
            return Err(F10Error::PptxEmitFailed {
                reason: format!("missing bound node {node_id} during PPTX emission"),
            });
        };
        let Some(laid_out_node) = self.layout.node(node_id) else {
            return Err(F10Error::PptxEmitFailed {
                reason: format!("missing laid-out node {node_id} during PPTX emission"),
            });
        };

        match &bound_node.kind {
            BoundNode::Box(bound_box) => match laid_out_node.kind {
                LaidOutNodeKind::Box { inner_rect } => self.emit_box(
                    w,
                    bound_box,
                    laid_out_node.rect,
                    inner_rect,
                    inherited_opacity,
                ),
                LaidOutNodeKind::Stack
                | LaidOutNodeKind::Row
                | LaidOutNodeKind::Grid(_)
                | LaidOutNodeKind::Layer
                | LaidOutNodeKind::Diagram(_)
                | LaidOutNodeKind::Text(_)
                | LaidOutNodeKind::List(_)
                | LaidOutNodeKind::Table(_)
                | LaidOutNodeKind::Image { .. }
                | LaidOutNodeKind::Chart(_)
                | LaidOutNodeKind::Rule => Err(F10Error::PptxEmitFailed {
                    reason: format!("layout kind mismatch for box node {node_id}"),
                }),
            },
            BoundNode::Stack(stack) => {
                for item in &stack.children {
                    self.emit_node(w, item.node, inherited_opacity)?;
                }
                Ok(())
            }
            BoundNode::Row(row) => {
                for item in &row.children {
                    self.emit_node(w, item.node, inherited_opacity)?;
                }
                Ok(())
            }
            BoundNode::Grid(grid) => {
                match &grid.items {
                    ValidatedGridItems::Pinned(items) => {
                        for item in items {
                            self.emit_node(w, item.node, inherited_opacity)?;
                        }
                    }
                    ValidatedGridItems::Auto(items) => {
                        for item in items {
                            self.emit_node(w, item.node, inherited_opacity)?;
                        }
                    }
                }
                Ok(())
            }
            BoundNode::Layer(layer) => {
                for item in &layer.children {
                    self.emit_node(w, item.node, inherited_opacity)?;
                }
                Ok(())
            }
            BoundNode::Text(bound_text) => match &laid_out_node.kind {
                LaidOutNodeKind::Text(paragraph) => self.emit_standalone_text(
                    w,
                    bound_text,
                    paragraph,
                    laid_out_node.rect,
                    inherited_opacity,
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
                | LaidOutNodeKind::Rule => Err(F10Error::PptxEmitFailed {
                    reason: format!("layout kind mismatch for text node {node_id}"),
                }),
            },
            BoundNode::List(bound_list) => match &laid_out_node.kind {
                LaidOutNodeKind::List(laid_out_list) => self.emit_list(
                    w,
                    node_id,
                    bound_list,
                    laid_out_list,
                    laid_out_node.rect,
                    inherited_opacity,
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
                | LaidOutNodeKind::Rule => Err(F10Error::PptxEmitFailed {
                    reason: format!("layout kind mismatch for list node {node_id}"),
                }),
            },
            BoundNode::Rule(bound_rule) => {
                self.emit_rule(w, bound_rule, laid_out_node.rect, inherited_opacity)
            }
            BoundNode::Table(bound_table) => match &laid_out_node.kind {
                LaidOutNodeKind::Table(laid_out_table) => {
                    let mut text_ctx = RichTextContext {
                        doc: self.doc,
                        fonts: self.fonts,
                        font_map: self.font_map,
                        slide_ctx: self.slide_ctx,
                        inherited_opacity,
                    };
                    emit_table(
                        w,
                        node_id,
                        bound_table,
                        laid_out_table,
                        laid_out_node.rect,
                        laid_out_node.content_size,
                        &mut text_ctx,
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
                | LaidOutNodeKind::Image { .. }
                | LaidOutNodeKind::Chart(_)
                | LaidOutNodeKind::Rule => Err(F10Error::PptxEmitFailed {
                    reason: format!("layout kind mismatch for table node {node_id}"),
                }),
            },
            BoundNode::Image(bound_image) => match laid_out_node.kind {
                LaidOutNodeKind::Image { draw_rect } => emit_image(
                    w,
                    self.doc,
                    self.slide_ctx,
                    self.media,
                    ImageEmitRequest {
                        node_id,
                        bound_image,
                        rect: laid_out_node.rect,
                        draw_rect,
                        corner_radius: 0.0,
                        inherited_opacity,
                    },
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
                | LaidOutNodeKind::Rule => Err(F10Error::PptxEmitFailed {
                    reason: format!("layout kind mismatch for image node {node_id}"),
                }),
            },
            BoundNode::Chart(_) => match &laid_out_node.kind {
                LaidOutNodeKind::Chart(scene) => {
                    let mut chart_ctx = ChartEmitContext {
                        fonts: self.fonts,
                        font_map: self.font_map,
                        shaper: self.shaper.reborrow(),
                        slide_ctx: self.slide_ctx,
                        inherited_opacity,
                    };
                    emit_chart(w, &mut chart_ctx, node_id, laid_out_node.rect, scene)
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
                | LaidOutNodeKind::Rule => Err(F10Error::PptxEmitFailed {
                    reason: format!("layout kind mismatch for chart node {node_id}"),
                }),
            },
            BoundNode::Diagram(bound_diagram) => match &laid_out_node.kind {
                LaidOutNodeKind::Diagram(laid_out_diagram) => self.emit_diagram(
                    w,
                    node_id,
                    bound_diagram,
                    laid_out_diagram,
                    inherited_opacity,
                ),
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
                | LaidOutNodeKind::Rule => Err(F10Error::PptxEmitFailed {
                    reason: format!("layout kind mismatch for diagram node {node_id}"),
                }),
            },
        }
    }

    fn emit_diagram(
        &mut self,
        w: &mut XmlWriter,
        node_id: NodeId,
        bound_diagram: &BoundDiagram,
        laid_out_diagram: &LaidOutDiagram,
        inherited_opacity: f64,
    ) -> Result<(), F10Error> {
        if bound_diagram.connectors.len() != laid_out_diagram.connectors.len() {
            return Err(F10Error::PptxEmitFailed {
                reason: format!(
                    "diagram node {node_id} connector count mismatch (bound={}, laid_out={})",
                    bound_diagram.connectors.len(),
                    laid_out_diagram.connectors.len()
                ),
            });
        }

        // Uniform paint z-order: 1. child -> 2. connector strokes/arrowheads -> 3. connector labels.
        self.emit_node(w, bound_diagram.child, inherited_opacity)?;

        for (bound_conn, laid_out_conn) in bound_diagram
            .connectors
            .iter()
            .zip(&laid_out_diagram.connectors)
        {
            match (bound_conn, laid_out_conn) {
                (BoundConnector::Edge(edge), LaidOutConnector::Edge { render_points, .. }) => {
                    self.emit_diagram_edge(
                        w,
                        node_id,
                        render_points,
                        edge.stroke,
                        (edge.start_arrow, edge.end_arrow),
                        inherited_opacity,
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
                    if let Some(seg) = *trunk {
                        self.emit_diagram_bus_segment(
                            w,
                            node_id,
                            seg,
                            bus.stroke,
                            (bus.start_arrow, ArrowHead::None),
                            inherited_opacity,
                        )?;
                    }
                    if let Some(seg) = *crossbar {
                        self.emit_diagram_bus_segment(
                            w,
                            node_id,
                            seg,
                            bus.stroke,
                            (ArrowHead::None, ArrowHead::None),
                            inherited_opacity,
                        )?;
                    }
                    for &seg in drops.iter().flatten() {
                        self.emit_diagram_bus_segment(
                            w,
                            node_id,
                            seg,
                            bus.stroke,
                            (ArrowHead::None, bus.end_arrow),
                            inherited_opacity,
                        )?;
                    }
                }
                (BoundConnector::Edge(_), LaidOutConnector::Bus { .. })
                | (BoundConnector::Bus(_), LaidOutConnector::Edge { .. }) => {
                    return Err(F10Error::PptxEmitFailed {
                        reason: format!("diagram connector kind mismatch for node {node_id}"),
                    });
                }
            }
        }

        for laid_out_conn in &laid_out_diagram.connectors {
            match laid_out_conn {
                LaidOutConnector::Edge { label_nodes, .. } => {
                    for &label_node_id in label_nodes {
                        self.emit_node(w, label_node_id, inherited_opacity)?;
                    }
                }
                LaidOutConnector::Bus {
                    trunk_label_nodes,
                    branch_label_nodes,
                    ..
                } => {
                    for &label_node_id in trunk_label_nodes {
                        self.emit_node(w, label_node_id, inherited_opacity)?;
                    }
                    for branch_labels in branch_label_nodes {
                        for &label_node_id in branch_labels {
                            self.emit_node(w, label_node_id, inherited_opacity)?;
                        }
                    }
                }
            }
        }

        Ok(())
    }

    fn emit_straight_connector(
        &mut self,
        w: &mut XmlWriter,
        node_id: NodeId,
        endpoints: ((i64, i64), (i64, i64)),
        side: BoundStrokeSide,
        arrows: (ArrowHead, ArrowHead),
        inherited_opacity: f64,
    ) -> Result<(), F10Error> {
        let ((x0, y0), (x1, y1)) = endpoints;
        if !side.weight.is_positive() || (x0 == x1 && y0 == y1) {
            return Ok(());
        }
        let off_x = x0.min(x1);
        let off_y = y0.min(y1);
        let max_x = x0.max(x1);
        let max_y = y0.max(y1);
        let cx = max_x
            .checked_sub(off_x)
            .ok_or_else(|| F10Error::PptxEmitFailed {
                reason: format!("connector width overflow for diagram node {node_id}"),
            })?;
        let cy = max_y
            .checked_sub(off_y)
            .ok_or_else(|| F10Error::PptxEmitFailed {
                reason: format!("connector height overflow for diagram node {node_id}"),
            })?;
        let cx = Emu::from_raw_non_negative("connector cx", cx)?.get();
        let cy = Emu::from_raw_non_negative("connector cy", cy)?.get();
        let flip_h = x1 < x0;
        let flip_v = y1 < y0;
        let (start_arrow, end_arrow) = arrows;

        let shape_id = self.slide_ctx.next_shape_id()?;
        let id_str = shape_id.to_string();
        let name = format!("Connector {shape_id}");
        w.elem("p:cxnSp", &[], |w| {
            w.elem("p:nvCxnSpPr", &[], |w| {
                w.empty(
                    "p:cNvPr",
                    &[("id", id_str.as_str()), ("name", name.as_str())],
                )?;
                w.empty("p:cNvCxnSpPr", &[])?;
                w.empty("p:nvPr", &[])
            })?;
            w.elem("p:spPr", &[], |w| {
                write_emu_xfrm(w, off_x, off_y, cx, cy, flip_h, flip_v)?;
                w.elem("a:prstGeom", &[("prst", "straightConnector1")], |w| {
                    w.empty("a:avLst", &[])
                })?;
                write_ln_with_arrows(
                    w,
                    side,
                    inherited_opacity,
                    StrokeAlign::Center,
                    start_arrow,
                    end_arrow,
                )
            })
        })
    }

    fn emit_diagram_bus_segment(
        &mut self,
        w: &mut XmlWriter,
        node_id: NodeId,
        segment: (Point, Point),
        side: BoundStrokeSide,
        arrows: (ArrowHead, ArrowHead),
        inherited_opacity: f64,
    ) -> Result<(), F10Error> {
        if !side.weight.is_positive() {
            return Ok(());
        }
        let (a, b) = segment;
        let start = (
            Emu::from_pt("connector x", a.x)?.get(),
            Emu::from_pt("connector y", a.y)?.get(),
        );
        let end = (
            Emu::from_pt("connector x", b.x)?.get(),
            Emu::from_pt("connector y", b.y)?.get(),
        );
        self.emit_straight_connector(w, node_id, (start, end), side, arrows, inherited_opacity)
    }

    fn emit_diagram_edge(
        &mut self,
        w: &mut XmlWriter,
        node_id: NodeId,
        render_points: &[Point],
        side: BoundStrokeSide,
        arrows: (ArrowHead, ArrowHead),
        inherited_opacity: f64,
    ) -> Result<(), F10Error> {
        if !side.weight.is_positive() || render_points.len() < 2 {
            return Ok(());
        }

        let mut emu_pts = Vec::with_capacity(render_points.len());
        for pt in render_points {
            let ex = Emu::from_pt("connector x", pt.x)?.get();
            let ey = Emu::from_pt("connector y", pt.y)?.get();
            emu_pts.push((ex, ey));
        }
        let emu_pts = collapse_emu_polyline(emu_pts);
        if emu_pts.len() < 2 {
            return Ok(());
        }

        if let &[start, end] = emu_pts.as_slice() {
            return self.emit_straight_connector(
                w,
                node_id,
                (start, end),
                side,
                arrows,
                inherited_opacity,
            );
        }

        let (start_arrow, end_arrow) = arrows;

        let mut min_x = i64::MAX;
        let mut min_y = i64::MAX;
        let mut max_x = i64::MIN;
        let mut max_y = i64::MIN;
        for &(ex, ey) in &emu_pts {
            min_x = min_x.min(ex);
            min_y = min_y.min(ey);
            max_x = max_x.max(ex);
            max_y = max_y.max(ey);
        }
        if min_x == max_x && min_y == max_y {
            return Ok(());
        }

        let raw_w = max_x
            .checked_sub(min_x)
            .ok_or_else(|| F10Error::PptxEmitFailed {
                reason: format!("connector path width overflow for diagram node {node_id}"),
            })?;
        let raw_h = max_y
            .checked_sub(min_y)
            .ok_or_else(|| F10Error::PptxEmitFailed {
                reason: format!("connector path height overflow for diagram node {node_id}"),
            })?;
        let w_emu = Emu::from_raw_non_negative("connector path w", raw_w.max(1))?.get();
        let h_emu = Emu::from_raw_non_negative("connector path h", raw_h.max(1))?.get();

        let mut cmds = Vec::with_capacity(emu_pts.len());
        for (idx, &(ex, ey)) in emu_pts.iter().enumerate() {
            let px = ex - min_x;
            let py = ey - min_y;
            if idx == 0 {
                cmds.push(EmuPathCmd::MoveTo(px, py));
            } else {
                cmds.push(EmuPathCmd::LineTo(px, py));
            }
        }

        let shape_id = self.slide_ctx.next_shape_id()?;
        let id_str = shape_id.to_string();
        let name = format!("Connector {shape_id}");
        w.elem("p:sp", &[], |w| {
            w.elem("p:nvSpPr", &[], |w| {
                w.empty(
                    "p:cNvPr",
                    &[("id", id_str.as_str()), ("name", name.as_str())],
                )?;
                w.empty("p:cNvSpPr", &[])?;
                w.empty("p:nvPr", &[])
            })?;
            w.elem("p:spPr", &[], |w| {
                write_emu_xfrm(w, min_x, min_y, w_emu, h_emu, false, false)?;
                write_cust_geom(w, w_emu, h_emu, CustomGeomFill::None, &cmds)?;
                w.empty("a:noFill", &[])?;
                write_ln_with_arrows(
                    w,
                    side,
                    inherited_opacity,
                    StrokeAlign::Center,
                    start_arrow,
                    end_arrow,
                )
            })
        })
    }

    fn emit_box(
        &mut self,
        w: &mut XmlWriter,
        bound_box: &'a BoundBox,
        rect: Rect,
        inner_rect: Rect,
        inherited_opacity: f64,
    ) -> Result<(), F10Error> {
        let box_opacity = if bound_box.opacity.is_finite() {
            f64::from(bound_box.opacity).clamp(0.0, 1.0)
        } else {
            1.0
        };
        let effective_opacity = inherited_opacity * box_opacity;
        let width = rect.width().get();
        let height = rect.height().get();
        let clamped_radius = clamp_radius(bound_box.radius.get(), width, height);

        if let Some(merged) =
            self.try_merge_box_text(bound_box, rect, inner_rect, clamped_radius)?
        {
            return self.emit_merged_box_text(
                w,
                bound_box.fill.as_ref(),
                merged,
                rect,
                clamped_radius,
                effective_opacity,
            );
        }

        if let Some(rounded_img) =
            self.try_rounded_clipped_box_image(bound_box, rect, inner_rect, clamped_radius)?
        {
            if bound_box.fill.is_some() || rounded_img.active_stroke.is_some() {
                self.emit_box_shape(
                    w,
                    rect,
                    clamped_radius,
                    bound_box.fill.as_ref(),
                    rounded_img.active_stroke,
                    effective_opacity,
                )?;
            }
            return emit_image(
                w,
                self.doc,
                self.slide_ctx,
                self.media,
                ImageEmitRequest {
                    node_id: rounded_img.child_id,
                    bound_image: rounded_img.bound_image,
                    rect: rounded_img.child_rect,
                    draw_rect: rounded_img.draw_rect,
                    corner_radius: rounded_img.inner_radius,
                    inherited_opacity: effective_opacity,
                },
            );
        }

        let has_area = width > 0.0 && height > 0.0;
        match &bound_box.stroke {
            None => {
                if let Some(fill) = &bound_box.fill
                    && has_area
                {
                    self.emit_box_shape(
                        w,
                        rect,
                        clamped_radius,
                        Some(fill),
                        None,
                        effective_opacity,
                    )?;
                }
                if let Some(child_id) = bound_box.child {
                    self.emit_node(w, child_id, effective_opacity)?;
                }
                Ok(())
            }
            Some(BoundBoxStroke::Uniform(side)) => {
                let weight = side.weight.get();
                let positive_stroke = weight.is_finite() && weight > 0.0;
                let degenerate =
                    positive_stroke && is_degenerate_uniform_stroke(weight, width, height);

                if degenerate {
                    if let Some(fill) = &bound_box.fill
                        && has_area
                    {
                        self.emit_box_shape(
                            w,
                            rect,
                            clamped_radius,
                            Some(fill),
                            None,
                            effective_opacity,
                        )?;
                    }
                    if let Some(child_id) = bound_box.child {
                        self.emit_node(w, child_id, effective_opacity)?;
                    }
                    if has_area {
                        self.emit_solid_box_shape(
                            w,
                            rect,
                            clamped_radius,
                            side.color,
                            effective_opacity,
                        )?;
                    }
                    return Ok(());
                }

                let active_stroke = positive_stroke.then_some(*side);
                if (bound_box.fill.is_some() || active_stroke.is_some()) && has_area {
                    self.emit_box_shape(
                        w,
                        rect,
                        clamped_radius,
                        bound_box.fill.as_ref(),
                        active_stroke,
                        effective_opacity,
                    )?;
                }
                if let Some(child_id) = bound_box.child {
                    self.emit_node(w, child_id, effective_opacity)?;
                }
                Ok(())
            }
            Some(BoundBoxStroke::PerSide(sides)) => {
                if let Some(fill) = &bound_box.fill
                    && has_area
                {
                    self.emit_box_shape(
                        w,
                        rect,
                        clamped_radius,
                        Some(fill),
                        None,
                        effective_opacity,
                    )?;
                }
                if let Some(child_id) = bound_box.child {
                    self.emit_node(w, child_id, effective_opacity)?;
                }

                let x = f64::from(rect.x().get());
                let y = f64::from(rect.y().get());
                let wf = f64::from(width);
                let hf = f64::from(height);
                if let Some(top) = sides.top
                    && width > 0.0
                    && top.weight.is_positive()
                {
                    let y_line = y + f64::from(top.weight.get()) * 0.5;
                    self.emit_connector_line(
                        w,
                        [x, y_line, wf, 0.0],
                        top,
                        (ArrowHead::None, ArrowHead::None),
                        effective_opacity,
                    )?;
                }
                if let Some(right) = sides.right
                    && height > 0.0
                    && right.weight.is_positive()
                {
                    let x_line = x + wf - f64::from(right.weight.get()) * 0.5;
                    self.emit_connector_line(
                        w,
                        [x_line, y, 0.0, hf],
                        right,
                        (ArrowHead::None, ArrowHead::None),
                        effective_opacity,
                    )?;
                }
                if let Some(bottom) = sides.bottom
                    && width > 0.0
                    && bottom.weight.is_positive()
                {
                    let y_line = y + hf - f64::from(bottom.weight.get()) * 0.5;
                    self.emit_connector_line(
                        w,
                        [x, y_line, wf, 0.0],
                        bottom,
                        (ArrowHead::None, ArrowHead::None),
                        effective_opacity,
                    )?;
                }
                if let Some(left) = sides.left
                    && height > 0.0
                    && left.weight.is_positive()
                {
                    let x_line = x + f64::from(left.weight.get()) * 0.5;
                    self.emit_connector_line(
                        w,
                        [x_line, y, 0.0, hf],
                        left,
                        (ArrowHead::None, ArrowHead::None),
                        effective_opacity,
                    )?;
                }
                Ok(())
            }
        }
    }

    fn try_merge_box_text(
        &self,
        bound_box: &BoundBox,
        rect: Rect,
        inner_rect: Rect,
        clamped_radius: f32,
    ) -> Result<Option<MergedBoxText<'a>>, F10Error> {
        let width = rect.width().get();
        let height = rect.height().get();
        if width <= 0.0 || height <= 0.0 {
            return Ok(None);
        }

        // Condition (1): painted surface required.
        if bound_box.fill.is_none() && bound_box.stroke.is_none() {
            return Ok(None);
        }

        // Condition (2): `None` or non-degenerate `Uniform` stroke.
        let uniform_stroke = match bound_box.stroke {
            None => None,
            Some(BoundBoxStroke::PerSide(_)) => return Ok(None),
            Some(BoundBoxStroke::Uniform(side)) => {
                let weight = side.weight.get();
                if !weight.is_finite() || weight <= 0.0 {
                    None
                } else if is_degenerate_uniform_stroke(weight, width, height) {
                    return Ok(None);
                } else {
                    Some(side)
                }
            }
        };

        // Condition (3): direct child is `BoundNode::Text`.
        let Some(child_id) = bound_box.child else {
            return Ok(None);
        };
        let Some(child_bound) = self.doc.node(child_id) else {
            return Err(F10Error::PptxEmitFailed {
                reason: format!("missing bound child node {child_id} during box->text check"),
            });
        };
        let BoundNode::Text(bound_text) = &child_bound.kind else {
            return Ok(None);
        };
        let Some(child_layout) = self.layout.node(child_id) else {
            return Err(F10Error::PptxEmitFailed {
                reason: format!("missing laid-out child node {child_id} during box->text check"),
            });
        };
        let LaidOutNodeKind::Text(paragraph) = &child_layout.kind else {
            return Err(F10Error::PptxEmitFailed {
                reason: format!("layout kind mismatch for text child node {child_id}"),
            });
        };

        // Condition (4): horizontal alignment matches physical text alignment (with stretch guard).
        let physical_align = resolve_physical_align(bound_text.align, paragraph.is_rtl);
        let h_align_ok = match bound_box.align {
            Align::Stretch => {
                (child_layout.rect.width().get() - inner_rect.width().get()).abs()
                    < STRETCH_WIDTH_EPS_PT
                    || physical_align == PhysicalTextAlign::Left
            }
            Align::Start => physical_align == PhysicalTextAlign::Left,
            Align::Center => physical_align == PhysicalTextAlign::Center,
            Align::End => physical_align == PhysicalTextAlign::Right,
        };
        if !h_align_ok {
            return Ok(None);
        }

        // Condition (5): `roundRect` built-in text-rectangle inset compensation guardrail.
        let stroke_w = uniform_stroke.map_or(0.0_f64, |s| f64::from(s.weight.get()));
        let pad_l = f64::from(bound_box.padding.left.get()) + stroke_w;
        let pad_r = f64::from(bound_box.padding.right.get()) + stroke_w;
        let pad_t = f64::from(bound_box.padding.top.get()) + stroke_w;
        let pad_b = f64::from(bound_box.padding.bottom.get()) + stroke_w;
        let hidden = if clamped_radius > 0.0 {
            f64::from(clamped_radius) * (1.0 - FRAC_1_SQRT_2)
        } else {
            0.0
        };

        if clamped_radius > 0.0 {
            let h_centered = physical_align == PhysicalTextAlign::Center
                && (pad_l - pad_r).abs() < SYMMETRIC_PAD_EPS_PT;
            let v_centered =
                bound_box.valign == Align::Center && (pad_t - pad_b).abs() < SYMMETRIC_PAD_EPS_PT;

            if (pad_l + ROUND_RECT_PAD_EPS_PT < hidden || pad_r + ROUND_RECT_PAD_EPS_PT < hidden)
                && !(h_centered && paragraph.lines.len() <= 1)
            {
                return Ok(None);
            }
            if (pad_t + ROUND_RECT_PAD_EPS_PT < hidden || pad_b + ROUND_RECT_PAD_EPS_PT < hidden)
                && !v_centered
            {
                return Ok(None);
            }
        }

        let anchor = match bound_box.valign {
            Align::Start | Align::Stretch => "t",
            Align::Center => "ctr",
            Align::End => "b",
        };
        let l_ins_pt = (pad_l - hidden).max(0.0);
        let r_ins_pt = (pad_r - hidden).max(0.0);
        let b_ins_pt = (pad_b - hidden).max(0.0);
        let t_ins_base_pt = (pad_t - hidden).max(0.0);
        let t_ins_pt = if anchor == "t" {
            t_ins_base_pt + f64::from(paragraph.top_half_leading.get())
        } else {
            t_ins_base_pt
        };

        let effective_text_w = f64::from(width) - (l_ins_pt + hidden) - (r_ins_pt + hidden);
        let wrap = if should_disable_wrap(paragraph, effective_text_w) {
            "none"
        } else {
            "square"
        };

        Ok(Some(MergedBoxText {
            uniform_stroke,
            bound_text,
            paragraph,
            anchor,
            wrap,
            l_ins_pt,
            t_ins_pt,
            r_ins_pt,
            b_ins_pt,
        }))
    }

    fn try_rounded_clipped_box_image(
        &self,
        bound_box: &BoundBox,
        rect: Rect,
        inner_rect: Rect,
        clamped_radius: f32,
    ) -> Result<Option<RoundedBoxImage<'a>>, F10Error> {
        if !bound_box.clip || clamped_radius <= 0.0 {
            return Ok(None);
        }
        if bound_box.padding.top.get() != 0.0
            || bound_box.padding.right.get() != 0.0
            || bound_box.padding.bottom.get() != 0.0
            || bound_box.padding.left.get() != 0.0
        {
            return Ok(None);
        }

        let width = rect.width().get();
        let height = rect.height().get();
        let active_stroke = match bound_box.stroke {
            None => None,
            Some(BoundBoxStroke::PerSide(_)) => return Ok(None),
            Some(BoundBoxStroke::Uniform(side)) => {
                let weight = side.weight.get();
                if !weight.is_finite() || weight <= 0.0 {
                    None
                } else if is_degenerate_uniform_stroke(weight, width, height) {
                    return Ok(None);
                } else {
                    Some(side)
                }
            }
        };

        let Some(child_id) = bound_box.child else {
            return Ok(None);
        };
        let Some(child_bound) = self.doc.node(child_id) else {
            return Err(F10Error::PptxEmitFailed {
                reason: format!("missing bound child node {child_id} during box->image check"),
            });
        };
        let BoundNode::Image(bound_image) = &child_bound.kind else {
            return Ok(None);
        };
        let Some(child_layout) = self.layout.node(child_id) else {
            return Err(F10Error::PptxEmitFailed {
                reason: format!("missing laid-out child node {child_id} during box->image check"),
            });
        };
        let LaidOutNodeKind::Image { draw_rect } = child_layout.kind else {
            return Err(F10Error::PptxEmitFailed {
                reason: format!("layout kind mismatch for image child node {child_id}"),
            });
        };

        let painted_rect = match bound_image.fit {
            ImageFit::Cover => child_layout.rect,
            ImageFit::Contain | ImageFit::Fill => draw_rect,
        };
        if !rects_match(painted_rect, inner_rect, ROUNDED_IMAGE_RECT_EPS_PT) {
            return Ok(None);
        }

        let stroke_w = active_stroke.map_or(0.0_f32, |s| s.weight.get());
        let inner_radius = (clamped_radius - stroke_w).max(0.0);
        Ok(Some(RoundedBoxImage {
            active_stroke,
            child_id,
            bound_image,
            child_rect: child_layout.rect,
            draw_rect,
            inner_radius,
        }))
    }

    fn emit_merged_box_text(
        &mut self,
        w: &mut XmlWriter,
        fill: Option<&BoundFill>,
        merged: MergedBoxText<'a>,
        rect: Rect,
        clamped_radius: f32,
        effective_opacity: f64,
    ) -> Result<(), F10Error> {
        let shape_id = self.slide_ctx.next_shape_id()?;
        let id_str = shape_id.to_string();
        let name = format!("Shape {shape_id}");
        let width = rect.width().get();
        let height = rect.height().get();

        let l_ins = Emu::from_non_negative_pt_f64("lIns", merged.l_ins_pt)?.to_string();
        let t_ins = Emu::from_non_negative_pt_f64("tIns", merged.t_ins_pt)?.to_string();
        let r_ins = Emu::from_non_negative_pt_f64("rIns", merged.r_ins_pt)?.to_string();
        let b_ins = Emu::from_non_negative_pt_f64("bIns", merged.b_ins_pt)?.to_string();

        w.elem("p:sp", &[], |w| {
            w.elem("p:nvSpPr", &[], |w| {
                w.empty(
                    "p:cNvPr",
                    &[("id", id_str.as_str()), ("name", name.as_str())],
                )?;
                w.empty("p:cNvSpPr", &[])?;
                w.empty("p:nvPr", &[])
            })?;
            w.elem("p:spPr", &[], |w| {
                write_rect_xfrm(w, rect)?;
                write_rect_or_round_rect_geom(w, clamped_radius, width, height)?;
                match fill {
                    Some(bound_fill) => {
                        write_fill(w, bound_fill, width, height, effective_opacity)?
                    }
                    None => w.empty("a:noFill", &[])?,
                }
                match merged.uniform_stroke {
                    Some(side) => write_ln(w, side, effective_opacity, StrokeAlign::Inset),
                    None => write_no_ln(w),
                }
            })?;
            w.elem("p:txBody", &[], |w| {
                w.elem(
                    "a:bodyPr",
                    &[
                        ("wrap", merged.wrap),
                        ("lIns", l_ins.as_str()),
                        ("tIns", t_ins.as_str()),
                        ("rIns", r_ins.as_str()),
                        ("bIns", b_ins.as_str()),
                        ("anchor", merged.anchor),
                    ],
                    |w| w.empty("a:noAutofit", &[]),
                )?;
                w.empty("a:lstStyle", &[])?;
                let mut text_ctx = RichTextContext {
                    doc: self.doc,
                    fonts: self.fonts,
                    font_map: self.font_map,
                    slide_ctx: self.slide_ctx,
                    inherited_opacity: effective_opacity,
                };
                let spec = RichTextSpec {
                    runs: &merged.bound_text.runs,
                    links: &merged.bound_text.links,
                    base_style: merged.bound_text.base_style,
                    leading: merged.bound_text.leading,
                    align: merged.bound_text.align,
                    paragraph: merged.paragraph,
                };
                write_text_paragraphs(w, &mut text_ctx, &spec)
            })
        })
    }

    fn emit_box_shape(
        &mut self,
        w: &mut XmlWriter,
        rect: Rect,
        clamped_radius: f32,
        fill: Option<&BoundFill>,
        stroke: Option<BoundStrokeSide>,
        effective_opacity: f64,
    ) -> Result<(), F10Error> {
        let shape_id = self.slide_ctx.next_shape_id()?;
        let id_str = shape_id.to_string();
        let name = format!("Shape {shape_id}");
        let width = rect.width().get();
        let height = rect.height().get();

        w.elem("p:sp", &[], |w| {
            w.elem("p:nvSpPr", &[], |w| {
                w.empty(
                    "p:cNvPr",
                    &[("id", id_str.as_str()), ("name", name.as_str())],
                )?;
                w.empty("p:cNvSpPr", &[])?;
                w.empty("p:nvPr", &[])
            })?;
            w.elem("p:spPr", &[], |w| {
                write_rect_xfrm(w, rect)?;
                write_rect_or_round_rect_geom(w, clamped_radius, width, height)?;
                match fill {
                    Some(bound_fill) => {
                        write_fill(w, bound_fill, width, height, effective_opacity)?
                    }
                    None => w.empty("a:noFill", &[])?,
                }
                match stroke {
                    Some(side) => write_ln(w, side, effective_opacity, StrokeAlign::Inset),
                    None => write_no_ln(w),
                }
            })
        })
    }

    fn emit_solid_box_shape(
        &mut self,
        w: &mut XmlWriter,
        rect: Rect,
        clamped_radius: f32,
        color: Rgba,
        effective_opacity: f64,
    ) -> Result<(), F10Error> {
        let shape_id = self.slide_ctx.next_shape_id()?;
        let id_str = shape_id.to_string();
        let name = format!("Shape {shape_id}");
        let width = rect.width().get();
        let height = rect.height().get();

        w.elem("p:sp", &[], |w| {
            w.elem("p:nvSpPr", &[], |w| {
                w.empty(
                    "p:cNvPr",
                    &[("id", id_str.as_str()), ("name", name.as_str())],
                )?;
                w.empty("p:cNvSpPr", &[])?;
                w.empty("p:nvPr", &[])
            })?;
            w.elem("p:spPr", &[], |w| {
                write_rect_xfrm(w, rect)?;
                write_rect_or_round_rect_geom(w, clamped_radius, width, height)?;
                write_solid_fill(w, color, effective_opacity)?;
                write_no_ln(w)
            })
        })
    }

    fn emit_rule(
        &mut self,
        w: &mut XmlWriter,
        rule: &BoundRule,
        rect: Rect,
        inherited_opacity: f64,
    ) -> Result<(), F10Error> {
        if !rule.weight.is_positive() {
            return Ok(());
        }
        let x = f64::from(rect.x().get());
        let y = f64::from(rect.y().get());
        let wf = f64::from(rect.width().get());
        let hf = f64::from(rect.height().get());
        let side = BoundStrokeSide {
            weight: rule.weight,
            color: rule.color,
            style: rule.style,
        };
        let arrows = (rule.start_arrow, rule.end_arrow);
        match rule.direction {
            Direction::Horizontal => {
                if wf > 0.0 {
                    self.emit_connector_line(
                        w,
                        [x, y + hf * 0.5, wf, 0.0],
                        side,
                        arrows,
                        inherited_opacity,
                    )?;
                }
            }
            Direction::Vertical => {
                if hf > 0.0 {
                    self.emit_connector_line(
                        w,
                        [x + wf * 0.5, y, 0.0, hf],
                        side,
                        arrows,
                        inherited_opacity,
                    )?;
                }
            }
        }
        Ok(())
    }

    fn emit_connector_line(
        &mut self,
        w: &mut XmlWriter,
        geom_pt: [f64; 4],
        side: BoundStrokeSide,
        arrows: (ArrowHead, ArrowHead),
        inherited_opacity: f64,
    ) -> Result<(), F10Error> {
        let [x_pt, y_pt, cx_pt, cy_pt] = geom_pt;
        let (start_arrow, end_arrow) = arrows;
        let prst = if start_arrow.is_none() && end_arrow.is_none() {
            "line"
        } else {
            "straightConnector1"
        };
        let shape_id = self.slide_ctx.next_shape_id()?;
        let id_str = shape_id.to_string();
        let name = format!("Line {shape_id}");
        let x = Emu::from_pt_f64("line x", x_pt)?.to_string();
        let y = Emu::from_pt_f64("line y", y_pt)?.to_string();
        let cx = Emu::from_non_negative_pt_f64("line cx", cx_pt)?.to_string();
        let cy = Emu::from_non_negative_pt_f64("line cy", cy_pt)?.to_string();

        w.elem("p:cxnSp", &[], |w| {
            w.elem("p:nvCxnSpPr", &[], |w| {
                w.empty(
                    "p:cNvPr",
                    &[("id", id_str.as_str()), ("name", name.as_str())],
                )?;
                w.empty("p:cNvCxnSpPr", &[])?;
                w.empty("p:nvPr", &[])
            })?;
            w.elem("p:spPr", &[], |w| {
                w.elem("a:xfrm", &[], |w| {
                    w.empty("a:off", &[("x", x.as_str()), ("y", y.as_str())])?;
                    w.empty("a:ext", &[("cx", cx.as_str()), ("cy", cy.as_str())])
                })?;
                w.elem("a:prstGeom", &[("prst", prst)], |w| w.empty("a:avLst", &[]))?;
                write_ln_with_arrows(
                    w,
                    side,
                    inherited_opacity,
                    StrokeAlign::Center,
                    start_arrow,
                    end_arrow,
                )
            })
        })
    }

    fn emit_standalone_text(
        &mut self,
        w: &mut XmlWriter,
        bound_text: &BoundText,
        paragraph: &ShapedParagraph,
        rect: Rect,
        inherited_opacity: f64,
    ) -> Result<(), F10Error> {
        if paragraph.text.is_empty() {
            return Ok(());
        }

        let shape_id = self.slide_ctx.next_shape_id()?;
        let id_str = shape_id.to_string();
        let name = format!("TextBox {shape_id}");
        let t_ins = Emu::from_non_negative_pt("tIns", paragraph.top_half_leading)?.to_string();
        let wrap = if should_disable_wrap(paragraph, f64::from(rect.width().get())) {
            "none"
        } else {
            "square"
        };

        w.elem("p:sp", &[], |w| {
            w.elem("p:nvSpPr", &[], |w| {
                w.empty(
                    "p:cNvPr",
                    &[("id", id_str.as_str()), ("name", name.as_str())],
                )?;
                w.empty("p:cNvSpPr", &[("txBox", "1")])?;
                w.empty("p:nvPr", &[])
            })?;
            w.elem("p:spPr", &[], |w| {
                write_rect_xfrm(w, rect)?;
                w.elem("a:prstGeom", &[("prst", "rect")], |w| {
                    w.empty("a:avLst", &[])
                })?;
                w.empty("a:noFill", &[])?;
                write_no_ln(w)
            })?;
            w.elem("p:txBody", &[], |w| {
                w.elem(
                    "a:bodyPr",
                    &[
                        ("wrap", wrap),
                        ("lIns", "0"),
                        ("tIns", t_ins.as_str()),
                        ("rIns", "0"),
                        ("bIns", "0"),
                        ("anchor", "t"),
                    ],
                    |w| w.empty("a:noAutofit", &[]),
                )?;
                w.empty("a:lstStyle", &[])?;
                let mut text_ctx = RichTextContext {
                    doc: self.doc,
                    fonts: self.fonts,
                    font_map: self.font_map,
                    slide_ctx: self.slide_ctx,
                    inherited_opacity,
                };
                let spec = RichTextSpec {
                    runs: &bound_text.runs,
                    links: &bound_text.links,
                    base_style: bound_text.base_style,
                    leading: bound_text.leading,
                    align: bound_text.align,
                    paragraph,
                };
                write_text_paragraphs(w, &mut text_ctx, &spec)
            })
        })
    }

    fn emit_list(
        &mut self,
        w: &mut XmlWriter,
        node_id: NodeId,
        bound_list: &BoundList,
        laid_out_list: &LaidOutList,
        rect: Rect,
        inherited_opacity: f64,
    ) -> Result<(), F10Error> {
        if bound_list.items.is_empty() {
            return Ok(());
        }

        let mut bound_items = Vec::new();
        collect_bound_list_items(&bound_list.items, &mut bound_items);
        if bound_items.len() != laid_out_list.items.len() {
            return Err(F10Error::PptxEmitFailed {
                reason: format!(
                    "list item count mismatch for node {node_id}: bound has {} items, layout has {}",
                    bound_items.len(),
                    laid_out_list.items.len()
                ),
            });
        }

        let t_ins_pt = laid_out_list
            .items
            .iter()
            .find(|item| !item.paragraph.text.is_empty())
            .map_or(Pt::ZERO, |item| item.paragraph.top_half_leading);
        let t_ins = Emu::from_non_negative_pt("tIns", t_ins_pt)?.to_string();

        let max_depth = laid_out_list
            .items
            .iter()
            .map(|item| item.depth)
            .max()
            .unwrap_or(0);
        let leading_val = HundredthsPt::from_spacing_pt(bound_list.leading.get())?.to_string();
        let item_gap_val = HundredthsPt::from_spacing_pt(bound_list.item_gap.get())?.to_string();
        let indent_f64 = f64::from(bound_list.indent.get());
        let sub_indent_f64 = f64::from(bound_list.sub_indent.get());
        let indent_emu = Emu::from_text_indent_pt_f64(-indent_f64)?.to_string();

        let shape_id = self.slide_ctx.next_shape_id()?;
        let id_str = shape_id.to_string();
        let name = format!("TextBox {shape_id}");
        let total_items = bound_items.len();

        w.elem("p:sp", &[], |w| {
            w.elem("p:nvSpPr", &[], |w| {
                w.empty(
                    "p:cNvPr",
                    &[("id", id_str.as_str()), ("name", name.as_str())],
                )?;
                w.empty("p:cNvSpPr", &[("txBox", "1")])?;
                w.empty("p:nvPr", &[])
            })?;
            w.elem("p:spPr", &[], |w| {
                write_rect_xfrm(w, rect)?;
                w.elem("a:prstGeom", &[("prst", "rect")], |w| {
                    w.empty("a:avLst", &[])
                })?;
                w.empty("a:noFill", &[])?;
                write_no_ln(w)
            })?;
            w.elem("p:txBody", &[], |w| {
                w.elem(
                    "a:bodyPr",
                    &[
                        ("wrap", "square"),
                        ("lIns", "0"),
                        ("tIns", t_ins.as_str()),
                        ("rIns", "0"),
                        ("bIns", "0"),
                        ("anchor", "t"),
                    ],
                    |w| w.empty("a:noAutofit", &[]),
                )?;
                w.empty("a:lstStyle", &[])?;

                for (idx, (bound_item, laid_out_item)) in
                    bound_items.iter().zip(&laid_out_list.items).enumerate()
                {
                    let lvl_str = laid_out_item.depth.min(MAX_NATIVE_LIST_DEPTH).to_string();
                    let mar_l_pt = f64::from(laid_out_item.depth) * sub_indent_f64 + indent_f64;
                    let mar_l_str = Emu::from_text_margin_pt_f64(mar_l_pt)?.to_string();
                    let spc_aft = if idx + 1 < total_items {
                        item_gap_val.as_str()
                    } else {
                        "0"
                    };

                    let marker_emit = resolve_list_item_marker(
                        self.doc,
                        self.font_map,
                        node_id,
                        &bound_list.marker,
                        &laid_out_item.marker,
                        max_depth,
                    )?;

                    let prefix_owned = match &marker_emit {
                        ListMarkerEmit::PrefixFallback {
                            marker_paragraph, ..
                        } => Some(format!("{}\t", marker_paragraph.text)),
                        ListMarkerEmit::BulletChar { .. } | ListMarkerEmit::AutoNum { .. } => None,
                    };
                    let prefix = match &marker_emit {
                        ListMarkerEmit::PrefixFallback {
                            style,
                            marker_paragraph,
                        } => prefix_owned.as_deref().map(|text| PrefixRun {
                            text,
                            style: *style,
                            marker_paragraph,
                        }),
                        ListMarkerEmit::BulletChar { .. } | ListMarkerEmit::AutoNum { .. } => None,
                    };

                    let mut text_ctx = RichTextContext {
                        doc: self.doc,
                        fonts: self.fonts,
                        font_map: self.font_map,
                        slide_ctx: self.slide_ctx,
                        inherited_opacity,
                    };
                    let item_spec = RichTextSpec {
                        runs: &bound_item.runs,
                        links: &bound_item.links,
                        base_style: bound_list.base_style,
                        leading: bound_list.leading,
                        align: TextAlign::Start,
                        paragraph: &laid_out_item.paragraph,
                    };
                    write_paragraphs_with_ppr(
                        w,
                        &mut text_ctx,
                        &item_spec,
                        NewlineMode::LineBreak,
                        prefix,
                        |w| {
                            w.elem(
                                "a:pPr",
                                &[
                                    ("lvl", lvl_str.as_str()),
                                    ("marL", mar_l_str.as_str()),
                                    ("indent", indent_emu.as_str()),
                                    ("algn", "l"),
                                ],
                                |w| {
                                    w.elem("a:lnSpc", &[], |w| {
                                        w.empty("a:spcPts", &[("val", leading_val.as_str())])
                                    })?;
                                    w.elem("a:spcBef", &[], |w| {
                                        w.empty("a:spcPts", &[("val", "0")])
                                    })?;
                                    w.elem("a:spcAft", &[], |w| {
                                        w.empty("a:spcPts", &[("val", spc_aft)])
                                    })?;
                                    write_list_marker_ppr(w, &marker_emit, inherited_opacity)
                                },
                            )
                        },
                    )?;
                }
                Ok(())
            })
        })
    }
}

enum ListMarkerEmit<'a> {
    BulletChar {
        color: Rgba,
        size_pt: f32,
        typeface: &'a str,
        ch: &'static str,
    },
    AutoNum {
        color: Rgba,
        size_pt: f32,
        typeface: &'a str,
        scheme: &'static str,
        start_at: Option<u32>,
    },
    PrefixFallback {
        style: crate::compiler::bind::BoundRunStyle,
        marker_paragraph: &'a ShapedParagraph,
    },
}

fn resolve_list_item_marker<'a>(
    doc: &'a BoundDocument,
    font_map: &'a ValidatedFontMap,
    node_id: NodeId,
    bound_marker: &BoundListMarker,
    laid_out_marker: &'a LaidOutListMarker,
    max_depth: u32,
) -> Result<ListMarkerEmit<'a>, F10Error> {
    match (bound_marker, laid_out_marker) {
        (BoundListMarker::Disc { size, color }, LaidOutListMarker::Disc { .. }) => {
            Ok(ListMarkerEmit::BulletChar {
                color: *color,
                size_pt: size.get() * 3.0,
                typeface: "Arial",
                ch: "\u{2022}",
            })
        }
        (BoundListMarker::Square { size, color }, LaidOutListMarker::Square { .. }) => {
            Ok(ListMarkerEmit::BulletChar {
                color: *color,
                size_pt: size.get() * 3.2,
                typeface: "Arial",
                ch: "\u{25AA}",
            })
        }
        (BoundListMarker::Dash { width, color, .. }, LaidOutListMarker::Dash { .. }) => {
            Ok(ListMarkerEmit::BulletChar {
                color: *color,
                size_pt: width.get() * 1.75,
                typeface: "Arial",
                ch: "\u{2013}",
            })
        }
        (
            BoundListMarker::Number {
                start,
                suffix,
                style,
                ..
            },
            LaidOutListMarker::Number { paragraph, .. },
        ) => {
            let scheme = match suffix.as_str() {
                "." => Some("arabicPeriod"),
                ")" => Some("arabicParenR"),
                _ => None,
            };
            if max_depth <= MAX_NATIVE_LIST_DEPTH
                && start.get() <= MAX_NATIVE_START_AT
                && let Some(auto_scheme) = scheme
            {
                let typeface = resolve_stack_primary_family(doc, style.font_stack, font_map)?;
                Ok(ListMarkerEmit::AutoNum {
                    color: style.color,
                    size_pt: style.size.get(),
                    typeface,
                    scheme: auto_scheme,
                    start_at: (start.get() != 1).then_some(start.get()),
                })
            } else {
                Ok(ListMarkerEmit::PrefixFallback {
                    style: *style,
                    marker_paragraph: paragraph,
                })
            }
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
        ) => Err(F10Error::PptxEmitFailed {
            reason: format!("list marker kind mismatch for node {node_id}"),
        }),
    }
}

/// Writes `<a:pPr>` bullet children in strict ECMA-376 XSD order:
/// `buClr -> buSzPts -> buFont -> buChar | buAutoNum | buNone`.
fn write_list_marker_ppr(
    w: &mut XmlWriter,
    marker: &ListMarkerEmit<'_>,
    inherited_opacity: f64,
) -> Result<(), F10Error> {
    match marker {
        ListMarkerEmit::BulletChar {
            color,
            size_pt,
            typeface,
            ch,
        } => {
            let sz_val = HundredthsPt::from_font_size_pt(*size_pt)?.to_string();
            w.elem("a:buClr", &[], |w| {
                write_srgb_clr(w, *color, inherited_opacity)
            })?;
            w.empty("a:buSzPts", &[("val", sz_val.as_str())])?;
            w.empty("a:buFont", &[("typeface", *typeface)])?;
            w.empty("a:buChar", &[("char", *ch)])
        }
        ListMarkerEmit::AutoNum {
            color,
            size_pt,
            typeface,
            scheme,
            start_at,
        } => {
            let sz_val = HundredthsPt::from_font_size_pt(*size_pt)?.to_string();
            w.elem("a:buClr", &[], |w| {
                write_srgb_clr(w, *color, inherited_opacity)
            })?;
            w.empty("a:buSzPts", &[("val", sz_val.as_str())])?;
            w.empty("a:buFont", &[("typeface", *typeface)])?;
            if let Some(start) = start_at {
                let start_str = start.to_string();
                w.empty(
                    "a:buAutoNum",
                    &[("type", *scheme), ("startAt", start_str.as_str())],
                )
            } else {
                w.empty("a:buAutoNum", &[("type", *scheme)])
            }
        }
        ListMarkerEmit::PrefixFallback { .. } => w.empty("a:buNone", &[]),
    }
}

/// Disables PowerPoint word-wrapping (`wrap="none"`) when `paragraph` never soft-wrapped
/// (every shaped line comes from an explicit `\n` break, matching `<a:p>` count) and horizontal
/// headroom is below `max(4pt, 8% of paragraph width)` so slight fallback-font growth cannot
/// trigger an unexpected wrap.
fn should_disable_wrap(paragraph: &ShapedParagraph, effective_text_w: f64) -> bool {
    let explicit_paragraphs = paragraph.text.bytes().filter(|&b| b == b'\n').count() + 1;
    if paragraph.lines.len() > explicit_paragraphs {
        return false;
    }
    let text_w = f64::from(paragraph.width.get());
    let threshold = ANTI_WRAP_MIN_SLACK_PT.max(text_w * ANTI_WRAP_SLACK_RATIO);
    (effective_text_w - text_w) < threshold
}

fn rects_match(a: Rect, b: Rect, eps: f32) -> bool {
    (a.x().get() - b.x().get()).abs() <= eps
        && (a.y().get() - b.y().get()).abs() <= eps
        && (a.width().get() - b.width().get()).abs() <= eps
        && (a.height().get() - b.height().get()).abs() <= eps
}

/// Drops consecutive coincident EMU points and merges strictly forward collinear EMU triples
/// using exact `i128` cross/dot products so flat sub-EMU bends emit `straightConnector1`.
fn collapse_emu_polyline(mut pts: Vec<(i64, i64)>) -> Vec<(i64, i64)> {
    pts.dedup();
    let mut collapsed: Vec<(i64, i64)> = Vec::with_capacity(pts.len());
    for pt in pts {
        while let [.., a, b] = collapsed.as_slice() {
            let v1x = i128::from(b.0) - i128::from(a.0);
            let v1y = i128::from(b.1) - i128::from(a.1);
            let v2x = i128::from(pt.0) - i128::from(b.0);
            let v2y = i128::from(pt.1) - i128::from(b.1);
            let cross = v1x * v2y - v1y * v2x;
            let dot = v1x * v2x + v1y * v2y;
            if cross == 0 && dot > 0 {
                collapsed.pop();
            } else {
                break;
            }
        }
        collapsed.push(pt);
    }
    collapsed
}
