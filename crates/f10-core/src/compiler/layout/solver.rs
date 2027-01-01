//! Unified single-pass `measure` -> `place` layout solver.

use std::num::NonZeroU32;

use crate::charts::{ChartClipState, ChartCompactMode, ChartScene, ChartViewport, render_chart};
use crate::compiler::bind::table::BoundTable;
use crate::compiler::bind::{
    BoundBox, BoundChart, BoundDocument, BoundImage, BoundIndexedNode, BoundNode, BoundPage,
    BoundRule, BoundRunStyle, BoundText, BoundTextRun, FontStackId,
};
use crate::compiler::ingest::ValidatedFlexItem;
use crate::compiler::layout::diagram::resolve_page_diagrams;
use crate::compiler::layout::table::{LaidOutTable, TableNodeMeta, solve_table};
use crate::compiler::layout::{
    AxisConstraint, BoxConstraints, LaidOutDiagram, LaidOutDocument, LaidOutGrid, LaidOutList,
    LaidOutNode, LaidOutNodeKind, LaidOutPage, LayoutOutput,
};
use crate::diagnostic::{Diagnostic, DiagnosticCode, Severity, sort_diagnostics};
use crate::error::F10Error;
use crate::fonts::FontSet;
use crate::geometry::{Point, Pt, Rect, Size, format_pt_f64};
use crate::id::NodeId;
use crate::spec::{Align, Direction, ImageFit, Justify};
use crate::text::{
    MissingGlyph, ParagraphSpec, ShapedParagraph, ShapingRun, ShapingRunStyle, TextShaper,
    TextWidthConstraint, format_missing_glyphs_message,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Axis {
    Horizontal,
    Vertical,
}

impl Axis {
    pub(super) const fn as_str(self) -> &'static str {
        match self {
            Self::Horizontal => "horizontal",
            Self::Vertical => "vertical",
        }
    }

    const fn other(self) -> Self {
        match self {
            Self::Horizontal => Self::Vertical,
            Self::Vertical => Self::Horizontal,
        }
    }

    const fn to_unbounded(self) -> UnboundedAxis {
        match self {
            Self::Horizontal => UnboundedAxis::Horizontal,
            Self::Vertical => UnboundedAxis::Vertical,
        }
    }

    const fn constraint(self, constraints: BoxConstraints) -> AxisConstraint {
        match self {
            Self::Horizontal => constraints.width,
            Self::Vertical => constraints.height,
        }
    }

    const fn size_component(self, size: Size) -> Pt {
        match self {
            Self::Horizontal => size.width(),
            Self::Vertical => size.height(),
        }
    }

    const fn make_constraints(self, main: AxisConstraint, cross: AxisConstraint) -> BoxConstraints {
        match self {
            Self::Horizontal => BoxConstraints {
                width: main,
                height: cross,
            },
            Self::Vertical => BoxConstraints {
                width: cross,
                height: main,
            },
        }
    }

    fn make_size(self, main: Pt, cross: Pt) -> Size {
        match self {
            Self::Horizontal => size_non_neg(main, cross),
            Self::Vertical => size_non_neg(cross, main),
        }
    }

    const fn make_offset(self, main: Pt, cross: Pt) -> (Pt, Pt) {
        match self {
            Self::Horizontal => (main, cross),
            Self::Vertical => (cross, main),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum UnboundedAxis {
    Horizontal,
    Vertical,
    Both,
}

impl UnboundedAxis {
    const fn as_str(self) -> &'static str {
        match self {
            Self::Horizontal => "horizontal",
            Self::Vertical => "vertical",
            Self::Both => "both",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum UnboundedNodeKind {
    Box,
    Stack,
    Row,
    Grid,
    Layer,
    Table,
    Image,
    Chart,
    Rule,
}

impl UnboundedNodeKind {
    const fn as_str(self) -> &'static str {
        match self {
            Self::Box => "box",
            Self::Stack => "stack",
            Self::Row => "row",
            Self::Grid => "grid",
            Self::Layer => "layer",
            Self::Table => "table",
            Self::Image => "image",
            Self::Chart => "chart",
            Self::Rule => "rule",
        }
    }
}

pub(super) struct MeasuredNode {
    pub(super) id: NodeId,
    pub(super) size: Size,
    pub(super) content_size: Size,
    pub(super) kind: MeasuredNodeKind,
}

pub(super) enum MeasuredNodeKind {
    Box {
        inset_left: Pt,
        inset_top: Pt,
        inset_right: Pt,
        inset_bottom: Pt,
        inner_size: Size,
        align: Align,
        valign: Align,
        child: Option<Box<PositionedChild>>,
    },
    Stack {
        children: Vec<PositionedChild>,
    },
    Row {
        children: Vec<PositionedChild>,
    },
    Grid {
        grid: LaidOutGrid,
        children: Vec<PositionedChild>,
    },
    Layer {
        children: Vec<PositionedChild>,
    },
    Diagram {
        child: Box<MeasuredNode>,
    },
    Text(ShapedParagraph),
    List(LaidOutList),
    Table(LaidOutTable),
    Image {
        fit: ImageFit,
        natural_width: f64,
        natural_height: f64,
    },
    Chart(Box<ChartScene>),
    Rule,
}

pub(super) struct PositionedChild {
    pub(super) dx: Pt,
    pub(super) dy: Pt,
    pub(super) node: MeasuredNode,
}

struct BoxAxisRequest {
    axis: Axis,
    desired_f64: Option<f64>,
    eff_parent: AxisConstraint,
    insets_f64: f64,
    align: Align,
    child_is_explicit: bool,
}

struct BoxAxisPre {
    outer: Option<Pt>,
    child_constraint: AxisConstraint,
}

struct FlexContainerInput<'a> {
    main_axis: Axis,
    gap: Pt,
    cross_align: Align,
    justify: Justify,
    children: &'a [ValidatedFlexItem],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CrossStretchMode {
    Standard,
    AutoCrossStretch,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum CrossRuleDeferral {
    Immediate,
    DeferredToContainerCross,
}

struct MeasuredFlexChild {
    measured: MeasuredNode,
    slot_main: Pt,
    cross_constraint: AxisConstraint,
    cross_rule: CrossRuleDeferral,
}

pub(super) struct PageSolver<'a> {
    pub(super) doc: &'a BoundDocument,
    pub(super) shaper: &'a TextShaper<'a>,
    pub(super) font_stacks: &'a [Vec<&'a str>],
    page_number: Option<NonZeroU32>,
    page_id: Option<&'a str>,
    diagnostics: Vec<Diagnostic>,
    fatal_error: Option<F10Error>,
}

pub(super) fn layout_document(
    doc: &BoundDocument,
    fonts: &FontSet,
) -> Result<LayoutOutput, F10Error> {
    let shaper = TextShaper::new(fonts);
    let font_stacks: Vec<Vec<&str>> = doc
        .font_stacks()
        .iter()
        .map(|stack| {
            stack
                .families
                .iter()
                .map(|family| family.canonical_name.as_str())
                .collect()
        })
        .collect();

    let mut pages = Vec::with_capacity(doc.pages.len());
    let mut placed: Vec<Option<LaidOutNode>> = vec![None; doc.node_count()];
    let mut diagnostics = Vec::new();

    for (page_index, page) in doc.pages.iter().enumerate() {
        let (laid_out_page, page_diags) =
            layout_page(doc, page_index, page, &shaper, &font_stacks, &mut placed)?;
        pages.push(laid_out_page);
        diagnostics.extend(page_diags);
    }

    let nodes = placed
        .into_iter()
        .enumerate()
        .map(|(idx, slot)| {
            slot.unwrap_or_else(|| {
                let fallback_id = doc
                    .nodes()
                    .get(idx)
                    .map_or_else(|| NodeId::new(u32::try_from(idx).unwrap_or(0)), |n| n.id);
                LaidOutNode {
                    id: fallback_id,
                    rect: Rect::from_origin_size(
                        Point {
                            x: Pt::ZERO,
                            y: Pt::ZERO,
                        },
                        Size::ZERO,
                    ),
                    content_size: Size::ZERO,
                    kind: LaidOutNodeKind::Rule,
                }
            })
        })
        .collect();

    sort_diagnostics(&mut diagnostics);

    Ok(LayoutOutput {
        layout: LaidOutDocument::new(pages, nodes),
        diagnostics,
    })
}

fn layout_page(
    doc: &BoundDocument,
    page_index: usize,
    page: &BoundPage,
    shaper: &TextShaper<'_>,
    font_stacks: &[Vec<&str>],
    placed: &mut [Option<LaidOutNode>],
) -> Result<(LaidOutPage, Vec<Diagnostic>), F10Error> {
    let laid_out_page = LaidOutPage {
        page_index,
        size: page.size,
        root: page.root,
    };

    let Some(root_id) = page.root else {
        return Ok((laid_out_page, Vec::new()));
    };
    let Some(root_node) = doc.node(root_id) else {
        return Ok((laid_out_page, Vec::new()));
    };

    let page_number = u32::try_from(page_index + 1).ok().and_then(NonZeroU32::new);
    let mut solver = PageSolver {
        doc,
        shaper,
        font_stacks,
        page_number,
        page_id: page.id.as_ref().map(|id| id.as_str()),
        diagnostics: Vec::new(),
        fatal_error: None,
    };

    let root_constraints = BoxConstraints {
        width: stretch_axis_constraint(
            &root_node.kind,
            Axis::Horizontal,
            page.size.width(),
            Align::Stretch,
        ),
        height: stretch_axis_constraint(
            &root_node.kind,
            Axis::Vertical,
            page.size.height(),
            Align::Stretch,
        ),
    };

    let measured_root = solver.measure_node(root_id, root_constraints);
    if let Some(err) = solver.fatal_error {
        return Err(err);
    }
    place_node(
        measured_root,
        Point {
            x: Pt::ZERO,
            y: Pt::ZERO,
        },
        placed,
    );
    resolve_page_diagrams(&mut solver, page_index, placed);
    if let Some(err) = solver.fatal_error {
        return Err(err);
    }

    Ok((laid_out_page, solver.diagnostics))
}

impl<'a> PageSolver<'a> {
    pub(super) const fn has_fatal_error(&self) -> bool {
        self.fatal_error.is_some()
    }

    fn ancestor_label(&self, node: &BoundIndexedNode) -> Option<&'a str> {
        if node.label.is_some() {
            None
        } else {
            self.doc.nearest_ancestor_label(node.id)
        }
    }

    pub(super) fn emit_diagnostic(
        &mut self,
        node: &BoundIndexedNode,
        code: DiagnosticCode,
        message: String,
    ) {
        let ancestor_label = self.ancestor_label(node).map(str::to_owned);
        self.diagnostics.push(Diagnostic {
            code,
            severity: Severity::Error,
            page: self.page_number,
            page_id: self.page_id.map(str::to_owned),
            node_id: Some(node.id),
            ast_path: Some(node.ast_path.clone()),
            label: node.label.clone(),
            ancestor_label,
            message,
        });
    }

    pub(super) fn emit_warning(
        &mut self,
        node: &BoundIndexedNode,
        code: DiagnosticCode,
        message: String,
    ) {
        let ancestor_label = self.ancestor_label(node).map(str::to_owned);
        self.diagnostics.push(Diagnostic {
            code,
            severity: Severity::Warning,
            page: self.page_number,
            page_id: self.page_id.map(str::to_owned),
            node_id: Some(node.id),
            ast_path: Some(node.ast_path.clone()),
            label: node.label.clone(),
            ancestor_label,
            message,
        });
    }

    pub(super) fn emit_connector_collision(
        &mut self,
        diagram_node: &BoundIndexedNode,
        connector_index: usize,
        message: String,
    ) {
        let ancestor_label = self.ancestor_label(diagram_node).map(str::to_owned);
        self.diagnostics.push(Diagnostic {
            code: DiagnosticCode::ConnectorCollision,
            severity: Severity::Warning,
            page: self.page_number,
            page_id: self.page_id.map(str::to_owned),
            node_id: Some(diagram_node.id),
            ast_path: Some(format!(
                "{}.connectors[{connector_index}]",
                diagram_node.ast_path
            )),
            label: diagram_node.label.clone(),
            ancestor_label,
            message,
        });
    }

    pub(super) fn emit_overflow(&mut self, node: &BoundIndexedNode, axis: Axis, excess_f64: f64) {
        if !excess_f64.is_finite() || excess_f64 <= 0.0 {
            return;
        }
        let message = format_overflow_message(axis, excess_f64);
        self.emit_diagnostic(node, DiagnosticCode::Overflow, message);
    }

    pub(super) fn emit_connector_overflow(
        &mut self,
        diagram_node: &BoundIndexedNode,
        connector_index: usize,
        axis: Axis,
        excess_f64: f64,
    ) {
        if !excess_f64.is_finite() || excess_f64 <= 0.0 {
            return;
        }
        let ancestor_label = self.ancestor_label(diagram_node).map(str::to_owned);
        self.diagnostics.push(Diagnostic {
            code: DiagnosticCode::Overflow,
            severity: Severity::Error,
            page: self.page_number,
            page_id: self.page_id.map(str::to_owned),
            node_id: Some(diagram_node.id),
            ast_path: Some(format!(
                "{}.connectors[{connector_index}]",
                diagram_node.ast_path
            )),
            label: diagram_node.label.clone(),
            ancestor_label,
            message: format_overflow_message(axis, excess_f64),
        });
    }

    fn emit_text_vertical_overflow(
        &mut self,
        node: &BoundIndexedNode,
        excess_f64: f64,
        leading: Pt,
    ) {
        if !excess_f64.is_finite() || excess_f64 <= 0.0 {
            return;
        }
        let message = if leading.is_positive() {
            let approx_lines = (excess_f64 / f64::from(leading.get())).ceil().max(1.0) as u64;
            let unit = if approx_lines == 1 { "line" } else { "lines" };
            format!(
                "{} (~{approx_lines} {unit})",
                format_overflow_message(Axis::Vertical, excess_f64),
            )
        } else {
            format_overflow_message(Axis::Vertical, excess_f64)
        };
        self.emit_diagnostic(node, DiagnosticCode::Overflow, message);
    }

    pub(super) fn emit_unbounded(
        &mut self,
        node: &BoundIndexedNode,
        axis: UnboundedAxis,
        node_kind: UnboundedNodeKind,
        reason: &str,
    ) {
        let message = format_unbounded_message(axis, node_kind, reason);
        self.emit_diagnostic(node, DiagnosticCode::UnboundedSize, message);
    }

    pub(super) fn emit_missing_glyphs(
        &mut self,
        node: &BoundIndexedNode,
        missing: &[MissingGlyph],
    ) {
        let Some(message) = format_missing_glyphs_message(missing) else {
            return;
        };
        self.emit_diagnostic(node, DiagnosticCode::MissingGlyph, message);
    }

    pub(super) fn measure_node(&mut self, id: NodeId, constraints: BoxConstraints) -> MeasuredNode {
        let Some(node) = self.doc.node(id) else {
            return MeasuredNode {
                id,
                size: Size::ZERO,
                content_size: Size::ZERO,
                kind: MeasuredNodeKind::Rule,
            };
        };

        match &node.kind {
            BoundNode::Box(bound_box) => self.measure_box(node, bound_box, constraints),
            BoundNode::Stack(stack) => self.measure_flex_container(
                node,
                FlexContainerInput {
                    main_axis: Axis::Vertical,
                    gap: stack.gap,
                    cross_align: stack.align,
                    justify: stack.justify,
                    children: &stack.children,
                },
                constraints,
            ),
            BoundNode::Row(row) => self.measure_flex_container(
                node,
                FlexContainerInput {
                    main_axis: Axis::Horizontal,
                    gap: row.gap,
                    cross_align: row.valign,
                    justify: row.justify,
                    children: &row.children,
                },
                constraints,
            ),
            BoundNode::Grid(grid) => self.measure_grid(node, grid, constraints),
            BoundNode::Layer(layer) => self.measure_layer(node, layer, constraints),
            BoundNode::Diagram(diagram) => {
                let child = self.measure_node(diagram.child, constraints);
                let size = child.size;
                let content_size = child.content_size;
                MeasuredNode {
                    id: node.id,
                    size,
                    content_size,
                    kind: MeasuredNodeKind::Diagram {
                        child: Box::new(child),
                    },
                }
            }
            BoundNode::Text(bound_text) => self.measure_text(node, bound_text, constraints),
            BoundNode::List(bound_list) => self.measure_list(node, bound_list, constraints),
            BoundNode::Table(bound_table) => self.measure_table(node, bound_table, constraints),
            BoundNode::Image(bound_image) => self.measure_image(node, bound_image, constraints),
            BoundNode::Chart(bound_chart) => self.measure_chart(node, bound_chart, constraints),
            BoundNode::Rule(bound_rule) => self.measure_rule(node, bound_rule, constraints),
        }
    }

    fn measure_box(
        &mut self,
        node: &BoundIndexedNode,
        b: &BoundBox,
        constraints: BoxConstraints,
    ) -> MeasuredNode {
        let (stroke_top, stroke_right, stroke_bottom, stroke_left) = b.stroke_weights();

        let inset_top = pt_add_non_neg(b.padding.top, stroke_top);
        let inset_right = pt_add_non_neg(b.padding.right, stroke_right);
        let inset_bottom = pt_add_non_neg(b.padding.bottom, stroke_bottom);
        let inset_left = pt_add_non_neg(b.padding.left, stroke_left);
        let (insets_w_f64, insets_h_f64) = b.insets_f64();

        let eff_parent_w = match b.max_width {
            Some(limit) => constraints.width.cap_max(limit),
            None => constraints.width,
        };
        let eff_parent_h = constraints.height;

        let (desired_w_f64, desired_h_f64) =
            self.resolve_box_desired_size(node, b, eff_parent_w, eff_parent_h);

        let child_node = b.child.and_then(|child_id| self.doc.node(child_id));
        let child_explicit_w =
            child_node.is_some_and(|child| is_explicitly_sized(&child.kind, Axis::Horizontal));
        let child_explicit_h =
            child_node.is_some_and(|child| is_explicitly_sized(&child.kind, Axis::Vertical));

        let pre_w = self.resolve_box_axis_pre(
            node,
            BoxAxisRequest {
                axis: Axis::Horizontal,
                desired_f64: desired_w_f64,
                eff_parent: eff_parent_w,
                insets_f64: insets_w_f64,
                align: b.align,
                child_is_explicit: child_explicit_w,
            },
        );
        let pre_h = self.resolve_box_axis_pre(
            node,
            BoxAxisRequest {
                axis: Axis::Vertical,
                desired_f64: desired_h_f64,
                eff_parent: eff_parent_h,
                insets_f64: insets_h_f64,
                align: b.valign,
                child_is_explicit: child_explicit_h,
            },
        );

        let measured_child = b.child.map(|child_id| {
            self.measure_node(
                child_id,
                BoxConstraints {
                    width: pre_w.child_constraint,
                    height: pre_h.child_constraint,
                },
            )
        });

        let (child_alloc_w, child_alloc_h, child_content_w, child_content_h) = match &measured_child
        {
            Some(child) => (
                clamp_to_constraint(child.size.width(), pre_w.child_constraint),
                clamp_to_constraint(child.size.height(), pre_h.child_constraint),
                child.content_size.width(),
                child.content_size.height(),
            ),
            None => (Pt::ZERO, Pt::ZERO, Pt::ZERO, Pt::ZERO),
        };

        let outer_w =
            resolve_box_axis_final(pre_w.outer, eff_parent_w, insets_w_f64, child_alloc_w);
        let outer_h =
            resolve_box_axis_final(pre_h.outer, eff_parent_h, insets_h_f64, child_alloc_h);
        let inner_w = Pt::non_negative_from_f64_saturated(f64::from(outer_w.get()) - insets_w_f64);
        let inner_h = Pt::non_negative_from_f64_saturated(f64::from(outer_h.get()) - insets_h_f64);

        let raw_content_w =
            (insets_w_f64 + f64::from(child_content_w.get())).max(desired_w_f64.unwrap_or(0.0));
        let raw_content_h =
            (insets_h_f64 + f64::from(child_content_h.get())).max(desired_h_f64.unwrap_or(0.0));
        let (content_w, content_h) = if b.is_painted_leaf() {
            (
                Pt::non_negative_from_f64_saturated(raw_content_w.max(f64::from(outer_w.get()))),
                Pt::non_negative_from_f64_saturated(raw_content_h.max(f64::from(outer_h.get()))),
            )
        } else {
            (
                Pt::non_negative_from_f64_saturated(raw_content_w),
                Pt::non_negative_from_f64_saturated(raw_content_h),
            )
        };

        let positioned_child = measured_child.map(|child| {
            let dx = pt_add_coord(
                inset_left,
                align_offset(b.align, inner_w, child.size.width()),
            );
            let dy = pt_add_coord(
                inset_top,
                align_offset(b.valign, inner_h, child.size.height()),
            );
            Box::new(PositionedChild {
                dx,
                dy,
                node: child,
            })
        });

        MeasuredNode {
            id: node.id,
            size: size_non_neg(outer_w, outer_h),
            content_size: size_non_neg(content_w, content_h),
            kind: MeasuredNodeKind::Box {
                inset_left,
                inset_top,
                inset_right,
                inset_bottom,
                inner_size: size_non_neg(inner_w, inner_h),
                align: b.align,
                valign: b.valign,
                child: positioned_child,
            },
        }
    }

    fn resolve_box_desired_size(
        &mut self,
        node: &BoundIndexedNode,
        b: &BoundBox,
        eff_parent_w: AxisConstraint,
        eff_parent_h: AxisConstraint,
    ) -> (Option<f64>, Option<f64>) {
        let Some(ratio) = b.aspect else {
            return (
                b.width.map(|w| f64::from(w.get())),
                b.height.map(|h| f64::from(h.get())),
            );
        };
        let ratio_f64 = f64::from(ratio);

        match (b.width, b.height) {
            (Some(w), None) => {
                let w_f64 = f64::from(w.get());
                (Some(w_f64), Some(w_f64 / ratio_f64))
            }
            (None, Some(h)) => {
                let h_f64 = f64::from(h.get());
                (Some(h_f64 * ratio_f64), Some(h_f64))
            }
            (None, None) => match (eff_parent_w.max_bound(), eff_parent_h.max_bound()) {
                (Some(max_w), Some(max_h)) => {
                    let max_w_f64 = f64::from(max_w.get());
                    let max_h_f64 = f64::from(max_h.get());
                    let h_from_w = max_w_f64 / ratio_f64;
                    if h_from_w <= max_h_f64 {
                        (Some(max_w_f64), Some(h_from_w.min(max_h_f64)))
                    } else {
                        (
                            Some((max_h_f64 * ratio_f64).min(max_w_f64)),
                            Some(max_h_f64),
                        )
                    }
                }
                (Some(max_w), None) => {
                    let max_w_f64 = f64::from(max_w.get());
                    (Some(max_w_f64), Some(max_w_f64 / ratio_f64))
                }
                (None, Some(max_h)) => {
                    let max_h_f64 = f64::from(max_h.get());
                    (Some(max_h_f64 * ratio_f64), Some(max_h_f64))
                }
                (None, None) => {
                    self.emit_unbounded(
                        node,
                        UnboundedAxis::Both,
                        UnboundedNodeKind::Box,
                        "aspect requires at least one bounded axis",
                    );
                    (None, None)
                }
            },
            (Some(w), Some(h)) => (Some(f64::from(w.get())), Some(f64::from(h.get()))),
        }
    }

    fn resolve_box_axis_pre(&mut self, node: &BoundIndexedNode, req: BoxAxisRequest) -> BoxAxisPre {
        if let Some(outer_f64) = req.desired_f64 {
            let outer = Pt::non_negative_from_f64_saturated(outer_f64);
            if let Some(max_p) = req.eff_parent.max_bound() {
                let max_p_f64 = f64::from(max_p.get());
                if outer_f64 > max_p_f64 {
                    self.emit_overflow(
                        node,
                        req.axis,
                        displayed_overflow_excess(outer, max_p, outer_f64 - max_p_f64),
                    );
                }
            }
            if req.insets_f64 > outer_f64 {
                self.emit_overflow(
                    node,
                    req.axis,
                    displayed_overflow_excess(
                        Pt::non_negative_from_f64_saturated(req.insets_f64),
                        outer,
                        req.insets_f64 - outer_f64,
                    ),
                );
            }
            let inner_avail =
                Pt::non_negative_from_f64_saturated(f64::from(outer.get()) - req.insets_f64);
            let child_constraint = if req.align == Align::Stretch && !req.child_is_explicit {
                AxisConstraint::Tight(inner_avail)
            } else {
                AxisConstraint::Loose(inner_avail)
            };
            return BoxAxisPre {
                outer: Some(outer),
                child_constraint,
            };
        }

        match req.eff_parent {
            AxisConstraint::Tight(outer) => {
                let outer_f64 = f64::from(outer.get());
                if req.insets_f64 > outer_f64 {
                    self.emit_overflow(
                        node,
                        req.axis,
                        displayed_overflow_excess(
                            Pt::non_negative_from_f64_saturated(req.insets_f64),
                            outer,
                            req.insets_f64 - outer_f64,
                        ),
                    );
                }
                let inner_avail = Pt::non_negative_from_f64_saturated(outer_f64 - req.insets_f64);
                let child_constraint = if req.align == Align::Stretch && !req.child_is_explicit {
                    AxisConstraint::Tight(inner_avail)
                } else {
                    AxisConstraint::Loose(inner_avail)
                };
                BoxAxisPre {
                    outer: Some(outer),
                    child_constraint,
                }
            }
            AxisConstraint::Loose(max_p) => {
                let max_p_f64 = f64::from(max_p.get());
                if req.insets_f64 > max_p_f64 {
                    self.emit_overflow(
                        node,
                        req.axis,
                        displayed_overflow_excess(
                            Pt::non_negative_from_f64_saturated(req.insets_f64),
                            max_p,
                            req.insets_f64 - max_p_f64,
                        ),
                    );
                }
                let inner_avail = Pt::non_negative_from_f64_saturated(max_p_f64 - req.insets_f64);
                BoxAxisPre {
                    outer: None,
                    child_constraint: AxisConstraint::Loose(inner_avail),
                }
            }
            AxisConstraint::Unbounded => BoxAxisPre {
                outer: None,
                child_constraint: AxisConstraint::Unbounded,
            },
        }
    }

    fn measure_flex_container(
        &mut self,
        node: &BoundIndexedNode,
        input: FlexContainerInput<'_>,
        constraints: BoxConstraints,
    ) -> MeasuredNode {
        let FlexContainerInput {
            main_axis,
            gap,
            cross_align,
            justify,
            children,
        } = input;
        let cross_axis = main_axis.other();
        let main_c = main_axis.constraint(constraints);
        let cross_c = cross_axis.constraint(constraints);

        let has_flex = children.iter().any(|item| item.size.is_flexible());

        let mut treat_flex_as_auto = false;
        let mut effective_justify = justify;

        if main_c == AxisConstraint::Unbounded {
            let reason = match (has_flex, justify != Justify::Start) {
                (true, true) => {
                    Some("flex children and non-start justify require a bounded main axis")
                }
                (true, false) => Some("flex children require a bounded main axis"),
                (false, true) => Some("non-start justify requires a bounded main axis"),
                (false, false) => None,
            };
            if let Some(reason) = reason {
                let node_kind = match main_axis {
                    Axis::Vertical => UnboundedNodeKind::Stack,
                    Axis::Horizontal => UnboundedNodeKind::Row,
                };
                self.emit_unbounded(node, main_axis.to_unbounded(), node_kind, reason);
                treat_flex_as_auto = true;
                effective_justify = Justify::Start;
            }
        }

        let cross_stretch_mode = match (cross_align, cross_c) {
            (Align::Stretch, AxisConstraint::Loose(_) | AxisConstraint::Unbounded) => {
                CrossStretchMode::AutoCrossStretch
            }
            (Align::Stretch, AxisConstraint::Tight(_))
            | (
                Align::Start | Align::Center | Align::End,
                AxisConstraint::Tight(_) | AxisConstraint::Loose(_) | AxisConstraint::Unbounded,
            ) => CrossStretchMode::Standard,
        };

        let gap_count = children.len().saturating_sub(1);
        let total_gap_f64 = f64::from(gap.get()) * (gap_count as f64);

        let mut measured_slots: Vec<Option<MeasuredFlexChild>> =
            (0..children.len()).map(|_| None).collect();

        let mut auto_sum_f64 = 0.0_f64;

        // Pass A: measure all `auto` items (and all items when recovering from unbounded main axis).
        for (item, slot_cell) in children.iter().zip(&mut measured_slots) {
            let is_auto = treat_flex_as_auto || item.size.is_auto();
            if !is_auto {
                continue;
            }
            let slot = self.measure_flex_child(
                item.node,
                main_axis,
                AxisConstraint::Unbounded,
                cross_c,
                cross_align,
                cross_stretch_mode,
            );
            auto_sum_f64 += f64::from(slot.slot_main.get());
            *slot_cell = Some(slot);
        }

        // Pass B: check bounded main-axis overflow and distribute remaining space across `flex` slots.
        let active_flex = has_flex && !treat_flex_as_auto;
        if let Some(max_m) = main_c.max_bound() {
            let auto_plus_gap_f64 = auto_sum_f64 + total_gap_f64;
            let max_m_f64 = f64::from(max_m.get());
            let remaining_f64 = if auto_plus_gap_f64 > max_m_f64 {
                let excess = displayed_overflow_excess(
                    Pt::non_negative_from_f64_saturated(auto_plus_gap_f64),
                    max_m,
                    auto_plus_gap_f64 - max_m_f64,
                );
                self.emit_overflow(node, main_axis, excess);
                0.0_f64
            } else {
                max_m_f64 - auto_plus_gap_f64
            };

            if active_flex {
                let total_weight: f64 = children
                    .iter()
                    .filter_map(|item| item.size.flex_weight().map(f64::from))
                    .sum();

                for (item, slot_cell) in children.iter().zip(&mut measured_slots) {
                    let Some(weight) = item.size.flex_weight() else {
                        continue;
                    };
                    let slot_main = if total_weight > 0.0 {
                        Pt::non_negative_from_f64_saturated(
                            remaining_f64 * (f64::from(weight) / total_weight),
                        )
                    } else {
                        Pt::ZERO
                    };
                    let child_main_c = self.doc.node(item.node).map_or(
                        AxisConstraint::Tight(slot_main),
                        |child_node| {
                            stretch_axis_constraint(
                                &child_node.kind,
                                main_axis,
                                slot_main,
                                Align::Stretch,
                            )
                        },
                    );
                    let slot = self.measure_flex_child(
                        item.node,
                        main_axis,
                        child_main_c,
                        cross_c,
                        cross_align,
                        cross_stretch_mode,
                    );
                    *slot_cell = Some(slot);
                }
            }
        }

        // Resolve container outer main & cross sizes.
        let outer_main = match main_c {
            AxisConstraint::Tight(bound) => bound,
            AxisConstraint::Loose(bound) => {
                if active_flex || effective_justify != Justify::Start {
                    bound
                } else {
                    Pt::non_negative_from_f64_saturated(auto_sum_f64 + total_gap_f64).min(bound)
                }
            }
            AxisConstraint::Unbounded => {
                Pt::non_negative_from_f64_saturated(auto_sum_f64 + total_gap_f64)
            }
        };

        let mut max_child_cross_alloc = Pt::ZERO;
        for slot in measured_slots.iter().flatten() {
            match slot.cross_rule {
                CrossRuleDeferral::DeferredToContainerCross => continue,
                CrossRuleDeferral::Immediate => {
                    let child_cross = cross_axis.size_component(slot.measured.size);
                    let bounded_cross = clamp_to_constraint(child_cross, slot.cross_constraint);
                    max_child_cross_alloc = max_child_cross_alloc.max(bounded_cross);
                }
            }
        }

        let outer_cross = match cross_c {
            AxisConstraint::Tight(bound) => bound,
            AxisConstraint::Loose(bound) => max_child_cross_alloc.min(bound),
            AxisConstraint::Unbounded => max_child_cross_alloc,
        };

        // O(1) post-measure `auto`-cross stretch for unsized direct `box`es and direct cross `rule`s.
        match cross_stretch_mode {
            CrossStretchMode::Standard => {}
            CrossStretchMode::AutoCrossStretch => {
                for (item, slot_opt) in children.iter().zip(&mut measured_slots) {
                    let Some(slot) = slot_opt.as_mut() else {
                        continue;
                    };
                    match slot.cross_rule {
                        CrossRuleDeferral::DeferredToContainerCross => {
                            stretch_deferred_cross_rule(
                                &mut slot.measured,
                                cross_axis,
                                outer_cross,
                            );
                        }
                        CrossRuleDeferral::Immediate => {
                            let Some(child_node) = self.doc.node(item.node) else {
                                continue;
                            };
                            if let BoundNode::Box(bound_box) = &child_node.kind {
                                stretch_direct_child_box(
                                    &mut slot.measured,
                                    bound_box,
                                    cross_axis,
                                    outer_cross,
                                );
                            }
                        }
                    }
                }
            }
        }

        // Compute main-axis justification offsets and final positioned children + content_size.
        let used_main_f64 = measured_slots
            .iter()
            .flatten()
            .map(|slot| f64::from(slot.slot_main.get()))
            .sum::<f64>()
            + total_gap_f64;
        let free_main_f64 = (f64::from(outer_main.get()) - used_main_f64).max(0.0);
        let (start_offset, extra_gap) = match effective_justify {
            Justify::Start => (0.0_f64, 0.0_f64),
            Justify::Center => (free_main_f64 * 0.5, 0.0_f64),
            Justify::End => (free_main_f64, 0.0_f64),
            Justify::SpaceBetween => {
                if children.len() >= 2 {
                    (0.0_f64, free_main_f64 / ((children.len() - 1) as f64))
                } else {
                    (0.0_f64, 0.0_f64)
                }
            }
        };

        let mut cursor_f64 = start_offset;
        let mut content_main_f64 = 0.0_f64;
        let mut content_cross = Pt::ZERO;
        let mut positioned = Vec::with_capacity(children.len());

        for (idx, slot_opt) in measured_slots.into_iter().enumerate() {
            let Some(slot) = slot_opt else {
                continue;
            };
            let slot_main = slot.slot_main;
            let child = slot.measured;
            let main_pos = Pt::non_negative_from_f64_saturated(cursor_f64);
            let child_cross = cross_axis.size_component(child.size);
            let cross_pos = align_offset(cross_align, outer_cross, child_cross);
            let (dx, dy) = main_axis.make_offset(main_pos, cross_pos);

            content_main_f64 += f64::from(main_axis.size_component(child.content_size).get());
            content_cross = content_cross.max(cross_axis.size_component(child.content_size));

            positioned.push(PositionedChild {
                dx,
                dy,
                node: child,
            });

            cursor_f64 += f64::from(slot_main.get());
            if idx + 1 < children.len() {
                cursor_f64 += f64::from(gap.get()) + extra_gap;
            }
        }

        let content_main = Pt::non_negative_from_f64_saturated(content_main_f64 + total_gap_f64);
        let size = main_axis.make_size(outer_main, outer_cross);
        let content_size = main_axis.make_size(content_main, content_cross);
        let kind = match main_axis {
            Axis::Vertical => MeasuredNodeKind::Stack {
                children: positioned,
            },
            Axis::Horizontal => MeasuredNodeKind::Row {
                children: positioned,
            },
        };

        MeasuredNode {
            id: node.id,
            size,
            content_size,
            kind,
        }
    }

    fn measure_flex_child(
        &mut self,
        child_id: NodeId,
        main_axis: Axis,
        child_main_c: AxisConstraint,
        parent_cross_c: AxisConstraint,
        cross_align: Align,
        cross_stretch_mode: CrossStretchMode,
    ) -> MeasuredFlexChild {
        let cross_axis = main_axis.other();
        let Some(child_node) = self.doc.node(child_id) else {
            return MeasuredFlexChild {
                measured: MeasuredNode {
                    id: child_id,
                    size: Size::ZERO,
                    content_size: Size::ZERO,
                    kind: MeasuredNodeKind::Rule,
                },
                slot_main: child_main_c.max_bound().unwrap_or(Pt::ZERO),
                cross_constraint: AxisConstraint::Unbounded,
                cross_rule: CrossRuleDeferral::Immediate,
            };
        };

        if cross_stretch_mode == CrossStretchMode::AutoCrossStretch
            && let BoundNode::Rule(rule) = &child_node.kind
            && rule_main_axis(rule.direction) == cross_axis
        {
            // Direct cross-axis rule inside `auto`-cross stretched `row`/`stack`:
            // contributes `0pt` during sibling measure and stretches to `outer_cross` post-measure.
            let measured =
                self.measure_deferred_cross_rule(child_node, rule, main_axis, child_main_c);
            let slot_main = child_main_c
                .max_bound()
                .unwrap_or_else(|| main_axis.size_component(measured.size));
            return MeasuredFlexChild {
                measured,
                slot_main,
                cross_constraint: AxisConstraint::Unbounded,
                cross_rule: CrossRuleDeferral::DeferredToContainerCross,
            };
        }

        let child_cross_c = match parent_cross_c {
            AxisConstraint::Tight(bound) => {
                stretch_axis_constraint(&child_node.kind, cross_axis, bound, cross_align)
            }
            AxisConstraint::Loose(bound) => AxisConstraint::Loose(bound),
            AxisConstraint::Unbounded => AxisConstraint::Unbounded,
        };

        let child_constraints = main_axis.make_constraints(child_main_c, child_cross_c);
        let measured = self.measure_node(child_id, child_constraints);
        let slot_main = child_main_c
            .max_bound()
            .unwrap_or_else(|| main_axis.size_component(measured.size));
        MeasuredFlexChild {
            measured,
            slot_main,
            cross_constraint: child_cross_c,
            cross_rule: CrossRuleDeferral::Immediate,
        }
    }

    pub(super) fn measure_deferred_cross_rule(
        &mut self,
        node: &BoundIndexedNode,
        rule: &BoundRule,
        container_main_axis: Axis,
        rule_cross_c: AxisConstraint,
    ) -> MeasuredNode {
        let (cross_extent, cross_extent_f64) = rule_cross_extent(rule);
        if let Some(max_cross) = rule_cross_c.max_bound()
            && cross_extent > max_cross
        {
            self.emit_overflow(
                node,
                container_main_axis,
                displayed_overflow_excess(
                    cross_extent,
                    max_cross,
                    cross_extent_f64 - f64::from(max_cross.get()),
                ),
            );
        }
        let size = container_main_axis.make_size(cross_extent, Pt::ZERO);
        MeasuredNode {
            id: node.id,
            size,
            content_size: size,
            kind: MeasuredNodeKind::Rule,
        }
    }

    fn measure_text(
        &mut self,
        node: &BoundIndexedNode,
        bound_text: &BoundText,
        constraints: BoxConstraints,
    ) -> MeasuredNode {
        let shaping_runs = to_shaping_runs(&bound_text.runs, self.font_stacks);

        let spec = ParagraphSpec {
            base_style: to_shaping_style(&bound_text.base_style, self.font_stacks),
            leading: bound_text.leading,
            align: bound_text.align,
            runs: &shaping_runs,
        };
        let width_constraint = match constraints.width {
            AxisConstraint::Unbounded => TextWidthConstraint::Unbounded,
            AxisConstraint::Loose(max_w) => TextWidthConstraint::Loose(max_w),
            AxisConstraint::Tight(w) => TextWidthConstraint::Tight(w),
        };

        let shaped = self.shaper.shape_paragraph(&spec, width_constraint);
        self.emit_missing_glyphs(node, &shaped.missing_glyphs);

        if let Some(max_w) = constraints.width.max_bound()
            && shaped.width > max_w
        {
            self.emit_overflow(
                node,
                Axis::Horizontal,
                f64::from(shaped.width.get()) - f64::from(max_w.get()),
            );
        }
        if let Some(max_h) = constraints.height.max_bound()
            && shaped.height > max_h
        {
            self.emit_text_vertical_overflow(
                node,
                f64::from(shaped.height.get()) - f64::from(max_h.get()),
                bound_text.leading,
            );
        }

        let alloc_w = match constraints.width {
            AxisConstraint::Tight(w) => w,
            AxisConstraint::Loose(max_w) => shaped.width.min(max_w),
            AxisConstraint::Unbounded => shaped.width,
        };
        let alloc_h = match constraints.height {
            AxisConstraint::Tight(h) => h,
            AxisConstraint::Loose(max_h) => shaped.height.min(max_h),
            AxisConstraint::Unbounded => shaped.height,
        };
        let content_size = size_non_neg(shaped.width, shaped.height);

        MeasuredNode {
            id: node.id,
            size: size_non_neg(alloc_w, alloc_h),
            content_size,
            kind: MeasuredNodeKind::Text(shaped),
        }
    }

    fn measure_table(
        &mut self,
        node: &BoundIndexedNode,
        bound_table: &BoundTable,
        constraints: BoxConstraints,
    ) -> MeasuredNode {
        let meta = TableNodeMeta {
            page: self.page_number,
            page_id: self.page_id,
            node_id: node.id,
            ast_path: &node.ast_path,
            label: node.label.as_deref(),
            ancestor_label: self.ancestor_label(node),
        };
        let output = solve_table(
            bound_table,
            self.shaper,
            self.font_stacks,
            constraints,
            &meta,
        );
        self.diagnostics.extend(output.diagnostics);
        MeasuredNode {
            id: node.id,
            size: output.size,
            content_size: output.content_size,
            kind: MeasuredNodeKind::Table(output.table),
        }
    }

    fn measure_image(
        &mut self,
        node: &BoundIndexedNode,
        image: &BoundImage,
        constraints: BoxConstraints,
    ) -> MeasuredNode {
        let Some(asset) = self.doc.image(image.asset_id) else {
            return MeasuredNode {
                id: node.id,
                size: Size::ZERO,
                content_size: Size::ZERO,
                kind: MeasuredNodeKind::Image {
                    fit: image.fit,
                    natural_width: 0.0,
                    natural_height: 0.0,
                },
            };
        };

        let nat_w = asset.natural_width;
        let nat_h = asset.natural_height;
        let ratio = nat_w / nat_h;

        let size = match (constraints.width, constraints.height) {
            (AxisConstraint::Tight(w), AxisConstraint::Tight(h)) => size_non_neg(w, h),
            (AxisConstraint::Tight(w), AxisConstraint::Loose(h)) => {
                let w_f64 = f64::from(w.get());
                let h_f64 = f64::from(h.get());
                let resolved_h = Pt::non_negative_from_f64_saturated((w_f64 / ratio).min(h_f64));
                size_non_neg(w, resolved_h)
            }
            (AxisConstraint::Loose(w), AxisConstraint::Tight(h)) => {
                let w_f64 = f64::from(w.get());
                let h_f64 = f64::from(h.get());
                let resolved_w = Pt::non_negative_from_f64_saturated((h_f64 * ratio).min(w_f64));
                size_non_neg(resolved_w, h)
            }
            (AxisConstraint::Loose(w), AxisConstraint::Loose(h)) => {
                let w_f64 = f64::from(w.get());
                let h_f64 = f64::from(h.get());
                let h_from_w = w_f64 / ratio;
                if h_from_w <= h_f64 {
                    size_non_neg(w, Pt::non_negative_from_f64_saturated(h_from_w.min(h_f64)))
                } else {
                    size_non_neg(
                        Pt::non_negative_from_f64_saturated((h_f64 * ratio).min(w_f64)),
                        h,
                    )
                }
            }
            (AxisConstraint::Tight(w) | AxisConstraint::Loose(w), AxisConstraint::Unbounded) => {
                let w_f64 = f64::from(w.get());
                size_non_neg(w, Pt::non_negative_from_f64_saturated(w_f64 / ratio))
            }
            (AxisConstraint::Unbounded, AxisConstraint::Tight(h) | AxisConstraint::Loose(h)) => {
                let h_f64 = f64::from(h.get());
                size_non_neg(Pt::non_negative_from_f64_saturated(h_f64 * ratio), h)
            }
            (AxisConstraint::Unbounded, AxisConstraint::Unbounded) => {
                self.emit_unbounded(
                    node,
                    UnboundedAxis::Both,
                    UnboundedNodeKind::Image,
                    "image requires at least one bounded axis",
                );
                Size::ZERO
            }
        };

        MeasuredNode {
            id: node.id,
            size,
            content_size: size,
            kind: MeasuredNodeKind::Image {
                fit: image.fit,
                natural_width: nat_w,
                natural_height: nat_h,
            },
        }
    }

    fn measure_chart(
        &mut self,
        node: &BoundIndexedNode,
        chart: &BoundChart,
        constraints: BoxConstraints,
    ) -> MeasuredNode {
        let bounded_w = constraints.width.max_bound();
        let bounded_h = constraints.height.max_bound();

        let unbounded_axis = match (bounded_w, bounded_h) {
            (Some(_), Some(_)) => None,
            (None, Some(_)) => Some(UnboundedAxis::Horizontal),
            (Some(_), None) => Some(UnboundedAxis::Vertical),
            (None, None) => Some(UnboundedAxis::Both),
        };

        if let Some(axis) = unbounded_axis {
            self.emit_unbounded(
                node,
                axis,
                UnboundedNodeKind::Chart,
                "chart requires both axes bounded",
            );
            let size = size_non_neg(bounded_w.unwrap_or(Pt::ZERO), bounded_h.unwrap_or(Pt::ZERO));
            let empty_scene = ChartScene {
                viewport: ChartViewport::from_size(size),
                plot_box: Rect::from_origin_size(
                    Point {
                        x: Pt::ZERO,
                        y: Pt::ZERO,
                    },
                    Size::ZERO,
                ),
                font_families: chart.theme.font_families.clone(),
                primitives: Vec::new(),
                zero_baseline: None,
                compact_mode: ChartCompactMode::Regular,
                clip_state: ChartClipState::Unclipped,
                domains: None,
                category_ticks: None,
                legend: None,
                value_labels: None,
                segment_labels: None,
                end_labels: None,
                stacked_area: None,
                polar: None,
                sankey: None,
                treemap: None,
            };
            return MeasuredNode {
                id: node.id,
                size,
                content_size: size,
                kind: MeasuredNodeKind::Chart(Box::new(empty_scene)),
            };
        }

        let size = size_non_neg(bounded_w.unwrap_or(Pt::ZERO), bounded_h.unwrap_or(Pt::ZERO));
        let viewport = ChartViewport::from_size(size);

        let scene = match render_chart(&chart.spec, viewport, &chart.theme, self.shaper) {
            Ok(output) => {
                let ancestor_label = self.ancestor_label(node);
                for diag in output.diagnostics {
                    self.diagnostics.push(Diagnostic {
                        code: diag.code,
                        severity: diag.severity,
                        page: self.page_number,
                        page_id: self.page_id.map(str::to_owned),
                        node_id: Some(node.id),
                        ast_path: Some(node.ast_path.clone()),
                        label: node.label.clone(),
                        ancestor_label: ancestor_label.map(str::to_owned),
                        message: diag.message,
                    });
                }
                output.scene
            }
            Err(err) => {
                if self.fatal_error.is_none() {
                    self.fatal_error = Some(F10Error::InvalidChart {
                        ast_path: node.ast_path.clone(),
                        reason: err.to_string(),
                    });
                }
                ChartScene {
                    viewport,
                    plot_box: Rect::from_origin_size(
                        Point {
                            x: Pt::ZERO,
                            y: Pt::ZERO,
                        },
                        Size::ZERO,
                    ),
                    font_families: chart.theme.font_families.clone(),
                    primitives: Vec::new(),
                    zero_baseline: None,
                    compact_mode: ChartCompactMode::Regular,
                    clip_state: ChartClipState::Unclipped,
                    domains: None,
                    category_ticks: None,
                    legend: None,
                    value_labels: None,
                    segment_labels: None,
                    end_labels: None,
                    stacked_area: None,
                    polar: None,
                    sankey: None,
                    treemap: None,
                }
            }
        };

        MeasuredNode {
            id: node.id,
            size,
            content_size: size,
            kind: MeasuredNodeKind::Chart(Box::new(scene)),
        }
    }

    fn measure_rule(
        &mut self,
        node: &BoundIndexedNode,
        rule: &BoundRule,
        constraints: BoxConstraints,
    ) -> MeasuredNode {
        let main_axis = rule_main_axis(rule.direction);
        let cross_axis = main_axis.other();
        let main_c = main_axis.constraint(constraints);
        let cross_c = cross_axis.constraint(constraints);

        let main_len = match main_c {
            AxisConstraint::Tight(bound) | AxisConstraint::Loose(bound) => bound,
            AxisConstraint::Unbounded => {
                self.emit_unbounded(
                    node,
                    main_axis.to_unbounded(),
                    UnboundedNodeKind::Rule,
                    "rule requires a bounded main axis",
                );
                Pt::ZERO
            }
        };

        let (cross_extent, cross_extent_f64) = rule_cross_extent(rule);
        if let Some(max_cross) = cross_c.max_bound()
            && cross_extent > max_cross
        {
            self.emit_overflow(
                node,
                cross_axis,
                displayed_overflow_excess(
                    cross_extent,
                    max_cross,
                    cross_extent_f64 - f64::from(max_cross.get()),
                ),
            );
        }

        let size = main_axis.make_size(main_len, cross_extent);
        MeasuredNode {
            id: node.id,
            size,
            content_size: size,
            kind: MeasuredNodeKind::Rule,
        }
    }
}

pub(super) fn place_node(
    measured: MeasuredNode,
    origin: Point,
    placed: &mut [Option<LaidOutNode>],
) {
    let rect = Rect::from_origin_size(origin, measured.size);
    let kind = match measured.kind {
        MeasuredNodeKind::Box {
            inset_left,
            inset_top,
            inset_right: _,
            inset_bottom: _,
            inner_size,
            align: _,
            valign: _,
            child,
        } => {
            let inner_origin = Point {
                x: pt_add_coord(origin.x, inset_left),
                y: pt_add_coord(origin.y, inset_top),
            };
            let inner_rect = Rect::from_origin_size(inner_origin, inner_size);
            if let Some(child_pos) = child {
                let child_origin = Point {
                    x: pt_add_coord(origin.x, child_pos.dx),
                    y: pt_add_coord(origin.y, child_pos.dy),
                };
                place_node(child_pos.node, child_origin, placed);
            }
            LaidOutNodeKind::Box { inner_rect }
        }
        MeasuredNodeKind::Stack { children } => {
            for child_pos in children {
                let child_origin = Point {
                    x: pt_add_coord(origin.x, child_pos.dx),
                    y: pt_add_coord(origin.y, child_pos.dy),
                };
                place_node(child_pos.node, child_origin, placed);
            }
            LaidOutNodeKind::Stack
        }
        MeasuredNodeKind::Row { children } => {
            for child_pos in children {
                let child_origin = Point {
                    x: pt_add_coord(origin.x, child_pos.dx),
                    y: pt_add_coord(origin.y, child_pos.dy),
                };
                place_node(child_pos.node, child_origin, placed);
            }
            LaidOutNodeKind::Row
        }
        MeasuredNodeKind::Grid { grid, children } => {
            for child_pos in children {
                let child_origin = Point {
                    x: pt_add_coord(origin.x, child_pos.dx),
                    y: pt_add_coord(origin.y, child_pos.dy),
                };
                place_node(child_pos.node, child_origin, placed);
            }
            LaidOutNodeKind::Grid(grid)
        }
        MeasuredNodeKind::Layer { children } => {
            for child_pos in children {
                let child_origin = Point {
                    x: pt_add_coord(origin.x, child_pos.dx),
                    y: pt_add_coord(origin.y, child_pos.dy),
                };
                place_node(child_pos.node, child_origin, placed);
            }
            LaidOutNodeKind::Layer
        }
        MeasuredNodeKind::Diagram { child } => {
            place_node(*child, origin, placed);
            LaidOutNodeKind::Diagram(LaidOutDiagram::default())
        }
        MeasuredNodeKind::Text(shaped) => LaidOutNodeKind::Text(shaped),
        MeasuredNodeKind::List(laid_out_list) => LaidOutNodeKind::List(laid_out_list),
        MeasuredNodeKind::Table(laid_out_table) => LaidOutNodeKind::Table(laid_out_table),
        MeasuredNodeKind::Image {
            fit,
            natural_width,
            natural_height,
        } => LaidOutNodeKind::Image {
            draw_rect: compute_image_draw_rect(rect, fit, natural_width, natural_height),
        },
        MeasuredNodeKind::Chart(scene) => LaidOutNodeKind::Chart(scene),
        MeasuredNodeKind::Rule => LaidOutNodeKind::Rule,
    };

    if let Some(slot) = placed.get_mut(measured.id.as_usize()) {
        *slot = Some(LaidOutNode {
            id: measured.id,
            rect,
            content_size: measured.content_size,
            kind,
        });
    }
}

pub(super) fn stretch_deferred_cross_rule(
    measured: &mut MeasuredNode,
    cross_axis: Axis,
    target_cross: Pt,
) {
    let main_axis = cross_axis.other();
    let main_dim = main_axis.size_component(measured.size);
    let new_size = main_axis.make_size(main_dim, target_cross);
    measured.size = new_size;
    measured.content_size = new_size;
}

pub(super) fn stretch_direct_child_box(
    measured: &mut MeasuredNode,
    bound_box: &BoundBox,
    cross_axis: Axis,
    container_cross: Pt,
) {
    let target = match cross_axis {
        Axis::Vertical => {
            if bound_box.has_explicit_height() {
                return;
            }
            container_cross
        }
        Axis::Horizontal => {
            if bound_box.has_explicit_width() {
                return;
            }
            match bound_box.max_width {
                Some(limit) => container_cross.min(limit),
                None => container_cross,
            }
        }
    };

    if target <= cross_axis.size_component(measured.size) {
        return;
    }

    let MeasuredNodeKind::Box {
        inset_left,
        inset_top,
        inset_right,
        inset_bottom,
        inner_size,
        align,
        valign,
        child,
    } = &mut measured.kind
    else {
        return;
    };

    match cross_axis {
        Axis::Vertical => {
            measured.size = size_non_neg(measured.size.width(), target);
            if bound_box.is_painted_leaf() {
                measured.content_size = size_non_neg(
                    measured.content_size.width(),
                    measured.content_size.height().max(target),
                );
            }
            let insets_h_f64 = f64::from(inset_top.get()) + f64::from(inset_bottom.get());
            let new_inner_h =
                Pt::non_negative_from_f64_saturated(f64::from(target.get()) - insets_h_f64);
            *inner_size = size_non_neg(inner_size.width(), new_inner_h);
            if let Some(child_pos) = child.as_deref_mut() {
                child_pos.dy = pt_add_coord(
                    *inset_top,
                    align_offset(*valign, new_inner_h, child_pos.node.size.height()),
                );
            }
        }
        Axis::Horizontal => {
            measured.size = size_non_neg(target, measured.size.height());
            if bound_box.is_painted_leaf() {
                measured.content_size = size_non_neg(
                    measured.content_size.width().max(target),
                    measured.content_size.height(),
                );
            }
            let insets_w_f64 = f64::from(inset_left.get()) + f64::from(inset_right.get());
            let new_inner_w =
                Pt::non_negative_from_f64_saturated(f64::from(target.get()) - insets_w_f64);
            *inner_size = size_non_neg(new_inner_w, inner_size.height());
            if let Some(child_pos) = child.as_deref_mut() {
                child_pos.dx = pt_add_coord(
                    *inset_left,
                    align_offset(*align, new_inner_w, child_pos.node.size.width()),
                );
            }
        }
    }
}

fn is_explicitly_sized(node: &BoundNode, axis: Axis) -> bool {
    match node {
        BoundNode::Box(b) => match axis {
            Axis::Horizontal => b.has_explicit_width(),
            Axis::Vertical => b.has_explicit_height(),
        },
        BoundNode::Rule(r) => rule_main_axis(r.direction) != axis,
        BoundNode::Stack(_)
        | BoundNode::Row(_)
        | BoundNode::Grid(_)
        | BoundNode::Layer(_)
        | BoundNode::Diagram(_)
        | BoundNode::Text(_)
        | BoundNode::List(_)
        | BoundNode::Table(_)
        | BoundNode::Image(_)
        | BoundNode::Chart(_) => false,
    }
}

fn compute_image_draw_rect(
    rect: Rect,
    fit: ImageFit,
    natural_width: f64,
    natural_height: f64,
) -> Rect {
    if !rect.width().is_positive()
        || !rect.height().is_positive()
        || !natural_width.is_finite()
        || !natural_height.is_finite()
        || natural_width <= 0.0
        || natural_height <= 0.0
    {
        return Rect::from_origin_size(rect.origin(), Size::ZERO);
    }

    match fit {
        ImageFit::Fill => rect,
        ImageFit::Contain => {
            let w_f64 = f64::from(rect.width().get());
            let h_f64 = f64::from(rect.height().get());
            let scale = (w_f64 / natural_width).min(h_f64 / natural_height);
            let dw_f64 = (natural_width * scale).min(w_f64);
            let dh_f64 = (natural_height * scale).min(h_f64);
            let dx = Pt::from_f64_saturated(f64::from(rect.x().get()) + (w_f64 - dw_f64) * 0.5);
            let dy = Pt::from_f64_saturated(f64::from(rect.y().get()) + (h_f64 - dh_f64) * 0.5);
            let size = size_non_neg(
                Pt::non_negative_from_f64_saturated(dw_f64),
                Pt::non_negative_from_f64_saturated(dh_f64),
            );
            Rect::from_origin_size(Point { x: dx, y: dy }, size)
        }
        ImageFit::Cover => {
            let w_f64 = f64::from(rect.width().get());
            let h_f64 = f64::from(rect.height().get());
            let scale = (w_f64 / natural_width).max(h_f64 / natural_height);
            let dw_f64 = (natural_width * scale).max(w_f64);
            let dh_f64 = (natural_height * scale).max(h_f64);
            let dx = Pt::from_f64_saturated(f64::from(rect.x().get()) + (w_f64 - dw_f64) * 0.5);
            let dy = Pt::from_f64_saturated(f64::from(rect.y().get()) + (h_f64 - dh_f64) * 0.5);
            let size = size_non_neg(
                Pt::non_negative_from_f64_saturated(dw_f64),
                Pt::non_negative_from_f64_saturated(dh_f64),
            );
            Rect::from_origin_size(Point { x: dx, y: dy }, size)
        }
    }
}

pub(super) fn stretch_axis_constraint(
    node: &BoundNode,
    axis: Axis,
    slot_size: Pt,
    align: Align,
) -> AxisConstraint {
    if align == Align::Stretch && !is_explicitly_sized(node, axis) {
        AxisConstraint::Tight(slot_size)
    } else {
        AxisConstraint::Loose(slot_size)
    }
}

pub(super) const fn rule_main_axis(direction: Direction) -> Axis {
    match direction {
        Direction::Horizontal => Axis::Horizontal,
        Direction::Vertical => Axis::Vertical,
    }
}

fn rule_cross_extent(rule: &BoundRule) -> (Pt, f64) {
    let weight_f64 = f64::from(rule.weight.get());
    let start_w = rule
        .start_arrow
        .dimensions(weight_f64)
        .map_or(0.0, |d| d.width);
    let end_w = rule
        .end_arrow
        .dimensions(weight_f64)
        .map_or(0.0, |d| d.width);
    let cross_f64 = weight_f64.max(start_w).max(end_w);
    (Pt::non_negative_from_f64_saturated(cross_f64), cross_f64)
}

fn resolve_box_axis_final(
    pre_outer: Option<Pt>,
    eff_parent: AxisConstraint,
    insets_f64: f64,
    child_alloc: Pt,
) -> Pt {
    if let Some(outer) = pre_outer {
        return outer;
    }
    let natural = Pt::non_negative_from_f64_saturated(insets_f64 + f64::from(child_alloc.get()));
    match eff_parent.max_bound() {
        Some(max_p) => natural.min(max_p),
        None => natural,
    }
}

fn clamp_to_constraint(size: Pt, constraint: AxisConstraint) -> Pt {
    match constraint.max_bound() {
        Some(max_bound) => size.min(max_bound),
        None => size,
    }
}

pub(crate) fn align_offset(align: Align, slot: Pt, child: Pt) -> Pt {
    let free = pt_sub_non_neg(slot, child);
    match align {
        Align::Start | Align::Stretch => Pt::ZERO,
        Align::Center => pt_half(free),
        Align::End => free,
    }
}

pub(super) fn stack_families<'a>(
    font_stacks: &'a [Vec<&'a str>],
    id: FontStackId,
) -> &'a [&'a str] {
    font_stacks.get(id.as_usize()).map_or(&[], Vec::as_slice)
}

pub(super) fn to_shaping_style<'a>(
    style: &BoundRunStyle,
    font_stacks: &'a [Vec<&'a str>],
) -> ShapingRunStyle<'a> {
    ShapingRunStyle {
        families: stack_families(font_stacks, style.font_stack),
        size: style.size,
        weight: style.weight,
        italic: style.italic,
        letter_spacing: style.letter_spacing,
        tnum: style.tnum,
        superscript: style.superscript,
    }
}

pub(super) fn to_shaping_runs<'a>(
    runs: &'a [BoundTextRun],
    font_stacks: &'a [Vec<&'a str>],
) -> Vec<ShapingRun<'a>> {
    runs.iter()
        .enumerate()
        .map(|(idx, run)| ShapingRun {
            text: run.text.as_str(),
            style: to_shaping_style(&run.style, font_stacks),
            run_index: u32::try_from(idx).unwrap_or(u32::MAX),
            link_index: run
                .link_index
                .map(|link_idx| u32::try_from(link_idx).unwrap_or(u32::MAX)),
        })
        .collect()
}

pub(super) fn format_overflow_delta(excess_f64: f64) -> String {
    let formatted = format_pt_f64(excess_f64);
    if excess_f64.is_finite() && excess_f64 > 0.0 && formatted == "0" {
        "<0.1pt".to_owned()
    } else {
        format!("+{formatted}pt")
    }
}

pub(super) fn format_overflow_message(axis: Axis, excess_f64: f64) -> String {
    format!(
        "{} overflow by {}",
        axis.as_str(),
        format_overflow_delta(excess_f64)
    )
}

pub(super) fn displayed_overflow_excess(content_pt: Pt, limit_pt: Pt, raw_excess_f64: f64) -> f64 {
    let diff = f64::from(content_pt.get()) - f64::from(limit_pt.get());
    if content_pt.get() == f32::MAX && raw_excess_f64 > diff {
        return raw_excess_f64;
    }
    if diff > 0.0 { diff } else { raw_excess_f64 }
}

pub(super) fn format_unbounded_message(
    axis: UnboundedAxis,
    node_kind: UnboundedNodeKind,
    reason: &str,
) -> String {
    format!(
        "unbounded {} axis on {}: {reason}",
        axis.as_str(),
        node_kind.as_str()
    )
}

pub(crate) fn pt_add_non_neg(a: Pt, b: Pt) -> Pt {
    a.checked_add(b)
        .unwrap_or_else(|| {
            let sum = f64::from(a.get()) + f64::from(b.get());
            if sum > 0.0 { Pt::MAX } else { Pt::ZERO }
        })
        .max(Pt::ZERO)
}

pub(super) fn pt_sub_non_neg(a: Pt, b: Pt) -> Pt {
    a.checked_sub(b).map_or(Pt::ZERO, |diff| diff.max(Pt::ZERO))
}

pub(crate) fn pt_add_coord(a: Pt, b: Pt) -> Pt {
    a.checked_add(b).unwrap_or_else(|| {
        let sum = f64::from(a.get()) + f64::from(b.get());
        if sum >= 0.0 { Pt::MAX } else { Pt::MIN }
    })
}

fn pt_half(value: Pt) -> Pt {
    value.checked_mul(0.5).unwrap_or(Pt::ZERO)
}

pub(crate) fn size_non_neg(width: Pt, height: Pt) -> Size {
    Size::new(width.max(Pt::ZERO), height.max(Pt::ZERO)).unwrap_or(Size::ZERO)
}
