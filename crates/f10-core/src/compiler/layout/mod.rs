//! Pass 3 single-pass constraint layout solver (`BoundDocument` + `FontSet` -> `LaidOutDocument`).

mod diagram;
mod grid;
mod layer;
mod list;
mod solver;
pub(crate) mod table;

#[cfg(test)]
mod tests;

use std::collections::BTreeMap;

use crate::charts::ChartScene;
use crate::compiler::bind::BoundDocument;
use crate::compiler::layout::table::LaidOutTable;
use crate::diagnostic::Diagnostic;
use crate::error::F10Error;
use crate::fonts::FontSet;
use crate::geometry::{Point, Pt, Rect, Size};
use crate::id::NodeId;
use crate::text::ShapedParagraph;

/// Solves per-page top-left `pt` geometry and collects sorted Pass 3 diagnostics.
pub(crate) fn layout_document(
    doc: &BoundDocument,
    fonts: &FontSet,
) -> Result<LayoutOutput, F10Error> {
    solver::layout_document(doc, fonts)
}

#[cfg(any(feature = "raster", test))]
pub(crate) use solver::{align_offset, pt_add_coord, pt_add_non_neg, pt_non_neg_f64, size_non_neg};

/// Typed single-axis constraint encoding Core Law 3 (`Tight`, `Loose`, `Unbounded`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AxisConstraint {
    Tight(Pt),
    Loose(Pt),
    Unbounded,
}

impl AxisConstraint {
    /// Returns the finite upper bound if this axis is `Tight` or `Loose`.
    pub(crate) const fn max_bound(self) -> Option<Pt> {
        match self {
            Self::Tight(limit) | Self::Loose(limit) => Some(limit),
            Self::Unbounded => None,
        }
    }

    /// Caps this axis with an upper bound (`Tight` stays `Tight`, `Loose`/`Unbounded` become `Loose`).
    pub(crate) fn cap_max(self, limit: Pt) -> Self {
        match self {
            Self::Tight(bound) => Self::Tight(bound.min(limit)),
            Self::Loose(bound) => Self::Loose(bound.min(limit)),
            Self::Unbounded => Self::Loose(limit),
        }
    }
}

/// Orthogonal 2D layout constraints passed top-down during `measure`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct BoxConstraints {
    pub width: AxisConstraint,
    pub height: AxisConstraint,
}

/// Result of Pass 3 layout: concrete page/node geometry plus deterministically sorted diagnostics.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct LayoutOutput {
    pub layout: LaidOutDocument,
    pub diagnostics: Vec<Diagnostic>,
}

/// Dense `NodeId`-indexed layout geometry tree paired 1:1 with `BoundDocument`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct LaidOutDocument {
    pub pages: Vec<LaidOutPage>,
    nodes: Vec<LaidOutNode>,
}

impl LaidOutDocument {
    pub(super) fn new(pages: Vec<LaidOutPage>, nodes: Vec<LaidOutNode>) -> Self {
        Self { pages, nodes }
    }

    #[cfg(test)]
    pub(crate) fn nodes(&self) -> &[LaidOutNode] {
        &self.nodes
    }

    #[cfg(test)]
    pub(crate) fn nodes_mut(&mut self) -> &mut [LaidOutNode] {
        &mut self.nodes
    }

    pub(crate) fn node(&self, id: NodeId) -> Option<&LaidOutNode> {
        self.nodes.get(id.as_usize())
    }

    #[cfg(test)]
    pub(crate) fn node_count(&self) -> usize {
        self.nodes.len()
    }
}

/// Laid-out page entry matching its corresponding `BoundPage` 1:1.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct LaidOutPage {
    pub page_index: usize,
    pub size: Size,
    pub root: Option<NodeId>,
}

/// Concrete top-left `pt` geometry for a single `NodeId`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct LaidOutNode {
    pub id: NodeId,
    pub rect: Rect,
    pub content_size: Size,
    pub kind: LaidOutNodeKind,
}

/// Laid-out marker geometry in `list`-local top-left `pt` coordinates.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum LaidOutListMarker {
    Disc {
        center: Point,
        diameter: Pt,
    },
    Square {
        rect: Rect,
    },
    Dash {
        rect: Rect,
    },
    Number {
        origin: Point,
        paragraph: ShapedParagraph,
    },
}

/// Single flattened laid-out item inside `LaidOutList` in DFS pre-order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct LaidOutListItem {
    pub depth: u32,
    pub marker: LaidOutListMarker,
    pub text_origin: Point,
    pub paragraph: ShapedParagraph,
}

/// Laid-out `list` leaf geometry flattened in DFS pre-order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct LaidOutList {
    pub items: Vec<LaidOutListItem>,
}

/// Resolved placement metadata for a single `grid` child item.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LaidOutGridItemPlacement {
    Placed {
        col: u32,
        row: u32,
        col_span: u32,
        row_span: u32,
        cell_size: Size,
    },
    OutOfBounds,
}

/// Resolved `grid` row track heights (dense for explicit rows, sparse `BTreeMap` for implicit rows).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum LaidOutGridRows {
    Explicit(Vec<Pt>),
    Implicit(BTreeMap<u32, Pt>),
}

/// Resolved `grid` track sizes and per-item placements.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct LaidOutGrid {
    pub col_widths: Vec<Pt>,
    pub rows: LaidOutGridRows,
    pub item_placements: Vec<LaidOutGridItemPlacement>,
}

/// Resolved geometry for a single `diagram` connector (`Edge` collapsed polyline or `Bus` orthogonal segments).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum LaidOutConnector {
    Edge {
        from_point: Point,
        to_point: Point,
        projected: bool,
        overflowed: bool,
        render_points: Vec<Point>,
        label_nodes: Vec<NodeId>,
    },
    Bus {
        from_point: Point,
        branch_points: Vec<Point>,
        bar_coord: Pt,
        overflowed: bool,
        trunk: Option<(Point, Point)>,
        crossbar: Option<(Point, Point)>,
        drops: Vec<Option<(Point, Point)>>,
        trunk_label_nodes: Vec<NodeId>,
        branch_label_nodes: Vec<Vec<NodeId>>,
    },
}

/// Structured advisory collision event computed once in Pass 3b and shared by diagnostics, Markdown, and debug X-Ray PDFs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum LaidOutConnectorCollision {
    SegmentObstacle {
        connector_index: usize,
        segments: Vec<(Point, Point)>,
        obstacle_node: NodeId,
        obstacle_rect: Rect,
    },
    LabelObstacle {
        connector_index: usize,
        label_node: NodeId,
        obstacle_node: NodeId,
        obstacle_rect: Rect,
        overlap_rect: Rect,
    },
    LabelLabel {
        connector_a: usize,
        label_a: NodeId,
        rect_a: Rect,
        connector_b: usize,
        label_b: NodeId,
        rect_b: Rect,
        overlap_rect: Rect,
    },
}

/// Resolved `diagram` container payload populated during Pass 3b.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct LaidOutDiagram {
    pub anchor_count: usize,
    pub connectors: Vec<LaidOutConnector>,
    pub collisions: Vec<LaidOutConnectorCollision>,
}

/// Node-kind-specific layout payload (semantic AST properties remain in `BoundDocument`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum LaidOutNodeKind {
    Box { inner_rect: Rect },
    Stack,
    Row,
    Grid(LaidOutGrid),
    Layer,
    Diagram(LaidOutDiagram),
    Text(ShapedParagraph),
    List(LaidOutList),
    Table(LaidOutTable),
    Image { draw_rect: Rect },
    Chart(Box<ChartScene>),
    Rule,
}
