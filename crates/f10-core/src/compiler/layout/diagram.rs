//! Pass 3b post-place `diagram` connector routing, polyline collapse, label placement, and bounds checks.

use crate::compiler::bind::{BoundConnector, BoundDiagram, BoundEdgeConnector, BoundNode};
use crate::compiler::ingest::{ValidatedEdgeRoute, ValidatedElbowBend, ValidatedPort};
use crate::compiler::layout::solver::{Axis, PageSolver, place_node, pt_coord_f64};
use crate::compiler::layout::{
    AxisConstraint, BoxConstraints, LaidOutConnector, LaidOutDiagram, LaidOutNode, LaidOutNodeKind,
};
use crate::geometry::{Point, Rect};
use crate::spec::PortSide;

const COLLAPSE_EPS: f64 = 1e-6;
const OVERFLOW_TOL_PT: f64 = 1e-3;

/// Resolves all `diagram` nodes on `page_index` in deterministic pre-order `NodeId` order
/// after Pass 3a `place_node` has populated every anchored `box` `Rect`.
pub(super) fn resolve_page_diagrams(
    solver: &mut PageSolver<'_>,
    page_index: usize,
    placed: &mut [Option<LaidOutNode>],
) {
    let diagram_nodes: Vec<_> = solver
        .doc
        .nodes()
        .iter()
        .filter(|node| node.page_index == page_index && matches!(node.kind, BoundNode::Diagram(_)))
        .collect();

    for diagram_node in diagram_nodes {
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
            solve_diagram(solver, diagram_node, bound_diagram, diagram_rect, placed);
        if let Some(Some(slot)) = placed.get_mut(diagram_node.id.as_usize()) {
            slot.kind = LaidOutNodeKind::Diagram(laid_out_diagram);
        }
    }
}

fn solve_diagram(
    solver: &mut PageSolver<'_>,
    diagram_node: &crate::compiler::bind::BoundIndexedNode,
    bound_diagram: &BoundDiagram,
    diagram_rect: Rect,
    placed: &mut [Option<LaidOutNode>],
) -> LaidOutDiagram {
    let (diag_left, diag_top, diag_right, diag_bottom) = rect_edges_f64(diagram_rect);
    let unbounded = BoxConstraints {
        width: AxisConstraint::Unbounded,
        height: AxisConstraint::Unbounded,
    };

    let mut laid_out_connectors = Vec::with_capacity(bound_diagram.connectors.len());
    for (conn_idx, connector) in bound_diagram.connectors.iter().enumerate() {
        match connector {
            BoundConnector::Edge(edge) => {
                let laid_out = solve_edge_connector(
                    solver,
                    diagram_node,
                    conn_idx,
                    edge,
                    (diag_left, diag_top, diag_right, diag_bottom),
                    unbounded,
                    placed,
                );
                laid_out_connectors.push(laid_out);
            }
        }
    }

    LaidOutDiagram {
        connectors: laid_out_connectors,
    }
}

fn solve_edge_connector(
    solver: &mut PageSolver<'_>,
    diagram_node: &crate::compiler::bind::BoundIndexedNode,
    conn_idx: usize,
    edge: &BoundEdgeConnector,
    diag_bounds: (f64, f64, f64, f64),
    unbounded: BoxConstraints,
    placed: &mut [Option<LaidOutNode>],
) -> LaidOutConnector {
    let (diag_left, diag_top, diag_right, diag_bottom) = diag_bounds;
    let from_rect = placed
        .get(edge.from.target_node.as_usize())
        .and_then(Option::as_ref)
        .map_or_else(
            || {
                Rect::from_origin_size(
                    Point {
                        x: crate::geometry::Pt::ZERO,
                        y: crate::geometry::Pt::ZERO,
                    },
                    crate::geometry::Size::ZERO,
                )
            },
            |n| n.rect,
        );
    let to_rect = placed
        .get(edge.to.target_node.as_usize())
        .and_then(Option::as_ref)
        .map_or_else(
            || {
                Rect::from_origin_size(
                    Point {
                        x: crate::geometry::Pt::ZERO,
                        y: crate::geometry::Pt::ZERO,
                    },
                    crate::geometry::Size::ZERO,
                )
            },
            |n| n.rect,
        );

    let (p0, p1) = resolve_edge_endpoints(from_rect, &edge.from, to_rect, &edge.to);
    let logical = build_logical_polyline(p0, p1, edge.from.side, edge.route);

    // Check polyline vertices against `diagram_rect` independently per axis.
    let mut min_x = f64::INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut max_y = f64::NEG_INFINITY;
    for &(px, py) in &logical {
        min_x = min_x.min(px);
        min_y = min_y.min(py);
        max_x = max_x.max(px);
        max_y = max_y.max(py);
    }
    if min_x.is_finite() && max_x.is_finite() {
        let horiz_excess = (diag_left - min_x).max(0.0) + (max_x - diag_right).max(0.0);
        if horiz_excess > OVERFLOW_TOL_PT {
            solver.emit_connector_overflow(diagram_node, conn_idx, Axis::Horizontal, horiz_excess);
        }
    }
    if min_y.is_finite() && max_y.is_finite() {
        let vert_excess = (diag_top - min_y).max(0.0) + (max_y - diag_bottom).max(0.0);
        if vert_excess > OVERFLOW_TOL_PT {
            solver.emit_connector_overflow(diagram_node, conn_idx, Axis::Vertical, vert_excess);
        }
    }

    // Collapse in f64, quantize to Pt(f32), and collapse once more so f32 rounding
    // can never re-introduce duplicate consecutive points or forward-collinear triples.
    let quantized: Vec<(f64, f64)> = collapse_polyline(&logical)
        .into_iter()
        .map(|(x, y)| {
            (
                f64::from(pt_coord_f64(x).get()),
                f64::from(pt_coord_f64(y).get()),
            )
        })
        .collect();
    let render_points = collapse_polyline(&quantized)
        .into_iter()
        .map(|(x, y)| Point {
            x: pt_coord_f64(x),
            y: pt_coord_f64(y),
        })
        .collect();

    let mut label_nodes = Vec::with_capacity(edge.labels.len());
    for label in &edge.labels {
        let anchor_pt = interpolate_label_anchor(&logical, label.segment, label.at);
        let measured = solver.measure_node(label.node, unbounded);
        let cx = anchor_pt.0 + f64::from(label.offset_x.get());
        let cy = anchor_pt.1 + f64::from(label.offset_y.get());
        let label_w = f64::from(measured.size.width().get());
        let label_h = f64::from(measured.size.height().get());
        let origin = Point {
            x: pt_coord_f64(cx - label_w * 0.5),
            y: pt_coord_f64(cy - label_h * 0.5),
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

    LaidOutConnector {
        render_points,
        label_nodes,
    }
}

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
) -> ((f64, f64), (f64, f64)) {
    if from.at.is_none() && to.at.is_none() {
        let (fl, ft, fr, fb) = rect_edges_f64(from_rect);
        let (tl, tt, tr, tb) = rect_edges_f64(to_rect);
        match (from.side, to.side) {
            (PortSide::Left, PortSide::Right) => {
                let lo = ft.max(tt);
                let hi = fb.min(tb);
                if lo < hi {
                    let mid_y = (lo + hi) * 0.5;
                    return ((fl, mid_y), (tr, mid_y));
                }
            }
            (PortSide::Right, PortSide::Left) => {
                let lo = ft.max(tt);
                let hi = fb.min(tb);
                if lo < hi {
                    let mid_y = (lo + hi) * 0.5;
                    return ((fr, mid_y), (tl, mid_y));
                }
            }
            (PortSide::Top, PortSide::Bottom) => {
                let lo = fl.max(tl);
                let hi = fr.min(tr);
                if lo < hi {
                    let mid_x = (lo + hi) * 0.5;
                    return ((mid_x, ft), (mid_x, tb));
                }
            }
            (PortSide::Bottom, PortSide::Top) => {
                let lo = fl.max(tl);
                let hi = fr.min(tr);
                if lo < hi {
                    let mid_x = (lo + hi) * 0.5;
                    return ((mid_x, fb), (mid_x, tt));
                }
            }
            (PortSide::Top, PortSide::Top | PortSide::Left | PortSide::Right)
            | (PortSide::Bottom, PortSide::Bottom | PortSide::Left | PortSide::Right)
            | (PortSide::Left, PortSide::Left | PortSide::Top | PortSide::Bottom)
            | (PortSide::Right, PortSide::Right | PortSide::Top | PortSide::Bottom) => {}
        }
    }

    (
        port_point_f64(from_rect, from.side, from.at.unwrap_or(0.5)),
        port_point_f64(to_rect, to.side, to.at.unwrap_or(0.5)),
    )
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
