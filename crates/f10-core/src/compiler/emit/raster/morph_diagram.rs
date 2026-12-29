//! Semantic `diagram` connector morphing (`MorphActorMode::Diagram` Stage 2):
//! single-source-of-truth `Edge` & `Bus` matching (strict unique ordered `(from, to)` edges,
//! unique `from` buses, unique `to` branches, plus `same_node` 1:1 bypass), equal-count
//! orthogonal-preserving and differing-count normalized arc-length vertex-union polyline
//! morphing with exact arc-length arrowhead shaft trimming, `Bus` unit interpolation reusing
//! `stroke.rs` crossbar sub-span opacity-level grouping, and visibility-first
//! `ValidatedDiagramOverrides` continuity.

use indexmap::{IndexMap, IndexSet};
use tiny_skia::{BlendMode, FilterQuality, PathBuilder, Pixmap, PixmapPaint, Transform};

use crate::compiler::bind::{
    BoundBusConnector, BoundConnector, BoundDiagram, BoundEdgeConnector, BoundStrokeSide,
};
use crate::compiler::emit::common::triangle_arrowhead_vertices;
use crate::compiler::emit::frame::{ValidatedDiagramOverrides, ValidatedTargetOverride};
use crate::compiler::emit::raster::morph::{
    TRANSPARENT_RGBA, allocate_tight_actor_rect, blend_pixmaps_premultiplied_in_place,
    is_stroke_weight_drawable, lerp_f64, lerp_premul_rgba_weighted, scale_pixmap_by_weight_u32,
    scale_pixmap_premultiplied, union_bbox,
};
use crate::compiler::emit::raster::paint::{
    MaskPool, RenderTarget, draw_arrowed_segment, draw_triangle_vertices, make_skia_stroke,
    solid_paint, transform_bbox_corners,
};
use crate::compiler::emit::raster::stroke::{
    BusCrossbarParams, CrossbarSpan, DashedPathCache, STUB_EPS_PT, build_bus_crossbar_spans,
    bus_branch_effective_opacity, bus_trunk_opacity, include_segment_bbox,
    paint_bus_crossbar_params,
};
use crate::compiler::emit::raster::{
    bus_connector_bboxes, connector_points_bbox, expand_bbox_by_transform,
    paint_single_diagram_connector,
};
use crate::compiler::layout::{LaidOutConnector, LaidOutDiagram};
use crate::error::{EmitTarget, F10Error};
use crate::geometry::{Point, Pt};
use crate::id::NodeId;
use crate::spec::{AnchorId, ArrowHead, PortSide, Rgba, StrokeStyle};

/// Single matched `BoundConnector::Edge` index pair.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct MatchedEdgePair {
    pub from_conn_idx: usize,
    pub to_conn_idx: usize,
}

/// Single matched `Bus` branch index pair inside a `MatchedBusPair`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct MatchedBusBranchPair {
    pub from_branch_idx: usize,
    pub to_branch_idx: usize,
}

/// Single matched `BoundConnector::Bus` index pair with its uniquely matched branch pairs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct MatchedBusPair {
    pub from_conn_idx: usize,
    pub to_conn_idx: usize,
    pub matched_branches: Vec<MatchedBusBranchPair>,
    pub from_matched_branches: IndexSet<usize>,
    pub to_matched_branches: IndexSet<usize>,
}

/// Complete deterministic connector matching between two matched `BoundDiagram` nodes, shared
/// between `MorphTopology::build` (connector label pairing) and Stage 2 connector morphing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct DiagramConnectorMatching {
    pub matched_edges: Vec<MatchedEdgePair>,
    pub matched_buses: Vec<MatchedBusPair>,
    pub from_matched_connectors: IndexSet<usize>,
    pub to_matched_connectors: IndexSet<usize>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum UniqueSlot {
    Unique(usize),
    Duplicate,
}

fn record_unique_slot<K>(map: &mut IndexMap<K, UniqueSlot>, key: K, idx: usize)
where
    K: Eq + std::hash::Hash,
{
    match map.get_mut(&key) {
        Some(slot) => *slot = UniqueSlot::Duplicate,
        None => {
            map.insert(key, UniqueSlot::Unique(idx));
        }
    }
}

/// Matches connectors and `Bus` branches between `diag_a` and `diag_b`.
///
/// - `same_node == true`: pairs every connector `(i, i)` and `Bus` branch `(b, b)` 1:1 so
///   same-page transitions never blink duplicate connectors or labels.
/// - `same_node == false`: pairs `Edge` strictly on unique ordered `(from.anchor, to.anchor)`,
///   `Bus` strictly on unique `from.anchor` (disjoint namespace from `Edge`), and `Bus` branches
///   strictly on unique `branch.to.anchor`.
pub(super) fn match_diagram_connectors(
    diag_a: &BoundDiagram,
    diag_b: &BoundDiagram,
    same_node: bool,
) -> DiagramConnectorMatching {
    let mut matched_edges = Vec::new();
    let mut matched_buses = Vec::new();
    let mut from_matched_connectors = IndexSet::new();
    let mut to_matched_connectors = IndexSet::new();

    if same_node {
        for (idx, (conn_a, conn_b)) in diag_a.connectors.iter().zip(&diag_b.connectors).enumerate()
        {
            match (conn_a, conn_b) {
                (BoundConnector::Edge(_), BoundConnector::Edge(_)) => {
                    matched_edges.push(MatchedEdgePair {
                        from_conn_idx: idx,
                        to_conn_idx: idx,
                    });
                    from_matched_connectors.insert(idx);
                    to_matched_connectors.insert(idx);
                }
                (BoundConnector::Bus(bus_a), BoundConnector::Bus(bus_b)) => {
                    let count = bus_a.branches.len().min(bus_b.branches.len());
                    let mut matched_branches = Vec::with_capacity(count);
                    let mut from_matched_branches = IndexSet::with_capacity(count);
                    let mut to_matched_branches = IndexSet::with_capacity(count);
                    for b_idx in 0..count {
                        matched_branches.push(MatchedBusBranchPair {
                            from_branch_idx: b_idx,
                            to_branch_idx: b_idx,
                        });
                        from_matched_branches.insert(b_idx);
                        to_matched_branches.insert(b_idx);
                    }
                    matched_buses.push(MatchedBusPair {
                        from_conn_idx: idx,
                        to_conn_idx: idx,
                        matched_branches,
                        from_matched_branches,
                        to_matched_branches,
                    });
                    from_matched_connectors.insert(idx);
                    to_matched_connectors.insert(idx);
                }
                (BoundConnector::Edge(_), BoundConnector::Bus(_))
                | (BoundConnector::Bus(_), BoundConnector::Edge(_)) => {}
            }
        }
        return DiagramConnectorMatching {
            matched_edges,
            matched_buses,
            from_matched_connectors,
            to_matched_connectors,
        };
    }

    let mut edges_a: IndexMap<(&AnchorId, &AnchorId), UniqueSlot> = IndexMap::new();
    let mut buses_a: IndexMap<&AnchorId, UniqueSlot> = IndexMap::new();
    for (idx, conn) in diag_a.connectors.iter().enumerate() {
        match conn {
            BoundConnector::Edge(edge) => {
                record_unique_slot(&mut edges_a, (&edge.from.anchor, &edge.to.anchor), idx);
            }
            BoundConnector::Bus(bus) => {
                record_unique_slot(&mut buses_a, &bus.from.anchor, idx);
            }
        }
    }

    let mut edges_b: IndexMap<(&AnchorId, &AnchorId), UniqueSlot> = IndexMap::new();
    let mut buses_b: IndexMap<&AnchorId, UniqueSlot> = IndexMap::new();
    for (idx, conn) in diag_b.connectors.iter().enumerate() {
        match conn {
            BoundConnector::Edge(edge) => {
                record_unique_slot(&mut edges_b, (&edge.from.anchor, &edge.to.anchor), idx);
            }
            BoundConnector::Bus(bus) => {
                record_unique_slot(&mut buses_b, &bus.from.anchor, idx);
            }
        }
    }

    for (to_idx, conn_b) in diag_b.connectors.iter().enumerate() {
        match conn_b {
            BoundConnector::Edge(edge_b) => {
                let key = (&edge_b.from.anchor, &edge_b.to.anchor);
                if edges_b.get(&key) == Some(&UniqueSlot::Unique(to_idx))
                    && let Some(&UniqueSlot::Unique(from_idx)) = edges_a.get(&key)
                {
                    matched_edges.push(MatchedEdgePair {
                        from_conn_idx: from_idx,
                        to_conn_idx: to_idx,
                    });
                    from_matched_connectors.insert(from_idx);
                    to_matched_connectors.insert(to_idx);
                }
            }
            BoundConnector::Bus(bus_b) => {
                let key = &bus_b.from.anchor;
                if buses_b.get(key) == Some(&UniqueSlot::Unique(to_idx))
                    && let Some(&UniqueSlot::Unique(from_idx)) = buses_a.get(key)
                    && let Some(BoundConnector::Bus(bus_a)) = diag_a.connectors.get(from_idx)
                {
                    let mut branches_a: IndexMap<&AnchorId, UniqueSlot> = IndexMap::new();
                    for (b_idx, br) in bus_a.branches.iter().enumerate() {
                        record_unique_slot(&mut branches_a, &br.to.anchor, b_idx);
                    }
                    let mut branches_b: IndexMap<&AnchorId, UniqueSlot> = IndexMap::new();
                    for (b_idx, br) in bus_b.branches.iter().enumerate() {
                        record_unique_slot(&mut branches_b, &br.to.anchor, b_idx);
                    }

                    let mut matched_branches = Vec::new();
                    let mut from_matched_branches = IndexSet::new();
                    let mut to_matched_branches = IndexSet::new();
                    for (to_b, br_b) in bus_b.branches.iter().enumerate() {
                        let br_key = &br_b.to.anchor;
                        if branches_b.get(br_key) == Some(&UniqueSlot::Unique(to_b))
                            && let Some(&UniqueSlot::Unique(from_b)) = branches_a.get(br_key)
                        {
                            matched_branches.push(MatchedBusBranchPair {
                                from_branch_idx: from_b,
                                to_branch_idx: to_b,
                            });
                            from_matched_branches.insert(from_b);
                            to_matched_branches.insert(to_b);
                        }
                    }

                    matched_buses.push(MatchedBusPair {
                        from_conn_idx: from_idx,
                        to_conn_idx: to_idx,
                        matched_branches,
                        from_matched_branches,
                        to_matched_branches,
                    });
                    from_matched_connectors.insert(from_idx);
                    to_matched_connectors.insert(to_idx);
                }
            }
        }
    }

    DiagramConnectorMatching {
        matched_edges,
        matched_buses,
        from_matched_connectors,
        to_matched_connectors,
    }
}

/// Borrowed execution context passed from `MorphActorMode::Diagram` Stage 2 scheduling.
pub(super) struct DiagramConnectorsMorphArgs<'a> {
    pub dashed_paths: &'a mut DashedPathCache,
    pub base_scale: f32,
    pub from_node: NodeId,
    pub to_node: NodeId,
    pub bound_a: &'a BoundDiagram,
    pub bound_b: &'a BoundDiagram,
    pub laid_a: &'a LaidOutDiagram,
    pub laid_b: &'a LaidOutDiagram,
    pub ts_a: Transform,
    pub ts_b: Transform,
    pub op_a: f32,
    pub op_b: f32,
    pub alpha_a: f32,
    pub alpha_b: f32,
    pub ov_a: Option<&'a ValidatedDiagramOverrides>,
    pub ov_b: Option<&'a ValidatedDiagramOverrides>,
    pub progress: f32,
}

// ============================================================================
// Polyline alignment, arc-length arrowhead trimming, and bbox helpers
// ============================================================================

#[inline]
fn diagonal_arrow_pad(weight: f32, start_arrow: ArrowHead, end_arrow: ArrowHead) -> f32 {
    let w_pos = weight.max(0.0);
    let w64 = f64::from(w_pos);
    let mut pad = w64 * 0.5;
    for head in [start_arrow, end_arrow] {
        if let Some(dims) = head.dimensions(w64) {
            pad = pad.max(dims.length.hypot(dims.width * 0.5));
        }
    }
    (pad as f32).max(w_pos * 5.0)
}

fn polyline_total_len(pts: &[(f64, f64)]) -> f64 {
    let mut total = 0.0_f64;
    for pair in pts.windows(2) {
        let [a, b] = *pair else {
            continue;
        };
        total += (b.0 - a.0).hypot(b.1 - a.1);
    }
    total
}

fn normalized_arc_stops(pts: &[(f64, f64)], total_len: f64) -> Vec<f64> {
    let mut stops = Vec::with_capacity(pts.len());
    if pts.is_empty() {
        return stops;
    }
    stops.push(0.0_f64);
    let mut acc = 0.0_f64;
    let last_idx = pts.len().saturating_sub(1);
    for (idx, pair) in pts.windows(2).enumerate() {
        let [a, b] = *pair else {
            continue;
        };
        acc += (b.0 - a.0).hypot(b.1 - a.1);
        if idx + 1 == last_idx {
            stops.push(1.0_f64);
        } else {
            stops.push((acc / total_len).clamp(0.0, 1.0));
        }
    }
    stops
}

/// 2D point in `f64` page-`pt` space.
pub(super) type Pt2 = (f64, f64);

#[derive(Clone, Copy)]
struct PolySeg {
    a: Pt2,
    b: Pt2,
    len: f64,
}

fn evaluate_polyline_at_stops(pts: &[Pt2], total_len: f64, stops: &[f64]) -> Vec<Pt2> {
    let (Some(&first), Some(&last)) = (pts.first(), pts.last()) else {
        return Vec::new();
    };
    let segs: Vec<PolySeg> = pts
        .windows(2)
        .filter_map(|pair| {
            let [a, b] = *pair else {
                return None;
            };
            let len = (b.0 - a.0).hypot(b.1 - a.1);
            (len > 0.0).then_some(PolySeg { a, b, len })
        })
        .collect();
    if segs.is_empty() {
        return vec![first; stops.len()];
    }

    let mut out = Vec::with_capacity(stops.len());
    let mut seg_idx = 0_usize;
    let mut seg_start_s = 0.0_f64;

    for &u in stops {
        if u <= 0.0 {
            out.push(first);
            continue;
        }
        if u >= 1.0 {
            out.push(last);
            continue;
        }
        let target_s = (u * total_len).clamp(0.0, total_len);
        while seg_idx + 1 < segs.len() {
            let Some(seg) = segs.get(seg_idx) else {
                break;
            };
            let seg_end_s = seg_start_s + seg.len;
            if target_s <= seg_end_s {
                break;
            }
            seg_start_s = seg_end_s;
            seg_idx += 1;
        }
        if let Some(seg) = segs.get(seg_idx) {
            let t = if seg.len > 0.0 {
                ((target_s - seg_start_s) / seg.len).clamp(0.0, 1.0)
            } else {
                0.0
            };
            out.push((lerp_f64(seg.a.0, seg.b.0, t), lerp_f64(seg.a.1, seg.b.1, t)));
        } else {
            out.push(last);
        }
    }
    out
}

/// Aligns two open polylines for linear vertex interpolation:
/// - Equal non-collapsed counts (`len >= 2`): preserves vertices 1:1 (exact 90-degree bends).
/// - Collapsed side (`len < 2` or length `<= 1e-12`): expands from/collapses into its anchor.
/// - Differing positive-length counts: merges normalized cumulative arc-length stops `u_a U u_b`
///   sorted with `f64::total_cmp`, deduplicated within `1e-9`, pinned at `0.0` and `1.0`.
pub(super) fn align_open_polylines(pts_a: &[Pt2], pts_b: &[Pt2]) -> (Vec<Pt2>, Vec<Pt2>) {
    if pts_a.iter().any(|&(x, y)| !x.is_finite() || !y.is_finite())
        || pts_b.iter().any(|&(x, y)| !x.is_finite() || !y.is_finite())
    {
        return (Vec::new(), Vec::new());
    }

    let len_a = polyline_total_len(pts_a);
    let len_b = polyline_total_len(pts_b);
    let collapsed_a = pts_a.len() < 2 || !len_a.is_finite() || len_a <= 1e-12;
    let collapsed_b = pts_b.len() < 2 || !len_b.is_finite() || len_b <= 1e-12;

    if collapsed_a && collapsed_b {
        return (Vec::new(), Vec::new());
    }
    if collapsed_a {
        let Some(&p0) = pts_a.first() else {
            return (Vec::new(), Vec::new());
        };
        return (vec![p0; pts_b.len()], pts_b.to_vec());
    }
    if collapsed_b {
        let Some(&p0) = pts_b.first() else {
            return (Vec::new(), Vec::new());
        };
        return (pts_a.to_vec(), vec![p0; pts_a.len()]);
    }
    if pts_a.len() == pts_b.len() {
        return (pts_a.to_vec(), pts_b.to_vec());
    }

    let mut raw_stops = normalized_arc_stops(pts_a, len_a);
    raw_stops.extend(normalized_arc_stops(pts_b, len_b));
    raw_stops.sort_by(f64::total_cmp);

    let mut merged = Vec::with_capacity(raw_stops.len());
    merged.push(0.0_f64);
    for u in raw_stops {
        if u <= 1e-9 || u >= 1.0 - 1e-9 {
            continue;
        }
        if merged.last().is_none_or(|&prev| u - prev > 1e-9) {
            merged.push(u);
        }
    }
    merged.push(1.0_f64);

    let eval_a = evaluate_polyline_at_stops(pts_a, len_a, &merged);
    let eval_b = evaluate_polyline_at_stops(pts_b, len_b, &merged);
    (eval_a, eval_b)
}

fn polyline_bbox_f64(pts: &[(f64, f64)], pad: f32) -> Option<[f32; 4]> {
    let mut min_x = f32::INFINITY;
    let mut min_y = f32::INFINITY;
    let mut max_x = f32::NEG_INFINITY;
    let mut max_y = f32::NEG_INFINITY;
    let mut any = false;
    let p = if pad.is_finite() { pad.max(0.0) } else { 0.0 };
    for &(x64, y64) in pts {
        let x = x64 as f32;
        let y = y64 as f32;
        if !x.is_finite() || !y.is_finite() {
            continue;
        }
        min_x = min_x.min(x - p);
        min_y = min_y.min(y - p);
        max_x = max_x.max(x + p);
        max_y = max_y.max(y + p);
        any = true;
    }
    any.then_some([min_x, min_y, max_x, max_y])
}

/// Paints a cleaned morphed polyline (`clean_pts` has consecutive vertices separated by `> STUB_EPS_PT`)
/// with exact arc-length arrowhead shaft trimming so transiently short legs never poke shaft stubs
/// into arrowheads.
fn paint_morphed_polyline_with_arrows(
    target: &mut RenderTarget<'_>,
    clean_pts: &[(f64, f64)],
    side: BoundStrokeSide,
    start_arrow: ArrowHead,
    end_arrow: ArrowHead,
) -> Result<(), F10Error> {
    if !side.weight.is_positive() || clean_pts.len() < 2 {
        return Ok(());
    }
    if let [p0, p1] = clean_pts {
        return draw_arrowed_segment(
            target,
            (p0.0 as f32, p0.1 as f32),
            (p1.0 as f32, p1.1 as f32),
            side,
            start_arrow,
            end_arrow,
        );
    }

    let total_len = polyline_total_len(clean_pts);
    if !total_len.is_finite() || total_len <= STUB_EPS_PT {
        return Ok(());
    }

    let ([p0, p1, ..], [.., pm, pn]) = (clean_pts, clean_pts) else {
        return Ok(());
    };
    let sdx = p1.0 - p0.0;
    let sdy = p1.1 - p0.1;
    let s_len = sdx.hypot(sdy);
    let edx = pn.0 - pm.0;
    let edy = pn.1 - pm.1;
    let e_len = edx.hypot(edy);
    if !s_len.is_finite() || !e_len.is_finite() || s_len <= STUB_EPS_PT || e_len <= STUB_EPS_PT {
        return Ok(());
    }

    let start_dir = (-sdx / s_len, -sdy / s_len);
    let end_dir = (edx / e_len, edy / e_len);

    let weight_f64 = f64::from(side.weight.get());
    let start_trim = start_arrow.dimensions(weight_f64).map_or(0.0, |d| d.length);
    let end_trim = end_arrow.dimensions(weight_f64).map_or(0.0, |d| d.length);
    if !start_trim.is_finite() || !end_trim.is_finite() {
        return Ok(());
    }

    if total_len > start_trim + end_trim + STUB_EPS_PT {
        let s_lo = start_trim;
        let s_hi = total_len - end_trim;
        let mut shaft_pts: Vec<(f32, f32)> = Vec::with_capacity(clean_pts.len() + 2);
        let mut acc = 0.0_f64;

        for pair in clean_pts.windows(2) {
            let [a, b] = *pair else {
                continue;
            };
            let seg_len = (b.0 - a.0).hypot(b.1 - a.1);
            let seg_s0 = acc;
            let seg_s1 = acc + seg_len;
            acc = seg_s1;
            if seg_len <= 0.0 || seg_s1 <= s_lo + 1e-12 || seg_s0 >= s_hi - 1e-12 {
                continue;
            }
            let t0 = if seg_s0 < s_lo {
                ((s_lo - seg_s0) / seg_len).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let t1 = if seg_s1 > s_hi {
                ((s_hi - seg_s0) / seg_len).clamp(0.0, 1.0)
            } else {
                1.0
            };
            if t1 <= t0 {
                continue;
            }
            let p_lo = (lerp_f64(a.0, b.0, t0) as f32, lerp_f64(a.1, b.1, t0) as f32);
            let p_hi = (lerp_f64(a.0, b.0, t1) as f32, lerp_f64(a.1, b.1, t1) as f32);
            if !p_lo.0.is_finite()
                || !p_lo.1.is_finite()
                || !p_hi.0.is_finite()
                || !p_hi.1.is_finite()
            {
                continue;
            }
            if shaft_pts.is_empty() {
                shaft_pts.push(p_lo);
            }
            if shaft_pts.last().is_none_or(|&prev| {
                (f64::from(p_hi.0) - f64::from(prev.0)).hypot(f64::from(p_hi.1) - f64::from(prev.1))
                    > STUB_EPS_PT
            }) {
                shaft_pts.push(p_hi);
            }
        }

        if let [first, rest @ ..] = shaft_pts.as_slice()
            && !rest.is_empty()
        {
            let skia_stroke = make_skia_stroke(side)?;
            let mut pb = PathBuilder::new();
            pb.move_to(first.0, first.1);
            for &(x, y) in rest {
                pb.line_to(x, y);
            }
            if let Some(path) = pb.finish() {
                let paint = solid_paint(side.color);
                target.stroke_path_in_page(&path, &paint, &skia_stroke);
            }
        }
    }

    if let Some(dims) = start_arrow.dimensions(weight_f64) {
        let verts = triangle_arrowhead_vertices(*p0, start_dir, dims, EmitTarget::Raster)?;
        draw_triangle_vertices(target, verts, side.color);
    }
    if let Some(dims) = end_arrow.dimensions(weight_f64) {
        let verts = triangle_arrowhead_vertices(*pn, end_dir, dims, EmitTarget::Raster)?;
        draw_triangle_vertices(target, verts, side.color);
    }

    Ok(())
}

// ============================================================================
// Visibility-first override helpers & resting connector bbox / crossfade
// ============================================================================

fn is_override_hidden(ov: Option<&ValidatedTargetOverride>) -> bool {
    let Some(ov) = ov else {
        return false;
    };
    ov.opacity.is_some_and(|o| o <= 0.0)
        || ov.transform.is_some_and(|t| t.is_singular())
        || ov.stroke_reveal.is_some_and(|sr| sr.progress <= 0.0)
}

fn override_has_partial_reveal_or_non_unit_scale(ov: Option<&ValidatedTargetOverride>) -> bool {
    let Some(ov) = ov else {
        return false;
    };
    let partial_reveal = ov
        .stroke_reveal
        .is_some_and(|sr| sr.progress > 0.0 && sr.progress < 1.0);
    let non_unit_scale = ov
        .transform
        .is_some_and(|t| t.scale_x != 1.0 || t.scale_y != 1.0);
    partial_reveal || non_unit_scale
}

fn pure_translate(ov: Option<&ValidatedTargetOverride>) -> (f64, f64) {
    ov.and_then(|o| o.transform).map_or((0.0, 0.0), |t| {
        (f64::from(t.translate_x), f64::from(t.translate_y))
    })
}

fn single_connector_local_bbox(
    bound_conn: &BoundConnector,
    laid_out_conn: &LaidOutConnector,
    conn_idx: usize,
    diag_ov: Option<&ValidatedDiagramOverrides>,
) -> Option<[f32; 4]> {
    let conn_ov = diag_ov
        .and_then(|d| d.connector_overrides.get(&conn_idx))
        .filter(|ov| !ov.is_resting_identity());
    match (bound_conn, laid_out_conn) {
        (BoundConnector::Edge(edge), LaidOutConnector::Edge { render_points, .. }) => {
            let pad =
                diagonal_arrow_pad(edge.stroke.weight.get(), edge.start_arrow, edge.end_arrow);
            let base = connector_points_bbox(render_points, pad)?;
            Some(match conn_ov.and_then(|o| o.transform) {
                Some(tr) => expand_bbox_by_transform(base, base, tr),
                None => base,
            })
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
            let (resting, local_layer) = bus_connector_bboxes(
                bus,
                *trunk,
                *crossbar,
                drops,
                conn_idx,
                diag_ov.map(|d| &d.bus_branch_overrides),
            )?;
            let pad = diagonal_arrow_pad(bus.stroke.weight.get(), bus.start_arrow, bus.end_arrow);
            let expanded_local = [
                local_layer[0] - pad,
                local_layer[1] - pad,
                local_layer[2] + pad,
                local_layer[3] + pad,
            ];
            Some(match conn_ov.and_then(|o| o.transform) {
                Some(tr) => expand_bbox_by_transform(expanded_local, resting, tr),
                None => expanded_local,
            })
        }
        (BoundConnector::Edge(_), LaidOutConnector::Bus { .. })
        | (BoundConnector::Bus(_), LaidOutConnector::Edge { .. }) => None,
    }
}

struct ConnectorEndpointFallback<'a> {
    node_id: NodeId,
    conn_idx: usize,
    bound_conn: &'a BoundConnector,
    laid_out_conn: &'a LaidOutConnector,
    ts: Transform,
    op: f32,
    diag_ov: Option<&'a ValidatedDiagramOverrides>,
    visible: bool,
}

/// Tight-bbox endpoint-exact `/ 256` crossfade for a single matched `Edge` or `Bus` when a
/// visible endpoint carries partial `stroke_reveal`, non-unit `Transform2D` scale, or a `Bus`
/// orientation flip.
fn render_single_connector_endpoint_crossfade(
    dst_target: &mut RenderTarget<'_>,
    dashed_paths: &mut DashedPathCache,
    base_scale: f32,
    ep_a: &ConnectorEndpointFallback<'_>,
    ep_b: &ConnectorEndpointFallback<'_>,
    progress: f32,
) -> Result<(), F10Error> {
    let bbox_a = if ep_a.visible {
        single_connector_local_bbox(
            ep_a.bound_conn,
            ep_a.laid_out_conn,
            ep_a.conn_idx,
            ep_a.diag_ov,
        )
        .and_then(|b| transform_bbox_corners(ep_a.ts, b))
    } else {
        None
    };
    let bbox_b = if ep_b.visible {
        single_connector_local_bbox(
            ep_b.bound_conn,
            ep_b.laid_out_conn,
            ep_b.conn_idx,
            ep_b.diag_ov,
        )
        .and_then(|b| transform_bbox_corners(ep_b.ts, b))
    } else {
        None
    };
    let page_bbox = match (bbox_a, bbox_b) {
        (Some(a), Some(b)) => union_bbox(a, b),
        (Some(a), None) => a,
        (None, Some(b)) => b,
        (None, None) => return Ok(()),
    };
    let Some(px_bounds) = transform_bbox_corners(dst_target.page_transform(), page_bbox) else {
        return Ok(());
    };
    let Some((lx0, ly0, lw, lh)) = allocate_tight_actor_rect(dst_target, px_bounds)? else {
        return Ok(());
    };
    let base_off_ts = Transform::from_translate(-(lx0 as f32), -(ly0 as f32))
        .pre_concat(dst_target.page_transform());

    let w_b = (f64::from(progress).clamp(0.0, 1.0) * 256.0).round() as u32;
    let w_a = 256_u32.saturating_sub(w_b);
    let blit_paint = PixmapPaint {
        opacity: 1.0,
        blend_mode: BlendMode::SourceOver,
        quality: FilterQuality::Nearest,
    };

    let render_ep = |pm: &mut Pixmap,
                     mask_pool: &mut MaskPool,
                     dp: &mut DashedPathCache,
                     ep: &ConnectorEndpointFallback<'_>|
     -> Result<(), F10Error> {
        let ep_ts = base_off_ts.pre_concat(ep.ts);
        let mut t = RenderTarget::with_transform(pm, mask_pool, base_scale, ep_ts, false);
        let res = paint_single_diagram_connector(
            &mut t,
            dp,
            ep.node_id,
            ep.conn_idx,
            ep.bound_conn,
            ep.laid_out_conn,
            ep.diag_ov,
        );
        t.finish();
        res?;
        if ep.op < 1.0 {
            scale_pixmap_premultiplied(pm, ep.op);
        }
        Ok(())
    };

    match (bbox_a.is_some(), bbox_b.is_some()) {
        (true, true) => {
            let mut pm_a = Pixmap::new(lw, lh).ok_or_else(|| F10Error::RasterEmitFailed {
                reason: format!("failed to allocate diagram connector crossfade A ({lw}x{lh})"),
            })?;
            let mut pm_b = Pixmap::new(lw, lh).ok_or_else(|| F10Error::RasterEmitFailed {
                reason: format!("failed to allocate diagram connector crossfade B ({lw}x{lh})"),
            })?;
            render_ep(&mut pm_a, dst_target.mask_pool, dashed_paths, ep_a)?;
            render_ep(&mut pm_b, dst_target.mask_pool, dashed_paths, ep_b)?;
            blend_pixmaps_premultiplied_in_place(&mut pm_a, &pm_b, progress);
            dst_target.pixmap.draw_pixmap(
                lx0,
                ly0,
                pm_a.as_ref(),
                &blit_paint,
                Transform::identity(),
                dst_target.clips.active(),
            );
        }
        (true, false) => {
            let mut pm_a = Pixmap::new(lw, lh).ok_or_else(|| F10Error::RasterEmitFailed {
                reason: format!("failed to allocate diagram connector crossfade A ({lw}x{lh})"),
            })?;
            render_ep(&mut pm_a, dst_target.mask_pool, dashed_paths, ep_a)?;
            scale_pixmap_by_weight_u32(&mut pm_a, w_a);
            dst_target.pixmap.draw_pixmap(
                lx0,
                ly0,
                pm_a.as_ref(),
                &blit_paint,
                Transform::identity(),
                dst_target.clips.active(),
            );
        }
        (false, true) => {
            let mut pm_b = Pixmap::new(lw, lh).ok_or_else(|| F10Error::RasterEmitFailed {
                reason: format!("failed to allocate diagram connector crossfade B ({lw}x{lh})"),
            })?;
            render_ep(&mut pm_b, dst_target.mask_pool, dashed_paths, ep_b)?;
            scale_pixmap_by_weight_u32(&mut pm_b, w_b);
            dst_target.pixmap.draw_pixmap(
                lx0,
                ly0,
                pm_b.as_ref(),
                &blit_paint,
                Transform::identity(),
                dst_target.clips.active(),
            );
        }
        (false, false) => {}
    }

    Ok(())
}

// ============================================================================
// Matched Edge morpher
// ============================================================================

struct MatchedEdgeMorphArgs<'a> {
    dashed_paths: &'a mut DashedPathCache,
    base_scale: f32,
    from_node: NodeId,
    to_node: NodeId,
    from_conn_idx: usize,
    to_conn_idx: usize,
    bound_conn_a: &'a BoundConnector,
    bound_conn_b: &'a BoundConnector,
    laid_conn_a: &'a LaidOutConnector,
    laid_conn_b: &'a LaidOutConnector,
    edge_a: &'a BoundEdgeConnector,
    edge_b: &'a BoundEdgeConnector,
    from_point_a: Point,
    from_point_b: Point,
    render_points_a: &'a [Point],
    render_points_b: &'a [Point],
    ts_a: Transform,
    ts_b: Transform,
    op_a: f32,
    op_b: f32,
    ov_a: Option<&'a ValidatedDiagramOverrides>,
    ov_b: Option<&'a ValidatedDiagramOverrides>,
    progress: f32,
}

fn render_matched_edge(
    dst_target: &mut RenderTarget<'_>,
    args: MatchedEdgeMorphArgs<'_>,
) -> Result<(), F10Error> {
    let conn_ov_a = args
        .ov_a
        .and_then(|d| d.connector_overrides.get(&args.from_conn_idx))
        .filter(|ov| !ov.is_resting_identity());
    let conn_ov_b = args
        .ov_b
        .and_then(|d| d.connector_overrides.get(&args.to_conn_idx))
        .filter(|ov| !ov.is_resting_identity());

    let hidden_a = args.op_a <= 0.0 || is_override_hidden(conn_ov_a);
    let hidden_b = args.op_b <= 0.0 || is_override_hidden(conn_ov_b);
    if hidden_a && hidden_b {
        return Ok(());
    }

    let needs_fallback_a = !hidden_a && override_has_partial_reveal_or_non_unit_scale(conn_ov_a);
    let needs_fallback_b = !hidden_b && override_has_partial_reveal_or_non_unit_scale(conn_ov_b);
    if needs_fallback_a || needs_fallback_b {
        return render_single_connector_endpoint_crossfade(
            dst_target,
            args.dashed_paths,
            args.base_scale,
            &ConnectorEndpointFallback {
                node_id: args.from_node,
                conn_idx: args.from_conn_idx,
                bound_conn: args.bound_conn_a,
                laid_out_conn: args.laid_conn_a,
                ts: args.ts_a,
                op: args.op_a,
                diag_ov: args.ov_a,
                visible: !hidden_a,
            },
            &ConnectorEndpointFallback {
                node_id: args.to_node,
                conn_idx: args.to_conn_idx,
                bound_conn: args.bound_conn_b,
                laid_out_conn: args.laid_conn_b,
                ts: args.ts_b,
                op: args.op_b,
                diag_ov: args.ov_b,
                visible: !hidden_b,
            },
            args.progress,
        );
    }

    let (eff_op_a, tr_a) = if hidden_a {
        (0.0_f64, (0.0_f64, 0.0_f64))
    } else {
        let ov_op = f64::from(
            conn_ov_a
                .and_then(|o| o.opacity)
                .unwrap_or(1.0)
                .clamp(0.0, 1.0),
        );
        (f64::from(args.op_a) * ov_op, pure_translate(conn_ov_a))
    };
    let (eff_op_b, tr_b) = if hidden_b {
        (0.0_f64, (0.0_f64, 0.0_f64))
    } else {
        let ov_op = f64::from(
            conn_ov_b
                .and_then(|o| o.opacity)
                .unwrap_or(1.0)
                .clamp(0.0, 1.0),
        );
        (f64::from(args.op_b) * ov_op, pure_translate(conn_ov_b))
    };

    let shift_a = (
        f64::from(args.ts_a.tx) + tr_a.0,
        f64::from(args.ts_a.ty) + tr_a.1,
    );
    let shift_b = (
        f64::from(args.ts_b.tx) + tr_b.0,
        f64::from(args.ts_b.ty) + tr_b.1,
    );

    let shift_edge_pts =
        |render_pts: &[Point], fallback_from: Point, shift: (f64, f64)| -> Vec<(f64, f64)> {
            if render_pts.len() >= 2 {
                render_pts
                    .iter()
                    .map(|pt| {
                        (
                            f64::from(pt.x.get()) + shift.0,
                            f64::from(pt.y.get()) + shift.1,
                        )
                    })
                    .collect()
            } else {
                vec![(
                    f64::from(fallback_from.x.get()) + shift.0,
                    f64::from(fallback_from.y.get()) + shift.1,
                )]
            }
        };

    let pts_a = shift_edge_pts(args.render_points_a, args.from_point_a, shift_a);
    let pts_b = shift_edge_pts(args.render_points_b, args.from_point_b, shift_b);
    let (aligned_a, aligned_b) = align_open_polylines(&pts_a, &pts_b);
    if aligned_a.len() < 2 || aligned_a.len() != aligned_b.len() {
        return Ok(());
    }

    let p = f64::from(args.progress);
    let mut clean_pts: Vec<(f64, f64)> = Vec::with_capacity(aligned_a.len());
    for (&(ax, ay), &(bx, by)) in aligned_a.iter().zip(&aligned_b) {
        let pt = (lerp_f64(ax, bx, p), lerp_f64(ay, by, p));
        if !pt.0.is_finite() || !pt.1.is_finite() {
            return Ok(());
        }
        if clean_pts
            .last()
            .is_none_or(|&prev| (pt.0 - prev.0).hypot(pt.1 - prev.1) > STUB_EPS_PT)
        {
            clean_pts.push(pt);
        }
    }
    if clean_pts.len() < 2 || polyline_total_len(&clean_pts) <= STUB_EPS_PT {
        return Ok(());
    }

    // One-sided visible fast path: render directly under the visible endpoint's style, weight,
    // color, and arrowheads at `lerp(eff_op_a, eff_op_b, p)`.
    if hidden_a || hidden_b {
        let (vis_edge, op_p_f64) = if hidden_a {
            (args.edge_b, lerp_f64(0.0, eff_op_b, p))
        } else {
            (args.edge_a, lerp_f64(eff_op_a, 0.0, p))
        };
        if !op_p_f64.is_finite() || op_p_f64 <= 0.0 {
            return Ok(());
        }
        let weight_p = vis_edge.stroke.weight.get();
        if vis_edge.stroke.color.a == 0
            || !is_stroke_weight_drawable(vis_edge.stroke.style, weight_p)
        {
            return Ok(());
        }
        let op_p = op_p_f64.clamp(0.0, 1.0) as f32;
        let pad = diagonal_arrow_pad(weight_p, vis_edge.start_arrow, vis_edge.end_arrow);
        let Some(edge_bbox) = polyline_bbox_f64(&clean_pts, pad) else {
            return Ok(());
        };
        if op_p < 1.0 {
            return dst_target.with_opacity_layer(op_p, edge_bbox, |t| {
                paint_morphed_polyline_with_arrows(
                    t,
                    &clean_pts,
                    vis_edge.stroke,
                    vis_edge.start_arrow,
                    vis_edge.end_arrow,
                )
            });
        }
        return paint_morphed_polyline_with_arrows(
            dst_target,
            &clean_pts,
            vis_edge.stroke,
            vis_edge.start_arrow,
            vis_edge.end_arrow,
        );
    }

    let wa_f64 = if args.edge_a.stroke.weight.is_positive() {
        f64::from(args.edge_a.stroke.weight.get())
    } else {
        0.0
    };
    let wb_f64 = if args.edge_b.stroke.weight.is_positive() {
        f64::from(args.edge_b.stroke.weight.get())
    } else {
        0.0
    };
    let weight_p = lerp_f64(wa_f64, wb_f64, p) as f32;
    let ca = if args.edge_a.stroke.weight.is_positive() {
        args.edge_a.stroke.color
    } else {
        TRANSPARENT_RGBA
    };
    let cb = if args.edge_b.stroke.weight.is_positive() {
        args.edge_b.stroke.color
    } else {
        TRANSPARENT_RGBA
    };

    if args.edge_a.stroke.style == args.edge_b.stroke.style
        && args.edge_a.start_arrow == args.edge_b.start_arrow
        && args.edge_a.end_arrow == args.edge_b.end_arrow
    {
        if !is_stroke_weight_drawable(args.edge_a.stroke.style, weight_p) {
            return Ok(());
        }
        let Ok(weight_pt) = Pt::positive("morph_edge_weight", weight_p) else {
            return Ok(());
        };
        let op_p_f64 = lerp_f64(eff_op_a, eff_op_b, p);
        if !op_p_f64.is_finite() || op_p_f64 <= 0.0 {
            return Ok(());
        }
        let op_p = op_p_f64.clamp(0.0, 1.0) as f32;
        let (wa_scale, wb_scale) = if op_p < 1.0 {
            (eff_op_a / op_p_f64, eff_op_b / op_p_f64)
        } else {
            (1.0, 1.0)
        };
        let color_p = lerp_premul_rgba_weighted(ca, wa_scale, cb, wb_scale, p);
        if color_p.a == 0 {
            return Ok(());
        }
        let side = BoundStrokeSide {
            weight: weight_pt,
            color: color_p,
            style: args.edge_a.stroke.style,
        };
        if op_p < 1.0 {
            let pad = diagonal_arrow_pad(weight_p, args.edge_a.start_arrow, args.edge_a.end_arrow);
            let Some(edge_bbox) = polyline_bbox_f64(&clean_pts, pad) else {
                return Ok(());
            };
            dst_target.with_opacity_layer(op_p, edge_bbox, |t| {
                paint_morphed_polyline_with_arrows(
                    t,
                    &clean_pts,
                    side,
                    args.edge_a.start_arrow,
                    args.edge_a.end_arrow,
                )
            })
        } else {
            paint_morphed_polyline_with_arrows(
                dst_target,
                &clean_pts,
                side,
                args.edge_a.start_arrow,
                args.edge_a.end_arrow,
            )
        }
    } else {
        // Mismatched style or arrowheads: paint interpolated polyline under A and B styles into
        // tight-bbox transparent pixmaps and `/ 256`-blend at `progress`.
        let draw_a = ca.a > 0 && is_stroke_weight_drawable(args.edge_a.stroke.style, weight_p);
        let draw_b = cb.a > 0 && is_stroke_weight_drawable(args.edge_b.stroke.style, weight_p);
        if !draw_a && !draw_b {
            return Ok(());
        }
        let Ok(weight_pt) = Pt::positive("morph_edge_weight", weight_p) else {
            return Ok(());
        };
        let pad_a = if draw_a {
            diagonal_arrow_pad(weight_p, args.edge_a.start_arrow, args.edge_a.end_arrow)
        } else {
            0.0
        };
        let pad_b = if draw_b {
            diagonal_arrow_pad(weight_p, args.edge_b.start_arrow, args.edge_b.end_arrow)
        } else {
            0.0
        };
        let Some(edge_bbox) = polyline_bbox_f64(&clean_pts, pad_a.max(pad_b)) else {
            return Ok(());
        };
        let Some(px_bounds) = transform_bbox_corners(dst_target.page_transform(), edge_bbox) else {
            return Ok(());
        };
        let Some((lx0, ly0, lw, lh)) = allocate_tight_actor_rect(dst_target, px_bounds)? else {
            return Ok(());
        };
        let off_ts = Transform::from_translate(-(lx0 as f32), -(ly0 as f32))
            .pre_concat(dst_target.page_transform());

        let w_b = (p.clamp(0.0, 1.0) * 256.0).round() as u32;
        let w_a = 256_u32.saturating_sub(w_b);
        let blit_paint = PixmapPaint {
            opacity: 1.0,
            blend_mode: BlendMode::SourceOver,
            quality: FilterQuality::Nearest,
        };

        let paint_side = |pm: &mut Pixmap,
                          mask_pool: &mut MaskPool,
                          color: Rgba,
                          style: StrokeStyle,
                          start_arrow: ArrowHead,
                          end_arrow: ArrowHead,
                          eff_op: f64|
         -> Result<(), F10Error> {
            let side = BoundStrokeSide {
                weight: weight_pt,
                color,
                style,
            };
            let mut t = RenderTarget::with_transform(pm, mask_pool, args.base_scale, off_ts, false);
            let res = paint_morphed_polyline_with_arrows(
                &mut t,
                &clean_pts,
                side,
                start_arrow,
                end_arrow,
            );
            t.finish();
            res?;
            if eff_op < 1.0 {
                scale_pixmap_premultiplied(pm, eff_op as f32);
            }
            Ok(())
        };

        match (draw_a, draw_b) {
            (true, true) => {
                let mut pm_a = Pixmap::new(lw, lh).ok_or_else(|| F10Error::RasterEmitFailed {
                    reason: format!("failed to allocate morph edge style A ({lw}x{lh})"),
                })?;
                let mut pm_b = Pixmap::new(lw, lh).ok_or_else(|| F10Error::RasterEmitFailed {
                    reason: format!("failed to allocate morph edge style B ({lw}x{lh})"),
                })?;
                paint_side(
                    &mut pm_a,
                    dst_target.mask_pool,
                    ca,
                    args.edge_a.stroke.style,
                    args.edge_a.start_arrow,
                    args.edge_a.end_arrow,
                    eff_op_a,
                )?;
                paint_side(
                    &mut pm_b,
                    dst_target.mask_pool,
                    cb,
                    args.edge_b.stroke.style,
                    args.edge_b.start_arrow,
                    args.edge_b.end_arrow,
                    eff_op_b,
                )?;
                blend_pixmaps_premultiplied_in_place(&mut pm_a, &pm_b, args.progress);
                dst_target.pixmap.draw_pixmap(
                    lx0,
                    ly0,
                    pm_a.as_ref(),
                    &blit_paint,
                    Transform::identity(),
                    dst_target.clips.active(),
                );
            }
            (true, false) => {
                let mut pm_a = Pixmap::new(lw, lh).ok_or_else(|| F10Error::RasterEmitFailed {
                    reason: format!("failed to allocate morph edge style A ({lw}x{lh})"),
                })?;
                paint_side(
                    &mut pm_a,
                    dst_target.mask_pool,
                    ca,
                    args.edge_a.stroke.style,
                    args.edge_a.start_arrow,
                    args.edge_a.end_arrow,
                    eff_op_a,
                )?;
                scale_pixmap_by_weight_u32(&mut pm_a, w_a);
                dst_target.pixmap.draw_pixmap(
                    lx0,
                    ly0,
                    pm_a.as_ref(),
                    &blit_paint,
                    Transform::identity(),
                    dst_target.clips.active(),
                );
            }
            (false, true) => {
                let mut pm_b = Pixmap::new(lw, lh).ok_or_else(|| F10Error::RasterEmitFailed {
                    reason: format!("failed to allocate morph edge style B ({lw}x{lh})"),
                })?;
                paint_side(
                    &mut pm_b,
                    dst_target.mask_pool,
                    cb,
                    args.edge_b.stroke.style,
                    args.edge_b.start_arrow,
                    args.edge_b.end_arrow,
                    eff_op_b,
                )?;
                scale_pixmap_by_weight_u32(&mut pm_b, w_b);
                dst_target.pixmap.draw_pixmap(
                    lx0,
                    ly0,
                    pm_b.as_ref(),
                    &blit_paint,
                    Transform::identity(),
                    dst_target.clips.active(),
                );
            }
            (false, false) => {}
        }
        Ok(())
    }
}

// ============================================================================
// Matched Bus morpher
// ============================================================================

#[derive(Debug, Clone, Copy)]
struct BusDropSnapshot {
    d_coord: f64,
    attached: bool,
    seg: Option<((f64, f64), (f64, f64))>,
    opacity: f32,
}

struct BusSnapshotDrawArgs<'a> {
    horizontal: bool,
    j_coord: f64,
    bar_fixed: f64,
    trunk_seg: Option<((f64, f64), (f64, f64))>,
    trunk_fallback_op: f32,
    drops: &'a [BusDropSnapshot],
    side: BoundStrokeSide,
    start_arrow: ArrowHead,
    end_arrow: ArrowHead,
}

fn pt_from_f64_pair(x: f64, y: f64) -> Option<Point> {
    let px = Pt::new("morph_bus_x", x as f32).ok()?;
    let py = Pt::new("morph_bus_y", y as f32).ok()?;
    Some(Point { x: px, y: py })
}

fn compute_bus_snapshot_bbox(
    horizontal: bool,
    j_coord: f64,
    bar_fixed: f64,
    trunk_seg: Option<((f64, f64), (f64, f64))>,
    drops: &[BusDropSnapshot],
    pad: f32,
) -> Option<[f32; 4]> {
    let mut bbox: Option<[f32; 4]> = None;
    if let Some((a, b)) = trunk_seg {
        include_segment_bbox(
            &mut bbox,
            (a.0 as f32, a.1 as f32),
            (b.0 as f32, b.1 as f32),
            pad,
        );
    }
    let mut bar_min = j_coord;
    let mut bar_max = j_coord;
    for d in drops {
        if d.attached && d.opacity > 0.0 {
            bar_min = bar_min.min(d.d_coord);
            bar_max = bar_max.max(d.d_coord);
        }
        if d.opacity > 0.0
            && let Some((a, b)) = d.seg
        {
            include_segment_bbox(
                &mut bbox,
                (a.0 as f32, a.1 as f32),
                (b.0 as f32, b.1 as f32),
                pad,
            );
        }
    }
    if bar_max > bar_min + STUB_EPS_PT {
        let (c0, c1) = if horizontal {
            (
                (bar_min as f32, bar_fixed as f32),
                (bar_max as f32, bar_fixed as f32),
            )
        } else {
            (
                (bar_fixed as f32, bar_min as f32),
                (bar_fixed as f32, bar_max as f32),
            )
        };
        include_segment_bbox(&mut bbox, c0, c1, pad);
    }
    bbox
}

/// Paints a single interpolated `Bus` geometry snapshot using `stroke.rs`'s
/// `build_bus_crossbar_spans` ascending opacity-level grouping so dimmed branches share one
/// opacity layer with zero T-junction double-paint dots and `0 px` dashed crossbar drift.
fn paint_bus_geometry_snapshot(
    target: &mut RenderTarget<'_>,
    dashed_paths: &mut DashedPathCache,
    args: BusSnapshotDrawArgs<'_>,
) -> Result<(), F10Error> {
    if !args.side.weight.is_positive() || args.side.color.a == 0 {
        return Ok(());
    }

    let mut attached_coords: Vec<f64> = Vec::with_capacity(args.drops.len());
    let mut attached_ops: Vec<f32> = Vec::with_capacity(args.drops.len());
    let mut has_attached = false;
    let mut bar_min = args.j_coord;
    let mut bar_max = args.j_coord;

    for drop in args.drops {
        if drop.attached {
            has_attached = true;
            if drop.opacity > 0.0 {
                attached_coords.push(drop.d_coord);
                attached_ops.push(drop.opacity);
                bar_min = bar_min.min(drop.d_coord);
                bar_max = bar_max.max(drop.d_coord);
            }
        }
    }

    let (crossbar_pts, crossbar_spans): (Option<(Point, Point)>, Vec<CrossbarSpan>) =
        if bar_max > bar_min + STUB_EPS_PT {
            let (p0, p1) = if args.horizontal {
                (
                    pt_from_f64_pair(bar_min, args.bar_fixed),
                    pt_from_f64_pair(bar_max, args.bar_fixed),
                )
            } else {
                (
                    pt_from_f64_pair(args.bar_fixed, bar_min),
                    pt_from_f64_pair(args.bar_fixed, bar_max),
                )
            };
            if let (Some(c0), Some(c1)) = (p0, p1) {
                let spans = build_bus_crossbar_spans(
                    args.j_coord,
                    bar_min,
                    bar_max,
                    &attached_coords,
                    &attached_ops,
                );
                (Some((c0, c1)), spans)
            } else {
                (None, Vec::new())
            }
        } else {
            (None, Vec::new())
        };

    let trunk_op = if has_attached {
        attached_ops.iter().copied().fold(0.0_f32, f32::max)
    } else {
        args.trunk_fallback_op.clamp(0.0, 1.0)
    };

    let mut opacity_levels: Vec<f32> = Vec::new();
    let mut record_level = |op: f32| {
        if op > 0.0 && !opacity_levels.iter().any(|&v| v.to_bits() == op.to_bits()) {
            opacity_levels.push(op);
        }
    };
    if args.trunk_seg.is_some() {
        record_level(trunk_op);
    }
    for span in &crossbar_spans {
        record_level(span.opacity);
    }
    for drop in args.drops {
        if drop.seg.is_some() {
            record_level(drop.opacity);
        }
    }
    opacity_levels.sort_by(f32::total_cmp);

    let w = args.side.weight.get();
    let trunk_pad = diagonal_arrow_pad(w, args.start_arrow, ArrowHead::None);
    let bar_pad = w.max(1.0) * 0.5;
    let drop_pad = diagonal_arrow_pad(w, ArrowHead::None, args.end_arrow);
    let single_span = crossbar_spans.len() == 1;

    for level in opacity_levels {
        let level_bits = level.to_bits();
        let trunk_in_level = args.trunk_seg.is_some() && trunk_op.to_bits() == level_bits;

        let mut paint_level = |t: &mut RenderTarget<'_>| -> Result<(), F10Error> {
            if trunk_in_level && let Some((a, b)) = args.trunk_seg {
                draw_arrowed_segment(
                    t,
                    (a.0 as f32, a.1 as f32),
                    (b.0 as f32, b.1 as f32),
                    args.side,
                    args.start_arrow,
                    ArrowHead::None,
                )?;
            }
            if let Some(crossbar) = crossbar_pts {
                for span in &crossbar_spans {
                    if span.opacity.to_bits() == level_bits {
                        paint_bus_crossbar_params(
                            t,
                            dashed_paths,
                            BusCrossbarParams {
                                crossbar,
                                horizontal: args.horizontal,
                                fixed: args.bar_fixed,
                                win_min: span.min,
                                win_max: span.max,
                                side: args.side,
                                full_resting: single_span,
                            },
                        )?;
                    }
                }
            }
            for drop in args.drops {
                if drop.opacity.to_bits() == level_bits
                    && let Some((a, b)) = drop.seg
                {
                    draw_arrowed_segment(
                        t,
                        (a.0 as f32, a.1 as f32),
                        (b.0 as f32, b.1 as f32),
                        args.side,
                        ArrowHead::None,
                        args.end_arrow,
                    )?;
                }
            }
            Ok(())
        };

        if level < 1.0 {
            let mut group_bbox: Option<[f32; 4]> = None;
            if trunk_in_level && let Some((a, b)) = args.trunk_seg {
                include_segment_bbox(
                    &mut group_bbox,
                    (a.0 as f32, a.1 as f32),
                    (b.0 as f32, b.1 as f32),
                    trunk_pad,
                );
            }
            for span in &crossbar_spans {
                if span.opacity.to_bits() == level_bits {
                    let (sa, sb) = if args.horizontal {
                        (
                            (span.min as f32, args.bar_fixed as f32),
                            (span.max as f32, args.bar_fixed as f32),
                        )
                    } else {
                        (
                            (args.bar_fixed as f32, span.min as f32),
                            (args.bar_fixed as f32, span.max as f32),
                        )
                    };
                    include_segment_bbox(&mut group_bbox, sa, sb, bar_pad);
                }
            }
            for drop in args.drops {
                if drop.opacity.to_bits() == level_bits
                    && let Some((a, b)) = drop.seg
                {
                    include_segment_bbox(
                        &mut group_bbox,
                        (a.0 as f32, a.1 as f32),
                        (b.0 as f32, b.1 as f32),
                        drop_pad,
                    );
                }
            }
            if let Some(bbox) = group_bbox {
                target.with_opacity_layer(level, bbox, paint_level)?;
            }
        } else {
            paint_level(target)?;
        }
    }

    Ok(())
}

struct MatchedBusMorphArgs<'a> {
    dashed_paths: &'a mut DashedPathCache,
    base_scale: f32,
    from_node: NodeId,
    to_node: NodeId,
    matched: &'a MatchedBusPair,
    bound_conn_a: &'a BoundConnector,
    bound_conn_b: &'a BoundConnector,
    laid_conn_a: &'a LaidOutConnector,
    laid_conn_b: &'a LaidOutConnector,
    bus_a: &'a BoundBusConnector,
    bus_b: &'a BoundBusConnector,
    from_point_a: Point,
    from_point_b: Point,
    branch_points_a: &'a [Point],
    branch_points_b: &'a [Point],
    bar_coord_a: Pt,
    bar_coord_b: Pt,
    drops_a: &'a [Option<(Point, Point)>],
    drops_b: &'a [Option<(Point, Point)>],
    ts_a: Transform,
    ts_b: Transform,
    op_a: f32,
    op_b: f32,
    alpha_a: f32,
    alpha_b: f32,
    ov_a: Option<&'a ValidatedDiagramOverrides>,
    ov_b: Option<&'a ValidatedDiagramOverrides>,
    progress: f32,
}

fn bus_endpoint_needs_fallback(
    conn_idx: usize,
    drop_count: usize,
    conn_ov: Option<&ValidatedTargetOverride>,
    branch_ovs: &IndexMap<(usize, usize), ValidatedTargetOverride>,
) -> bool {
    if override_has_partial_reveal_or_non_unit_scale(conn_ov) {
        return true;
    }
    for b_idx in 0..drop_count {
        let b_ov = branch_ovs
            .get(&(conn_idx, b_idx))
            .filter(|ov| !ov.is_resting_identity());
        if bus_branch_effective_opacity(b_ov) > 0.0
            && override_has_partial_reveal_or_non_unit_scale(b_ov)
        {
            return true;
        }
    }
    false
}

fn render_matched_bus(
    dst_target: &mut RenderTarget<'_>,
    args: MatchedBusMorphArgs<'_>,
) -> Result<(), F10Error> {
    let empty_branch_map: IndexMap<(usize, usize), ValidatedTargetOverride> = IndexMap::new();
    let branch_ovs_a = args
        .ov_a
        .map(|d| &d.bus_branch_overrides)
        .unwrap_or(&empty_branch_map);
    let branch_ovs_b = args
        .ov_b
        .map(|d| &d.bus_branch_overrides)
        .unwrap_or(&empty_branch_map);

    let conn_ov_a = args
        .ov_a
        .and_then(|d| d.connector_overrides.get(&args.matched.from_conn_idx))
        .filter(|ov| !ov.is_resting_identity());
    let conn_ov_b = args
        .ov_b
        .and_then(|d| d.connector_overrides.get(&args.matched.to_conn_idx))
        .filter(|ov| !ov.is_resting_identity());

    let trunk_rel_a =
        bus_trunk_opacity(args.drops_a.len(), args.matched.from_conn_idx, branch_ovs_a);
    let trunk_rel_b = bus_trunk_opacity(args.drops_b.len(), args.matched.to_conn_idx, branch_ovs_b);

    let hidden_a = args.op_a <= 0.0 || is_override_hidden(conn_ov_a) || trunk_rel_a <= 0.0;
    let hidden_b = args.op_b <= 0.0 || is_override_hidden(conn_ov_b) || trunk_rel_b <= 0.0;
    if hidden_a && hidden_b {
        return Ok(());
    }

    let horizontal_a = matches!(args.bus_a.from.side, PortSide::Top | PortSide::Bottom);
    let horizontal_b = matches!(args.bus_b.from.side, PortSide::Top | PortSide::Bottom);

    let needs_fallback_a = !hidden_a
        && bus_endpoint_needs_fallback(
            args.matched.from_conn_idx,
            args.drops_a.len(),
            conn_ov_a,
            branch_ovs_a,
        );
    let needs_fallback_b = !hidden_b
        && bus_endpoint_needs_fallback(
            args.matched.to_conn_idx,
            args.drops_b.len(),
            conn_ov_b,
            branch_ovs_b,
        );

    if horizontal_a != horizontal_b || needs_fallback_a || needs_fallback_b {
        return render_single_connector_endpoint_crossfade(
            dst_target,
            args.dashed_paths,
            args.base_scale,
            &ConnectorEndpointFallback {
                node_id: args.from_node,
                conn_idx: args.matched.from_conn_idx,
                bound_conn: args.bound_conn_a,
                laid_out_conn: args.laid_conn_a,
                ts: args.ts_a,
                op: args.op_a,
                diag_ov: args.ov_a,
                visible: !hidden_a,
            },
            &ConnectorEndpointFallback {
                node_id: args.to_node,
                conn_idx: args.matched.to_conn_idx,
                bound_conn: args.bound_conn_b,
                laid_out_conn: args.laid_conn_b,
                ts: args.ts_b,
                op: args.op_b,
                diag_ov: args.ov_b,
                visible: !hidden_b,
            },
            args.progress,
        );
    }

    let horizontal = horizontal_a;
    let p = f64::from(args.progress);

    let (bus_eff_a, conn_tr_a) = if hidden_a {
        (0.0_f64, (0.0_f64, 0.0_f64))
    } else {
        let ov_op = f64::from(
            conn_ov_a
                .and_then(|o| o.opacity)
                .unwrap_or(1.0)
                .clamp(0.0, 1.0),
        );
        (f64::from(args.op_a) * ov_op, pure_translate(conn_ov_a))
    };
    let (bus_eff_b, conn_tr_b) = if hidden_b {
        (0.0_f64, (0.0_f64, 0.0_f64))
    } else {
        let ov_op = f64::from(
            conn_ov_b
                .and_then(|o| o.opacity)
                .unwrap_or(1.0)
                .clamp(0.0, 1.0),
        );
        (f64::from(args.op_b) * ov_op, pure_translate(conn_ov_b))
    };

    let shift_a = (
        f64::from(args.ts_a.tx) + conn_tr_a.0,
        f64::from(args.ts_a.ty) + conn_tr_a.1,
    );
    let shift_b = (
        f64::from(args.ts_b.tx) + conn_tr_b.0,
        f64::from(args.ts_b.ty) + conn_tr_b.1,
    );

    let from_a = (
        f64::from(args.from_point_a.x.get()) + shift_a.0,
        f64::from(args.from_point_a.y.get()) + shift_a.1,
    );
    let from_b = (
        f64::from(args.from_point_b.x.get()) + shift_b.0,
        f64::from(args.from_point_b.y.get()) + shift_b.1,
    );
    let from_p = (
        lerp_f64(from_a.0, from_b.0, p),
        lerp_f64(from_a.1, from_b.1, p),
    );

    let bar_a = f64::from(args.bar_coord_a.get()) + if horizontal { shift_a.1 } else { shift_a.0 };
    let bar_b = f64::from(args.bar_coord_b.get()) + if horizontal { shift_b.1 } else { shift_b.0 };
    let bar_p = lerp_f64(bar_a, bar_b, p);
    if !from_p.0.is_finite() || !from_p.1.is_finite() || !bar_p.is_finite() {
        return Ok(());
    }

    let (j_pt_p, j_coord_p) = if horizontal {
        ((from_p.0, bar_p), from_p.0)
    } else {
        ((bar_p, from_p.1), from_p.1)
    };
    let trunk_len = (j_pt_p.0 - from_p.0).hypot(j_pt_p.1 - from_p.1);
    let trunk_seg_p = (trunk_len > STUB_EPS_PT).then_some((from_p, j_pt_p));

    let raw_trunk_a = bus_eff_a * f64::from(trunk_rel_a);
    let raw_trunk_b = bus_eff_b * f64::from(trunk_rel_b);

    // Build matched, exiting, and entering drop geometries once so direct and `/ 256` crossfade
    // modes share identical interpolated geometry.
    let mut direct_drops: Vec<BusDropSnapshot> =
        Vec::with_capacity(args.drops_a.len() + args.drops_b.len());
    let mut snap_drops_a: Vec<BusDropSnapshot> = Vec::with_capacity(args.drops_a.len());
    let mut snap_drops_b: Vec<BusDropSnapshot> = Vec::with_capacity(args.drops_b.len());
    let mut active_matched_ratios: Vec<(f64, f64)> =
        Vec::with_capacity(args.matched.matched_branches.len());

    // 1. Matched branches
    for br in &args.matched.matched_branches {
        let (Some(bp_a_pt), Some(bp_b_pt)) = (
            args.branch_points_a.get(br.from_branch_idx),
            args.branch_points_b.get(br.to_branch_idx),
        ) else {
            continue;
        };
        let bp_a = (
            f64::from(bp_a_pt.x.get()) + shift_a.0,
            f64::from(bp_a_pt.y.get()) + shift_a.1,
        );
        let bp_b = (
            f64::from(bp_b_pt.x.get()) + shift_b.0,
            f64::from(bp_b_pt.y.get()) + shift_b.1,
        );
        let bp_p = (lerp_f64(bp_a.0, bp_b.0, p), lerp_f64(bp_a.1, bp_b.1, p));
        if !bp_p.0.is_finite() || !bp_p.1.is_finite() {
            continue;
        }
        let (d_coord_p, base_start) = if horizontal {
            (bp_p.0, (bp_p.0, bar_p))
        } else {
            (bp_p.1, (bar_p, bp_p.1))
        };

        let b_ov_a = branch_ovs_a.get(&(args.matched.from_conn_idx, br.from_branch_idx));
        let b_ov_b = branch_ovs_b.get(&(args.matched.to_conn_idx, br.to_branch_idx));
        let raw_op_a = if hidden_a {
            0.0
        } else {
            bus_eff_a * f64::from(bus_branch_effective_opacity(b_ov_a))
        };
        let raw_op_b = if hidden_b {
            0.0
        } else {
            bus_eff_b * f64::from(bus_branch_effective_opacity(b_ov_b))
        };

        let b_tr_a = if raw_op_a > 0.0 {
            pure_translate(b_ov_a)
        } else {
            (0.0, 0.0)
        };
        let b_tr_b = if raw_op_b > 0.0 {
            pure_translate(b_ov_b)
        } else {
            (0.0, 0.0)
        };
        let b_tr_p = (
            lerp_f64(b_tr_a.0, b_tr_b.0, p),
            lerp_f64(b_tr_a.1, b_tr_b.1, p),
        );
        let drop_start = (base_start.0 + b_tr_p.0, base_start.1 + b_tr_p.1);
        let drop_tip = (bp_p.0 + b_tr_p.0, bp_p.1 + b_tr_p.1);
        let drop_len = (drop_tip.0 - drop_start.0).hypot(drop_tip.1 - drop_start.1);
        let seg = (drop_len > STUB_EPS_PT).then_some((drop_start, drop_tip));

        let op_p = lerp_f64(raw_op_a, raw_op_b, p).clamp(0.0, 1.0) as f32;
        if raw_op_a > 0.0 || raw_op_b > 0.0 {
            active_matched_ratios.push((raw_op_a, raw_op_b));
            direct_drops.push(BusDropSnapshot {
                d_coord: d_coord_p,
                attached: true,
                seg,
                opacity: op_p,
            });
        }
        if raw_op_a > 0.0 {
            snap_drops_a.push(BusDropSnapshot {
                d_coord: d_coord_p,
                attached: true,
                seg,
                opacity: raw_op_a.clamp(0.0, 1.0) as f32,
            });
        }
        if raw_op_b > 0.0 {
            snap_drops_b.push(BusDropSnapshot {
                d_coord: d_coord_p,
                attached: true,
                seg,
                opacity: raw_op_b.clamp(0.0, 1.0) as f32,
            });
        }
    }

    // 2. Unmatched exiting branches
    let mut has_active_exiting = false;
    if !hidden_a {
        for (b_idx, drop_opt) in args.drops_a.iter().enumerate() {
            if args.matched.from_matched_branches.contains(&b_idx) {
                continue;
            }
            let Some(bp_pt) = args.branch_points_a.get(b_idx) else {
                continue;
            };
            let b_ov = branch_ovs_a.get(&(args.matched.from_conn_idx, b_idx));
            let raw_op = bus_eff_a * f64::from(bus_branch_effective_opacity(b_ov));
            if raw_op <= 0.0 {
                continue;
            }
            let b_tr = pure_translate(b_ov);
            let tip_x = f64::from(bp_pt.x.get()) + shift_a.0;
            let tip_y = f64::from(bp_pt.y.get()) + shift_a.1;
            let (d_coord, tip_axis) = if horizontal {
                (tip_x, tip_y)
            } else {
                (tip_y, tip_x)
            };

            let attached = drop_opt.is_some()
                && (tip_axis - bar_a) * (tip_axis - bar_p) > 0.0
                && (tip_axis - bar_p).abs() > STUB_EPS_PT;
            let seg = if attached {
                let (s0, s1) = if horizontal {
                    (
                        (d_coord + b_tr.0, bar_p + b_tr.1),
                        (d_coord + b_tr.0, tip_axis + b_tr.1),
                    )
                } else {
                    (
                        (bar_p + b_tr.0, d_coord + b_tr.1),
                        (tip_axis + b_tr.0, d_coord + b_tr.1),
                    )
                };
                Some((s0, s1))
            } else {
                drop_opt.map(|(da0, da1)| {
                    (
                        (
                            f64::from(da0.x.get()) + shift_a.0 + b_tr.0,
                            f64::from(da0.y.get()) + shift_a.1 + b_tr.1,
                        ),
                        (
                            f64::from(da1.x.get()) + shift_a.0 + b_tr.0,
                            f64::from(da1.y.get()) + shift_a.1 + b_tr.1,
                        ),
                    )
                })
            };
            if !attached && seg.is_none() {
                continue;
            }
            has_active_exiting = true;

            let fade_op = (raw_op * f64::from(args.alpha_a)).clamp(0.0, 1.0) as f32;
            direct_drops.push(BusDropSnapshot {
                d_coord,
                attached,
                seg,
                opacity: fade_op,
            });
            snap_drops_a.push(BusDropSnapshot {
                d_coord,
                attached,
                seg,
                opacity: raw_op.clamp(0.0, 1.0) as f32,
            });
        }
    }

    // 3. Unmatched entering branches
    let mut has_active_entering = false;
    if !hidden_b {
        for (b_idx, drop_opt) in args.drops_b.iter().enumerate() {
            if args.matched.to_matched_branches.contains(&b_idx) {
                continue;
            }
            let Some(bp_pt) = args.branch_points_b.get(b_idx) else {
                continue;
            };
            let b_ov = branch_ovs_b.get(&(args.matched.to_conn_idx, b_idx));
            let raw_op = bus_eff_b * f64::from(bus_branch_effective_opacity(b_ov));
            if raw_op <= 0.0 {
                continue;
            }
            let b_tr = pure_translate(b_ov);
            let tip_x = f64::from(bp_pt.x.get()) + shift_b.0;
            let tip_y = f64::from(bp_pt.y.get()) + shift_b.1;
            let (d_coord, tip_axis) = if horizontal {
                (tip_x, tip_y)
            } else {
                (tip_y, tip_x)
            };

            let attached = drop_opt.is_some()
                && (tip_axis - bar_b) * (tip_axis - bar_p) > 0.0
                && (tip_axis - bar_p).abs() > STUB_EPS_PT;
            let seg = if attached {
                let (s0, s1) = if horizontal {
                    (
                        (d_coord + b_tr.0, bar_p + b_tr.1),
                        (d_coord + b_tr.0, tip_axis + b_tr.1),
                    )
                } else {
                    (
                        (bar_p + b_tr.0, d_coord + b_tr.1),
                        (tip_axis + b_tr.0, d_coord + b_tr.1),
                    )
                };
                Some((s0, s1))
            } else {
                drop_opt.map(|(db0, db1)| {
                    (
                        (
                            f64::from(db0.x.get()) + shift_b.0 + b_tr.0,
                            f64::from(db0.y.get()) + shift_b.1 + b_tr.1,
                        ),
                        (
                            f64::from(db1.x.get()) + shift_b.0 + b_tr.0,
                            f64::from(db1.y.get()) + shift_b.1 + b_tr.1,
                        ),
                    )
                })
            };
            if !attached && seg.is_none() {
                continue;
            }
            has_active_entering = true;

            let fade_op = (raw_op * f64::from(args.alpha_b)).clamp(0.0, 1.0) as f32;
            direct_drops.push(BusDropSnapshot {
                d_coord,
                attached,
                seg,
                opacity: fade_op,
            });
            snap_drops_b.push(BusDropSnapshot {
                d_coord,
                attached,
                seg,
                opacity: raw_op.clamp(0.0, 1.0) as f32,
            });
        }
    }

    // One-endpoint-hidden direct path: render directly under the visible bus's style/color/arrows.
    if hidden_a || hidden_b {
        let (vis_bus, trunk_fallback_op) = if hidden_a {
            (args.bus_b, lerp_f64(0.0, raw_trunk_b, p) as f32)
        } else {
            (args.bus_a, lerp_f64(raw_trunk_a, 0.0, p) as f32)
        };
        let weight_p = vis_bus.stroke.weight.get();
        if vis_bus.stroke.color.a == 0 || !is_stroke_weight_drawable(vis_bus.stroke.style, weight_p)
        {
            return Ok(());
        }
        return paint_bus_geometry_snapshot(
            dst_target,
            args.dashed_paths,
            BusSnapshotDrawArgs {
                horizontal,
                j_coord: j_coord_p,
                bar_fixed: bar_p,
                trunk_seg: trunk_seg_p,
                trunk_fallback_op,
                drops: &direct_drops,
                side: vis_bus.stroke,
                start_arrow: vis_bus.start_arrow,
                end_arrow: vis_bus.end_arrow,
            },
        );
    }

    let wa_f64 = if args.bus_a.stroke.weight.is_positive() {
        f64::from(args.bus_a.stroke.weight.get())
    } else {
        0.0
    };
    let wb_f64 = if args.bus_b.stroke.weight.is_positive() {
        f64::from(args.bus_b.stroke.weight.get())
    } else {
        0.0
    };
    let weight_p = lerp_f64(wa_f64, wb_f64, p) as f32;
    let Ok(weight_pt) = Pt::positive("morph_bus_weight", weight_p) else {
        return Ok(());
    };

    let styles_and_arrows_match = args.bus_a.stroke.style == args.bus_b.stroke.style
        && args.bus_a.start_arrow == args.bus_b.start_arrow
        && args.bus_a.end_arrow == args.bus_b.end_arrow;

    let same_color = args.bus_a.stroke.color == args.bus_b.stroke.color;
    let uniform_ratio: Option<(f64, f64)> = if !has_active_exiting && !has_active_entering {
        let base_ratio = active_matched_ratios
            .first()
            .copied()
            .unwrap_or((raw_trunk_a, raw_trunk_b));
        let all_match = active_matched_ratios.iter().all(|&(ra, rb)| {
            let lhs = ra * base_ratio.1;
            let rhs = rb * base_ratio.0;
            (lhs - rhs).abs() <= 1e-6 * lhs.abs().max(rhs.abs()).max(1.0)
        });
        all_match.then_some(base_ratio)
    } else {
        None
    };

    if styles_and_arrows_match && (same_color || uniform_ratio.is_some()) {
        if !is_stroke_weight_drawable(args.bus_a.stroke.style, weight_p) {
            return Ok(());
        }
        let color_p = if same_color {
            args.bus_a.stroke.color
        } else if let Some((r0_a, r0_b)) = uniform_ratio {
            let op_0 = lerp_f64(r0_a, r0_b, p);
            if !op_0.is_finite() || op_0 <= 0.0 {
                return Ok(());
            }
            lerp_premul_rgba_weighted(
                args.bus_a.stroke.color,
                r0_a / op_0,
                args.bus_b.stroke.color,
                r0_b / op_0,
                p,
            )
        } else {
            return Ok(());
        };
        if color_p.a == 0 {
            return Ok(());
        }
        let side = BoundStrokeSide {
            weight: weight_pt,
            color: color_p,
            style: args.bus_a.stroke.style,
        };
        return paint_bus_geometry_snapshot(
            dst_target,
            args.dashed_paths,
            BusSnapshotDrawArgs {
                horizontal,
                j_coord: j_coord_p,
                bar_fixed: bar_p,
                trunk_seg: trunk_seg_p,
                trunk_fallback_op: lerp_f64(raw_trunk_a, raw_trunk_b, p) as f32,
                drops: &direct_drops,
                side,
                start_arrow: args.bus_a.start_arrow,
                end_arrow: args.bus_a.end_arrow,
            },
        );
    }

    // Mismatched style/arrows OR heterogeneous color with exiting/entering drops or differing
    // per-branch opacity ratios: render interpolated bus under A (matched + exiting, raw endpoint
    // opacities without `alpha_a`) and B (matched + entering, raw endpoint opacities without
    // `alpha_b`) into tight-bbox transparent pixmaps and `/ 256`-blend at `progress`.
    let draw_a = args.bus_a.stroke.color.a > 0
        && is_stroke_weight_drawable(args.bus_a.stroke.style, weight_p);
    let draw_b = args.bus_b.stroke.color.a > 0
        && is_stroke_weight_drawable(args.bus_b.stroke.style, weight_p);
    if !draw_a && !draw_b {
        return Ok(());
    }

    let pad_a = if draw_a {
        diagonal_arrow_pad(weight_p, args.bus_a.start_arrow, args.bus_a.end_arrow)
    } else {
        0.0
    };
    let pad_b = if draw_b {
        diagonal_arrow_pad(weight_p, args.bus_b.start_arrow, args.bus_b.end_arrow)
    } else {
        0.0
    };
    let pad = pad_a.max(pad_b);

    let bbox_a = draw_a
        .then(|| {
            compute_bus_snapshot_bbox(
                horizontal,
                j_coord_p,
                bar_p,
                trunk_seg_p,
                &snap_drops_a,
                pad,
            )
        })
        .flatten();
    let bbox_b = draw_b
        .then(|| {
            compute_bus_snapshot_bbox(
                horizontal,
                j_coord_p,
                bar_p,
                trunk_seg_p,
                &snap_drops_b,
                pad,
            )
        })
        .flatten();
    let page_bbox = match (bbox_a, bbox_b) {
        (Some(a), Some(b)) => union_bbox(a, b),
        (Some(a), None) => a,
        (None, Some(b)) => b,
        (None, None) => return Ok(()),
    };
    let Some(px_bounds) = transform_bbox_corners(dst_target.page_transform(), page_bbox) else {
        return Ok(());
    };
    let Some((lx0, ly0, lw, lh)) = allocate_tight_actor_rect(dst_target, px_bounds)? else {
        return Ok(());
    };
    let off_ts = Transform::from_translate(-(lx0 as f32), -(ly0 as f32))
        .pre_concat(dst_target.page_transform());

    let w_b = (p.clamp(0.0, 1.0) * 256.0).round() as u32;
    let w_a = 256_u32.saturating_sub(w_b);
    let blit_paint = PixmapPaint {
        opacity: 1.0,
        blend_mode: BlendMode::SourceOver,
        quality: FilterQuality::Nearest,
    };

    let side_a = BoundStrokeSide {
        weight: weight_pt,
        color: args.bus_a.stroke.color,
        style: args.bus_a.stroke.style,
    };
    let side_b = BoundStrokeSide {
        weight: weight_pt,
        color: args.bus_b.stroke.color,
        style: args.bus_b.stroke.style,
    };

    match (bbox_a.is_some(), bbox_b.is_some()) {
        (true, true) => {
            let mut pm_a = Pixmap::new(lw, lh).ok_or_else(|| F10Error::RasterEmitFailed {
                reason: format!("failed to allocate morph bus crossfade A ({lw}x{lh})"),
            })?;
            let mut pm_b = Pixmap::new(lw, lh).ok_or_else(|| F10Error::RasterEmitFailed {
                reason: format!("failed to allocate morph bus crossfade B ({lw}x{lh})"),
            })?;
            {
                let mut ta = RenderTarget::with_transform(
                    &mut pm_a,
                    dst_target.mask_pool,
                    args.base_scale,
                    off_ts,
                    false,
                );
                let res = paint_bus_geometry_snapshot(
                    &mut ta,
                    args.dashed_paths,
                    BusSnapshotDrawArgs {
                        horizontal,
                        j_coord: j_coord_p,
                        bar_fixed: bar_p,
                        trunk_seg: trunk_seg_p,
                        trunk_fallback_op: raw_trunk_a.clamp(0.0, 1.0) as f32,
                        drops: &snap_drops_a,
                        side: side_a,
                        start_arrow: args.bus_a.start_arrow,
                        end_arrow: args.bus_a.end_arrow,
                    },
                );
                ta.finish();
                res?;
            }
            {
                let mut tb = RenderTarget::with_transform(
                    &mut pm_b,
                    dst_target.mask_pool,
                    args.base_scale,
                    off_ts,
                    false,
                );
                let res = paint_bus_geometry_snapshot(
                    &mut tb,
                    args.dashed_paths,
                    BusSnapshotDrawArgs {
                        horizontal,
                        j_coord: j_coord_p,
                        bar_fixed: bar_p,
                        trunk_seg: trunk_seg_p,
                        trunk_fallback_op: raw_trunk_b.clamp(0.0, 1.0) as f32,
                        drops: &snap_drops_b,
                        side: side_b,
                        start_arrow: args.bus_b.start_arrow,
                        end_arrow: args.bus_b.end_arrow,
                    },
                );
                tb.finish();
                res?;
            }
            blend_pixmaps_premultiplied_in_place(&mut pm_a, &pm_b, args.progress);
            dst_target.pixmap.draw_pixmap(
                lx0,
                ly0,
                pm_a.as_ref(),
                &blit_paint,
                Transform::identity(),
                dst_target.clips.active(),
            );
        }
        (true, false) => {
            let mut pm_a = Pixmap::new(lw, lh).ok_or_else(|| F10Error::RasterEmitFailed {
                reason: format!("failed to allocate morph bus crossfade A ({lw}x{lh})"),
            })?;
            {
                let mut ta = RenderTarget::with_transform(
                    &mut pm_a,
                    dst_target.mask_pool,
                    args.base_scale,
                    off_ts,
                    false,
                );
                let res = paint_bus_geometry_snapshot(
                    &mut ta,
                    args.dashed_paths,
                    BusSnapshotDrawArgs {
                        horizontal,
                        j_coord: j_coord_p,
                        bar_fixed: bar_p,
                        trunk_seg: trunk_seg_p,
                        trunk_fallback_op: raw_trunk_a.clamp(0.0, 1.0) as f32,
                        drops: &snap_drops_a,
                        side: side_a,
                        start_arrow: args.bus_a.start_arrow,
                        end_arrow: args.bus_a.end_arrow,
                    },
                );
                ta.finish();
                res?;
            }
            scale_pixmap_by_weight_u32(&mut pm_a, w_a);
            dst_target.pixmap.draw_pixmap(
                lx0,
                ly0,
                pm_a.as_ref(),
                &blit_paint,
                Transform::identity(),
                dst_target.clips.active(),
            );
        }
        (false, true) => {
            let mut pm_b = Pixmap::new(lw, lh).ok_or_else(|| F10Error::RasterEmitFailed {
                reason: format!("failed to allocate morph bus crossfade B ({lw}x{lh})"),
            })?;
            {
                let mut tb = RenderTarget::with_transform(
                    &mut pm_b,
                    dst_target.mask_pool,
                    args.base_scale,
                    off_ts,
                    false,
                );
                let res = paint_bus_geometry_snapshot(
                    &mut tb,
                    args.dashed_paths,
                    BusSnapshotDrawArgs {
                        horizontal,
                        j_coord: j_coord_p,
                        bar_fixed: bar_p,
                        trunk_seg: trunk_seg_p,
                        trunk_fallback_op: raw_trunk_b.clamp(0.0, 1.0) as f32,
                        drops: &snap_drops_b,
                        side: side_b,
                        start_arrow: args.bus_b.start_arrow,
                        end_arrow: args.bus_b.end_arrow,
                    },
                );
                tb.finish();
                res?;
            }
            scale_pixmap_by_weight_u32(&mut pm_b, w_b);
            dst_target.pixmap.draw_pixmap(
                lx0,
                ly0,
                pm_b.as_ref(),
                &blit_paint,
                Transform::identity(),
                dst_target.clips.active(),
            );
        }
        (false, false) => {}
    }

    Ok(())
}

// ============================================================================
// Stage 2 top-level connector morph dispatcher
// ============================================================================

/// Renders Stage 2 (`diagram.connectors`) for a matched `MorphActorMode::Diagram`:
/// 1. All unmatched exiting connectors in `from_conn_idx` order inside one atomic tight-bbox layer
///    at `op_a * alpha_a` (preventing crossing bleed-through between exiting connectors).
/// 2. Matched and unmatched entering connectors interleaved in `to_conn_idx` order.
pub(super) fn render_diagram_connectors(
    dst_target: &mut RenderTarget<'_>,
    args: DiagramConnectorsMorphArgs<'_>,
) -> Result<(), F10Error> {
    if args.bound_a.connectors.len() != args.laid_a.connectors.len() {
        return Err(F10Error::RasterEmitFailed {
            reason: format!(
                "diagram connector count mismatch for from-node {}: bound has {}, layout has {}",
                args.from_node,
                args.bound_a.connectors.len(),
                args.laid_a.connectors.len()
            ),
        });
    }
    if args.bound_b.connectors.len() != args.laid_b.connectors.len() {
        return Err(F10Error::RasterEmitFailed {
            reason: format!(
                "diagram connector count mismatch for to-node {}: bound has {}, layout has {}",
                args.to_node,
                args.bound_b.connectors.len(),
                args.laid_b.connectors.len()
            ),
        });
    }

    let same_node = args.from_node == args.to_node;
    let matching = match_diagram_connectors(args.bound_a, args.bound_b, same_node);

    // 1. Exiting unmatched connectors (one atomic layer at `op_a * alpha_a`).
    let exit_op = (f64::from(args.op_a) * f64::from(args.alpha_a)).clamp(0.0, 1.0) as f32;
    if exit_op > 0.0 {
        let mut exit_indices: Vec<usize> = Vec::new();
        let mut exit_bbox: Option<[f32; 4]> = None;
        for (conn_idx, (bound_conn, laid_conn)) in args
            .bound_a
            .connectors
            .iter()
            .zip(&args.laid_a.connectors)
            .enumerate()
        {
            if matching.from_matched_connectors.contains(&conn_idx) {
                continue;
            }
            exit_indices.push(conn_idx);
            if let Some(b) = single_connector_local_bbox(bound_conn, laid_conn, conn_idx, args.ov_a)
            {
                exit_bbox = Some(match exit_bbox {
                    Some(prev) => union_bbox(prev, b),
                    None => b,
                });
            }
        }

        if !exit_indices.is_empty()
            && let Some(union_b) = exit_bbox
        {
            let dashed_paths = &mut *args.dashed_paths;
            let mut paint_exiting = |t: &mut RenderTarget<'_>| -> Result<(), F10Error> {
                for &conn_idx in &exit_indices {
                    if let (Some(bound_conn), Some(laid_conn)) = (
                        args.bound_a.connectors.get(conn_idx),
                        args.laid_a.connectors.get(conn_idx),
                    ) {
                        paint_single_diagram_connector(
                            t,
                            dashed_paths,
                            args.from_node,
                            conn_idx,
                            bound_conn,
                            laid_conn,
                            args.ov_a,
                        )?;
                    }
                }
                Ok(())
            };
            dst_target.with_page_transform(args.ts_a, true, |st| {
                if exit_op < 1.0 {
                    st.with_opacity_layer(exit_op, union_b, paint_exiting)
                } else {
                    paint_exiting(st)
                }
            })?;
        }
    }

    // 2. Matched and entering connectors interleaved in `to_conn_idx` order.
    let mut matched_edge_by_to: IndexMap<usize, usize> =
        IndexMap::with_capacity(matching.matched_edges.len());
    for ep in &matching.matched_edges {
        matched_edge_by_to.insert(ep.to_conn_idx, ep.from_conn_idx);
    }
    let mut matched_bus_by_to: IndexMap<usize, usize> =
        IndexMap::with_capacity(matching.matched_buses.len());
    for (idx, bp) in matching.matched_buses.iter().enumerate() {
        matched_bus_by_to.insert(bp.to_conn_idx, idx);
    }

    let enter_op = (f64::from(args.op_b) * f64::from(args.alpha_b)).clamp(0.0, 1.0) as f32;

    for (to_conn_idx, (bound_conn_b, laid_conn_b)) in args
        .bound_b
        .connectors
        .iter()
        .zip(&args.laid_b.connectors)
        .enumerate()
    {
        if let Some(&from_conn_idx) = matched_edge_by_to.get(&to_conn_idx) {
            if let (Some(bound_conn_a), Some(laid_conn_a)) = (
                args.bound_a.connectors.get(from_conn_idx),
                args.laid_a.connectors.get(from_conn_idx),
            ) && let (
                BoundConnector::Edge(edge_a),
                BoundConnector::Edge(edge_b),
                LaidOutConnector::Edge {
                    from_point: from_point_a,
                    render_points: render_points_a,
                    ..
                },
                LaidOutConnector::Edge {
                    from_point: from_point_b,
                    render_points: render_points_b,
                    ..
                },
            ) = (bound_conn_a, bound_conn_b, laid_conn_a, laid_conn_b)
            {
                render_matched_edge(
                    dst_target,
                    MatchedEdgeMorphArgs {
                        dashed_paths: args.dashed_paths,
                        base_scale: args.base_scale,
                        from_node: args.from_node,
                        to_node: args.to_node,
                        from_conn_idx,
                        to_conn_idx,
                        bound_conn_a,
                        bound_conn_b,
                        laid_conn_a,
                        laid_conn_b,
                        edge_a,
                        edge_b,
                        from_point_a: *from_point_a,
                        from_point_b: *from_point_b,
                        render_points_a,
                        render_points_b,
                        ts_a: args.ts_a,
                        ts_b: args.ts_b,
                        op_a: args.op_a,
                        op_b: args.op_b,
                        ov_a: args.ov_a,
                        ov_b: args.ov_b,
                        progress: args.progress,
                    },
                )?;
            }
        } else if let Some(&bus_idx) = matched_bus_by_to.get(&to_conn_idx) {
            if let Some(matched_bus) = matching.matched_buses.get(bus_idx)
                && let (Some(bound_conn_a), Some(laid_conn_a)) = (
                    args.bound_a.connectors.get(matched_bus.from_conn_idx),
                    args.laid_a.connectors.get(matched_bus.from_conn_idx),
                )
                && let (
                    BoundConnector::Bus(bus_a),
                    BoundConnector::Bus(bus_b),
                    LaidOutConnector::Bus {
                        from_point: from_point_a,
                        branch_points: branch_points_a,
                        bar_coord: bar_coord_a,
                        drops: drops_a,
                        ..
                    },
                    LaidOutConnector::Bus {
                        from_point: from_point_b,
                        branch_points: branch_points_b,
                        bar_coord: bar_coord_b,
                        drops: drops_b,
                        ..
                    },
                ) = (bound_conn_a, bound_conn_b, laid_conn_a, laid_conn_b)
            {
                render_matched_bus(
                    dst_target,
                    MatchedBusMorphArgs {
                        dashed_paths: args.dashed_paths,
                        base_scale: args.base_scale,
                        from_node: args.from_node,
                        to_node: args.to_node,
                        matched: matched_bus,
                        bound_conn_a,
                        bound_conn_b,
                        laid_conn_a,
                        laid_conn_b,
                        bus_a,
                        bus_b,
                        from_point_a: *from_point_a,
                        from_point_b: *from_point_b,
                        branch_points_a,
                        branch_points_b,
                        bar_coord_a: *bar_coord_a,
                        bar_coord_b: *bar_coord_b,
                        drops_a,
                        drops_b,
                        ts_a: args.ts_a,
                        ts_b: args.ts_b,
                        op_a: args.op_a,
                        op_b: args.op_b,
                        alpha_a: args.alpha_a,
                        alpha_b: args.alpha_b,
                        ov_a: args.ov_a,
                        ov_b: args.ov_b,
                        progress: args.progress,
                    },
                )?;
            }
        } else if enter_op > 0.0
            && let Some(bbox) =
                single_connector_local_bbox(bound_conn_b, laid_conn_b, to_conn_idx, args.ov_b)
        {
            let dashed_paths = &mut *args.dashed_paths;
            dst_target.with_page_transform(args.ts_b, true, |st| {
                if enter_op < 1.0 {
                    st.with_opacity_layer(enter_op, bbox, |lt| {
                        paint_single_diagram_connector(
                            lt,
                            dashed_paths,
                            args.to_node,
                            to_conn_idx,
                            bound_conn_b,
                            laid_conn_b,
                            args.ov_b,
                        )
                    })
                } else {
                    paint_single_diagram_connector(
                        st,
                        dashed_paths,
                        args.to_node,
                        to_conn_idx,
                        bound_conn_b,
                        laid_conn_b,
                        args.ov_b,
                    )
                }
            })?;
        }
    }

    Ok(())
}

#[cfg(test)]
#[path = "morph_diagram_tests.rs"]
mod tests;
