//! `growthArrow` overlay mark pad reservation and obstacle-scored stepped bracket placement.

use std::cmp::Ordering;

use crate::charts::bars::bar_label_gap_pt;
use crate::charts::cartesian::{
    CartesianFrameSpec, CartesianPlotContext, ChartOrientation, frame_outer_pad_pt,
};
use crate::charts::marks::common::{MARK_LABEL_EDGE_INSET_PT, MarkRenderEnv, resolve_mark_anchor};
use crate::charts::marks::geom::{
    Aabb, Segment2D, SeriesObstacles, segment_interior_overlap_length, segment_intersects_aabb,
    segments_intersect,
};
use crate::charts::marks::point_marker::{
    POINT_MARKER_HALO_STROKE_PT, POINT_MARKER_RADIUS_COMPACT_PT, POINT_MARKER_RADIUS_REGULAR_PT,
};
use crate::charts::marks::scoring::{compute_hard_overlap_area, compute_series_overlap_score};
use crate::charts::marks::{
    ChartMark, GrowthArrowMark, OverlayMarksOutcome, resolve_growth_arrow_color,
};
use crate::charts::scales::normalize_f64_zero;
use crate::charts::scene::{
    ChartError, ChartPrimitive, ChartStroke, ChartText, ChartTextAnchor, ChartTextBaseline,
    MAX_MARKER_OPTICAL_SCALE, PathCommand, point_from_f64, pt_non_neg_from_f64,
};
use crate::charts::theme::{ChartTheme, ResolvedChartViewport, resolve_legible_label_color};
use crate::geometry::{Pt, Rect};
use crate::spec::StrokeStyle;
use crate::text::{FontMeasurer, MissingGlyph, TextMeasureStyle};

const BRACKET_STROKE_REGULAR_PT: f64 = 1.0;
const BRACKET_STROKE_COMPACT_PT: f64 = 0.75;
const PILL_STROKE_PT: f64 = 0.75;
const PILL_RADIUS_PT: f64 = 2.0;
const PILL_PAD_X_REGULAR_PT: f64 = 5.0;
const PILL_PAD_X_COMPACT_PT: f64 = 3.75;
const PILL_PAD_Y_REGULAR_PT: f64 = 2.5;
const PILL_PAD_Y_COMPACT_PT: f64 = 1.75;
const PILL_TEXT_WEIGHT: u16 = 600;

const TIP_GAP_REGULAR_PT: f64 = 4.5;
const TIP_GAP_COMPACT_PT: f64 = 3.75;
const MIN_STEM_LEN_REGULAR_PT: f64 = 8.0;
const MIN_STEM_LEN_COMPACT_PT: f64 = 6.0;
const ARROW_LEN_REGULAR_PT: f64 = 5.0;
const ARROW_LEN_COMPACT_PT: f64 = 4.0;
const ARROW_HALF_W_REGULAR_PT: f64 = 2.75;
const ARROW_HALF_W_COMPACT_PT: f64 = 2.2;
const PILL_GAP_REGULAR_PT: f64 = 3.0;
const PILL_GAP_COMPACT_PT: f64 = 2.25;
const BRIDGE_STUB_MIN_REGULAR_PT: f64 = 4.0;
const BRIDGE_STUB_MIN_COMPACT_PT: f64 = 3.0;
const LANE_GAP_REGULAR_PT: f64 = 4.0;
const LANE_GAP_COMPACT_PT: f64 = 3.0;
const OUTER_GAP_REGULAR_PT: f64 = 1.5;
const OUTER_GAP_COMPACT_PT: f64 = 1.0;

const CANDIDATE_DEDUP_EPS_PT: f64 = 0.25;
const FALLBACK_LADDER_STEPS: usize = 8;
const PRIMARY_LABEL_NEAR_MIN_PT: f64 = -0.5;
/// Extra near-edge tolerance beyond `bar_label_gap_pt` covering direct bar labels and
/// `footballField` `low == high` midpoint diamond anchor expansion (`3.25 * 1.15 + 0.375 = 4.1125pt`
/// regular; `2.5 * 1.15 + 0.375 = 3.25pt` compact).
const PRIMARY_LABEL_NEAR_EXTRA_PT: f64 = 4.5;
const CROSS_SHIFT_EPS_PT: f64 = 1e-6;
const OUTWARD_SLACK_EPS_PT: f64 = 1e-9;

const _: () = {
    let max_point_marker_extent_reg = POINT_MARKER_RADIUS_REGULAR_PT * MAX_MARKER_OPTICAL_SCALE
        + 0.5 * POINT_MARKER_HALO_STROKE_PT;
    let max_point_marker_extent_cmp = POINT_MARKER_RADIUS_COMPACT_PT * MAX_MARKER_OPTICAL_SCALE
        + 0.5 * POINT_MARKER_HALO_STROKE_PT;
    assert!(TIP_GAP_REGULAR_PT >= max_point_marker_extent_reg + 0.05);
    assert!(TIP_GAP_COMPACT_PT >= max_point_marker_extent_cmp + 0.05);
    // Bounds `footballField` midpoint diamond half-extent + half-stroke (`4.1125pt` regular).
    assert!(PRIMARY_LABEL_NEAR_EXTRA_PT >= max_point_marker_extent_reg + 0.05);
    assert!(MIN_STEM_LEN_REGULAR_PT > ARROW_LEN_REGULAR_PT);
    assert!(MIN_STEM_LEN_COMPACT_PT > ARROW_LEN_COMPACT_PT);
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BracketSide {
    High,
    Low,
}

impl BracketSide {
    fn preferred(start_value: f64, end_value: f64) -> Self {
        let s = normalize_f64_zero(start_value);
        let e = normalize_f64_zero(end_value);
        if s <= 0.0 && e <= 0.0 && (s < 0.0 || e < 0.0) {
            Self::Low
        } else {
            Self::High
        }
    }

    const fn opposite(self) -> Self {
        match self {
            Self::High => Self::Low,
            Self::Low => Self::High,
        }
    }

    const fn outward_sign(self, orientation: ChartOrientation) -> f64 {
        match (orientation, self) {
            (ChartOrientation::Vertical, Self::High) => -1.0,
            (ChartOrientation::Vertical, Self::Low) => 1.0,
            (ChartOrientation::Horizontal, Self::High) => 1.0,
            (ChartOrientation::Horizontal, Self::Low) => -1.0,
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct GrowthArrowMetrics {
    bracket_stroke: f64,
    pad_x: f64,
    pad_y: f64,
    tip_gap: f64,
    min_stem_len: f64,
    arrow_len: f64,
    arrow_half_w: f64,
    pill_gap: f64,
    bridge_stub_min: f64,
    lane_gap: f64,
    outer_gap: f64,
}

impl GrowthArrowMetrics {
    const fn for_viewport(resolved_vp: ResolvedChartViewport) -> Self {
        if resolved_vp.is_compact {
            Self {
                bracket_stroke: BRACKET_STROKE_COMPACT_PT,
                pad_x: PILL_PAD_X_COMPACT_PT,
                pad_y: PILL_PAD_Y_COMPACT_PT,
                tip_gap: TIP_GAP_COMPACT_PT,
                min_stem_len: MIN_STEM_LEN_COMPACT_PT,
                arrow_len: ARROW_LEN_COMPACT_PT,
                arrow_half_w: ARROW_HALF_W_COMPACT_PT,
                pill_gap: PILL_GAP_COMPACT_PT,
                bridge_stub_min: BRIDGE_STUB_MIN_COMPACT_PT,
                lane_gap: LANE_GAP_COMPACT_PT,
                outer_gap: OUTER_GAP_COMPACT_PT,
            }
        } else {
            Self {
                bracket_stroke: BRACKET_STROKE_REGULAR_PT,
                pad_x: PILL_PAD_X_REGULAR_PT,
                pad_y: PILL_PAD_Y_REGULAR_PT,
                tip_gap: TIP_GAP_REGULAR_PT,
                min_stem_len: MIN_STEM_LEN_REGULAR_PT,
                arrow_len: ARROW_LEN_REGULAR_PT,
                arrow_half_w: ARROW_HALF_W_REGULAR_PT,
                pill_gap: PILL_GAP_REGULAR_PT,
                bridge_stub_min: BRIDGE_STUB_MIN_REGULAR_PT,
                lane_gap: LANE_GAP_REGULAR_PT,
                outer_gap: OUTER_GAP_REGULAR_PT,
            }
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct MeasuredPill {
    pill_w: f64,
    pill_h: f64,
    asc: f64,
    cap_h: f64,
}

fn measure_pill_label(
    label: &str,
    family_refs: &[&str],
    resolved_vp: ResolvedChartViewport,
    metrics: GrowthArrowMetrics,
    fonts: &dyn FontMeasurer,
    missing_glyphs: &mut Vec<MissingGlyph>,
) -> MeasuredPill {
    let style = TextMeasureStyle {
        families: family_refs,
        size: resolved_vp.typography.value_size,
        weight: PILL_TEXT_WEIGHT,
        italic: false,
        letter_spacing: Pt::ZERO,
        tnum: true,
    };
    let measured = fonts.measure_text(label, &style);
    missing_glyphs.extend(measured.missing_glyphs.iter().copied());
    let text_w = f64::from(measured.width.get());
    let asc = f64::from(measured.ascent.get()).max(f64::from(measured.cap_height.get()));
    let desc = f64::from(measured.descent.get());
    let cap_h = f64::from(measured.cap_height.get());
    MeasuredPill {
        pill_w: text_w + 2.0 * metrics.pad_x,
        pill_h: (asc + desc).max(cap_h) + 2.0 * metrics.pad_y,
        asc,
        cap_h,
    }
}

#[derive(Debug, Clone, Copy)]
struct LaneInterval {
    orig_idx: usize,
    lo: usize,
    hi: usize,
    extent: f64,
}

/// Optimal interval-graph greedy lane packing over closed slot intervals `[lo, hi]`.
///
/// Sorts by `(lo, hi, orig_idx)` and assigns each interval to the lowest lane whose prior
/// interval ends strictly before `lo` (`prev_hi < lo`), so shared endpoints occupy distinct lanes.
fn pack_lanes(intervals: &mut [LaneInterval]) -> (Vec<f64>, Vec<(usize, usize)>) {
    if intervals.is_empty() {
        return (Vec::new(), Vec::new());
    }
    intervals.sort_by_key(|item| (item.lo, item.hi, item.orig_idx));
    let mut lane_ends: Vec<usize> = Vec::new();
    let mut lane_extents: Vec<f64> = Vec::new();
    let mut assignments: Vec<(usize, usize)> = Vec::with_capacity(intervals.len());

    for item in intervals.iter() {
        if let Some(lane_idx) = lane_ends.iter().position(|&prev_hi| prev_hi < item.lo) {
            if let Some(end_slot) = lane_ends.get_mut(lane_idx) {
                *end_slot = item.hi;
            }
            if let Some(ext_slot) = lane_extents.get_mut(lane_idx) {
                *ext_slot = ext_slot.max(item.extent);
            }
            assignments.push((item.orig_idx, lane_idx));
        } else {
            let lane_idx = lane_ends.len();
            lane_ends.push(item.hi);
            lane_extents.push(item.extent);
            assignments.push((item.orig_idx, lane_idx));
        }
    }
    (lane_extents, assignments)
}

fn compute_side_pad(lane_extents: &[f64], metrics: GrowthArrowMetrics) -> f64 {
    let Some((&first, rest)) = lane_extents.split_first() else {
        return 0.0;
    };
    let mut total = metrics.tip_gap + metrics.min_stem_len + metrics.pill_gap + first;
    for &ext in rest {
        total += metrics.lane_gap + metrics.pill_gap + ext;
    }
    total + metrics.outer_gap
}

fn add_side_pad(pad: &mut Pt, added: f64, field: &'static str) -> Result<(), ChartError> {
    if added > 0.0 {
        *pad = pt_non_neg_from_f64(field, f64::from(pad.get()) + added)?;
    }
    Ok(())
}

/// Reserves `FontMeasurer`-exact outer margin pads on `frame_spec` for all in-domain
/// `growthArrow` marks using optimal interval-graph lane packing, recording their
/// `MissingGlyph`s into `premeasured_missing_glyphs` for `CHART_TOO_SMALL` parity.
///
/// Leaves `frame_spec` and `premeasured_missing_glyphs` untouched when no in-domain
/// `growthArrow` exists or when `frame_spec.explicit_lim` is invalid (`!min.is_finite() ||
/// !max.is_finite() || min >= max || !(max - min).is_finite()`).
pub(crate) fn apply_growth_arrow_frame_pads(
    frame_spec: &mut CartesianFrameSpec,
    marks: &[ChartMark],
    resolved_vp: ResolvedChartViewport,
    theme: &ChartTheme,
    fonts: &dyn FontMeasurer,
    premeasured_missing_glyphs: &mut Vec<MissingGlyph>,
) -> Result<(), ChartError> {
    let has_growth_arrow = marks.iter().any(|m| matches!(m, ChartMark::GrowthArrow(_)));
    if !has_growth_arrow {
        return Ok(());
    }

    let explicit_domain = match frame_spec.explicit_lim {
        Some((raw_min, raw_max)) => {
            if !raw_min.is_finite()
                || !raw_max.is_finite()
                || raw_min >= raw_max
                || !(raw_max - raw_min).is_finite()
            {
                return Ok(());
            }
            Some((normalize_f64_zero(raw_min), normalize_f64_zero(raw_max)))
        }
        None => None,
    };

    let metrics = GrowthArrowMetrics::for_viewport(resolved_vp);
    let family_refs: Vec<&str> = theme.font_families.iter().map(String::as_str).collect();
    let mut high_intervals: Vec<LaneInterval> = Vec::new();
    let mut low_intervals: Vec<LaneInterval> = Vec::new();

    for (idx, mark) in marks.iter().enumerate() {
        let ga = match mark {
            ChartMark::GrowthArrow(ga) => ga,
            ChartMark::ReferenceLine(_)
            | ChartMark::Band(_)
            | ChartMark::PointMarker(_)
            | ChartMark::Callout(_)
            | ChartMark::LineOverlay(_) => continue,
        };
        let s = normalize_f64_zero(ga.start_value);
        let e = normalize_f64_zero(ga.end_value);
        if let Some((d_min, d_max)) = explicit_domain
            && (s < d_min || s > d_max || e < d_min || e > d_max)
        {
            continue;
        }
        let pill = measure_pill_label(
            &ga.label,
            &family_refs,
            resolved_vp,
            metrics,
            fonts,
            premeasured_missing_glyphs,
        );
        let extent = match frame_spec.orientation {
            ChartOrientation::Vertical => pill.pill_h,
            ChartOrientation::Horizontal => pill.pill_w,
        };
        let interval = LaneInterval {
            orig_idx: idx,
            lo: ga.start_index.min(ga.end_index),
            hi: ga.start_index.max(ga.end_index),
            extent,
        };
        match BracketSide::preferred(s, e) {
            BracketSide::High => high_intervals.push(interval),
            BracketSide::Low => low_intervals.push(interval),
        }
    }

    let (high_extents, _) = pack_lanes(&mut high_intervals);
    let (low_extents, _) = pack_lanes(&mut low_intervals);
    let high_pad = compute_side_pad(&high_extents, metrics);
    let low_pad = compute_side_pad(&low_extents, metrics);

    match frame_spec.orientation {
        ChartOrientation::Vertical => {
            add_side_pad(&mut frame_spec.top_pad, high_pad, "top_pad")?;
            add_side_pad(&mut frame_spec.bottom_pad, low_pad, "bottom_pad")?;
        }
        ChartOrientation::Horizontal => {
            add_side_pad(&mut frame_spec.right_pad, high_pad, "right_pad")?;
            add_side_pad(&mut frame_spec.left_pad, low_pad, "left_pad")?;
        }
    }
    Ok(())
}

#[derive(Debug, Clone, Copy)]
struct BracketSegments {
    items: [Segment2D; 4],
    len: usize,
}

impl BracketSegments {
    fn from_three(a: Segment2D, b: Segment2D, c: Segment2D) -> Self {
        Self {
            items: [a, b, c, c],
            len: 3,
        }
    }

    fn from_four(a: Segment2D, b: Segment2D, c: Segment2D, d: Segment2D) -> Self {
        Self {
            items: [a, b, c, d],
            len: 4,
        }
    }

    fn as_slice(&self) -> &[Segment2D] {
        &self.items[..self.len]
    }
}

#[derive(Debug, Clone, Copy)]
struct GrowthArrowScore {
    viewport_overflow_area: f64,
    pill_hard_overlap_area: f64,
    bracket_hard_crossings: usize,
    pill_series_overlap_score: f64,
    side_rank: usize,
    bracket_series_crossings: usize,
    outside_plot_area: f64,
    bridge_distance: f64,
    cand_idx: usize,
}

impl GrowthArrowScore {
    fn cmp_lex(&self, other: &Self) -> Ordering {
        normalize_f64_zero(self.viewport_overflow_area)
            .total_cmp(&normalize_f64_zero(other.viewport_overflow_area))
            .then_with(|| {
                normalize_f64_zero(self.pill_hard_overlap_area)
                    .total_cmp(&normalize_f64_zero(other.pill_hard_overlap_area))
            })
            .then_with(|| {
                self.bracket_hard_crossings
                    .cmp(&other.bracket_hard_crossings)
            })
            .then_with(|| {
                normalize_f64_zero(self.pill_series_overlap_score)
                    .total_cmp(&normalize_f64_zero(other.pill_series_overlap_score))
            })
            .then_with(|| self.side_rank.cmp(&other.side_rank))
            .then_with(|| {
                self.bracket_series_crossings
                    .cmp(&other.bracket_series_crossings)
            })
            .then_with(|| {
                normalize_f64_zero(self.outside_plot_area)
                    .total_cmp(&normalize_f64_zero(other.outside_plot_area))
            })
            .then_with(|| {
                normalize_f64_zero(self.bridge_distance)
                    .total_cmp(&normalize_f64_zero(other.bridge_distance))
            })
            .then_with(|| self.cand_idx.cmp(&other.cand_idx))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BridgeLayout {
    Straddle,
    Outside,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CrossAxisShift {
    Locked,
    ClampToViewport,
}

#[derive(Debug, Clone, Copy)]
enum CandidateKind {
    VerticalStraddle { start_pill_x: f64, end_pill_x: f64 },
    Continuous,
}

#[derive(Debug, Clone, Copy)]
struct EvaluatedCandidate {
    start_tip: f64,
    arrow_base: f64,
    bridge: f64,
    kind: CandidateKind,
    pill_aabb: Aabb,
    arrowhead_aabb: Aabb,
    arrow_vertices: [(f64, f64); 3],
    segments: BracketSegments,
    score: GrowthArrowScore,
}

#[derive(Debug, Clone, Copy)]
struct CandidateQuery {
    side_rank: usize,
    layout: BridgeLayout,
    bridge: f64,
    cross_center: f64,
    cand_idx: usize,
}

struct SideGeometry {
    side: BracketSide,
    dir: f64,
    start_tip: f64,
    end_tip: f64,
    base_bridge: f64,
}

struct ResolvedArrow<'a> {
    mark: &'a GrowthArrowMark,
    start_cat: f64,
    start_val: f64,
    end_cat: f64,
    end_val: f64,
    pill: MeasuredPill,
    preferred_side: BracketSide,
    reserved_lane_offset: f64,
}

fn advance_endpoint_tip(
    orientation: ChartOrientation,
    side: BracketSide,
    cat_pos: f64,
    val_pos: f64,
    primary_label_boxes: &[Rect],
    resolved_vp: ResolvedChartViewport,
    metrics: GrowthArrowMetrics,
) -> f64 {
    let dir = side.outward_sign(orientation);
    let mut tip = val_pos + dir * metrics.tip_gap;
    let max_near_dist = bar_label_gap_pt(resolved_vp) + PRIMARY_LABEL_NEAR_EXTRA_PT;

    for &rect in primary_label_boxes {
        let aabb = Aabb::from_rect(rect);
        let (cross_min, cross_max, val_min, val_max) = match orientation {
            ChartOrientation::Vertical => (aabb.left, aabb.right, aabb.top, aabb.bottom),
            ChartOrientation::Horizontal => (aabb.top, aabb.bottom, aabb.left, aabb.right),
        };
        if cross_max < cat_pos - metrics.arrow_half_w || cross_min > cat_pos + metrics.arrow_half_w
        {
            continue;
        }
        let (near_edge, far_edge) = if dir > 0.0 {
            (val_min, val_max)
        } else {
            (val_max, val_min)
        };
        let near_dist = (near_edge - val_pos) * dir;
        if (PRIMARY_LABEL_NEAR_MIN_PT..=max_near_dist).contains(&near_dist) {
            let candidate_tip = far_edge + dir * metrics.tip_gap;
            if (candidate_tip - tip) * dir > 0.0 {
                tip = candidate_tip;
            }
        }
    }
    tip
}

fn build_cross_axis_centers(
    mid: f64,
    pill_cross: f64,
    vp_min: f64,
    vp_max: f64,
    shift: CrossAxisShift,
) -> [Option<f64>; 2] {
    match shift {
        CrossAxisShift::Locked => return [Some(mid), None],
        CrossAxisShift::ClampToViewport => {}
    }
    let half = 0.5 * pill_cross;
    if mid - half >= vp_min && mid + half <= vp_max {
        return [Some(mid), None];
    }
    let lo = vp_min + MARK_LABEL_EDGE_INSET_PT + half;
    let hi = vp_max - MARK_LABEL_EDGE_INSET_PT - half;
    let clamped = if lo <= hi {
        mid.clamp(lo, hi)
    } else {
        0.5 * (vp_min + vp_max)
    };
    if (clamped - mid).abs() > CROSS_SHIFT_EPS_PT {
        [Some(mid), Some(clamped)]
    } else {
        [Some(mid), None]
    }
}

fn margin_band_limit(
    ctx: &CartesianPlotContext<'_>,
    env: &MarkRenderEnv<'_>,
    side: BracketSide,
    metrics: GrowthArrowMetrics,
) -> f64 {
    let pad_outer = frame_outer_pad_pt(ctx.resolved_viewport);
    match (ctx.orientation, side) {
        (ChartOrientation::Vertical, BracketSide::High) => {
            let mut limit = env.viewport_aabb.top + pad_outer + metrics.outer_gap;
            for &rect in ctx.external_legend_boxes {
                let b = Aabb::from_rect(rect);
                if b.bottom <= env.plot_aabb.top {
                    limit = limit.max(b.bottom + metrics.outer_gap);
                }
            }
            for &rect in ctx.frame_label_boxes {
                let b = Aabb::from_rect(rect);
                if b.bottom <= env.plot_aabb.top && b.right > env.plot_aabb.left {
                    limit = limit.max(b.bottom + metrics.outer_gap);
                }
            }
            limit
        }
        (ChartOrientation::Vertical, BracketSide::Low) => {
            let mut limit = env.viewport_aabb.bottom - pad_outer - metrics.outer_gap;
            for &rect in ctx.external_legend_boxes {
                let b = Aabb::from_rect(rect);
                if b.top >= env.plot_aabb.bottom {
                    limit = limit.min(b.top - metrics.outer_gap);
                }
            }
            for &rect in ctx.frame_label_boxes {
                let b = Aabb::from_rect(rect);
                if b.top >= env.plot_aabb.bottom && b.right > env.plot_aabb.left {
                    limit = limit.min(b.top - metrics.outer_gap);
                }
            }
            limit
        }
        (ChartOrientation::Horizontal, BracketSide::High) => {
            env.viewport_aabb.right - pad_outer - metrics.outer_gap
        }
        (ChartOrientation::Horizontal, BracketSide::Low) => {
            let mut limit = env.viewport_aabb.left + pad_outer + metrics.outer_gap;
            for &rect in ctx.frame_label_boxes {
                let b = Aabb::from_rect(rect);
                if b.right <= env.plot_aabb.left
                    && b.bottom > env.plot_aabb.top
                    && b.top < env.plot_aabb.bottom
                {
                    limit = limit.max(b.right + metrics.outer_gap);
                }
            }
            limit
        }
    }
}

struct CandidateGenContext<'a> {
    ctx: &'a CartesianPlotContext<'a>,
    env: &'a MarkRenderEnv<'a>,
    hard_obstacles: &'a [Aabb],
    series_obstacles: &'a SeriesObstacles,
    metrics: GrowthArrowMetrics,
}

fn push_rect_clearance_candidates(
    out: &mut Vec<f64>,
    rect: Aabb,
    orientation: ChartOrientation,
    dir: f64,
    env_span: (f64, f64),
    straddle_half_h: Option<f64>,
    lane_gap: f64,
) {
    let (cross_min, cross_max, val_min, val_max) = match orientation {
        ChartOrientation::Vertical => (rect.left, rect.right, rect.top, rect.bottom),
        ChartOrientation::Horizontal => (rect.top, rect.bottom, rect.left, rect.right),
    };
    if cross_max < env_span.0 || cross_min > env_span.1 {
        return;
    }
    let far = if dir > 0.0 { val_max } else { val_min };
    out.push(far + dir * lane_gap);
    if let Some(half_h) = straddle_half_h {
        out.push(far + dir * (lane_gap + half_h));
    }
}

fn build_bridge_candidates(
    cand_ctx: &CandidateGenContext<'_>,
    arrow: &ResolvedArrow<'_>,
    side_geom: &SideGeometry,
    layout: BridgeLayout,
    env_span: (f64, f64),
) -> Vec<f64> {
    let orientation = cand_ctx.ctx.orientation;
    let dir = side_geom.dir;
    let base = side_geom.base_bridge;
    let straddle_half_h = match layout {
        BridgeLayout::Straddle => Some(0.5 * arrow.pill.pill_h),
        BridgeLayout::Outside => None,
    };

    let mut raw = Vec::with_capacity(
        FALLBACK_LADDER_STEPS
            + 3
            + cand_ctx.hard_obstacles.len()
            + cand_ctx.series_obstacles.rects.len()
            + cand_ctx.series_obstacles.segments.len(),
    );
    raw.push(base);

    for &obs in cand_ctx.hard_obstacles {
        push_rect_clearance_candidates(
            &mut raw,
            obs,
            orientation,
            dir,
            env_span,
            straddle_half_h,
            cand_ctx.metrics.lane_gap,
        );
    }
    for &rect in &cand_ctx.series_obstacles.rects {
        push_rect_clearance_candidates(
            &mut raw,
            rect,
            orientation,
            dir,
            env_span,
            straddle_half_h,
            cand_ctx.metrics.lane_gap,
        );
    }
    for &seg in &cand_ctx.series_obstacles.segments {
        let (c1, c2, v1, v2) = match orientation {
            ChartOrientation::Vertical => (seg.x1, seg.x2, seg.y1, seg.y2),
            ChartOrientation::Horizontal => (seg.y1, seg.y2, seg.x1, seg.x2),
        };
        if c1.max(c2) < env_span.0 || c1.min(c2) > env_span.1 {
            continue;
        }
        let far = if dir > 0.0 { v1.max(v2) } else { v1.min(v2) };
        raw.push(far + dir * cand_ctx.metrics.lane_gap);
        if let Some(half_h) = straddle_half_h {
            raw.push(far + dir * (cand_ctx.metrics.lane_gap + half_h));
        }
    }

    let plot_edge = match (orientation, side_geom.side) {
        (ChartOrientation::Vertical, BracketSide::High) => cand_ctx.env.plot_aabb.top,
        (ChartOrientation::Vertical, BracketSide::Low) => cand_ctx.env.plot_aabb.bottom,
        (ChartOrientation::Horizontal, BracketSide::High) => cand_ctx.env.plot_aabb.right,
        (ChartOrientation::Horizontal, BracketSide::Low) => cand_ctx.env.plot_aabb.left,
    };
    if side_geom.side == arrow.preferred_side {
        raw.push(plot_edge + dir * arrow.reserved_lane_offset);
    }

    let pill_outward = match (orientation, layout) {
        (ChartOrientation::Vertical, BridgeLayout::Straddle) => 0.5 * arrow.pill.pill_h,
        (ChartOrientation::Vertical, BridgeLayout::Outside) => {
            cand_ctx.metrics.pill_gap + arrow.pill.pill_h
        }
        (ChartOrientation::Horizontal, BridgeLayout::Straddle | BridgeLayout::Outside) => {
            cand_ctx.metrics.pill_gap + arrow.pill.pill_w
        }
    };
    let band_limit =
        margin_band_limit(cand_ctx.ctx, cand_ctx.env, side_geom.side, cand_ctx.metrics);
    let outer_bridge = band_limit - dir * pill_outward;
    if (outer_bridge - base) * dir > 0.0 {
        for step in 1..FALLBACK_LADDER_STEPS {
            let frac = (step as f64) / (FALLBACK_LADDER_STEPS as f64);
            raw.push(base + (outer_bridge - base) * frac);
        }
        raw.push(outer_bridge);
    }

    let mut filtered: Vec<f64> = raw
        .into_iter()
        .filter_map(|c| {
            if !c.is_finite() {
                return None;
            }
            let delta = (c - base) * dir;
            if delta >= 0.0 {
                Some(normalize_f64_zero(c))
            } else if delta >= -OUTWARD_SLACK_EPS_PT {
                Some(normalize_f64_zero(base))
            } else {
                None
            }
        })
        .collect();
    filtered.sort_by(|&a, &b| {
        normalize_f64_zero((a - base) * dir).total_cmp(&normalize_f64_zero((b - base) * dir))
    });

    let mut deduped = Vec::with_capacity(filtered.len());
    for c in filtered {
        if deduped
            .last()
            .is_none_or(|&prev: &f64| (c - prev).abs() >= CANDIDATE_DEDUP_EPS_PT)
        {
            deduped.push(c);
        }
    }
    deduped
}

fn union_aabb(a: Aabb, b: Aabb) -> Aabb {
    Aabb::from_ltrb(
        a.left.min(b.left),
        a.top.min(b.top),
        a.right.max(b.right),
        a.bottom.max(b.bottom),
    )
}

fn evaluate_candidate(
    cand_ctx: &CandidateGenContext<'_>,
    arrow: &ResolvedArrow<'_>,
    side_geom: &SideGeometry,
    query: CandidateQuery,
) -> EvaluatedCandidate {
    let m = cand_ctx.metrics;
    let dir = side_geom.dir;
    let bridge = query.bridge;
    let cross_center = query.cross_center;
    let arrow_base = side_geom.end_tip + dir * m.arrow_len;
    let sc = arrow.start_cat;
    let ec = arrow.end_cat;

    let (kind, pill_aabb, arrowhead_aabb, arrow_vertices, segments) = match cand_ctx.ctx.orientation
    {
        ChartOrientation::Vertical => {
            let arrow_vertices = [
                (ec, side_geom.end_tip),
                (ec - m.arrow_half_w, arrow_base),
                (ec + m.arrow_half_w, arrow_base),
            ];
            let arrowhead_aabb = Aabb::from_ltrb(
                ec - m.arrow_half_w,
                side_geom.end_tip.min(arrow_base),
                ec + m.arrow_half_w,
                side_geom.end_tip.max(arrow_base),
            );
            match query.layout {
                BridgeLayout::Straddle => {
                    let pill_aabb = Aabb::from_ltrb(
                        cross_center - 0.5 * arrow.pill.pill_w,
                        bridge - 0.5 * arrow.pill.pill_h,
                        cross_center + 0.5 * arrow.pill.pill_w,
                        bridge + 0.5 * arrow.pill.pill_h,
                    );
                    let (start_pill_x, end_pill_x) = if sc < ec {
                        (pill_aabb.left, pill_aabb.right)
                    } else {
                        (pill_aabb.right, pill_aabb.left)
                    };
                    let segs = BracketSegments::from_four(
                        Segment2D {
                            x1: sc,
                            y1: side_geom.start_tip,
                            x2: sc,
                            y2: bridge,
                        },
                        Segment2D {
                            x1: sc,
                            y1: bridge,
                            x2: start_pill_x,
                            y2: bridge,
                        },
                        Segment2D {
                            x1: end_pill_x,
                            y1: bridge,
                            x2: ec,
                            y2: bridge,
                        },
                        Segment2D {
                            x1: ec,
                            y1: bridge,
                            x2: ec,
                            y2: side_geom.end_tip,
                        },
                    );
                    (
                        CandidateKind::VerticalStraddle {
                            start_pill_x,
                            end_pill_x,
                        },
                        pill_aabb,
                        arrowhead_aabb,
                        arrow_vertices,
                        segs,
                    )
                }
                BridgeLayout::Outside => {
                    let (pill_top, pill_bottom) = match side_geom.side {
                        BracketSide::High => {
                            let bottom = bridge - m.pill_gap;
                            (bottom - arrow.pill.pill_h, bottom)
                        }
                        BracketSide::Low => {
                            let top = bridge + m.pill_gap;
                            (top, top + arrow.pill.pill_h)
                        }
                    };
                    let pill_aabb = Aabb::from_ltrb(
                        cross_center - 0.5 * arrow.pill.pill_w,
                        pill_top,
                        cross_center + 0.5 * arrow.pill.pill_w,
                        pill_bottom,
                    );
                    let segs = BracketSegments::from_three(
                        Segment2D {
                            x1: sc,
                            y1: side_geom.start_tip,
                            x2: sc,
                            y2: bridge,
                        },
                        Segment2D {
                            x1: sc,
                            y1: bridge,
                            x2: ec,
                            y2: bridge,
                        },
                        Segment2D {
                            x1: ec,
                            y1: bridge,
                            x2: ec,
                            y2: side_geom.end_tip,
                        },
                    );
                    (
                        CandidateKind::Continuous,
                        pill_aabb,
                        arrowhead_aabb,
                        arrow_vertices,
                        segs,
                    )
                }
            }
        }
        ChartOrientation::Horizontal => {
            let arrow_vertices = [
                (side_geom.end_tip, ec),
                (arrow_base, ec - m.arrow_half_w),
                (arrow_base, ec + m.arrow_half_w),
            ];
            let arrowhead_aabb = Aabb::from_ltrb(
                side_geom.end_tip.min(arrow_base),
                ec - m.arrow_half_w,
                side_geom.end_tip.max(arrow_base),
                ec + m.arrow_half_w,
            );
            let (pill_left, pill_right) = match side_geom.side {
                BracketSide::High => {
                    let left = bridge + m.pill_gap;
                    (left, left + arrow.pill.pill_w)
                }
                BracketSide::Low => {
                    let right = bridge - m.pill_gap;
                    (right - arrow.pill.pill_w, right)
                }
            };
            let pill_aabb = Aabb::from_ltrb(
                pill_left,
                cross_center - 0.5 * arrow.pill.pill_h,
                pill_right,
                cross_center + 0.5 * arrow.pill.pill_h,
            );
            let segs = BracketSegments::from_three(
                Segment2D {
                    x1: side_geom.start_tip,
                    y1: sc,
                    x2: bridge,
                    y2: sc,
                },
                Segment2D {
                    x1: bridge,
                    y1: sc,
                    x2: bridge,
                    y2: ec,
                },
                Segment2D {
                    x1: bridge,
                    y1: ec,
                    x2: side_geom.end_tip,
                    y2: ec,
                },
            );
            (
                CandidateKind::Continuous,
                pill_aabb,
                arrowhead_aabb,
                arrow_vertices,
                segs,
            )
        }
    };

    let seg_slice = segments.as_slice();
    let mut combined = union_aabb(pill_aabb, arrowhead_aabb);
    for &seg in seg_slice {
        combined = union_aabb(
            combined,
            Aabb::from_ltrb(
                seg.x1.min(seg.x2),
                seg.y1.min(seg.y2),
                seg.x1.max(seg.x2),
                seg.y1.max(seg.y2),
            ),
        );
    }

    let bracket_hard_crossings = cand_ctx
        .hard_obstacles
        .iter()
        .filter(|&&obs| {
            seg_slice
                .iter()
                .any(|&seg| segment_intersects_aabb(seg, obs))
        })
        .count();

    let rect_crossings = cand_ctx
        .series_obstacles
        .rects
        .iter()
        .filter(|&&rect| {
            seg_slice
                .iter()
                .any(|&seg| segment_interior_overlap_length(seg, rect) > 0.0)
        })
        .count();
    let seg_crossings = cand_ctx
        .series_obstacles
        .segments
        .iter()
        .filter(|&&obs_seg| {
            seg_slice
                .iter()
                .any(|&seg| segments_intersect(seg, obs_seg))
        })
        .count();

    let score = GrowthArrowScore {
        viewport_overflow_area: combined.outside_area(cand_ctx.env.viewport_aabb),
        pill_hard_overlap_area: compute_hard_overlap_area(pill_aabb, cand_ctx.hard_obstacles),
        bracket_hard_crossings,
        pill_series_overlap_score: compute_series_overlap_score(
            pill_aabb,
            cand_ctx.series_obstacles,
        ),
        side_rank: query.side_rank,
        bracket_series_crossings: rect_crossings + seg_crossings,
        outside_plot_area: pill_aabb.outside_area(cand_ctx.env.plot_aabb),
        bridge_distance: (bridge - side_geom.base_bridge).abs(),
        cand_idx: query.cand_idx,
    };

    EvaluatedCandidate {
        start_tip: side_geom.start_tip,
        arrow_base,
        bridge,
        kind,
        pill_aabb,
        arrowhead_aabb,
        arrow_vertices,
        segments,
        score,
    }
}

fn lane_bridge_offset(lane_extents: &[f64], lane_idx: usize, metrics: GrowthArrowMetrics) -> f64 {
    let mut offset = metrics.tip_gap + metrics.min_stem_len;
    for &ext in lane_extents.iter().take(lane_idx) {
        offset += metrics.pill_gap + ext + metrics.lane_gap;
    }
    offset
}

fn emit_growth_arrow(
    ctx: &mut CartesianPlotContext<'_>,
    arrow: &ResolvedArrow<'_>,
    chosen: &EvaluatedCandidate,
    metrics: GrowthArrowMetrics,
) -> Result<Rect, ChartError> {
    let accent = resolve_growth_arrow_color(
        arrow.mark.color,
        arrow.mark.start_value,
        arrow.mark.end_value,
        ctx.theme,
    );
    let bracket_stroke = ChartStroke {
        color: accent,
        width: pt_non_neg_from_f64("growth_arrow.stroke_width", metrics.bracket_stroke)?,
        style: StrokeStyle::Solid,
    };
    let sc = arrow.start_cat;
    let ec = arrow.end_cat;

    // 1. Mitered stepped bracket `Path`(s).
    match (ctx.orientation, chosen.kind) {
        (
            ChartOrientation::Vertical,
            CandidateKind::VerticalStraddle {
                start_pill_x,
                end_pill_x,
            },
        ) => {
            ctx.unclipped_primitives.push(ChartPrimitive::Path {
                commands: vec![
                    PathCommand::MoveTo(point_from_f64(
                        "growth_arrow.start_tip",
                        sc,
                        chosen.start_tip,
                    )?),
                    PathCommand::LineTo(point_from_f64(
                        "growth_arrow.start_corner",
                        sc,
                        chosen.bridge,
                    )?),
                    PathCommand::LineTo(point_from_f64(
                        "growth_arrow.start_pill",
                        start_pill_x,
                        chosen.bridge,
                    )?),
                ],
                fill: None,
                stroke: Some(bracket_stroke),
            });
            ctx.unclipped_primitives.push(ChartPrimitive::Path {
                commands: vec![
                    PathCommand::MoveTo(point_from_f64(
                        "growth_arrow.end_pill",
                        end_pill_x,
                        chosen.bridge,
                    )?),
                    PathCommand::LineTo(point_from_f64(
                        "growth_arrow.end_corner",
                        ec,
                        chosen.bridge,
                    )?),
                    PathCommand::LineTo(point_from_f64(
                        "growth_arrow.arrow_base",
                        ec,
                        chosen.arrow_base,
                    )?),
                ],
                fill: None,
                stroke: Some(bracket_stroke),
            });
        }
        (ChartOrientation::Vertical, CandidateKind::Continuous) => {
            ctx.unclipped_primitives.push(ChartPrimitive::Path {
                commands: vec![
                    PathCommand::MoveTo(point_from_f64(
                        "growth_arrow.start_tip",
                        sc,
                        chosen.start_tip,
                    )?),
                    PathCommand::LineTo(point_from_f64(
                        "growth_arrow.start_corner",
                        sc,
                        chosen.bridge,
                    )?),
                    PathCommand::LineTo(point_from_f64(
                        "growth_arrow.end_corner",
                        ec,
                        chosen.bridge,
                    )?),
                    PathCommand::LineTo(point_from_f64(
                        "growth_arrow.arrow_base",
                        ec,
                        chosen.arrow_base,
                    )?),
                ],
                fill: None,
                stroke: Some(bracket_stroke),
            });
        }
        (
            ChartOrientation::Horizontal,
            CandidateKind::Continuous | CandidateKind::VerticalStraddle { .. },
        ) => {
            ctx.unclipped_primitives.push(ChartPrimitive::Path {
                commands: vec![
                    PathCommand::MoveTo(point_from_f64(
                        "growth_arrow.start_tip",
                        chosen.start_tip,
                        sc,
                    )?),
                    PathCommand::LineTo(point_from_f64(
                        "growth_arrow.start_corner",
                        chosen.bridge,
                        sc,
                    )?),
                    PathCommand::LineTo(point_from_f64(
                        "growth_arrow.end_corner",
                        chosen.bridge,
                        ec,
                    )?),
                    PathCommand::LineTo(point_from_f64(
                        "growth_arrow.arrow_base",
                        chosen.arrow_base,
                        ec,
                    )?),
                ],
                fill: None,
                stroke: Some(bracket_stroke),
            });
        }
    }

    // 2. Filled unstroked triangular arrowhead `Polygon`.
    let [v0, v1, v2] = chosen.arrow_vertices;
    ctx.unclipped_primitives.push(ChartPrimitive::Polygon {
        points: vec![
            point_from_f64("growth_arrow.arrow_tip", v0.0, v0.1)?,
            point_from_f64("growth_arrow.arrow_base_a", v1.0, v1.1)?,
            point_from_f64("growth_arrow.arrow_base_b", v2.0, v2.1)?,
        ],
        fill: Some(accent),
        stroke: None,
    });

    // 3. Opaque bordered pill `Rect`.
    let pill_rect = chosen.pill_aabb.to_rect("growth_arrow.pill")?;
    ctx.unclipped_primitives.push(ChartPrimitive::Rect {
        rect: pill_rect,
        radius: pt_non_neg_from_f64("growth_arrow.pill_radius", PILL_RADIUS_PT)?,
        fill: Some(ctx.theme.callout_fill),
        stroke: Some(ChartStroke {
            color: accent,
            width: pt_non_neg_from_f64("growth_arrow.pill_stroke", PILL_STROKE_PT)?,
            style: StrokeStyle::Solid,
        }),
    });

    // 4. Contrast-gated tabular pill `Text`.
    let text_color =
        resolve_legible_label_color(accent, ctx.theme.callout_fill, ctx.theme.label_color);
    let text_x = chosen.pill_aabb.left + 0.5 * arrow.pill.pill_w;
    let text_y = chosen.pill_aabb.top + metrics.pad_y + arrow.pill.asc - 0.5 * arrow.pill.cap_h;
    ctx.unclipped_primitives
        .push(ChartPrimitive::Text(ChartText {
            content: arrow.mark.label.clone(),
            position: point_from_f64("growth_arrow.text", text_x, text_y)?,
            anchor: ChartTextAnchor::Middle,
            baseline: ChartTextBaseline::CapCenter,
            size: ctx.resolved_viewport.typography.value_size,
            weight: PILL_TEXT_WEIGHT,
            italic: false,
            tnum: true,
            color: text_color,
        }));

    Ok(pill_rect)
}

/// Step 6: `growthArrow` unclipped stepped brackets, triangular arrowheads, and opaque bordered
/// pill labels emitted after `pointMarker` and before deferred `referenceLine` splicing and `callout`.
pub(super) fn render_growth_arrows(
    ctx: &mut CartesianPlotContext<'_>,
    growth_arrows: &[&GrowthArrowMark],
    primary_label_boxes: &[Rect],
    env: &MarkRenderEnv<'_>,
    active_obstacles: &mut Option<SeriesObstacles>,
    hard_obstacles: &mut Vec<Aabb>,
    outcome: &mut OverlayMarksOutcome,
) -> Result<(), ChartError> {
    if growth_arrows.is_empty() {
        return Ok(());
    }

    let metrics = GrowthArrowMetrics::for_viewport(ctx.resolved_viewport);
    let mut resolved = Vec::with_capacity(growth_arrows.len());
    let mut high_intervals = Vec::new();
    let mut low_intervals = Vec::new();

    for &ga in growth_arrows {
        let Some((sx, sy)) =
            resolve_mark_anchor(ctx, "growthArrow", ga.start_index, ga.start_value, outcome)?
        else {
            continue;
        };
        let Some((ex, ey)) =
            resolve_mark_anchor(ctx, "growthArrow", ga.end_index, ga.end_value, outcome)?
        else {
            continue;
        };
        let pill = measure_pill_label(
            &ga.label,
            env.family_refs,
            ctx.resolved_viewport,
            metrics,
            ctx.fonts,
            &mut ctx.missing_glyphs,
        );
        let (start_cat, start_val, end_cat, end_val, extent) = match ctx.orientation {
            ChartOrientation::Vertical => (
                f64::from(sx.get()),
                f64::from(sy.get()),
                f64::from(ex.get()),
                f64::from(ey.get()),
                pill.pill_h,
            ),
            ChartOrientation::Horizontal => (
                f64::from(sy.get()),
                f64::from(sx.get()),
                f64::from(ey.get()),
                f64::from(ex.get()),
                pill.pill_w,
            ),
        };
        let preferred_side = BracketSide::preferred(ga.start_value, ga.end_value);
        let orig_idx = resolved.len();
        let interval = LaneInterval {
            orig_idx,
            lo: ga.start_index.min(ga.end_index),
            hi: ga.start_index.max(ga.end_index),
            extent,
        };
        match preferred_side {
            BracketSide::High => high_intervals.push(interval),
            BracketSide::Low => low_intervals.push(interval),
        }
        resolved.push(ResolvedArrow {
            mark: ga,
            start_cat,
            start_val,
            end_cat,
            end_val,
            pill,
            preferred_side,
            reserved_lane_offset: metrics.tip_gap + metrics.min_stem_len,
        });
    }

    let (high_extents, high_assign) = pack_lanes(&mut high_intervals);
    for (orig_idx, lane_idx) in high_assign {
        if let Some(entry) = resolved.get_mut(orig_idx) {
            entry.reserved_lane_offset = lane_bridge_offset(&high_extents, lane_idx, metrics);
        }
    }
    let (low_extents, low_assign) = pack_lanes(&mut low_intervals);
    for (orig_idx, lane_idx) in low_assign {
        if let Some(entry) = resolved.get_mut(orig_idx) {
            entry.reserved_lane_offset = lane_bridge_offset(&low_extents, lane_idx, metrics);
        }
    }

    for arrow in &resolved {
        let layout = match ctx.orientation {
            ChartOrientation::Vertical
                if (arrow.end_cat - arrow.start_cat).abs()
                    >= arrow.pill.pill_w + 2.0 * metrics.bridge_stub_min =>
            {
                BridgeLayout::Straddle
            }
            ChartOrientation::Vertical | ChartOrientation::Horizontal => BridgeLayout::Outside,
        };
        let shift = match layout {
            BridgeLayout::Straddle => CrossAxisShift::Locked,
            BridgeLayout::Outside => CrossAxisShift::ClampToViewport,
        };
        let mid_cross = 0.5 * (arrow.start_cat + arrow.end_cat);
        let (pill_cross, vp_cross_min, vp_cross_max) = match ctx.orientation {
            ChartOrientation::Vertical => (
                arrow.pill.pill_w,
                env.viewport_aabb.left,
                env.viewport_aabb.right,
            ),
            ChartOrientation::Horizontal => (
                arrow.pill.pill_h,
                env.viewport_aabb.top,
                env.viewport_aabb.bottom,
            ),
        };
        let cross_centers =
            build_cross_axis_centers(mid_cross, pill_cross, vp_cross_min, vp_cross_max, shift);
        let mut env_min = arrow.start_cat.min(arrow.end_cat);
        let mut env_max = arrow.start_cat.max(arrow.end_cat);
        for c in cross_centers.into_iter().flatten() {
            env_min = env_min.min(c - 0.5 * pill_cross);
            env_max = env_max.max(c + 0.5 * pill_cross);
        }

        let current_series_obs = active_obstacles.as_ref().unwrap_or(env.series_obstacles);
        let cand_ctx = CandidateGenContext {
            ctx,
            env,
            hard_obstacles,
            series_obstacles: current_series_obs,
            metrics,
        };

        let sides = [arrow.preferred_side, arrow.preferred_side.opposite()];
        let mut best: Option<EvaluatedCandidate> = None;
        let mut cand_idx = 0_usize;

        for (side_rank, side) in sides.into_iter().enumerate() {
            let dir = side.outward_sign(ctx.orientation);
            let start_tip = advance_endpoint_tip(
                ctx.orientation,
                side,
                arrow.start_cat,
                arrow.start_val,
                primary_label_boxes,
                ctx.resolved_viewport,
                metrics,
            );
            let end_tip = advance_endpoint_tip(
                ctx.orientation,
                side,
                arrow.end_cat,
                arrow.end_val,
                primary_label_boxes,
                ctx.resolved_viewport,
                metrics,
            );
            let outermost_tip = if dir > 0.0 {
                start_tip.max(end_tip)
            } else {
                start_tip.min(end_tip)
            };
            let side_geom = SideGeometry {
                side,
                dir,
                start_tip,
                end_tip,
                base_bridge: outermost_tip + dir * metrics.min_stem_len,
            };

            let bridges =
                build_bridge_candidates(&cand_ctx, arrow, &side_geom, layout, (env_min, env_max));
            for bridge in bridges {
                for cross_center in cross_centers.into_iter().flatten() {
                    let cand = evaluate_candidate(
                        &cand_ctx,
                        arrow,
                        &side_geom,
                        CandidateQuery {
                            side_rank,
                            layout,
                            bridge,
                            cross_center,
                            cand_idx,
                        },
                    );
                    cand_idx += 1;
                    let is_better = match best {
                        None => true,
                        Some(ref prev) => cand.score.cmp_lex(&prev.score) == Ordering::Less,
                    };
                    if is_better {
                        best = Some(cand);
                    }
                }
            }
        }

        if let Some(chosen) = best {
            let pill_rect = emit_growth_arrow(ctx, arrow, &chosen, metrics)?;
            outcome.mark_label_boxes.push(pill_rect);
            hard_obstacles.push(Aabb::from_rect(pill_rect));
            let obs = active_obstacles.get_or_insert_with(|| env.series_obstacles.clone());
            obs.segments.extend_from_slice(chosen.segments.as_slice());
            obs.rects.push(chosen.arrowhead_aabb);
        }
    }

    Ok(())
}
