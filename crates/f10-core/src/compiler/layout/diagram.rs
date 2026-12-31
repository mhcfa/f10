//! Pass 3b post-place `diagram` connector routing, polyline collapse, label placement, bounds checks, and collision audit.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

use indexmap::IndexMap;

use crate::charts::{CollisionDetailList, quote_collision_text};
use crate::compiler::bind::{
    BoundBusConnector, BoundConnector, BoundDiagram, BoundDocument, BoundEdgeConnector,
    BoundIndexedNode, BoundNode,
};
use crate::compiler::ingest::{
    ValidatedConnectorLabel, ValidatedEdgeRoute, ValidatedElbowBend, ValidatedGridItems,
    ValidatedPort,
};
use crate::compiler::layout::solver::{Axis, PageSolver, place_node, size_non_neg};
use crate::compiler::layout::{
    AxisConstraint, BoxConstraints, LaidOutConnector, LaidOutConnectorCollision, LaidOutDiagram,
    LaidOutGridItemPlacement, LaidOutNode, LaidOutNodeKind,
};
use crate::diagnostic::DiagnosticCode;
use crate::geometry::{Point, Pt, Rect, Size, format_pt_f64};
use crate::id::NodeId;
use crate::spec::PortSide;

const COLLAPSE_EPS: f64 = 1e-6;
const OVERFLOW_TOL_PT: f64 = 1e-3;
const COLLISION_TOL_PT: f64 = 1e-3;

type RectEdges = (f64, f64, f64, f64);
type SegmentHitMap = BTreeMap<NodeId, (Rect, Vec<(Point, Point)>)>;

struct LabelSlotEntry {
    connector_index: usize,
    branch_index: Option<usize>,
    label_index: usize,
    node_id: NodeId,
}

/// Resolves all `diagram` nodes on `page_index` in deterministic two-phase pre-order `NodeId` sweeps
/// after Pass 3a `place_node` has populated every anchored `box` `Rect`:
/// 1. Phase 1 routes connectors, checks bounds, places connector labels, and computes lexical `anchor_count`.
/// 2. Phase 2 runs the unified post-routing collision audit across `edge`/`bus` segments, labels, and nested diagrams.
pub(super) fn resolve_page_diagrams(
    solver: &mut PageSolver<'_>,
    page_index: usize,
    placed: &mut [Option<LaidOutNode>],
) {
    let diagram_nodes: Vec<&BoundIndexedNode> = solver
        .doc
        .nodes()
        .iter()
        .filter(|node| node.page_index == page_index && matches!(node.kind, BoundNode::Diagram(_)))
        .collect();

    // Phase 1: route connectors, check connector/label overflow, and place every connector label.
    for &diagram_node in &diagram_nodes {
        let BoundNode::Diagram(bound_diagram) = &diagram_node.kind else {
            continue;
        };
        let Some(diagram_rect) = placed
            .get(diagram_node.id.as_usize())
            .and_then(Option::as_ref)
            .map(|n| n.rect)
        else {
            continue;
        };

        let laid_out_diagram =
            solve_diagram_phase1(solver, diagram_node, bound_diagram, diagram_rect, placed);
        if let Some(Some(slot)) = placed.get_mut(diagram_node.id.as_usize()) {
            slot.kind = LaidOutNodeKind::Diagram(laid_out_diagram);
        }
    }

    if solver.has_fatal_error() {
        return;
    }

    // Phase 2: audit segment-vs-obstacle, label-vs-obstacle, and label-vs-label collisions.
    for &diagram_node in &diagram_nodes {
        let BoundNode::Diagram(bound_diagram) = &diagram_node.kind else {
            continue;
        };
        let Some(collisions) =
            audit_diagram_collisions(solver, diagram_node, bound_diagram, placed)
        else {
            continue;
        };
        if let Some(Some(slot)) = placed.get_mut(diagram_node.id.as_usize())
            && let LaidOutNodeKind::Diagram(laid_out_diagram) = &mut slot.kind
        {
            laid_out_diagram.collisions = collisions;
        }
    }
}

fn solve_diagram_phase1(
    solver: &mut PageSolver<'_>,
    diagram_node: &BoundIndexedNode,
    bound_diagram: &BoundDiagram,
    diagram_rect: Rect,
    placed: &mut [Option<LaidOutNode>],
) -> LaidOutDiagram {
    let diag_bounds = rect_edges_f64(diagram_rect);
    let unbounded = BoxConstraints {
        width: AxisConstraint::Unbounded,
        height: AxisConstraint::Unbounded,
    };

    let anchor_count = bound_diagram.anchors.len();

    let mut laid_out_connectors = Vec::with_capacity(bound_diagram.connectors.len());
    for (conn_idx, connector) in bound_diagram.connectors.iter().enumerate() {
        let laid_out = match connector {
            BoundConnector::Edge(edge) => solve_edge_connector(
                solver,
                diagram_node,
                conn_idx,
                edge,
                diag_bounds,
                unbounded,
                placed,
            ),
            BoundConnector::Bus(bus) => solve_bus_connector(
                solver,
                diagram_node,
                conn_idx,
                bus,
                diag_bounds,
                unbounded,
                placed,
            ),
        };
        laid_out_connectors.push(laid_out);
    }

    LaidOutDiagram {
        anchor_count,
        connectors: laid_out_connectors,
        collisions: Vec::new(),
    }
}

fn target_rect(placed: &[Option<LaidOutNode>], target_node: NodeId) -> Rect {
    placed
        .get(target_node.as_usize())
        .and_then(Option::as_ref)
        .map_or_else(
            || {
                Rect::from_origin_size(
                    Point {
                        x: Pt::ZERO,
                        y: Pt::ZERO,
                    },
                    Size::ZERO,
                )
            },
            |n| n.rect,
        )
}

fn check_connector_bounds(
    solver: &mut PageSolver<'_>,
    diagram_node: &BoundIndexedNode,
    conn_idx: usize,
    vertices: &[(f64, f64)],
    diag_bounds: (f64, f64, f64, f64),
) -> bool {
    let (diag_left, diag_top, diag_right, diag_bottom) = diag_bounds;
    let mut min_x = f64::INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut max_y = f64::NEG_INFINITY;
    for &(px, py) in vertices {
        min_x = min_x.min(px);
        min_y = min_y.min(py);
        max_x = max_x.max(px);
        max_y = max_y.max(py);
    }
    let mut overflowed = false;
    if min_x.is_finite() && max_x.is_finite() {
        let horiz_excess = (diag_left - min_x).max(0.0) + (max_x - diag_right).max(0.0);
        if horiz_excess > OVERFLOW_TOL_PT {
            solver.emit_connector_overflow(diagram_node, conn_idx, Axis::Horizontal, horiz_excess);
            overflowed = true;
        }
    }
    if min_y.is_finite() && max_y.is_finite() {
        let vert_excess = (diag_top - min_y).max(0.0) + (max_y - diag_bottom).max(0.0);
        if vert_excess > OVERFLOW_TOL_PT {
            solver.emit_connector_overflow(diagram_node, conn_idx, Axis::Vertical, vert_excess);
            overflowed = true;
        }
    }
    overflowed
}

fn collapse_segment(a: (f64, f64), b: (f64, f64)) -> Option<(Point, Point)> {
    if (b.0 - a.0).hypot(b.1 - a.1) <= COLLAPSE_EPS {
        return None;
    }
    let pa = Point {
        x: Pt::from_f64_saturated(a.0),
        y: Pt::from_f64_saturated(a.1),
    };
    let pb = Point {
        x: Pt::from_f64_saturated(b.0),
        y: Pt::from_f64_saturated(b.1),
    };
    if pa == pb {
        return None;
    }
    Some((pa, pb))
}

fn place_connector_labels(
    solver: &mut PageSolver<'_>,
    labels: &[ValidatedConnectorLabel],
    logical: &[(f64, f64)],
    diag_bounds: (f64, f64, f64, f64),
    unbounded: BoxConstraints,
    placed: &mut [Option<LaidOutNode>],
) -> Vec<NodeId> {
    let (diag_left, diag_top, diag_right, diag_bottom) = diag_bounds;
    let mut label_nodes = Vec::with_capacity(labels.len());
    for label in labels {
        let anchor_pt = interpolate_label_anchor(logical, label.segment, label.at);
        let measured = solver.measure_node(label.node, unbounded);
        let cx = anchor_pt.0 + f64::from(label.offset_x.get());
        let cy = anchor_pt.1 + f64::from(label.offset_y.get());
        let label_w = f64::from(measured.size.width().get());
        let label_h = f64::from(measured.size.height().get());
        let origin = Point {
            x: Pt::from_f64_saturated(cx - label_w * 0.5),
            y: Pt::from_f64_saturated(cy - label_h * 0.5),
        };
        place_node(measured, origin, placed);

        if let (Some(label_bound), Some(label_laid_out)) = (
            solver.doc.node(label.node),
            placed.get(label.node.as_usize()).and_then(Option::as_ref),
        ) {
            let (l_left, l_top, l_right, l_bottom) = rect_edges_f64(label_laid_out.rect);
            let h_excess = (diag_left - l_left).max(0.0) + (l_right - diag_right).max(0.0);
            if h_excess > OVERFLOW_TOL_PT {
                solver.emit_overflow(label_bound, Axis::Horizontal, h_excess);
            }
            let v_excess = (diag_top - l_top).max(0.0) + (l_bottom - diag_bottom).max(0.0);
            if v_excess > OVERFLOW_TOL_PT {
                solver.emit_overflow(label_bound, Axis::Vertical, v_excess);
            }
        }

        label_nodes.push(label.node);
    }
    label_nodes
}

fn solve_edge_connector(
    solver: &mut PageSolver<'_>,
    diagram_node: &BoundIndexedNode,
    conn_idx: usize,
    edge: &BoundEdgeConnector,
    diag_bounds: (f64, f64, f64, f64),
    unbounded: BoxConstraints,
    placed: &mut [Option<LaidOutNode>],
) -> LaidOutConnector {
    let from_rect = target_rect(placed, edge.from.target_node);
    let to_rect = target_rect(placed, edge.to.target_node);

    let (p0, p1, projected) = resolve_edge_endpoints(from_rect, &edge.from, to_rect, &edge.to);
    let from_point = Point {
        x: Pt::from_f64_saturated(p0.0),
        y: Pt::from_f64_saturated(p0.1),
    };
    let to_point = Point {
        x: Pt::from_f64_saturated(p1.0),
        y: Pt::from_f64_saturated(p1.1),
    };
    let logical = build_logical_polyline(p0, p1, edge.from.side, edge.route);

    let overflowed = check_connector_bounds(solver, diagram_node, conn_idx, &logical, diag_bounds);

    // Collapse in f64, quantize to Pt(f32), and collapse once more so f32 rounding
    // can never re-introduce duplicate consecutive points or forward-collinear triples.
    let quantized: Vec<(f64, f64)> = collapse_polyline(&logical)
        .into_iter()
        .map(|(x, y)| {
            (
                f64::from(Pt::from_f64_saturated(x).get()),
                f64::from(Pt::from_f64_saturated(y).get()),
            )
        })
        .collect();
    let render_points = collapse_polyline(&quantized)
        .into_iter()
        .map(|(x, y)| Point {
            x: Pt::from_f64_saturated(x),
            y: Pt::from_f64_saturated(y),
        })
        .collect();

    let label_nodes = place_connector_labels(
        solver,
        &edge.labels,
        &logical,
        diag_bounds,
        unbounded,
        placed,
    );

    LaidOutConnector::Edge {
        from_point,
        to_point,
        projected,
        overflowed,
        render_points,
        label_nodes,
    }
}

fn solve_bus_connector(
    solver: &mut PageSolver<'_>,
    diagram_node: &BoundIndexedNode,
    conn_idx: usize,
    bus: &BoundBusConnector,
    diag_bounds: (f64, f64, f64, f64),
    unbounded: BoxConstraints,
    placed: &mut [Option<LaidOutNode>],
) -> LaidOutConnector {
    let from_rect = target_rect(placed, bus.from.target_node);
    let p0 = port_point_f64(from_rect, bus.from.side, bus.from.at.unwrap_or(0.5));
    let from_point = Point {
        x: Pt::from_f64_saturated(p0.0),
        y: Pt::from_f64_saturated(p0.1),
    };

    let branch_pts: Vec<(f64, f64)> = bus
        .branches
        .iter()
        .map(|branch| {
            let rect = target_rect(placed, branch.to.target_node);
            port_point_f64(rect, branch.to.side, branch.to.at.unwrap_or(0.5))
        })
        .collect();
    let branch_points: Vec<Point> = branch_pts
        .iter()
        .map(|&(bx, by)| Point {
            x: Pt::from_f64_saturated(bx),
            y: Pt::from_f64_saturated(by),
        })
        .collect();

    let Some(&(first_x, first_y)) = branch_pts.first() else {
        let bar_coord = match bus.from.side {
            PortSide::Top | PortSide::Bottom => from_point.y,
            PortSide::Left | PortSide::Right => from_point.x,
        };
        let trunk_label_nodes = place_connector_labels(
            solver,
            &bus.labels,
            &[p0, p0],
            diag_bounds,
            unbounded,
            placed,
        );
        return LaidOutConnector::Bus {
            from_point,
            branch_points,
            bar_coord,
            overflowed: false,
            trunk: None,
            crossbar: None,
            drops: Vec::new(),
            trunk_label_nodes,
            branch_label_nodes: Vec::new(),
        };
    };

    let (bar_coord_f64, p_trunk_bar, p_bar_min, p_bar_max, branch_segments) = match bus.from.side {
        PortSide::Bottom | PortSide::Top => {
            let ref_y = match bus.from.side {
                PortSide::Bottom => branch_pts
                    .iter()
                    .skip(1)
                    .map(|&(_, y)| y)
                    .fold(first_y, f64::min),
                PortSide::Top => branch_pts
                    .iter()
                    .skip(1)
                    .map(|&(_, y)| y)
                    .fold(first_y, f64::max),
                PortSide::Left | PortSide::Right => p0.1,
            };
            let y_bar = match bus.bend {
                ValidatedElbowBend::Ratio(f) => p0.1 + (ref_y - p0.1) * f64::from(f),
                ValidatedElbowBend::Offset(d) => {
                    p0.1 + exit_sign(bus.from.side) * f64::from(d.get())
                }
            };
            let mut x_min = p0.0;
            let mut x_max = p0.0;
            for &(bx, _) in &branch_pts {
                x_min = x_min.min(bx);
                x_max = x_max.max(bx);
            }
            let branch_segs: Vec<((f64, f64), (f64, f64))> = branch_pts
                .iter()
                .map(|&(bx, by)| ((bx, y_bar), (bx, by)))
                .collect();
            (
                y_bar,
                (p0.0, y_bar),
                (x_min, y_bar),
                (x_max, y_bar),
                branch_segs,
            )
        }
        PortSide::Right | PortSide::Left => {
            let ref_x = match bus.from.side {
                PortSide::Right => branch_pts
                    .iter()
                    .skip(1)
                    .map(|&(x, _)| x)
                    .fold(first_x, f64::min),
                PortSide::Left => branch_pts
                    .iter()
                    .skip(1)
                    .map(|&(x, _)| x)
                    .fold(first_x, f64::max),
                PortSide::Top | PortSide::Bottom => p0.0,
            };
            let x_bar = match bus.bend {
                ValidatedElbowBend::Ratio(f) => p0.0 + (ref_x - p0.0) * f64::from(f),
                ValidatedElbowBend::Offset(d) => {
                    p0.0 + exit_sign(bus.from.side) * f64::from(d.get())
                }
            };
            let mut y_min = p0.1;
            let mut y_max = p0.1;
            for &(_, by) in &branch_pts {
                y_min = y_min.min(by);
                y_max = y_max.max(by);
            }
            let branch_segs: Vec<((f64, f64), (f64, f64))> = branch_pts
                .iter()
                .map(|&(bx, by)| ((x_bar, by), (bx, by)))
                .collect();
            (
                x_bar,
                (x_bar, p0.1),
                (x_bar, y_min),
                (x_bar, y_max),
                branch_segs,
            )
        }
    };

    let mut bounds_vertices = Vec::with_capacity(4 + branch_pts.len());
    bounds_vertices.push(p0);
    bounds_vertices.push(p_trunk_bar);
    bounds_vertices.push(p_bar_min);
    bounds_vertices.push(p_bar_max);
    bounds_vertices.extend_from_slice(&branch_pts);
    let overflowed = check_connector_bounds(
        solver,
        diagram_node,
        conn_idx,
        &bounds_vertices,
        diag_bounds,
    );

    let bar_coord = Pt::from_f64_saturated(bar_coord_f64);
    let trunk = collapse_segment(p0, p_trunk_bar);
    let crossbar = collapse_segment(p_bar_min, p_bar_max);
    let drops: Vec<Option<(Point, Point)>> = branch_segments
        .iter()
        .map(|&(a, b)| collapse_segment(a, b))
        .collect();

    let trunk_label_nodes = place_connector_labels(
        solver,
        &bus.labels,
        &[p0, p_trunk_bar],
        diag_bounds,
        unbounded,
        placed,
    );
    let mut branch_label_nodes = Vec::with_capacity(bus.branches.len());
    for (branch, &(p_drop_bar, p_to)) in bus.branches.iter().zip(&branch_segments) {
        let nodes = place_connector_labels(
            solver,
            &branch.labels,
            &[p_drop_bar, p_to],
            diag_bounds,
            unbounded,
            placed,
        );
        branch_label_nodes.push(nodes);
    }

    LaidOutConnector::Bus {
        from_point,
        branch_points,
        bar_coord,
        overflowed,
        trunk,
        crossbar,
        drops,
        trunk_label_nodes,
        branch_label_nodes,
    }
}

// ---------------------------------------------------------------------------
// Phase 2: Unified post-routing collision audit & advisory warnings
// ---------------------------------------------------------------------------

fn audit_diagram_collisions(
    solver: &mut PageSolver<'_>,
    diagram_node: &BoundIndexedNode,
    bound_diagram: &BoundDiagram,
    placed: &[Option<LaidOutNode>],
) -> Option<Vec<LaidOutConnectorCollision>> {
    let laid_connectors = placed
        .get(diagram_node.id.as_usize())
        .and_then(Option::as_ref)
        .and_then(|n| laid_out_diagram_connectors(&n.kind))?;

    let doc = solver.doc;
    let mut conn_ancestors: Vec<BTreeSet<NodeId>> =
        Vec::with_capacity(bound_diagram.connectors.len());
    let mut label_entries: Vec<LabelSlotEntry> = Vec::new();

    for (conn_idx, bound_conn) in bound_diagram.connectors.iter().enumerate() {
        match bound_conn {
            BoundConnector::Edge(edge) => {
                let ids = [edge.from.target_node, edge.to.target_node];
                conn_ancestors.push(proper_ancestors(doc, diagram_node.id, &ids));
                for (label_idx, label) in edge.labels.iter().enumerate() {
                    label_entries.push(LabelSlotEntry {
                        connector_index: conn_idx,
                        branch_index: None,
                        label_index: label_idx,
                        node_id: label.node,
                    });
                }
            }
            BoundConnector::Bus(bus) => {
                let mut ids = Vec::with_capacity(1 + bus.branches.len());
                ids.push(bus.from.target_node);
                for branch in &bus.branches {
                    ids.push(branch.to.target_node);
                }
                conn_ancestors.push(proper_ancestors(doc, diagram_node.id, &ids));
                for (label_idx, label) in bus.labels.iter().enumerate() {
                    label_entries.push(LabelSlotEntry {
                        connector_index: conn_idx,
                        branch_index: None,
                        label_index: label_idx,
                        node_id: label.node,
                    });
                }
                for (branch_idx, branch) in bus.branches.iter().enumerate() {
                    for (label_idx, label) in branch.labels.iter().enumerate() {
                        label_entries.push(LabelSlotEntry {
                            connector_index: conn_idx,
                            branch_index: Some(branch_idx),
                            label_index: label_idx,
                            node_id: label.node,
                        });
                    }
                }
            }
        }
    }

    let mut collisions: Vec<LaidOutConnectorCollision> = Vec::new();
    let empty_ancestors = BTreeSet::new();

    // 1. Segment-vs-obstacle in strict (connector_index, obstacle_node) order.
    for (conn_idx, (bound_conn, laid_conn)) in bound_diagram
        .connectors
        .iter()
        .zip(laid_connectors)
        .enumerate()
    {
        let Some(ancestors) = conn_ancestors.get(conn_idx) else {
            continue;
        };
        let mut hits = SegmentHitMap::new();
        let mut audit_segment = |seg: (Point, Point)| {
            collect_segment_obstacles(doc, placed, bound_diagram.child, ancestors, seg, &mut hits);
            for sibling in &label_entries {
                if sibling.connector_index != conn_idx {
                    collect_segment_obstacles(
                        doc,
                        placed,
                        sibling.node_id,
                        &empty_ancestors,
                        seg,
                        &mut hits,
                    );
                }
            }
        };

        match (bound_conn, laid_conn) {
            (
                BoundConnector::Edge(_),
                LaidOutConnector::Edge {
                    from_point: _,
                    to_point: _,
                    projected: _,
                    overflowed: _,
                    render_points,
                    label_nodes: _,
                },
            ) => {
                for pair in render_points.windows(2) {
                    if let [a, b] = *pair {
                        audit_segment((a, b));
                    }
                }
            }
            (
                BoundConnector::Bus(_),
                LaidOutConnector::Bus {
                    from_point: _,
                    branch_points: _,
                    bar_coord: _,
                    overflowed: _,
                    trunk,
                    crossbar,
                    drops,
                    trunk_label_nodes: _,
                    branch_label_nodes: _,
                },
            ) => {
                if let Some(seg) = *trunk {
                    audit_segment(seg);
                }
                if let Some(seg) = *crossbar {
                    audit_segment(seg);
                }
                for drop_opt in drops {
                    if let Some(seg) = *drop_opt {
                        audit_segment(seg);
                    }
                }
            }
            (BoundConnector::Edge(_), LaidOutConnector::Bus { .. })
            | (BoundConnector::Bus(_), LaidOutConnector::Edge { .. }) => {}
        }

        for (obstacle_node, (obstacle_rect, segments)) in hits {
            collisions.push(LaidOutConnectorCollision::SegmentObstacle {
                connector_index: conn_idx,
                segments,
                obstacle_node,
                obstacle_rect,
            });
        }
    }

    // 2. Label-vs-obstacle in strict (label_slot_order, obstacle_node) order.
    let label_rects: Vec<Option<(Rect, RectEdges)>> = label_entries
        .iter()
        .map(|entry| valid_node_rect(placed, entry.node_id))
        .collect();

    for (entry, rect_opt) in label_entries.iter().zip(&label_rects) {
        let Some(&(_, label_edges)) = rect_opt.as_ref() else {
            continue;
        };
        let Some(ancestors) = conn_ancestors.get(entry.connector_index) else {
            continue;
        };
        let mut hits: BTreeMap<NodeId, (Rect, Rect)> = BTreeMap::new();
        walk_obstacles(
            doc,
            placed,
            bound_diagram.child,
            ancestors,
            &mut |obs_id, obs_rect, obs_edges| {
                if let Some(overlap_rect) = rect_overlap(label_edges, obs_edges) {
                    hits.entry(obs_id).or_insert((obs_rect, overlap_rect));
                    true
                } else {
                    false
                }
            },
        );

        for (obstacle_node, (obstacle_rect, overlap_rect)) in hits {
            collisions.push(LaidOutConnectorCollision::LabelObstacle {
                connector_index: entry.connector_index,
                label_node: entry.node_id,
                obstacle_node,
                obstacle_rect,
                overlap_rect,
            });
        }
    }

    // 3. Label-vs-label in strict (label_idx_a, label_idx_b) order with a < b.
    for (idx_a, (entry_a, rect_a_opt)) in label_entries.iter().zip(&label_rects).enumerate() {
        let Some(&(rect_a, edges_a)) = rect_a_opt.as_ref() else {
            continue;
        };
        for (entry_b, rect_b_opt) in label_entries.iter().zip(&label_rects).skip(idx_a + 1) {
            let Some(&(rect_b, edges_b)) = rect_b_opt.as_ref() else {
                continue;
            };
            if let Some(overlap_rect) = rect_overlap(edges_a, edges_b) {
                collisions.push(LaidOutConnectorCollision::LabelLabel {
                    connector_a: entry_a.connector_index,
                    label_a: entry_a.node_id,
                    rect_a,
                    connector_b: entry_b.connector_index,
                    label_b: entry_b.node_id,
                    rect_b,
                    overlap_rect,
                });
            }
        }
    }

    emit_collision_diagnostics(
        solver,
        diagram_node,
        bound_diagram,
        laid_connectors,
        &label_entries,
        &collisions,
        placed,
    );

    Some(collisions)
}

fn collect_segment_obstacles(
    doc: &BoundDocument,
    placed: &[Option<LaidOutNode>],
    root: NodeId,
    ancestors: &BTreeSet<NodeId>,
    segment: (Point, Point),
    hits: &mut SegmentHitMap,
) {
    let ax = f64::from(segment.0.x.get());
    let ay = f64::from(segment.0.y.get());
    let bx = f64::from(segment.1.x.get());
    let by = f64::from(segment.1.y.get());
    if !ax.is_finite() || !ay.is_finite() || !bx.is_finite() || !by.is_finite() {
        return;
    }
    let seg_len = (bx - ax).hypot(by - ay);
    if !seg_len.is_finite() || seg_len <= COLLAPSE_EPS {
        return;
    }

    walk_obstacles(
        doc,
        placed,
        root,
        ancestors,
        &mut |obs_id, obs_rect, obs_edges| {
            if segment_intersects_rect_interior((ax, ay), (bx, by), seg_len, obs_edges) {
                hits.entry(obs_id)
                    .or_insert_with(|| (obs_rect, Vec::new()))
                    .1
                    .push(segment);
                true
            } else {
                false
            }
        },
    );
}

/// Top-down DFS over `root` enforcing proper-ancestor exclusions, shaped text ink bounds,
/// painted-card child deduplication, `GridOutOfBounds` skipping, and nested-diagram descent.
fn walk_obstacles<F>(
    doc: &BoundDocument,
    placed: &[Option<LaidOutNode>],
    root: NodeId,
    ancestors: &BTreeSet<NodeId>,
    test_obstacle: &mut F,
) where
    F: FnMut(NodeId, Rect, (f64, f64, f64, f64)) -> bool,
{
    let mut stack = vec![root];
    let max_visits = doc.node_count();
    let mut visits = 0_usize;

    while let Some(node_id) = stack.pop() {
        if visits >= max_visits {
            break;
        }
        visits += 1;

        let Some(node) = doc.node(node_id) else {
            continue;
        };

        // Exclude proper enclosing ancestors (e.g. swimlanes or wrapping `group` containers)
        // while keeping non-ancestor siblings and own non-ancestor endpoint interiors catchable.
        if !ancestors.contains(&node_id) {
            match &node.kind {
                BoundNode::Box(bound_box) if bound_box.is_painted() => {
                    if let Some((obs_rect, obs_edges)) = obstacle_node_rect(node, placed)
                        && test_obstacle(node_id, obs_rect, obs_edges)
                    {
                        // Painted card collided: stop descending into its children to avoid spam.
                        continue;
                    }
                }
                BoundNode::Text(_)
                | BoundNode::List(_)
                | BoundNode::Table(_)
                | BoundNode::Image(_)
                | BoundNode::Chart(_)
                | BoundNode::Rule(_) => {
                    if let Some((obs_rect, obs_edges)) = obstacle_node_rect(node, placed) {
                        let _ = test_obstacle(node_id, obs_rect, obs_edges);
                    }
                    continue;
                }
                BoundNode::Box(_)
                | BoundNode::Stack(_)
                | BoundNode::Row(_)
                | BoundNode::Grid(_)
                | BoundNode::Layer(_)
                | BoundNode::Diagram(_) => {}
            }
        }

        // Push children in reverse so the LIFO stack visits them in canonical AST pre-order.
        match &node.kind {
            BoundNode::Box(bound_box) => {
                if let Some(child_id) = bound_box.child {
                    stack.push(child_id);
                }
            }
            BoundNode::Stack(s) => {
                for item in s.children.iter().rev() {
                    stack.push(item.node);
                }
            }
            BoundNode::Row(r) => {
                for item in r.children.iter().rev() {
                    stack.push(item.node);
                }
            }
            BoundNode::Grid(g) => {
                let placements = placed
                    .get(node_id.as_usize())
                    .and_then(Option::as_ref)
                    .and_then(|n| laid_out_grid_placements(&n.kind))
                    .unwrap_or(&[]);
                match &g.items {
                    ValidatedGridItems::Pinned(items) => {
                        for (idx, item) in items.iter().enumerate().rev() {
                            if is_grid_item_placed(placements.get(idx)) {
                                stack.push(item.node);
                            }
                        }
                    }
                    ValidatedGridItems::Auto(items) => {
                        for (idx, item) in items.iter().enumerate().rev() {
                            if is_grid_item_placed(placements.get(idx)) {
                                stack.push(item.node);
                            }
                        }
                    }
                }
            }
            BoundNode::Layer(l) => {
                for item in l.children.iter().rev() {
                    stack.push(item.node);
                }
            }
            BoundNode::Diagram(inner) => {
                // Descend into `inner.child` and all of `inner`'s connector label root subtrees.
                for conn in inner.connectors.iter().rev() {
                    match conn {
                        BoundConnector::Edge(edge) => {
                            for label in edge.labels.iter().rev() {
                                stack.push(label.node);
                            }
                        }
                        BoundConnector::Bus(bus) => {
                            for branch in bus.branches.iter().rev() {
                                for label in branch.labels.iter().rev() {
                                    stack.push(label.node);
                                }
                            }
                            for label in bus.labels.iter().rev() {
                                stack.push(label.node);
                            }
                        }
                    }
                }
                stack.push(inner.child);
            }
            BoundNode::Text(_)
            | BoundNode::List(_)
            | BoundNode::Table(_)
            | BoundNode::Image(_)
            | BoundNode::Chart(_)
            | BoundNode::Rule(_) => {}
        }
    }
}

fn proper_ancestors(doc: &BoundDocument, diagram_id: NodeId, ids: &[NodeId]) -> BTreeSet<NodeId> {
    let mut ancestors = BTreeSet::new();
    let max_steps = doc.node_count();
    for &id in ids {
        let Some(mut current) = doc.node(id).and_then(|n| n.parent) else {
            continue;
        };
        for _ in 0..max_steps {
            if current == diagram_id || current == id {
                break;
            }
            ancestors.insert(current);
            let Some(next) = doc.node(current).and_then(|n| n.parent) else {
                break;
            };
            if next == current {
                break;
            }
            current = next;
        }
    }
    ancestors
}

fn valid_rect_with_edges(rect: Rect) -> Option<(Rect, RectEdges)> {
    let (left, top, right, bottom) = rect_edges_f64(rect);
    if !left.is_finite()
        || !top.is_finite()
        || !right.is_finite()
        || !bottom.is_finite()
        || right <= left
        || bottom <= top
    {
        return None;
    }
    Some((rect, (left, top, right, bottom)))
}

fn valid_node_rect(placed: &[Option<LaidOutNode>], node_id: NodeId) -> Option<(Rect, RectEdges)> {
    let rect = placed.get(node_id.as_usize())?.as_ref()?.rect;
    valid_rect_with_edges(rect)
}

fn obstacle_node_rect(
    node: &BoundIndexedNode,
    placed: &[Option<LaidOutNode>],
) -> Option<(Rect, RectEdges)> {
    let laid_out = placed.get(node.id.as_usize())?.as_ref()?;
    match &node.kind {
        BoundNode::Text(_) => text_ink_rect(laid_out),
        BoundNode::Box(_)
        | BoundNode::Stack(_)
        | BoundNode::Row(_)
        | BoundNode::Grid(_)
        | BoundNode::Layer(_)
        | BoundNode::Diagram(_)
        | BoundNode::List(_)
        | BoundNode::Table(_)
        | BoundNode::Image(_)
        | BoundNode::Chart(_)
        | BoundNode::Rule(_) => valid_rect_with_edges(laid_out.rect),
    }
}

/// Computes the exact positioned visible-line bounding box of a `text` leaf so stretched `Tight`
/// headings do not act as full-width invisible obstacles across open connector channels.
fn text_ink_rect(laid_out: &LaidOutNode) -> Option<(Rect, RectEdges)> {
    let LaidOutNodeKind::Text(paragraph) = &laid_out.kind else {
        return valid_rect_with_edges(laid_out.rect);
    };
    let rx = f64::from(laid_out.rect.x().get());
    let ry = f64::from(laid_out.rect.y().get());
    if !rx.is_finite() || !ry.is_finite() {
        return None;
    }

    let mut min_x = f64::INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut max_y = f64::NEG_INFINITY;
    for line in &paragraph.lines {
        if !line.visible_advance.is_positive() || !line.height.is_positive() {
            continue;
        }
        let (x0, x1) = line.visible_x_span_f64(paragraph.is_rtl);
        let y0 = f64::from(line.top.get());
        let y1 = y0 + f64::from(line.height.get());
        min_x = min_x.min(x0);
        max_x = max_x.max(x1);
        min_y = min_y.min(y0);
        max_y = max_y.max(y1);
    }

    if !min_x.is_finite() || !min_y.is_finite() || !max_x.is_finite() || !max_y.is_finite() {
        return None;
    }
    let left = rx + min_x;
    let top = ry + min_y;
    let right = rx + max_x;
    let bottom = ry + max_y;
    if !left.is_finite()
        || !top.is_finite()
        || !right.is_finite()
        || !bottom.is_finite()
        || right <= left
        || bottom <= top
    {
        return None;
    }
    let ink_rect = Rect::from_origin_size(
        Point {
            x: Pt::from_f64_saturated(left),
            y: Pt::from_f64_saturated(top),
        },
        size_non_neg(
            Pt::non_negative_from_f64_saturated(right - left),
            Pt::non_negative_from_f64_saturated(bottom - top),
        ),
    );
    Some((ink_rect, (left, top, right, bottom)))
}

/// Liang–Barsky strict-interior segment clipping against tolerance-shrunk obstacle rect `R_in`.
fn segment_intersects_rect_interior(
    a: (f64, f64),
    b: (f64, f64),
    seg_len: f64,
    rect_edges: (f64, f64, f64, f64),
) -> bool {
    let (l, t, r, bot) = rect_edges;
    let eps_x = COLLISION_TOL_PT.min((r - l) * 0.25);
    let eps_y = COLLISION_TOL_PT.min((bot - t) * 0.25);
    let x_min = l + eps_x;
    let x_max = r - eps_x;
    let y_min = t + eps_y;
    let y_max = bot - eps_y;
    if x_max <= x_min || y_max <= y_min {
        return false;
    }

    let dx = b.0 - a.0;
    let dy = b.1 - a.1;
    let planes = [
        (-dx, a.0 - x_min),
        (dx, x_max - a.0),
        (-dy, a.1 - y_min),
        (dy, y_max - a.1),
    ];

    let mut t0 = 0.0_f64;
    let mut t1 = 1.0_f64;
    for (p, q) in planes {
        if p == 0.0 {
            if q <= 0.0 {
                return false;
            }
            continue;
        }
        let ratio = q / p;
        if p < 0.0 {
            if ratio >= t1 {
                return false;
            }
            if ratio > t0 {
                t0 = ratio;
            }
        } else {
            if ratio <= t0 {
                return false;
            }
            if ratio < t1 {
                t1 = ratio;
            }
        }
    }

    t1 > t0 && (t1 - t0) * seg_len > COLLAPSE_EPS
}

fn rect_overlap(a: (f64, f64, f64, f64), b: (f64, f64, f64, f64)) -> Option<Rect> {
    let left = a.0.max(b.0);
    let top = a.1.max(b.1);
    let right = a.2.min(b.2);
    let bottom = a.3.min(b.3);
    let overlap_w = right - left;
    let overlap_h = bottom - top;
    if !overlap_w.is_finite()
        || !overlap_h.is_finite()
        || overlap_w <= COLLISION_TOL_PT
        || overlap_h <= COLLISION_TOL_PT
    {
        return None;
    }
    Some(Rect::from_origin_size(
        Point {
            x: Pt::from_f64_saturated(left),
            y: Pt::from_f64_saturated(top),
        },
        size_non_neg(
            Pt::non_negative_from_f64_saturated(overlap_w),
            Pt::non_negative_from_f64_saturated(overlap_h),
        ),
    ))
}

fn emit_collision_diagnostics(
    solver: &mut PageSolver<'_>,
    diagram_node: &BoundIndexedNode,
    bound_diagram: &BoundDiagram,
    laid_connectors: &[LaidOutConnector],
    label_entries: &[LabelSlotEntry],
    collisions: &[LaidOutConnectorCollision],
    placed: &[Option<LaidOutNode>],
) {
    if collisions.is_empty() {
        return;
    }

    let label_meta_by_key: BTreeMap<(usize, NodeId), &LabelSlotEntry> = label_entries
        .iter()
        .map(|entry| ((entry.connector_index, entry.node_id), entry))
        .collect();
    let label_meta_by_node: BTreeMap<NodeId, &LabelSlotEntry> = label_entries
        .iter()
        .map(|entry| (entry.node_id, entry))
        .collect();

    let mut seg_details: BTreeMap<usize, CollisionDetailList> = BTreeMap::new();
    let mut lbl_obs_details: IndexMap<(usize, NodeId), CollisionDetailList> = IndexMap::new();
    let mut lbl_lbl_details = CollisionDetailList::default();

    for collision in collisions {
        match collision {
            LaidOutConnectorCollision::SegmentObstacle {
                connector_index,
                segments: _,
                obstacle_node,
                obstacle_rect: _,
            } => {
                seg_details.entry(*connector_index).or_default().record(|| {
                    format_obstacle_culprit(solver.doc, placed, &label_meta_by_node, *obstacle_node)
                });
            }
            LaidOutConnectorCollision::LabelObstacle {
                connector_index,
                label_node,
                obstacle_node,
                obstacle_rect: _,
                overlap_rect: _,
            } => {
                lbl_obs_details
                    .entry((*connector_index, *label_node))
                    .or_default()
                    .record(|| {
                        format_obstacle_culprit(
                            solver.doc,
                            placed,
                            &label_meta_by_node,
                            *obstacle_node,
                        )
                    });
            }
            LaidOutConnectorCollision::LabelLabel {
                connector_a,
                label_a,
                rect_a: _,
                connector_b,
                label_b,
                rect_b: _,
                overlap_rect: _,
            } => {
                lbl_lbl_details.record(|| {
                    let slot_a = format_label_slot_for_key(
                        solver.doc,
                        &label_meta_by_key,
                        *connector_a,
                        *label_a,
                    );
                    let slot_b = format_label_slot_for_key(
                        solver.doc,
                        &label_meta_by_key,
                        *connector_b,
                        *label_b,
                    );
                    format!("{slot_a} vs {slot_b}")
                });
            }
        }
    }

    for (conn_idx, details) in seg_details {
        let Some(bound_conn) = bound_diagram.connectors.get(conn_idx) else {
            continue;
        };
        let desc = format_connector_desc(bound_conn);
        let n = details.count();
        let unit = if n == 1 { "obstacle" } else { "obstacles" };
        let hint = corridor_clearance_hint(
            bound_conn,
            laid_connectors.get(conn_idx),
            collisions,
            conn_idx,
        )
        .unwrap_or_default();
        let message = format!(
            "connector {desc} intersects {n} {unit}{}{hint}",
            details.suffix()
        );
        solver.emit_connector_collision(diagram_node, conn_idx, message);
    }

    for ((conn_idx, label_node), details) in lbl_obs_details {
        let Some(label_bound) = solver.doc.node(label_node) else {
            continue;
        };
        let slot = format_label_slot_for_key(solver.doc, &label_meta_by_key, conn_idx, label_node);
        let n = details.count();
        let unit = if n == 1 { "obstacle" } else { "obstacles" };
        let message = format!(
            "connector label ({slot}) overlaps {n} {unit}{}",
            details.suffix()
        );
        solver.emit_warning(label_bound, DiagnosticCode::ConnectorCollision, message);
    }

    if lbl_lbl_details.count() > 0 {
        let n = lbl_lbl_details.count();
        let unit = if n == 1 { "pair" } else { "pairs" };
        let message = format!(
            "connector labels overlap ({n} overlapping label {unit}{})",
            lbl_lbl_details.suffix()
        );
        solver.emit_warning(diagram_node, DiagnosticCode::ConnectorCollision, message);
    }
}

fn corridor_clearance_hint(
    bound_conn: &BoundConnector,
    laid_conn: Option<&LaidOutConnector>,
    collisions: &[LaidOutConnectorCollision],
    conn_idx: usize,
) -> Option<String> {
    let BoundConnector::Edge(edge) = bound_conn else {
        return None;
    };
    let ValidatedEdgeRoute::Corridor { clearance } = edge.route else {
        return None;
    };
    let Some(LaidOutConnector::Edge {
        from_point,
        to_point,
        ..
    }) = laid_conn
    else {
        return None;
    };

    let c = f64::from(clearance.get());
    let p0 = (f64::from(from_point.x.get()), f64::from(from_point.y.get()));
    let p1 = (f64::from(to_point.x.get()), f64::from(to_point.y.get()));
    let (horizontal_lane, base, lane) = match edge.from.side {
        PortSide::Top => {
            let b = p0.1.min(p1.1);
            (true, b, b - c)
        }
        PortSide::Bottom => {
            let b = p0.1.max(p1.1);
            (true, b, b + c)
        }
        PortSide::Left => {
            let b = p0.0.min(p1.0);
            (false, b, b - c)
        }
        PortSide::Right => {
            let b = p0.0.max(p1.0);
            (false, b, b + c)
        }
    };

    let mut max_needed = f64::NEG_INFINITY;
    for collision in collisions {
        let LaidOutConnectorCollision::SegmentObstacle {
            connector_index,
            segments,
            obstacle_rect,
            ..
        } = collision
        else {
            continue;
        };
        if *connector_index != conn_idx {
            continue;
        }
        if segments.is_empty() {
            return None;
        }
        for &(a, b) in segments {
            let is_lane_seg = if horizontal_lane {
                (f64::from(a.y.get()) - lane).abs() <= COLLISION_TOL_PT
                    && (f64::from(b.y.get()) - lane).abs() <= COLLISION_TOL_PT
                    && (f64::from(a.x.get()) - f64::from(b.x.get())).abs() > COLLAPSE_EPS
            } else {
                (f64::from(a.x.get()) - lane).abs() <= COLLISION_TOL_PT
                    && (f64::from(b.x.get()) - lane).abs() <= COLLISION_TOL_PT
                    && (f64::from(a.y.get()) - f64::from(b.y.get())).abs() > COLLAPSE_EPS
            };
            if !is_lane_seg {
                return None;
            }
        }
        let (obs_l, obs_t, obs_r, obs_b) = rect_edges_f64(*obstacle_rect);
        let needed = match edge.from.side {
            PortSide::Top => base - obs_t,
            PortSide::Bottom => obs_b - base,
            PortSide::Left => base - obs_l,
            PortSide::Right => obs_r - base,
        };
        max_needed = max_needed.max(needed);
    }

    if !max_needed.is_finite() || max_needed <= c + COLLISION_TOL_PT {
        return None;
    }
    let min_pt = (max_needed * 10.0 - 1e-9).ceil() / 10.0;
    Some(format!(
        "; increase corridor clearance above {}pt to clear",
        format_pt_f64(min_pt)
    ))
}

fn format_connector_desc(connector: &BoundConnector) -> String {
    match connector {
        BoundConnector::Edge(edge) => format!("edge ({} -> {})", edge.from.anchor, edge.to.anchor),
        BoundConnector::Bus(bus) => {
            let count = bus.branches.len();
            let unit = if count == 1 { "branch" } else { "branches" };
            format!("bus ({} -> {count} {unit})", bus.from.anchor)
        }
    }
}

fn format_obstacle_culprit(
    doc: &BoundDocument,
    placed: &[Option<LaidOutNode>],
    label_meta_by_node: &BTreeMap<NodeId, &LabelSlotEntry>,
    obstacle_node: NodeId,
) -> String {
    let Some(node) = doc.node(obstacle_node) else {
        return format!("node {obstacle_node}");
    };
    if let Some(entry) = label_meta_by_node.get(&obstacle_node) {
        return format_label_slot(entry, node.label.as_deref());
    }
    if let BoundNode::Box(bound_box) = &node.kind
        && let Some(anchor) = &bound_box.anchor
    {
        return format!("anchor {}", quote_collision_text(anchor.as_str()));
    }
    let kind = node.kind.kind_str();
    if let Some(label) = node.label.as_deref() {
        return format!("{kind} {}", quote_collision_text(label));
    }
    if let BoundNode::Text(_) = &node.kind
        && let Some(text) = placed
            .get(obstacle_node.as_usize())
            .and_then(Option::as_ref)
            .and_then(|n| laid_out_text_str(&n.kind))
    {
        let trimmed = text.trim();
        if !trimmed.is_empty() {
            return format!("text {}", quote_collision_text(trimmed));
        }
    }
    format!("{kind} ({})", node.ast_path)
}

fn format_label_slot_for_key(
    doc: &BoundDocument,
    meta: &BTreeMap<(usize, NodeId), &LabelSlotEntry>,
    connector_index: usize,
    label_node: NodeId,
) -> String {
    let label = doc.node(label_node).and_then(|n| n.label.as_deref());
    match meta.get(&(connector_index, label_node)) {
        Some(entry) => format_label_slot(entry, label),
        None => format!("conn {connector_index}"),
    }
}

fn format_label_slot(entry: &LabelSlotEntry, label: Option<&str>) -> String {
    let mut out = match entry.branch_index {
        None => format!("conn {} label {}", entry.connector_index, entry.label_index),
        Some(branch_idx) => format!(
            "conn {} branch {branch_idx} label {}",
            entry.connector_index, entry.label_index
        ),
    };
    if let Some(lbl) = label {
        let _ = write!(out, " ({})", quote_collision_text(lbl));
    }
    out
}

const fn is_grid_item_placed(placement: Option<&LaidOutGridItemPlacement>) -> bool {
    match placement {
        Some(LaidOutGridItemPlacement::Placed { .. }) => true,
        Some(LaidOutGridItemPlacement::OutOfBounds) | None => false,
    }
}

fn laid_out_diagram_connectors(kind: &LaidOutNodeKind) -> Option<&[LaidOutConnector]> {
    match kind {
        LaidOutNodeKind::Diagram(diagram) => Some(diagram.connectors.as_slice()),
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
        | LaidOutNodeKind::Rule => None,
    }
}

fn laid_out_grid_placements(kind: &LaidOutNodeKind) -> Option<&[LaidOutGridItemPlacement]> {
    match kind {
        LaidOutNodeKind::Grid(grid) => Some(grid.item_placements.as_slice()),
        LaidOutNodeKind::Box { .. }
        | LaidOutNodeKind::Stack
        | LaidOutNodeKind::Row
        | LaidOutNodeKind::Layer
        | LaidOutNodeKind::Diagram(_)
        | LaidOutNodeKind::Text(_)
        | LaidOutNodeKind::List(_)
        | LaidOutNodeKind::Table(_)
        | LaidOutNodeKind::Image { .. }
        | LaidOutNodeKind::Chart(_)
        | LaidOutNodeKind::Rule => None,
    }
}

fn laid_out_text_str(kind: &LaidOutNodeKind) -> Option<&str> {
    match kind {
        LaidOutNodeKind::Text(paragraph) => Some(paragraph.text.as_str()),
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
        | LaidOutNodeKind::Rule => None,
    }
}

// ---------------------------------------------------------------------------
// Port resolution, polyline routing, collapse & label interpolation
// ---------------------------------------------------------------------------

fn rect_edges_f64(rect: Rect) -> (f64, f64, f64, f64) {
    let left = f64::from(rect.x().get());
    let top = f64::from(rect.y().get());
    let right = left + f64::from(rect.width().get());
    let bottom = top + f64::from(rect.height().get());
    (left, top, right, bottom)
}

fn port_point_f64(rect: Rect, side: PortSide, at: f32) -> (f64, f64) {
    let (left, top, right, bottom) = rect_edges_f64(rect);
    let t = f64::from(at);
    match side {
        PortSide::Top => (left + (right - left) * t, top),
        PortSide::Bottom => (left + (right - left) * t, bottom),
        PortSide::Left => (left, top + (bottom - top) * t),
        PortSide::Right => (right, top + (bottom - top) * t),
    }
}

fn resolve_edge_endpoints(
    from_rect: Rect,
    from: &ValidatedPort,
    to_rect: Rect,
    to: &ValidatedPort,
) -> ((f64, f64), (f64, f64), bool) {
    let default_from = port_point_f64(from_rect, from.side, from.at.unwrap_or(0.5));
    let default_to = port_point_f64(to_rect, to.side, to.at.unwrap_or(0.5));

    if from.at.is_none() && to.at.is_none() {
        let (fl, ft, fr, fb) = rect_edges_f64(from_rect);
        let (tl, tt, tr, tb) = rect_edges_f64(to_rect);
        let projected_pair = match (from.side, to.side) {
            (PortSide::Left, PortSide::Right) => {
                let lo = ft.max(tt);
                let hi = fb.min(tb);
                (lo < hi).then(|| {
                    let mid_y = (lo + hi) * 0.5;
                    ((fl, mid_y), (tr, mid_y))
                })
            }
            (PortSide::Right, PortSide::Left) => {
                let lo = ft.max(tt);
                let hi = fb.min(tb);
                (lo < hi).then(|| {
                    let mid_y = (lo + hi) * 0.5;
                    ((fr, mid_y), (tl, mid_y))
                })
            }
            (PortSide::Top, PortSide::Bottom) => {
                let lo = fl.max(tl);
                let hi = fr.min(tr);
                (lo < hi).then(|| {
                    let mid_x = (lo + hi) * 0.5;
                    ((mid_x, ft), (mid_x, tb))
                })
            }
            (PortSide::Bottom, PortSide::Top) => {
                let lo = fl.max(tl);
                let hi = fr.min(tr);
                (lo < hi).then(|| {
                    let mid_x = (lo + hi) * 0.5;
                    ((mid_x, fb), (mid_x, tt))
                })
            }
            (PortSide::Top, PortSide::Top | PortSide::Left | PortSide::Right)
            | (PortSide::Bottom, PortSide::Bottom | PortSide::Left | PortSide::Right)
            | (PortSide::Left, PortSide::Left | PortSide::Top | PortSide::Bottom)
            | (PortSide::Right, PortSide::Right | PortSide::Top | PortSide::Bottom) => None,
        };
        if let Some((p0, p1)) = projected_pair {
            let shifted = (p0.0 - default_from.0).hypot(p0.1 - default_from.1) > COLLAPSE_EPS
                || (p1.0 - default_to.0).hypot(p1.1 - default_to.1) > COLLAPSE_EPS;
            return (p0, p1, shifted);
        }
    }

    (default_from, default_to, false)
}

const fn exit_sign(side: PortSide) -> f64 {
    match side {
        PortSide::Right | PortSide::Bottom => 1.0,
        PortSide::Left | PortSide::Top => -1.0,
    }
}

fn build_logical_polyline(
    p0: (f64, f64),
    p1: (f64, f64),
    from_side: PortSide,
    route: ValidatedEdgeRoute,
) -> Vec<(f64, f64)> {
    match route {
        ValidatedEdgeRoute::Straight => vec![p0, p1],
        ValidatedEdgeRoute::ElbowPerpendicular => match from_side {
            PortSide::Left | PortSide::Right => vec![p0, (p1.0, p0.1), p1],
            PortSide::Top | PortSide::Bottom => vec![p0, (p0.0, p1.1), p1],
        },
        ValidatedEdgeRoute::ElbowOpposite(bend) => match from_side {
            PortSide::Left | PortSide::Right => {
                let x_mid = match bend {
                    ValidatedElbowBend::Ratio(f) => p0.0 + (p1.0 - p0.0) * f64::from(f),
                    ValidatedElbowBend::Offset(d) => {
                        p0.0 + exit_sign(from_side) * f64::from(d.get())
                    }
                };
                vec![p0, (x_mid, p0.1), (x_mid, p1.1), p1]
            }
            PortSide::Top | PortSide::Bottom => {
                let y_mid = match bend {
                    ValidatedElbowBend::Ratio(f) => p0.1 + (p1.1 - p0.1) * f64::from(f),
                    ValidatedElbowBend::Offset(d) => {
                        p0.1 + exit_sign(from_side) * f64::from(d.get())
                    }
                };
                vec![p0, (p0.0, y_mid), (p1.0, y_mid), p1]
            }
        },
        ValidatedEdgeRoute::Corridor { clearance } => {
            let c = f64::from(clearance.get());
            match from_side {
                PortSide::Top => {
                    let lane_y = p0.1.min(p1.1) - c;
                    vec![p0, (p0.0, lane_y), (p1.0, lane_y), p1]
                }
                PortSide::Bottom => {
                    let lane_y = p0.1.max(p1.1) + c;
                    vec![p0, (p0.0, lane_y), (p1.0, lane_y), p1]
                }
                PortSide::Left => {
                    let lane_x = p0.0.min(p1.0) - c;
                    vec![p0, (lane_x, p0.1), (lane_x, p1.1), p1]
                }
                PortSide::Right => {
                    let lane_x = p0.0.max(p1.0) + c;
                    vec![p0, (lane_x, p0.1), (lane_x, p1.1), p1]
                }
            }
        }
    }
}

/// Drops consecutive coincident points (`hypot <= 1e-6`) and merges strictly forward collinear
/// triples (`|cross| <= 1e-6 * len1 * len2 && dot > 0`).
pub(super) fn collapse_polyline(logical: &[(f64, f64)]) -> Vec<(f64, f64)> {
    let mut dedup: Vec<(f64, f64)> = Vec::with_capacity(logical.len());
    for &pt in logical {
        if let Some(&prev) = dedup.last()
            && (pt.0 - prev.0).hypot(pt.1 - prev.1) <= COLLAPSE_EPS
        {
            continue;
        }
        dedup.push(pt);
    }

    let mut collapsed: Vec<(f64, f64)> = Vec::with_capacity(dedup.len());
    for pt in dedup {
        while let [.., a, b] = collapsed.as_slice() {
            let v1x = b.0 - a.0;
            let v1y = b.1 - a.1;
            let v2x = pt.0 - b.0;
            let v2y = pt.1 - b.1;
            let len1 = v1x.hypot(v1y);
            let len2 = v2x.hypot(v2y);
            let cross = v1x * v2y - v1y * v2x;
            let dot = v1x * v2x + v1y * v2y;
            if cross.abs() <= COLLAPSE_EPS * len1 * len2 && dot > 0.0 {
                collapsed.pop();
            } else {
                break;
            }
        }
        collapsed.push(pt);
    }

    collapsed
}

/// Evaluates label anchor on uncollapsed logical polyline `[q_0, ..., q_M]`.
fn interpolate_label_anchor(logical: &[(f64, f64)], segment: Option<u32>, at: f32) -> (f64, f64) {
    let t = f64::from(at);
    if let Some(seg) = segment {
        let idx = seg as usize;
        if let (Some(&a), Some(&b)) = (logical.get(idx), logical.get(idx + 1)) {
            return (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);
        }
    }

    let Some(&first) = logical.first() else {
        return (0.0, 0.0);
    };
    let seg_lens: Vec<f64> = logical
        .windows(2)
        .filter_map(|w| match w {
            [a, b] => Some((b.0 - a.0).hypot(b.1 - a.1)),
            _ => None,
        })
        .collect();
    let total_len: f64 = seg_lens.iter().sum();
    if !total_len.is_finite() || total_len <= 0.0 {
        return first;
    }

    let target = total_len * t;
    let mut acc = 0.0_f64;
    for (w, &seg_len) in logical.windows(2).zip(&seg_lens) {
        let next_acc = acc + seg_len;
        if seg_len > 0.0
            && target <= next_acc
            && let [a, b] = w
        {
            let local_t = ((target - acc) / seg_len).clamp(0.0, 1.0);
            return (a.0 + (b.0 - a.0) * local_t, a.1 + (b.1 - a.1) * local_t);
        }
        acc = next_acc;
    }
    logical.last().copied().unwrap_or(first)
}
