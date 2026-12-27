//! `callout` overlay mark rendering (3-tier x 8-direction obstacle-avoiding cards, cross-axis
//! cardinal clamping, 3-stage bar-label routing, and untrimmed leader/anchor collision checks).

use std::cmp::Ordering;
use std::f64::consts::{FRAC_1_SQRT_2, SQRT_2};

use crate::charts::bars::bar_label_gap_pt;
use crate::charts::cartesian::CartesianPlotContext;
use crate::charts::marks::bar_label::{
    BarLabelHost, BarLabelOutwardSide, PrimaryLabelPlacementState, PrimaryLabelTable,
    RelocatedLabel, RelocationEnv, try_relocate_bar_label_crown,
};
use crate::charts::marks::common::{
    CanvasMarkEnv, HardObstacleRanges, MARK_LABEL_EDGE_INSET_PT, MarkRenderEnv, PlotCanvas,
    mark_label_gap_pt, resolve_mark_anchor,
};
use crate::charts::marks::geom::{
    Aabb, Segment2D, SeriesObstacles, segment_interior_overlap_length, segment_intersects_aabb,
    segments_intersect,
};
use crate::charts::marks::point_marker::{
    POINT_MARKER_HALO_STROKE_PT, POINT_MARKER_RADIUS_COMPACT_PT, POINT_MARKER_RADIUS_REGULAR_PT,
};
use crate::charts::marks::scoring::{
    compute_hard_overlap_area, compute_series_area_overlap, compute_series_hard_overlap_score,
};
use crate::charts::marks::{CalloutMark, OverlayMarksOutcome, resolve_callout_color};
use crate::charts::scales::normalize_f64_zero;
use crate::charts::scene::{
    ChartError, ChartPrimitive, ChartStroke, ChartText, ChartTextAnchor, ChartTextBaseline,
    MAX_MARKER_OPTICAL_SCALE, point_from_f64, pt_non_neg_from_f64, quote_collision_text,
};
use crate::charts::tag::{ChartGeometryAnchor, ChartPart, ChartTag, ChartTarget};
use crate::charts::theme::ResolvedChartViewport;
use crate::geometry::{Point, Pt, Rect};
use crate::spec::{Rgba, StrokeStyle};
use crate::text::TextMeasureStyle;

const CALLOUT_TIERS_REGULAR_PT: [f64; 3] = [14.0, 28.0, 44.0];
const CALLOUT_TIERS_COMPACT_PT: [f64; 3] = [10.0, 20.0, 32.0];
const CALLOUT_DOT_RADIUS_REGULAR_PT: f64 = 2.5;
const CALLOUT_DOT_RADIUS_COMPACT_PT: f64 = 2.0;
const CALLOUT_ANCHOR_CLEARANCE_REGULAR_PT: f64 = 6.3;
const CALLOUT_ANCHOR_CLEARANCE_COMPACT_PT: f64 = 5.1;

const CALLOUT_LEADER_STROKE_PT: f64 = 0.75;
const CALLOUT_HALO_STROKE_PT: f64 = 0.75;
const CALLOUT_CARD_STROKE_PT: f64 = 0.75;
const CALLOUT_CARD_RADIUS_PT: f64 = 2.0;
const CALLOUT_CARD_PAD_X_REGULAR_PT: f64 = 6.0;
const CALLOUT_CARD_PAD_X_COMPACT_PT: f64 = 4.5;
const CALLOUT_CARD_PAD_Y_REGULAR_PT: f64 = 3.5;
const CALLOUT_CARD_PAD_Y_COMPACT_PT: f64 = 2.5;
const CALLOUT_TEXT_WEIGHT: u16 = 500;

const CLAMP_SHIFT_EPS_PT: f64 = 1e-6;
const HOST_NEAR_MIN_PT: f64 = -0.5;
const HOST_NEAR_EXTRA_PT: f64 = 4.5;
const HOST_ENDPOINT_TOL_PT: f64 = 0.5;

const _: () = {
    let reg_diag = (POINT_MARKER_RADIUS_REGULAR_PT * MAX_MARKER_OPTICAL_SCALE
        + 0.5 * POINT_MARKER_HALO_STROKE_PT)
        * SQRT_2
        + 0.05;
    let cmp_diag = (POINT_MARKER_RADIUS_COMPACT_PT * MAX_MARKER_OPTICAL_SCALE
        + 0.5 * POINT_MARKER_HALO_STROKE_PT)
        * SQRT_2
        + 0.05;
    assert!(CALLOUT_ANCHOR_CLEARANCE_REGULAR_PT >= reg_diag);
    assert!(CALLOUT_ANCHOR_CLEARANCE_REGULAR_PT < CALLOUT_TIERS_REGULAR_PT[0]);
    assert!(CALLOUT_ANCHOR_CLEARANCE_COMPACT_PT >= cmp_diag);
    assert!(CALLOUT_ANCHOR_CLEARANCE_COMPACT_PT < CALLOUT_TIERS_COMPACT_PT[0]);
};

/// Outer radius of the haloed callout anchor dot (`dot_radius + 0.5 * halo_stroke`: `2.875pt`
/// regular / `2.375pt` compact), shared across `callout.rs` and `xy/bubble.rs`.
pub(crate) const fn callout_dot_outer_radius_pt(is_compact: bool) -> f64 {
    let dot_radius = if is_compact {
        CALLOUT_DOT_RADIUS_COMPACT_PT
    } else {
        CALLOUT_DOT_RADIUS_REGULAR_PT
    };
    dot_radius + 0.5 * CALLOUT_HALO_STROKE_PT
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CalloutDirection {
    N,
    NE,
    NW,
    E,
    W,
    SE,
    SW,
    S,
}

fn clamp_within_span(start: f64, size: f64, lo: f64, hi: f64) -> Option<f64> {
    let max_start = hi - size;
    (lo <= max_start).then(|| start.clamp(lo, max_start))
}

fn clamp_card_axis(start: f64, size: f64, vp_min: f64, vp_max: f64) -> f64 {
    if let Some(clamped) = clamp_within_span(
        start,
        size,
        vp_min + MARK_LABEL_EDGE_INSET_PT,
        vp_max - MARK_LABEL_EDGE_INSET_PT,
    ) {
        return clamped;
    }
    if let Some(clamped) = clamp_within_span(start, size, vp_min, vp_max) {
        return clamped;
    }
    0.5 * (vp_min + vp_max) - 0.5 * size
}

impl CalloutDirection {
    const ALL: [Self; 8] = [
        Self::N,
        Self::NE,
        Self::NW,
        Self::E,
        Self::W,
        Self::SE,
        Self::SW,
        Self::S,
    ];

    fn place_box(self, ax: f64, ay: f64, dist: f64, w: f64, h: f64) -> Aabb {
        let diag = dist * FRAC_1_SQRT_2;
        let (left, top) = match self {
            Self::N => (ax - 0.5 * w, ay - dist - h),
            Self::NE => (ax + diag, ay - diag - h),
            Self::NW => (ax - diag - w, ay - diag - h),
            Self::E => (ax + dist, ay - 0.5 * h),
            Self::W => (ax - dist - w, ay - 0.5 * h),
            Self::SE => (ax + diag, ay + diag),
            Self::SW => (ax - diag - w, ay + diag),
            Self::S => (ax - 0.5 * w, ay + dist),
        };
        Aabb::from_ltrb(left, top, left + w, top + h)
    }

    fn plot_clamped_box(self, raw: Aabb, plot_aabb: Aabb) -> Option<Aabb> {
        match self {
            Self::N | Self::S => {
                let w = raw.right - raw.left;
                let clamped_left = clamp_within_span(raw.left, w, plot_aabb.left, plot_aabb.right)?;
                ((clamped_left - raw.left).abs() > CLAMP_SHIFT_EPS_PT)
                    .then(|| Aabb::from_ltrb(clamped_left, raw.top, clamped_left + w, raw.bottom))
            }
            Self::E | Self::W => {
                let h = raw.bottom - raw.top;
                let clamped_top = clamp_within_span(raw.top, h, plot_aabb.top, plot_aabb.bottom)?;
                ((clamped_top - raw.top).abs() > CLAMP_SHIFT_EPS_PT)
                    .then(|| Aabb::from_ltrb(raw.left, clamped_top, raw.right, clamped_top + h))
            }
            Self::NE | Self::NW | Self::SE | Self::SW => None,
        }
    }

    fn viewport_clamped_box(self, raw: Aabb, viewport_aabb: Aabb) -> Option<Aabb> {
        match self {
            Self::N | Self::S => {
                let w = raw.right - raw.left;
                let clamped_left =
                    clamp_card_axis(raw.left, w, viewport_aabb.left, viewport_aabb.right);
                ((clamped_left - raw.left).abs() > CLAMP_SHIFT_EPS_PT)
                    .then(|| Aabb::from_ltrb(clamped_left, raw.top, clamped_left + w, raw.bottom))
            }
            Self::E | Self::W => {
                let h = raw.bottom - raw.top;
                let clamped_top =
                    clamp_card_axis(raw.top, h, viewport_aabb.top, viewport_aabb.bottom);
                ((clamped_top - raw.top).abs() > CLAMP_SHIFT_EPS_PT)
                    .then(|| Aabb::from_ltrb(raw.left, clamped_top, raw.right, clamped_top + h))
            }
            Self::NE | Self::NW | Self::SE | Self::SW => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum CardinalClamp {
    Unclamped,
    Clamped,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CalloutDotMode {
    WithDot,
    Dotless,
}

struct CalloutMetrics {
    tiers: [f64; 3],
    dot_radius: f64,
    trim_start: f64,
    pad_x: f64,
    pad_y: f64,
}

impl CalloutMetrics {
    const fn for_viewport(resolved_vp: ResolvedChartViewport) -> Self {
        if resolved_vp.is_compact {
            Self {
                tiers: CALLOUT_TIERS_COMPACT_PT,
                dot_radius: CALLOUT_DOT_RADIUS_COMPACT_PT,
                trim_start: CALLOUT_ANCHOR_CLEARANCE_COMPACT_PT,
                pad_x: CALLOUT_CARD_PAD_X_COMPACT_PT,
                pad_y: CALLOUT_CARD_PAD_Y_COMPACT_PT,
            }
        } else {
            Self {
                tiers: CALLOUT_TIERS_REGULAR_PT,
                dot_radius: CALLOUT_DOT_RADIUS_REGULAR_PT,
                trim_start: CALLOUT_ANCHOR_CLEARANCE_REGULAR_PT,
                pad_x: CALLOUT_CARD_PAD_X_REGULAR_PT,
                pad_y: CALLOUT_CARD_PAD_Y_REGULAR_PT,
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct LeaderCrossings {
    hard: usize,
    series: usize,
}

#[derive(Debug, Clone, Copy)]
struct CalloutScore {
    viewport_overflow_area: f64,
    card_hard_overlap_area: f64,
    anchor_dot_hard_hits: usize,
    leader_hard_crossings: usize,
    card_series_overlap_score: f64,
    card_area_overlap_area: f64,
    leader_series_crossings: usize,
    plot_outside_area: f64,
    tier_idx: usize,
    dir_idx: usize,
    clamp: CardinalClamp,
}

impl CalloutScore {
    fn cmp_lex(&self, other: &Self) -> Ordering {
        normalize_f64_zero(self.viewport_overflow_area)
            .total_cmp(&normalize_f64_zero(other.viewport_overflow_area))
            .then_with(|| {
                normalize_f64_zero(self.card_hard_overlap_area)
                    .total_cmp(&normalize_f64_zero(other.card_hard_overlap_area))
            })
            .then_with(|| self.anchor_dot_hard_hits.cmp(&other.anchor_dot_hard_hits))
            .then_with(|| self.leader_hard_crossings.cmp(&other.leader_hard_crossings))
            .then_with(|| {
                normalize_f64_zero(self.card_series_overlap_score)
                    .total_cmp(&normalize_f64_zero(other.card_series_overlap_score))
            })
            .then_with(|| {
                normalize_f64_zero(self.card_area_overlap_area)
                    .total_cmp(&normalize_f64_zero(other.card_area_overlap_area))
            })
            .then_with(|| {
                self.leader_series_crossings
                    .cmp(&other.leader_series_crossings)
            })
            .then_with(|| {
                normalize_f64_zero(self.plot_outside_area)
                    .total_cmp(&normalize_f64_zero(other.plot_outside_area))
            })
            .then_with(|| self.tier_idx.cmp(&other.tier_idx))
            .then_with(|| self.dir_idx.cmp(&other.dir_idx))
            .then_with(|| self.clamp.cmp(&other.clamp))
    }
}

#[derive(Debug, Clone, Copy)]
struct CalloutPlacement {
    origin_x_pt: Pt,
    origin_y_pt: Pt,
    card_aabb: Aabb,
    leader_end: (f64, f64),
    score: CalloutScore,
    dot_mode: CalloutDotMode,
}

fn is_placement_clean(placement: CalloutPlacement, viewport_aabb: Aabb) -> bool {
    placement.score.viewport_overflow_area == 0.0
        && !placement.card_aabb.exceeds(viewport_aabb)
        && placement.score.card_hard_overlap_area == 0.0
        && placement.score.card_series_overlap_score == 0.0
        && placement.score.anchor_dot_hard_hits == 0
        && placement.score.leader_hard_crossings == 0
}

struct LeaderRayQuery {
    ax: f64,
    ay: f64,
    bx: f64,
    by: f64,
    trim_start: f64,
}

fn count_leader_crossings(
    query: LeaderRayQuery,
    hard_obstacles: &[Aabb],
    series_obstacles: &SeriesObstacles,
    placed_leaders: &[Segment2D],
) -> LeaderCrossings {
    // Test `hard_obstacles` against the full untrimmed segment before `trim_start` so short or
    // near-anchor rays crossing adjacent labels never go undetected.
    let full_seg = Segment2D {
        x1: query.ax,
        y1: query.ay,
        x2: query.bx,
        y2: query.by,
    };
    let mut hard = 0_usize;
    for &obs in hard_obstacles {
        if segment_intersects_aabb(full_seg, obs) {
            hard += 1;
        }
    }

    let dx = query.bx - query.ax;
    let dy = query.by - query.ay;
    let dist = dx.hypot(dy);
    if dist <= query.trim_start {
        return LeaderCrossings { hard, series: 0 };
    }
    let seg = if query.trim_start > 0.0 {
        let inv = 1.0 / dist;
        Segment2D {
            x1: query.ax + dx * inv * query.trim_start,
            y1: query.ay + dy * inv * query.trim_start,
            x2: query.bx,
            y2: query.by,
        }
    } else {
        full_seg
    };

    let mut series = 0_usize;
    for &rect in &series_obstacles.rects {
        if segment_interior_overlap_length(seg, rect) > 0.0 {
            series += 1;
        }
    }
    for &series_seg in &series_obstacles.segments {
        if segments_intersect(seg, series_seg) {
            series += 1;
        }
    }
    for &prior_leader in placed_leaders {
        if segments_intersect(seg, prior_leader) {
            series += 1;
        }
    }
    LeaderCrossings { hard, series }
}

struct CandidateScoringEnv<'a> {
    card_w: f64,
    card_h: f64,
    metrics: &'a CalloutMetrics,
    is_compact: bool,
    canvas_env: CanvasMarkEnv<'a>,
    series_obstacles: &'a SeriesObstacles,
    placed_leaders: &'a [Segment2D],
}

fn score_callout_candidates(
    origin_x_pt: Pt,
    origin_y_pt: Pt,
    dot_mode: CalloutDotMode,
    hard_obstacles: &[Aabb],
    scoring_env: &CandidateScoringEnv<'_>,
) -> Option<CalloutPlacement> {
    let ax = f64::from(origin_x_pt.get());
    let ay = f64::from(origin_y_pt.get());
    let (trim_start, anchor_dot_hard_hits) = match dot_mode {
        CalloutDotMode::WithDot => {
            let dot_r = callout_dot_outer_radius_pt(scoring_env.is_compact);
            let hits = hard_obstacles
                .iter()
                .filter(|&&obs| obs.intersects_circle(ax, ay, dot_r))
                .count();
            (scoring_env.metrics.trim_start, hits)
        }
        CalloutDotMode::Dotless => (0.0, 0),
    };

    let mut best: Option<CalloutPlacement> = None;
    let mut consider = |cand: Aabb, tier_idx: usize, dir_idx: usize, clamp: CardinalClamp| {
        let viewport_overflow_area = cand.outside_area(scoring_env.canvas_env.viewport_aabb);
        let plot_outside_area = cand.outside_area(scoring_env.canvas_env.plot_aabb);
        let card_hard_overlap_area = compute_hard_overlap_area(cand, hard_obstacles);
        let card_series_overlap_score =
            compute_series_hard_overlap_score(cand, scoring_env.series_obstacles);
        let card_area_overlap_area =
            compute_series_area_overlap(cand, scoring_env.series_obstacles);

        let (bx, by) = cand.closest_point(ax, ay);
        let leader_crossings = count_leader_crossings(
            LeaderRayQuery {
                ax,
                ay,
                bx,
                by,
                trim_start,
            },
            hard_obstacles,
            scoring_env.series_obstacles,
            scoring_env.placed_leaders,
        );

        let score = CalloutScore {
            viewport_overflow_area,
            card_hard_overlap_area,
            anchor_dot_hard_hits,
            leader_hard_crossings: leader_crossings.hard,
            card_series_overlap_score,
            card_area_overlap_area,
            leader_series_crossings: leader_crossings.series,
            plot_outside_area,
            tier_idx,
            dir_idx,
            clamp,
        };
        let is_better = match best {
            None => true,
            Some(best_place) => score.cmp_lex(&best_place.score) == Ordering::Less,
        };
        if is_better {
            best = Some(CalloutPlacement {
                origin_x_pt,
                origin_y_pt,
                card_aabb: cand,
                leader_end: (bx, by),
                score,
                dot_mode,
            });
        }
    };

    for (tier_idx, &tier_dist) in scoring_env.metrics.tiers.iter().enumerate() {
        for (dir_idx, &dir) in CalloutDirection::ALL.iter().enumerate() {
            let raw_cand = dir.place_box(ax, ay, tier_dist, scoring_env.card_w, scoring_env.card_h);
            consider(raw_cand, tier_idx, dir_idx, CardinalClamp::Unclamped);
            if let Some(plot_clamped) =
                dir.plot_clamped_box(raw_cand, scoring_env.canvas_env.plot_aabb)
            {
                consider(plot_clamped, tier_idx, dir_idx, CardinalClamp::Clamped);
            }
            if let Some(vp_clamped) =
                dir.viewport_clamped_box(raw_cand, scoring_env.canvas_env.viewport_aabb)
            {
                consider(vp_clamped, tier_idx, dir_idx, CardinalClamp::Clamped);
            }
        }
    }

    best
}

fn host_is_on_endpoint_side(host: BarLabelHost, ax: f64, ay: f64) -> bool {
    let Some(bar) = host.bar_rect.aabb() else {
        return true;
    };
    match host.outward_side() {
        BarLabelOutwardSide::Above => {
            ay <= bar.top + HOST_ENDPOINT_TOL_PT && ay <= 0.5 * (bar.top + bar.bottom)
        }
        BarLabelOutwardSide::Below => {
            ay >= bar.bottom - HOST_ENDPOINT_TOL_PT && ay >= 0.5 * (bar.top + bar.bottom)
        }
        BarLabelOutwardSide::Right => {
            ax >= bar.right - HOST_ENDPOINT_TOL_PT && ax >= 0.5 * (bar.left + bar.right)
        }
        BarLabelOutwardSide::Left => {
            ax <= bar.left + HOST_ENDPOINT_TOL_PT && ax <= 0.5 * (bar.left + bar.right)
        }
    }
}

fn host_matches_anchor(
    host: BarLabelHost,
    obs: Aabb,
    ax: f64,
    ay: f64,
    resolved_vp: ResolvedChartViewport,
) -> bool {
    let dot_r = callout_dot_outer_radius_pt(resolved_vp.is_compact);
    if obs.intersects_circle(ax, ay, dot_r) {
        return true;
    }

    let max_near = bar_label_gap_pt(resolved_vp) + HOST_NEAR_EXTRA_PT;
    let side = host.outward_side();
    let (in_cross_axis, near_dist) = match side {
        BarLabelOutwardSide::Above => (obs.left <= ax && ax <= obs.right, ay - obs.bottom),
        BarLabelOutwardSide::Below => (obs.left <= ax && ax <= obs.right, obs.top - ay),
        BarLabelOutwardSide::Right => (obs.top <= ay && ay <= obs.bottom, obs.left - ax),
        BarLabelOutwardSide::Left => (obs.top <= ay && ay <= obs.bottom, ax - obs.right),
    };
    if !in_cross_axis || near_dist < HOST_NEAR_MIN_PT || near_dist > max_near {
        return false;
    }

    host_is_on_endpoint_side(host, ax, ay)
}

fn find_matching_hosts(
    ax: f64,
    ay: f64,
    primary_labels: &PrimaryLabelTable<'_>,
    hard_obstacles: &[Aabb],
    resolved_vp: ResolvedChartViewport,
) -> Vec<(usize, BarLabelHost)> {
    let mut matched = Vec::new();
    for (i, slot) in primary_labels.slots.iter().enumerate() {
        let Some(host) = slot.host else {
            continue;
        };
        if slot.state == PrimaryLabelPlacementState::RelocatedCrown {
            continue;
        }
        let Some(&obs) = hard_obstacles.get(primary_labels.obs_idx(i)) else {
            continue;
        };
        if host_matches_anchor(host, obs, ax, ay, resolved_vp) {
            matched.push((i, host));
        }
    }
    matched
}

fn compute_lifted_origin(
    ax: f64,
    ay: f64,
    matching_hosts: &[(usize, BarLabelHost)],
    primary_labels: &PrimaryLabelTable<'_>,
    hard_obstacles: &[Aabb],
    is_compact: bool,
) -> Result<Option<Point>, ChartError> {
    let Some((_, first_host)) = matching_hosts.first().copied() else {
        return Ok(None);
    };
    let side = first_host.outward_side();
    if !matching_hosts
        .iter()
        .all(|&(_, h)| h.outward_side() == side && host_is_on_endpoint_side(h, ax, ay))
    {
        return Ok(None);
    }

    let gap = mark_label_gap_pt(is_compact);
    let raw_coords = match side {
        BarLabelOutwardSide::Above => matching_hosts
            .iter()
            .filter_map(|&(i, _)| hard_obstacles.get(primary_labels.obs_idx(i)))
            .map(|obs| obs.top)
            .reduce(f64::min)
            .map(|min_top| (ax, min_top - gap)),
        BarLabelOutwardSide::Below => matching_hosts
            .iter()
            .filter_map(|&(i, _)| hard_obstacles.get(primary_labels.obs_idx(i)))
            .map(|obs| obs.bottom)
            .reduce(f64::max)
            .map(|max_bottom| (ax, max_bottom + gap)),
        BarLabelOutwardSide::Right => matching_hosts
            .iter()
            .filter_map(|&(i, _)| hard_obstacles.get(primary_labels.obs_idx(i)))
            .map(|obs| obs.right)
            .reduce(f64::max)
            .map(|max_right| (max_right + gap, ay)),
        BarLabelOutwardSide::Left => matching_hosts
            .iter()
            .filter_map(|&(i, _)| hard_obstacles.get(primary_labels.obs_idx(i)))
            .map(|obs| obs.left)
            .reduce(f64::min)
            .map(|min_left| (min_left - gap, ay)),
    };

    match raw_coords {
        Some((lx, ly)) => Ok(Some(point_from_f64("callout.lifted_origin", lx, ly)?)),
        None => Ok(None),
    }
}

struct BarLabelCalloutCtx<'a, 'b> {
    primary_labels: &'a mut PrimaryLabelTable<'b>,
    marker_obstacles: &'a [Aabb],
    line_overlay_segments: &'a [Segment2D],
}

struct PendingCrownRelocation {
    label_idx: usize,
    relocated: RelocatedLabel,
}

struct Stage1Candidate {
    placement: CalloutPlacement,
    relocations: Vec<PendingCrownRelocation>,
}

fn apply_crown_relocations(
    relocations: Vec<PendingCrownRelocation>,
    canvas: &mut PlotCanvas<'_>,
    bl_ctx: &mut BarLabelCalloutCtx<'_, '_>,
    hard_obstacles: &mut [Aabb],
) {
    for pending in relocations {
        bl_ctx.primary_labels.apply_relocation(
            pending.label_idx,
            pending.relocated,
            PrimaryLabelPlacementState::RelocatedCrown,
            canvas.unclipped_primitives,
            hard_obstacles,
        );
    }
}

#[derive(Debug, Clone)]
struct PlacedCallout {
    text: String,
    origin_x: f64,
    origin_y: f64,
    dot_mode: CalloutDotMode,
    card_aabb: Aabb,
    card_hard_obs_idx: usize,
    leader: Segment2D,
    card_series_overlap_score: f64,
    viewport_overflow_area: f64,
}

struct EmitCalloutSpec<'a> {
    mark_index: usize,
    placement: CalloutPlacement,
    text: &'a str,
    accent: Rgba,
    card_w: f64,
    asc: f64,
    cap_h: f64,
    metrics: &'a CalloutMetrics,
}

fn emit_callout_placement(
    canvas: &mut PlotCanvas<'_>,
    spec: EmitCalloutSpec<'_>,
    hard_obstacles: &mut Vec<Aabb>,
    placed_leaders: &mut Vec<Segment2D>,
) -> Result<PlacedCallout, ChartError> {
    let placement = spec.placement;
    let (bx, by) = placement.leader_end;
    let origin = Point {
        x: placement.origin_x_pt,
        y: placement.origin_y_pt,
    };
    let target = ChartTarget::Mark {
        mark_index: spec.mark_index,
    };

    // Unclipped primitives in `leader -> [dot] -> card -> text` z-order so leaders are
    // never severed when a card lands outside `plot_box`.
    canvas.unclipped_primitives.push(ChartPrimitive::tagged_one(
        ChartTag::target(target.clone(), ChartPart::Leader, None),
        ChartPrimitive::Line {
            start: origin,
            end: point_from_f64("callout.leader_end", bx, by)?,
            stroke: ChartStroke {
                color: spec.accent,
                width: pt_non_neg_from_f64("callout.leader_width", CALLOUT_LEADER_STROKE_PT)?,
                style: StrokeStyle::Solid,
            },
        },
    ));
    match placement.dot_mode {
        CalloutDotMode::WithDot => {
            canvas.unclipped_primitives.push(ChartPrimitive::tagged_one(
                ChartTag::target(
                    target.clone(),
                    ChartPart::Marker,
                    Some(ChartGeometryAnchor::Center(origin)),
                ),
                ChartPrimitive::Circle {
                    center: origin,
                    radius: pt_non_neg_from_f64("callout.dot_radius", spec.metrics.dot_radius)?,
                    fill: Some(spec.accent),
                    stroke: Some(ChartStroke {
                        color: canvas.theme.marker_halo_color,
                        width: pt_non_neg_from_f64("callout.halo_width", CALLOUT_HALO_STROKE_PT)?,
                        style: StrokeStyle::Solid,
                    }),
                },
            ));
        }
        CalloutDotMode::Dotless => {}
    }

    let card_rect = placement.card_aabb.to_rect("callout.card")?;
    canvas.unclipped_primitives.push(ChartPrimitive::tagged_one(
        ChartTag::target(target.clone(), ChartPart::Backdrop, None),
        ChartPrimitive::Rect {
            rect: card_rect,
            radius: pt_non_neg_from_f64("callout.card_radius", CALLOUT_CARD_RADIUS_PT)?,
            fill: Some(canvas.theme.callout_fill),
            stroke: Some(ChartStroke {
                color: spec.accent,
                width: pt_non_neg_from_f64("callout.card_stroke", CALLOUT_CARD_STROKE_PT)?,
                style: StrokeStyle::Solid,
            }),
        },
    ));

    let typo = canvas.resolved_viewport.typography;
    let text_x = placement.card_aabb.left + 0.5 * spec.card_w;
    let text_y = placement.card_aabb.top + spec.metrics.pad_y + spec.asc - 0.5 * spec.cap_h;
    canvas.unclipped_primitives.push(ChartPrimitive::tagged_one(
        ChartTag::target(target, ChartPart::Label, None),
        ChartPrimitive::Text(ChartText {
            content: spec.text.to_owned(),
            position: point_from_f64("callout.text", text_x, text_y)?,
            anchor: ChartTextAnchor::Middle,
            baseline: ChartTextBaseline::CapCenter,
            size: typo.value_size,
            weight: CALLOUT_TEXT_WEIGHT,
            italic: false,
            tnum: false,
            color: canvas.theme.label_color,
        }),
    ));

    // Record placed callout card & emitted leader origin as obstacles for subsequent callouts.
    let card_hard_obs_idx = hard_obstacles.len();
    hard_obstacles.push(placement.card_aabb);
    let origin_x = f64::from(placement.origin_x_pt.get());
    let origin_y = f64::from(placement.origin_y_pt.get());
    let leader = Segment2D {
        x1: origin_x,
        y1: origin_y,
        x2: bx,
        y2: by,
    };
    placed_leaders.push(leader);

    Ok(PlacedCallout {
        text: spec.text.to_owned(),
        origin_x,
        origin_y,
        dot_mode: placement.dot_mode,
        card_aabb: placement.card_aabb,
        card_hard_obs_idx,
        leader,
        card_series_overlap_score: placement.score.card_series_overlap_score,
        viewport_overflow_area: placement.score.viewport_overflow_area,
    })
}

/// Post-hoc Pass 3 collision audit over all placed callouts against finalized `hard_obstacles`
/// (including all primary-label crown relocations across callouts `0..N`).
fn audit_placed_callouts(
    placed_callouts: &[PlacedCallout],
    hard_obstacles: &[Aabb],
    hard_ranges: HardObstacleRanges,
    viewport_aabb: Aabb,
    is_compact: bool,
    outcome: &mut OverlayMarksOutcome,
) {
    let dot_r = callout_dot_outer_radius_pt(is_compact);
    for placed in placed_callouts {
        let active_hard = hard_obstacles
            .get(..placed.card_hard_obs_idx)
            .unwrap_or(hard_obstacles);
        let legend_end = hard_ranges.legend_end.min(active_hard.len());
        let axis_end = hard_ranges.axis_end.min(active_hard.len());
        let hits_legend = active_hard
            .get(..legend_end)
            .unwrap_or_default()
            .iter()
            .any(|&obs| placed.card_aabb.overlaps(obs));
        let hits_axis = active_hard
            .get(legend_end..axis_end)
            .unwrap_or_default()
            .iter()
            .any(|&obs| placed.card_aabb.overlaps(obs));
        let hits_label = active_hard
            .get(axis_end..)
            .unwrap_or_default()
            .iter()
            .any(|&obs| placed.card_aabb.overlaps(obs));
        let hits_series = placed.card_series_overlap_score > 0.0;
        if hits_label || hits_legend || hits_axis || hits_series {
            outcome.callout_overlaps.record(|| {
                let mut kinds = Vec::with_capacity(4);
                if hits_label {
                    kinds.push("label");
                }
                if hits_legend {
                    kinds.push("legend");
                }
                if hits_axis {
                    kinds.push("axis");
                }
                if hits_series {
                    kinds.push("series");
                }
                format!(
                    "{} -> {}",
                    quote_collision_text(&placed.text),
                    kinds.join("/")
                )
            });
        }
        if placed.viewport_overflow_area > 0.0 || placed.card_aabb.exceeds(viewport_aabb) {
            outcome
                .callout_out_of_bounds
                .record(|| quote_collision_text(&placed.text));
        }
        let dot_hits_hard = match placed.dot_mode {
            CalloutDotMode::WithDot => active_hard
                .iter()
                .any(|&obs| obs.intersects_circle(placed.origin_x, placed.origin_y, dot_r)),
            CalloutDotMode::Dotless => false,
        };
        let leader_hits_hard = active_hard
            .iter()
            .any(|&obs| segment_intersects_aabb(placed.leader, obs));
        if dot_hits_hard || leader_hits_hard {
            outcome
                .callout_leader_or_anchor_overlaps
                .record(|| quote_collision_text(&placed.text));
        }
    }
}

enum ChosenBarCalloutStage {
    Stage0(CalloutPlacement),
    Stage1(Stage1Candidate),
    Stage2(CalloutPlacement),
}

pub(super) struct ResolvedCallout<'a> {
    pub(super) mark_index: usize,
    pub(super) anchor_x_pt: Pt,
    pub(super) anchor_y_pt: Pt,
    pub(super) text: &'a str,
    pub(super) accent: Rgba,
}

fn crown_hits_prior_callout(
    effective: Aabb,
    placed_callouts: &[PlacedCallout],
    dot_r: f64,
) -> bool {
    placed_callouts.iter().any(|prev| {
        let hits_dot = match prev.dot_mode {
            CalloutDotMode::WithDot => {
                effective.intersects_circle(prev.origin_x, prev.origin_y, dot_r)
            }
            CalloutDotMode::Dotless => false,
        };
        hits_dot || segment_intersects_aabb(prev.leader, effective)
    })
}

fn horizontal_crown_violates_same_bar_sibling_gap(
    label_idx: usize,
    host: BarLabelHost,
    cand_rect: Rect,
    primary_labels: &PrimaryLabelTable<'_>,
    spec_relocations: &[PendingCrownRelocation],
    spec_hard: &[Aabb],
    gap: f64,
) -> bool {
    if !host.placement.is_horizontal() {
        return false;
    }
    let Some(bar) = host.bar_rect.aabb() else {
        return false;
    };
    let cand = Aabb::from_rect(cand_rect);
    primary_labels.slots.iter().enumerate().any(|(j, other)| {
        if j == label_idx {
            return false;
        }
        let is_crown_relocated = other.state == PrimaryLabelPlacementState::RelocatedCrown
            || spec_relocations.iter().any(|p| p.label_idx == j);
        if !is_crown_relocated {
            return false;
        }
        let same_horizontal_bar = other
            .host
            .is_some_and(|oh| oh.bar_rect.aabb() == Some(bar) && oh.placement.is_horizontal());
        if !same_horizontal_bar {
            return false;
        }
        spec_hard
            .get(primary_labels.obs_idx(j))
            .is_some_and(|obs| !(cand.right + gap <= obs.left || cand.left >= obs.right + gap))
    })
}

fn resolve_bar_callout_stage(
    stage0: CalloutPlacement,
    anchor: (Pt, Pt),
    canvas: &mut PlotCanvas<'_>,
    bl_ctx: &mut BarLabelCalloutCtx<'_, '_>,
    placed_callouts: &[PlacedCallout],
    hard_obstacles: &mut [Aabb],
    scoring_env: &CandidateScoringEnv<'_>,
) -> Result<CalloutPlacement, ChartError> {
    let resolved_vp = canvas.resolved_viewport;
    let viewport_aabb = scoring_env.canvas_env.viewport_aabb;
    let stage0_clean = is_placement_clean(stage0, viewport_aabb);
    if stage0_clean && stage0.score.leader_series_crossings == 0 {
        return Ok(stage0);
    }

    let ax = f64::from(anchor.0.get());
    let ay = f64::from(anchor.1.get());
    let matching_hosts =
        find_matching_hosts(ax, ay, bl_ctx.primary_labels, hard_obstacles, resolved_vp);

    if matching_hosts.is_empty() {
        return Ok(stage0);
    }

    // Stage 1: speculative inside-bar crown relocation (`bar_label_gap_pt` along-bar inset),
    // guarding against prior callouts' anchor dots/leaders and same-bar horizontal siblings.
    let dot_r = callout_dot_outer_radius_pt(resolved_vp.is_compact);
    let bar_gap = bar_label_gap_pt(resolved_vp);
    let mut spec_hard = hard_obstacles.to_vec();
    let mut spec_relocations: Vec<PendingCrownRelocation> = Vec::new();
    for &(i, host) in &matching_hosts {
        if bl_ctx.primary_labels.text_prim_idx(i).is_none() {
            continue;
        }
        let obs_idx = bl_ctx.primary_labels.obs_idx(i);
        let reloc_env = RelocationEnv {
            resolved_vp,
            theme: canvas.theme,
            viewport_aabb,
            marker_obstacles: bl_ctx.marker_obstacles,
            line_overlay_segments: bl_ctx.line_overlay_segments,
            hard_obstacles: &spec_hard,
            series_bar_rects: &scoring_env.canvas_env.series_obstacles.rects,
        };
        if let Some(relocated) = try_relocate_bar_label_crown(host, obs_idx, reloc_env)? {
            if crown_hits_prior_callout(relocated.effective, placed_callouts, dot_r) {
                continue;
            }
            if horizontal_crown_violates_same_bar_sibling_gap(
                i,
                host,
                relocated.cand_rect,
                bl_ctx.primary_labels,
                &spec_relocations,
                &spec_hard,
                bar_gap,
            ) {
                continue;
            }
            if let Some(obs_slot) = spec_hard.get_mut(obs_idx) {
                *obs_slot = relocated.effective;
            }
            spec_relocations.push(PendingCrownRelocation {
                label_idx: i,
                relocated,
            });
        }
    }

    let stage1 = if spec_relocations.is_empty() {
        None
    } else {
        score_callout_candidates(
            anchor.0,
            anchor.1,
            CalloutDotMode::WithDot,
            &spec_hard,
            scoring_env,
        )
        .map(|placement| Stage1Candidate {
            placement,
            relocations: spec_relocations,
        })
    };

    if stage1.as_ref().is_some_and(|cand1| {
        is_placement_clean(cand1.placement, viewport_aabb)
            && (!stage0_clean
                || cand1.placement.score.leader_series_crossings
                    < stage0.score.leader_series_crossings)
    }) && let Some(committed) = stage1
    {
        apply_crown_relocations(committed.relocations, canvas, bl_ctx, hard_obstacles);
        return Ok(committed.placement);
    }

    // Stage 2: outward dotless lifted stem past active `hard_obstacles` along a single
    // consistent outward side (gated on endpoint-side alignment so mid-bar callouts never
    // silently detach) when the quantized lifted origin stays inside `viewport_aabb`.
    let stage2 = if let Some(lifted_pt) = compute_lifted_origin(
        ax,
        ay,
        &matching_hosts,
        bl_ctx.primary_labels,
        hard_obstacles,
        resolved_vp.is_compact,
    )? {
        let qx = f64::from(lifted_pt.x.get());
        let qy = f64::from(lifted_pt.y.get());
        if viewport_aabb.contains_point(qx, qy) {
            score_callout_candidates(
                lifted_pt.x,
                lifted_pt.y,
                CalloutDotMode::Dotless,
                hard_obstacles,
                scoring_env,
            )
        } else {
            None
        }
    } else {
        None
    };

    if let Some(p2) = stage2 {
        let stage2_clean = is_placement_clean(p2, viewport_aabb);
        if stage2_clean
            && (!stage0_clean
                || p2.score.leader_series_crossings < stage0.score.leader_series_crossings)
        {
            return Ok(p2);
        }
    }

    // Preserve a clean anchored Stage 0 placement if neither Stage 1 nor Stage 2 strictly
    // reduced `leader_series_crossings` cleanly.
    if stage0_clean {
        return Ok(stage0);
    }

    // Fallback: best lexicographic score with deterministic `Stage 0 > Stage 1 > Stage 2` tie-break.
    match select_fallback_stage(stage0, stage1, stage2) {
        ChosenBarCalloutStage::Stage0(p) | ChosenBarCalloutStage::Stage2(p) => Ok(p),
        ChosenBarCalloutStage::Stage1(cand1) => {
            apply_crown_relocations(cand1.relocations, canvas, bl_ctx, hard_obstacles);
            Ok(cand1.placement)
        }
    }
}

fn select_fallback_stage(
    stage0: CalloutPlacement,
    stage1: Option<Stage1Candidate>,
    stage2: Option<CalloutPlacement>,
) -> ChosenBarCalloutStage {
    let mut chosen = ChosenBarCalloutStage::Stage0(stage0);
    let mut chosen_score = stage0.score;
    if let Some(cand1) = stage1
        && cand1.placement.score.cmp_lex(&chosen_score) == Ordering::Less
    {
        chosen_score = cand1.placement.score;
        chosen = ChosenBarCalloutStage::Stage1(cand1);
    }
    if let Some(p2) = stage2
        && p2.score.cmp_lex(&chosen_score) == Ordering::Less
    {
        chosen = ChosenBarCalloutStage::Stage2(p2);
    }
    chosen
}

/// Mutable hard obstacle vector paired with contiguous category boundaries for callout auditing.
pub(super) struct CalloutHardObstacles<'a> {
    pub(super) obstacles: &'a mut Vec<Aabb>,
    pub(super) ranges: HardObstacleRanges,
}

fn render_callouts_core(
    canvas: &mut PlotCanvas<'_>,
    resolved: &[ResolvedCallout<'_>],
    env: CanvasMarkEnv<'_>,
    mut bar_label_ctx: Option<BarLabelCalloutCtx<'_, '_>>,
    series_obstacles: &SeriesObstacles,
    hard: CalloutHardObstacles<'_>,
    outcome: &mut OverlayMarksOutcome,
) -> Result<(), ChartError> {
    let CalloutHardObstacles {
        obstacles: hard_obstacles,
        ranges: hard_ranges,
    } = hard;
    let resolved_vp = canvas.resolved_viewport;
    let is_compact = resolved_vp.is_compact;
    let metrics = CalloutMetrics::for_viewport(resolved_vp);
    let typo = resolved_vp.typography;
    let mut placed_leaders: Vec<Segment2D> = Vec::with_capacity(resolved.len());
    let mut placed_callouts: Vec<PlacedCallout> = Vec::with_capacity(resolved.len());
    let callout_text_style = TextMeasureStyle {
        families: env.family_refs,
        size: typo.value_size,
        weight: CALLOUT_TEXT_WEIGHT,
        italic: false,
        letter_spacing: Pt::ZERO,
        tnum: false,
    };

    for co in resolved {
        let measured = canvas.fonts.measure_text(co.text, &callout_text_style);
        canvas
            .missing_glyphs
            .extend(measured.missing_glyphs.iter().copied());
        let text_w = f64::from(measured.width.get());
        let asc = f64::from(measured.ascent.get()).max(f64::from(measured.cap_height.get()));
        let desc = f64::from(measured.descent.get());
        let cap_h = f64::from(measured.cap_height.get());
        let card_w = text_w + 2.0 * metrics.pad_x;
        let card_h = (asc + desc).max(cap_h) + 2.0 * metrics.pad_y;

        let scoring_env = CandidateScoringEnv {
            card_w,
            card_h,
            metrics: &metrics,
            is_compact,
            canvas_env: env,
            series_obstacles,
            placed_leaders: &placed_leaders,
        };

        // Stage 0: direct anchor with haloed dot.
        let Some(stage0) = score_callout_candidates(
            co.anchor_x_pt,
            co.anchor_y_pt,
            CalloutDotMode::WithDot,
            hard_obstacles,
            &scoring_env,
        ) else {
            continue;
        };

        let chosen_placement = match bar_label_ctx.as_mut() {
            Some(bl_ctx) => resolve_bar_callout_stage(
                stage0,
                (co.anchor_x_pt, co.anchor_y_pt),
                canvas,
                bl_ctx,
                &placed_callouts,
                hard_obstacles,
                &scoring_env,
            )?,
            None => stage0,
        };

        let placed = emit_callout_placement(
            canvas,
            EmitCalloutSpec {
                mark_index: co.mark_index,
                placement: chosen_placement,
                text: co.text,
                accent: co.accent,
                card_w,
                asc,
                cap_h,
                metrics: &metrics,
            },
            hard_obstacles,
            &mut placed_leaders,
        )?;
        placed_callouts.push(placed);
    }

    audit_placed_callouts(
        &placed_callouts,
        hard_obstacles,
        hard_ranges,
        env.viewport_aabb,
        is_compact,
        outcome,
    );
    Ok(())
}

/// Shared 3-tier x 8-direction obstacle-avoiding placement for resolved XY `callout` marks.
pub(super) fn render_resolved_callouts(
    canvas: &mut PlotCanvas<'_>,
    resolved: &[ResolvedCallout<'_>],
    env: CanvasMarkEnv<'_>,
    series_obstacles: &SeriesObstacles,
    hard: CalloutHardObstacles<'_>,
    outcome: &mut OverlayMarksOutcome,
) -> Result<(), ChartError> {
    render_callouts_core(canvas, resolved, env, None, series_obstacles, hard, outcome)
}

/// Categorical bar-label state threaded from `render_overlay_marks` into `render_callouts`.
pub(super) struct CategoricalCalloutContext<'a, 'b> {
    pub(super) primary_labels: &'a mut PrimaryLabelTable<'b>,
    pub(super) marker_obstacles: &'a [Aabb],
    pub(super) line_overlay_segments: &'a [Segment2D],
}

/// Pass 8: categorical `callout` marks delegating to the shared scoring/emission core with
/// 3-stage bar-label crown relocation, dotless lifted-stem fallback, and post-hoc collision audit.
pub(super) fn render_callouts(
    ctx: &mut CartesianPlotContext<'_>,
    callouts: &[(usize, &CalloutMark)],
    env: &MarkRenderEnv<'_>,
    cat_ctx: CategoricalCalloutContext<'_, '_>,
    series_obstacles: &SeriesObstacles,
    hard: CalloutHardObstacles<'_>,
    outcome: &mut OverlayMarksOutcome,
) -> Result<(), ChartError> {
    let mut resolved = Vec::with_capacity(callouts.len());
    for &(mark_index, co) in callouts {
        let Some((anchor_x_pt, anchor_y_pt)) =
            resolve_mark_anchor(ctx, "callout", co.category_index, co.value, outcome)?
        else {
            continue;
        };
        resolved.push(ResolvedCallout {
            mark_index,
            anchor_x_pt,
            anchor_y_pt,
            text: &co.text,
            accent: resolve_callout_color(co.color, ctx.theme),
        });
    }
    let bar_label_ctx = cat_ctx
        .primary_labels
        .has_bar_hosts
        .then_some(BarLabelCalloutCtx {
            primary_labels: cat_ctx.primary_labels,
            marker_obstacles: cat_ctx.marker_obstacles,
            line_overlay_segments: cat_ctx.line_overlay_segments,
        });
    render_callouts_core(
        &mut PlotCanvas::from_cartesian(ctx),
        &resolved,
        env.as_canvas_env(),
        bar_label_ctx,
        series_obstacles,
        hard,
        outcome,
    )
}

#[cfg(test)]
mod tests {
    use super::{
        CALLOUT_ANCHOR_CLEARANCE_REGULAR_PT, CalloutDirection, CalloutDotMode, LeaderCrossings,
        LeaderRayQuery, PlacedCallout, audit_placed_callouts, callout_dot_outer_radius_pt,
        count_leader_crossings, crown_hits_prior_callout,
    };
    use crate::charts::marks::OverlayMarksOutcome;
    use crate::charts::marks::common::HardObstacleRanges;
    use crate::charts::marks::geom::{Aabb, Segment2D, SeriesObstacles};

    #[test]
    fn count_leader_crossings_checks_untrimmed_hard_obstacles_while_trimming_series() {
        let trim = CALLOUT_ANCHOR_CLEARANCE_REGULAR_PT; // 6.3pt
        let dot_r = callout_dot_outer_radius_pt(false); // 2.875pt

        // Obstacle strictly inside `(dot_r, trim]` (`x in [3.2, 5.5]`, `y in [48, 52]`): clear of
        // the anchor dot at `(0, 50)` yet strictly inside `trim_start`.
        let near_box = Aabb::from_ltrb(3.2, 48.0, 5.5, 52.0);
        assert!(!near_box.intersects_circle(0.0, 50.0, dot_r));
        let near_seg = Segment2D {
            x1: 4.5,
            y1: 45.0,
            x2: 4.5,
            y2: 55.0,
        };
        let series_near_only = SeriesObstacles {
            rects: vec![near_box],
            segments: vec![near_seg],
            areas: Vec::new(),
        };
        let placed_near = [near_seg];

        // 1. Short ray (`dist = 6.0 <= trim_start = 6.3`): untrimmed hard check still counts `hard = 1`,
        // while `series` returns `0` under the `dist <= trim_start` guard.
        let short_res = count_leader_crossings(
            LeaderRayQuery {
                ax: 0.0,
                ay: 50.0,
                bx: 6.0,
                by: 50.0,
                trim_start: trim,
            },
            &[near_box],
            &series_near_only,
            &placed_near,
        );
        assert_eq!(short_res, LeaderCrossings { hard: 1, series: 0 });

        // 2. Longer ray (`dist = 20.0 > trim_start = 6.3`) whose intersection with `near_box`
        // finishes before `trim_start`: hard obstacle is still counted (`hard = 1`), whereas
        // series rects/segments and prior leaders strictly before `trim_start` remain ignored (`series = 0`).
        let long_res = count_leader_crossings(
            LeaderRayQuery {
                ax: 0.0,
                ay: 50.0,
                bx: 20.0,
                by: 50.0,
                trim_start: trim,
            },
            &[near_box],
            &series_near_only,
            &placed_near,
        );
        assert_eq!(long_res, LeaderCrossings { hard: 1, series: 0 });

        // 3. With `trim_start = 0.0` (Stage 2 dotless lifted stem), near-origin series obstacles
        // and prior leaders are also counted without trimming.
        let dotless_res = count_leader_crossings(
            LeaderRayQuery {
                ax: 0.0,
                ay: 50.0,
                bx: 20.0,
                by: 50.0,
                trim_start: 0.0,
            },
            &[near_box],
            &series_near_only,
            &placed_near,
        );
        assert_eq!(dotless_res, LeaderCrossings { hard: 1, series: 3 });

        // 4. Series obstacle past `trim_start` IS counted on trimmed rays.
        let far_series = SeriesObstacles {
            rects: vec![Aabb::from_ltrb(10.0, 48.0, 14.0, 52.0)],
            segments: vec![Segment2D {
                x1: 16.0,
                y1: 45.0,
                x2: 16.0,
                y2: 55.0,
            }],
            areas: Vec::new(),
        };
        let far_res = count_leader_crossings(
            LeaderRayQuery {
                ax: 0.0,
                ay: 50.0,
                bx: 20.0,
                by: 50.0,
                trim_start: trim,
            },
            &[near_box],
            &far_series,
            &[],
        );
        assert_eq!(far_res, LeaderCrossings { hard: 1, series: 2 });
    }

    #[test]
    fn cardinal_clamping_prefers_plot_box_and_handles_oversized_cards_without_panicking() {
        let vp = Aabb::from_ltrb(0.0, 0.0, 200.0, 120.0);
        let plot = Aabb::from_ltrb(40.0, 12.0, 188.0, 96.0);

        // Card fits inside plot_box (width 100 <= 148) -> plot clamp pins to `plot.left = 40.0`.
        let raw_left = Aabb::from_ltrb(-10.0, 20.0, 90.0, 36.0);
        let plot_clamped = CalloutDirection::N
            .plot_clamped_box(raw_left, plot)
            .expect("expected plot-box clamp");
        assert!((plot_clamped.left - 40.0).abs() < 1e-9);
        assert!((plot_clamped.right - 140.0).abs() < 1e-9);

        // Card wider than plot_box (width 170 > 148) -> plot clamp returns None, viewport clamp pins to `4.0`.
        let raw_wide = Aabb::from_ltrb(-20.0, 20.0, 150.0, 36.0);
        assert!(
            CalloutDirection::N
                .plot_clamped_box(raw_wide, plot)
                .is_none()
        );
        let vp_clamped = CalloutDirection::N
            .viewport_clamped_box(raw_wide, vp)
            .expect("expected viewport clamp");
        assert!((vp_clamped.left - 4.0).abs() < 1e-9);
        assert!((vp_clamped.right - 174.0).abs() < 1e-9);

        // Card wider than entire viewport (width 240 > 200) -> centers at `100.0` without panicking.
        let raw_huge = Aabb::from_ltrb(-60.0, 20.0, 180.0, 36.0);
        let huge_clamped = CalloutDirection::N
            .viewport_clamped_box(raw_huge, vp)
            .expect("expected centered fallback for oversized card");
        assert!((0.5 * (huge_clamped.left + huge_clamped.right) - 100.0).abs() < 1e-9);

        // Symmetric vertical clamping on `E`/`W` against `[plot.top, plot.bottom]`.
        let raw_top = Aabb::from_ltrb(100.0, -5.0, 140.0, 25.0);
        let plot_v = CalloutDirection::E
            .plot_clamped_box(raw_top, plot)
            .expect("expected vertical plot clamp");
        assert!((plot_v.top - 12.0).abs() < 1e-9);
        assert!((plot_v.bottom - 42.0).abs() < 1e-9);
    }

    #[test]
    fn crown_hits_prior_callout_detects_dot_and_leader_while_skipping_dotless_origin() {
        let dot_r = callout_dot_outer_radius_pt(false); // 2.875pt
        let with_dot = PlacedCallout {
            text: "Peak".to_owned(),
            origin_x: 100.0,
            origin_y: 80.0,
            dot_mode: CalloutDotMode::WithDot,
            card_aabb: Aabb::from_ltrb(120.0, 60.0, 160.0, 76.0),
            card_hard_obs_idx: 1,
            leader: Segment2D {
                x1: 100.0,
                y1: 80.0,
                x2: 120.0,
                y2: 76.0,
            },
            card_series_overlap_score: 0.0,
            viewport_overflow_area: 0.0,
        };
        // Box strictly below `(100, 80)` within `dot_r` (misses leader going NE, hits anchor dot).
        let near_dot_only = Aabb::from_ltrb(95.0, 82.0, 105.0, 90.0);
        assert!(crown_hits_prior_callout(
            near_dot_only,
            std::slice::from_ref(&with_dot),
            dot_r
        ));

        // Same origin with `Dotless` does not trigger dot hit on `near_dot_only`.
        let dotless = PlacedCallout {
            dot_mode: CalloutDotMode::Dotless,
            ..with_dot.clone()
        };
        assert!(!crown_hits_prior_callout(
            near_dot_only,
            std::slice::from_ref(&dotless),
            dot_r
        ));

        // Box crossing the leader mid-span triggers for both `WithDot` and `Dotless`.
        let on_leader = Aabb::from_ltrb(108.0, 74.0, 114.0, 82.0);
        assert!(crown_hits_prior_callout(
            on_leader,
            std::slice::from_ref(&with_dot),
            dot_r
        ));
        assert!(crown_hits_prior_callout(
            on_leader,
            std::slice::from_ref(&dotless),
            dot_r
        ));

        // Box clear of both dot and leader passes.
        let clear = Aabb::from_ltrb(60.0, 90.0, 80.0, 100.0);
        assert!(!crown_hits_prior_callout(
            clear,
            std::slice::from_ref(&with_dot),
            dot_r
        ));
    }

    #[test]
    fn audit_placed_callouts_catches_post_hoc_primary_label_mutations() {
        let vp = Aabb::from_ltrb(0.0, 0.0, 300.0, 200.0);
        let label_only_ranges = HardObstacleRanges {
            legend_end: 0,
            axis_end: 0,
        };
        let placed0 = PlacedCallout {
            text: "Peak".to_owned(),
            origin_x: 100.0,
            origin_y: 80.0,
            dot_mode: CalloutDotMode::WithDot,
            card_aabb: Aabb::from_ltrb(120.0, 40.0, 170.0, 56.0),
            card_hard_obs_idx: 1,
            leader: Segment2D {
                x1: 100.0,
                y1: 80.0,
                x2: 120.0,
                y2: 56.0,
            },
            card_series_overlap_score: 0.0,
            viewport_overflow_area: 0.0,
        };

        // 1. Clean final hard obstacles -> all counts zero.
        let mut out_clean = OverlayMarksOutcome::default();
        audit_placed_callouts(
            std::slice::from_ref(&placed0),
            &[Aabb::from_ltrb(10.0, 10.0, 30.0, 20.0), placed0.card_aabb],
            label_only_ranges,
            vp,
            false,
            &mut out_clean,
        );
        assert_eq!(out_clean.callout_overlaps.count(), 0);
        assert_eq!(out_clean.callout_out_of_bounds.count(), 0);
        assert_eq!(out_clean.callout_leader_or_anchor_overlaps.count(), 0);

        // 2. Post-hoc primary label (index 0 < card_hard_obs_idx) moved onto anchor dot -> caught!
        let mut out_dot = OverlayMarksOutcome::default();
        audit_placed_callouts(
            std::slice::from_ref(&placed0),
            &[Aabb::from_ltrb(95.0, 82.0, 105.0, 90.0), placed0.card_aabb],
            label_only_ranges,
            vp,
            false,
            &mut out_dot,
        );
        assert_eq!(out_dot.callout_overlaps.count(), 0);
        assert_eq!(out_dot.callout_leader_or_anchor_overlaps.count(), 1);
        assert_eq!(
            out_dot.callout_leader_or_anchor_overlaps.suffix(),
            " [\"Peak\"]"
        );

        // 3. Post-hoc primary label moved onto dotless leader -> caught!
        let placed_dotless = PlacedCallout {
            dot_mode: CalloutDotMode::Dotless,
            ..placed0.clone()
        };
        let mut out_leader = OverlayMarksOutcome::default();
        audit_placed_callouts(
            &[placed_dotless],
            &[Aabb::from_ltrb(106.0, 62.0, 114.0, 74.0), placed0.card_aabb],
            label_only_ranges,
            vp,
            false,
            &mut out_leader,
        );
        assert_eq!(out_leader.callout_leader_or_anchor_overlaps.count(), 1);

        // 4. Post-hoc primary label moved onto card -> caught with `label` kind!
        let mut out_card = OverlayMarksOutcome::default();
        audit_placed_callouts(
            std::slice::from_ref(&placed0),
            &[Aabb::from_ltrb(130.0, 44.0, 150.0, 52.0), placed0.card_aabb],
            label_only_ranges,
            vp,
            false,
            &mut out_card,
        );
        assert_eq!(out_card.callout_overlaps.count(), 1);
        assert_eq!(out_card.callout_overlaps.suffix(), " [\"Peak\" -> label]");

        // 5. Later callout card (idx > placed0.card_hard_obs_idx) overlapping placed0's card
        // counts only the later callout once (no double counting).
        let placed1 = PlacedCallout {
            text: "Secondary".to_owned(),
            origin_x: 200.0,
            origin_y: 80.0,
            dot_mode: CalloutDotMode::WithDot,
            card_aabb: Aabb::from_ltrb(160.0, 44.0, 210.0, 60.0),
            card_hard_obs_idx: 2,
            leader: Segment2D {
                x1: 200.0,
                y1: 80.0,
                x2: 200.0,
                y2: 60.0,
            },
            card_series_overlap_score: 0.0,
            viewport_overflow_area: 0.0,
        };
        let mut out_pair = OverlayMarksOutcome::default();
        audit_placed_callouts(
            &[placed0.clone(), placed1],
            &[
                Aabb::from_ltrb(10.0, 10.0, 30.0, 20.0),
                placed0.card_aabb,
                Aabb::from_ltrb(160.0, 44.0, 210.0, 60.0),
            ],
            label_only_ranges,
            vp,
            false,
            &mut out_pair,
        );
        assert_eq!(out_pair.callout_overlaps.count(), 1);
        assert_eq!(
            out_pair.callout_overlaps.suffix(),
            " [\"Secondary\" -> label]"
        );

        // 6. Overlapping legend + axis + label + series emits fixed output order `label/legend/axis/series`
        // despite memory layout being `legend -> axis -> label`.
        let overlap_box = Aabb::from_ltrb(130.0, 44.0, 150.0, 52.0);
        let placed_all = PlacedCallout {
            text: "Crowded".to_owned(),
            card_hard_obs_idx: 3,
            card_series_overlap_score: 12.0,
            ..placed0
        };
        let mut out_all = OverlayMarksOutcome::default();
        audit_placed_callouts(
            &[placed_all],
            &[overlap_box, overlap_box, overlap_box, placed0.card_aabb],
            HardObstacleRanges {
                legend_end: 1,
                axis_end: 2,
            },
            vp,
            false,
            &mut out_all,
        );
        assert_eq!(out_all.callout_overlaps.count(), 1);
        assert_eq!(
            out_all.callout_overlaps.suffix(),
            " [\"Crowded\" -> label/legend/axis/series]"
        );

        // 7. Callout card overhanging viewport emits exact `callout_out_of_bounds` culprit suffix.
        let oob_card = Aabb::from_ltrb(270.0, 40.0, 320.0, 56.0);
        let placed_oob = PlacedCallout {
            text: "Clipped Note".to_owned(),
            origin_x: 250.0,
            origin_y: 80.0,
            dot_mode: CalloutDotMode::WithDot,
            card_aabb: oob_card,
            card_hard_obs_idx: 0,
            leader: Segment2D {
                x1: 250.0,
                y1: 80.0,
                x2: 270.0,
                y2: 56.0,
            },
            card_series_overlap_score: 0.0,
            viewport_overflow_area: 320.0,
        };
        let mut out_oob = OverlayMarksOutcome::default();
        audit_placed_callouts(
            &[placed_oob],
            &[oob_card],
            label_only_ranges,
            vp,
            false,
            &mut out_oob,
        );
        assert_eq!(out_oob.callout_overlaps.count(), 0);
        assert_eq!(out_oob.callout_leader_or_anchor_overlaps.count(), 0);
        assert_eq!(out_oob.callout_out_of_bounds.count(), 1);
        assert_eq!(
            out_oob.callout_out_of_bounds.suffix(),
            " [\"Clipped Note\"]"
        );
    }

    #[test]
    fn host_is_on_endpoint_side_preserves_mid_bar_gating_for_occupied_bar_host_rect() {
        use crate::charts::bars::HorizontalLabelPlacement;
        use crate::charts::marks::bar_label::{
            BarHostRect, BarLabelHost, BarLabelPlacement, BarObstacleSpan,
        };
        use crate::charts::scene::TextBoxMetrics;
        use crate::charts::tests::{pt, rgb};

        let bar = Aabb::from_ltrb(100.0, 60.0, 200.0, 80.0);
        let occupied = BarLabelHost {
            bar_rect: BarHostRect::Occupied(bar),
            own_rects: BarObstacleSpan::new(0, 1),
            bar_color: rgb(30, 58, 138),
            placement: BarLabelPlacement::Horizontal {
                placement: HorizontalLabelPlacement::Right,
                y: pt(70.0),
                inner_obstacle_x: None,
            },
            metrics: TextBoxMetrics {
                width: pt(20.0),
                ascent: pt(7.0),
                descent: pt(2.0),
                cap_height: pt(6.0),
            },
            color: rgb(15, 23, 42),
        };
        // Endpoint anchor at `bar.right` matches; off-center mid-bar anchor (`bar.right - 3.0`)
        // does NOT match even though `BarHostRect::Occupied` blocks crown relocation.
        assert!(super::host_is_on_endpoint_side(occupied, 200.0, 70.0));
        assert!(!super::host_is_on_endpoint_side(occupied, 197.0, 70.0));
    }
}
