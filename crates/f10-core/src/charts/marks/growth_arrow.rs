//! `growthArrow` overlay mark pad reservation and obstacle-scored stepped bracket placement.

use std::cmp::Ordering;

use crate::charts::bars::{
    ClusterSlotLayout, HorizontalLabelDemand, HorizontalLabelPlacement, InsideBarFallbackProbe,
    InsideBarLabelPlacement, InsideBarProbeEntry, InsideBarProbeSide, ValueLabelMode,
    VerticalLabelDemand, VerticalLabelPlacement, bar_label_gap_pt, cluster_slot_center,
    compute_cluster_slot_layout, compute_inside_bar_label, is_valid_explicit_lim,
    max_stem_dot_outer_radius_pt,
};
use crate::charts::cartesian::{
    CartesianFrameSpec, CartesianPlotContext, ChartLegendLoc, ChartOrientation,
    solve_plot_box_for_growth_arrows,
};
use crate::charts::legend::frame_outer_pad_pt;
use crate::charts::marks::bar_label::PrimaryLabelEntry;
use crate::charts::marks::common::{MARK_LABEL_EDGE_INSET_PT, MarkRenderEnv, resolve_mark_anchor};
use crate::charts::marks::geom::{
    Aabb, AxisPadDemand, AxisSpanOrientation, CoupledAxisPadInput, Segment2D, SeriesObstacles,
    break_axis_aligned_intervals, segment_interior_overlap_length, segment_intersects_aabb,
    segments_intersect, solve_coupled_axis_pads,
};
use crate::charts::marks::line_overlay::{
    line_overlay_label_offset_pt, resolve_line_overlay_style,
};
use crate::charts::marks::point_marker::{
    POINT_MARKER_HALO_STROKE_PT, POINT_MARKER_RADIUS_COMPACT_PT, POINT_MARKER_RADIUS_REGULAR_PT,
};
use crate::charts::marks::scoring::{compute_hard_overlap_area, compute_series_overlap_score};
use crate::charts::marks::{
    ChartMark, FixedMarkObstacleScales, GrowthArrowMark, LineOverlayAxis, OverlayMarksOutcome,
    collect_fixed_mark_marker_obstacles_from_scales, resolve_growth_arrow_color,
};
use crate::charts::multi_scenario_lines::series::{
    emphasis_marker_radius_pt, marker_obstacle_extent, should_draw_series_marker,
    sparse_non_null_bounds,
};
use crate::charts::scales::{BandScale, LinearScale};
use crate::charts::scene::{
    ChartClipState, ChartError, ChartPrimitive, ChartStroke, ChartText, ChartTextAnchor,
    ChartTextBaseline, LabeledRect, MAX_MARKER_OPTICAL_SCALE, PathCommand, point_from_f64,
    pt_from_f64, pt_non_neg_from_f64,
};
use crate::charts::tag::{ChartPart, ChartTag, ChartTarget};
use crate::charts::theme::{ChartTheme, ResolvedChartViewport, resolve_legible_label_color};
use crate::geometry::{Point, Pt, Rect, normalize_f64_zero};
use crate::spec::{GrowthArrowStyle, StrokeStyle};
use crate::text::{FontMeasurer, MissingGlyph, TextMeasureStyle};

const BRACKET_STROKE_REGULAR_PT: f64 = 1.0;
const BRACKET_STROKE_COMPACT_PT: f64 = 0.75;
const PILL_STROKE_PT: f64 = 0.75;
const PILL_RADIUS_PT: f64 = 2.0;
const PILL_PAD_X_REGULAR_PT: f64 = 5.0;
const PILL_PAD_X_COMPACT_PT: f64 = 3.75;
const PILL_PAD_Y_REGULAR_PT: f64 = 2.5;
const PILL_PAD_Y_COMPACT_PT: f64 = 1.75;
const PLAIN_STRADDLE_PAD_X_REGULAR_PT: f64 = 3.0;
const PLAIN_STRADDLE_PAD_X_COMPACT_PT: f64 = 2.25;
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
    let stem_dot_outer_reg = max_stem_dot_outer_radius_pt(false);
    let stem_dot_outer_cmp = max_stem_dot_outer_radius_pt(true);
    assert!(TIP_GAP_REGULAR_PT >= max_point_marker_extent_reg + 0.05);
    assert!(TIP_GAP_COMPACT_PT >= max_point_marker_extent_cmp + 0.05);
    assert!(TIP_GAP_REGULAR_PT >= stem_dot_outer_reg + 0.05);
    assert!(TIP_GAP_COMPACT_PT >= stem_dot_outer_cmp + 0.05);
    // Bounds `footballField` midpoint diamond half-extent + half-stroke (`4.1125pt` regular)
    // and stem-dot outer radius (`4.375pt` regular / `3.625pt` compact).
    assert!(PRIMARY_LABEL_NEAR_EXTRA_PT >= max_point_marker_extent_reg + 0.05);
    assert!(PRIMARY_LABEL_NEAR_EXTRA_PT >= stem_dot_outer_reg + 0.05);
    assert!(PRIMARY_LABEL_NEAR_EXTRA_PT >= stem_dot_outer_cmp + 0.05);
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
    outside_w: f64,
    straddle_w: f64,
    pill_h: f64,
    pad_y: f64,
    text_h: f64,
    asc: f64,
    cap_h: f64,
}

impl MeasuredPill {
    const fn width_for(self, layout: BridgeLayout) -> f64 {
        match layout {
            BridgeLayout::Straddle => self.straddle_w,
            BridgeLayout::Outside => self.outside_w,
        }
    }
}

fn measure_pill_label(
    label: &str,
    arrow_style: GrowthArrowStyle,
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
    let text_h = (asc + desc).max(cap_h);
    let (pad_y, pad_x_outside, pad_x_straddle) = match arrow_style {
        GrowthArrowStyle::Pill => (metrics.pad_y, metrics.pad_x, metrics.pad_x),
        GrowthArrowStyle::Plain => {
            let straddle_pad = if resolved_vp.is_compact {
                PLAIN_STRADDLE_PAD_X_COMPACT_PT
            } else {
                PLAIN_STRADDLE_PAD_X_REGULAR_PT
            };
            (0.0, 0.0, straddle_pad)
        }
    };
    MeasuredPill {
        outside_w: text_w + 2.0 * pad_x_outside,
        straddle_w: text_w + 2.0 * pad_x_straddle,
        pill_h: text_h + 2.0 * pad_y,
        pad_y,
        text_h,
        asc,
        cap_h,
    }
}

#[derive(Debug, Clone, Copy)]
struct PackedLane {
    inward_ext: f64,
    outward_ext: f64,
}

#[derive(Debug, Clone, Copy)]
struct LaneInterval {
    orig_idx: usize,
    lo: usize,
    hi: usize,
    lane: PackedLane,
}

fn classify_bridge_layout(
    orientation: ChartOrientation,
    start_cat: f64,
    end_cat: f64,
    pill_w: f64,
    metrics: GrowthArrowMetrics,
) -> BridgeLayout {
    match orientation {
        ChartOrientation::Vertical
            if (end_cat - start_cat).abs() >= pill_w + 2.0 * metrics.bridge_stub_min =>
        {
            BridgeLayout::Straddle
        }
        ChartOrientation::Vertical | ChartOrientation::Horizontal => BridgeLayout::Outside,
    }
}

fn packed_lane_for_layout(
    orientation: ChartOrientation,
    layout: BridgeLayout,
    pill: MeasuredPill,
    metrics: GrowthArrowMetrics,
) -> PackedLane {
    match (orientation, layout) {
        (ChartOrientation::Vertical, BridgeLayout::Straddle) => PackedLane {
            inward_ext: 0.5 * pill.pill_h,
            outward_ext: 0.5 * pill.pill_h,
        },
        (ChartOrientation::Vertical, BridgeLayout::Outside) => PackedLane {
            inward_ext: 0.0,
            outward_ext: metrics.pill_gap + pill.pill_h,
        },
        (ChartOrientation::Horizontal, BridgeLayout::Straddle | BridgeLayout::Outside) => {
            PackedLane {
                inward_ext: 0.0,
                outward_ext: metrics.pill_gap + pill.outside_w,
            }
        }
    }
}

/// Optimal interval-graph greedy lane packing over closed slot intervals `[lo, hi]`.
///
/// Sorts by `(lo, hi, orig_idx)` and assigns each interval to the lowest lane whose prior
/// interval ends strictly before `lo` (`prev_hi < lo`), so shared endpoints occupy distinct lanes.
fn pack_lanes(intervals: &mut [LaneInterval]) -> (Vec<PackedLane>, Vec<(usize, usize)>) {
    if intervals.is_empty() {
        return (Vec::new(), Vec::new());
    }
    intervals.sort_by_key(|item| (item.lo, item.hi, item.orig_idx));
    let mut lane_ends: Vec<usize> = Vec::new();
    let mut lanes: Vec<PackedLane> = Vec::new();
    let mut assignments: Vec<(usize, usize)> = Vec::with_capacity(intervals.len());

    for item in intervals.iter() {
        if let Some(lane_idx) = lane_ends.iter().position(|&prev_hi| prev_hi < item.lo) {
            if let Some(end_slot) = lane_ends.get_mut(lane_idx) {
                *end_slot = item.hi;
            }
            if let Some(lane_slot) = lanes.get_mut(lane_idx) {
                lane_slot.inward_ext = lane_slot.inward_ext.max(item.lane.inward_ext);
                lane_slot.outward_ext = lane_slot.outward_ext.max(item.lane.outward_ext);
            }
            assignments.push((item.orig_idx, lane_idx));
        } else {
            let lane_idx = lane_ends.len();
            lane_ends.push(item.hi);
            lanes.push(item.lane);
            assignments.push((item.orig_idx, lane_idx));
        }
    }
    (lanes, assignments)
}

fn lane_bridge_offset(lanes: &[PackedLane], lane_idx: usize, metrics: GrowthArrowMetrics) -> f64 {
    let Some(first) = lanes.first() else {
        return metrics.tip_gap + metrics.min_stem_len;
    };
    let mut offset =
        (metrics.tip_gap + metrics.min_stem_len).max(metrics.pill_gap + first.inward_ext);
    for k in 1..=lane_idx {
        if let (Some(prev), Some(cur)) = (lanes.get(k - 1), lanes.get(k)) {
            offset += prev.outward_ext + metrics.lane_gap + cur.inward_ext;
        }
    }
    offset
}

fn compute_side_pad(lanes: &[PackedLane], metrics: GrowthArrowMetrics) -> f64 {
    let Some(last) = lanes.last() else {
        return 0.0;
    };
    let last_offset = lane_bridge_offset(lanes, lanes.len() - 1, metrics);
    last_offset + last.outward_ext + metrics.outer_gap
}

fn add_side_pad(pad: &mut Pt, added: f64, field: &'static str) -> Result<(), ChartError> {
    if added > 0.0 {
        *pad = pt_non_neg_from_f64(field, f64::from(pad.get()) + added)?;
    }
    Ok(())
}

/// Whether preset primary value/end labels consume unreserved in-plot headroom during closed-form
/// outer frame deficit pad computation.
#[derive(Debug, Clone, Copy)]
pub(crate) enum GrowthArrowPrimaryLabels<'a> {
    Unreserved,
    /// Explicit-`y_lim` vertical bar label demands solved jointly with `growthArrow` pads in one
    /// unpadded plot-box probe, replacing `frame_spec.top_pad` / `frame_spec.bottom_pad`.
    ExplicitVerticalBarDemands(&'a [VerticalLabelDemand]),
    /// Auto-domain vertical outside bar/total label demands (multi-line overrides or non-zero
    /// `anchor_pad_pt` such as `BarStyle::Lollipop`) solved jointly with `growthArrow` pads in one
    /// unpadded plot-box probe, reserving deficit padding strictly when a label exceeds `12%`
    /// auto-domain headroom.
    AutoMultilineVerticalBarDemands(&'a [VerticalLabelDemand]),
    /// Auto-domain without immediate `bottom_pad` reservation (covering both `lo < 0.0` and
    /// `lo == 0.0` cases such as non-negative `varianceBridge` negative deltas) with visible
    /// bottom tick marks: `Below`-only demands checked so `bottom_pad` stays `0.0` unless a
    /// `Below` label spills past `plot_bottom`.
    AutoBelowTickGuard(&'a [VerticalLabelDemand]),
    /// Horizontal outside bar label demands (`horizontalBars` with `BarStyle::Lollipop`) solved
    /// jointly with `growthArrow` pads in one unpadded plot-box probe, replacing
    /// `frame_spec.left_pad` / `frame_spec.right_pad` with exact coupled deficit padding.
    HorizontalBarDemands(&'a [HorizontalLabelDemand]),
    /// Single-probe Pass A + Pass B inside-bar value-label fallback pad reservation (both
    /// vertical and horizontal, across both auto-domain and explicit limits).
    InsideBarFallback(InsideBarFallbackProbe<'a>),
    ReservedOrAbsent,
}

/// Preset options for closed-form `growthArrow` (and optional bar label) outer frame padding.
#[derive(Debug, Clone, Copy)]
pub(crate) struct GrowthArrowPadOptions<'a> {
    pub(crate) primary_labels: GrowthArrowPrimaryLabels<'a>,
    pub(crate) clustered_series_count: Option<usize>,
}

#[derive(Debug, Clone, Copy)]
struct OverlayLabelDemand {
    f_hi: f64,
    f_lo: f64,
    overlay_ext: f64,
}

fn update_domain_extrema(val: f64, d_min: f64, d_max: f64, f_hi: &mut f64, f_lo: &mut f64) {
    if !val.is_finite() {
        return;
    }
    let span = d_max - d_min;
    if span <= 0.0 || !span.is_finite() {
        return;
    }
    let clamped = normalize_f64_zero(val).clamp(d_min, d_max);
    let hi = ((clamped - d_min) / span).clamp(0.0, 1.0);
    let lo = ((d_max - clamped) / span).clamp(0.0, 1.0);
    *f_hi = f_hi.max(hi);
    *f_lo = f_lo.max(lo);
}

fn probe_anchor_cat_pos(
    band: &BandScale,
    category_index: usize,
    series_index: Option<usize>,
    clustered_series_count: Option<usize>,
) -> Result<Option<f64>, ChartError> {
    match (series_index, clustered_series_count) {
        (Some(s), Some(n)) if n > 0 && s < n => {
            let Some(start_pt) = band.start(category_index) else {
                return Ok(None);
            };
            let slot_size = f64::from(band.band_width().get()) / (n as f64);
            let pos = cluster_slot_center(
                f64::from(start_pt.get()),
                slot_size,
                s,
                "growth_arrow.probe_cat",
            )?;
            Ok(Some(f64::from(pos.get())))
        }
        (None, _) => Ok(band.center(category_index).map(|p| f64::from(p.get()))),
        (Some(_), _) => Ok(None),
    }
}

/// Reserves single-pass closed-form coupled deficit outer margin pads on `frame_spec` using a
/// single `solve_plot_box_for_growth_arrows` probe across optional explicit-`y_lim` vertical bar
/// label demands and all in-domain `growthArrow` marks (optimal interval-graph lane packing),
/// recording arrow `MissingGlyph`s into `premeasured_missing_glyphs` for `CHART_TOO_SMALL` parity.
///
/// Leaves `frame_spec` and `premeasured_missing_glyphs` untouched when neither explicit bar
/// demands nor in-domain `growthArrow`s are active, or when `frame_spec.explicit_lim` is invalid
/// (`!min.is_finite() || !max.is_finite() || min >= max || !(max - min).is_finite()`), and
/// propagates any `ChartError` returned by the plot-box probe immediately.
pub(crate) fn apply_growth_arrow_frame_pads(
    frame_spec: &mut CartesianFrameSpec,
    marks: &[ChartMark],
    options: GrowthArrowPadOptions<'_>,
    resolved_vp: ResolvedChartViewport,
    theme: &ChartTheme,
    fonts: &dyn FontMeasurer,
    premeasured_missing_glyphs: &mut Vec<MissingGlyph>,
) -> Result<(), ChartError> {
    let primary_labels = options.primary_labels;
    let clustered_series_count = options.clustered_series_count;
    let raw_explicit = match (frame_spec.orientation, primary_labels) {
        (
            ChartOrientation::Vertical,
            GrowthArrowPrimaryLabels::ExplicitVerticalBarDemands(demands),
        ) if !demands.is_empty() => Some(demands),
        (
            ChartOrientation::Vertical | ChartOrientation::Horizontal,
            GrowthArrowPrimaryLabels::Unreserved
            | GrowthArrowPrimaryLabels::ExplicitVerticalBarDemands(_)
            | GrowthArrowPrimaryLabels::AutoMultilineVerticalBarDemands(_)
            | GrowthArrowPrimaryLabels::AutoBelowTickGuard(_)
            | GrowthArrowPrimaryLabels::HorizontalBarDemands(_)
            | GrowthArrowPrimaryLabels::InsideBarFallback(_)
            | GrowthArrowPrimaryLabels::ReservedOrAbsent,
        ) => None,
    };
    let raw_auto_multiline = match (frame_spec.orientation, primary_labels) {
        (
            ChartOrientation::Vertical,
            GrowthArrowPrimaryLabels::AutoMultilineVerticalBarDemands(demands),
        ) if !demands.is_empty() => Some(demands),
        (
            ChartOrientation::Vertical | ChartOrientation::Horizontal,
            GrowthArrowPrimaryLabels::Unreserved
            | GrowthArrowPrimaryLabels::ExplicitVerticalBarDemands(_)
            | GrowthArrowPrimaryLabels::AutoMultilineVerticalBarDemands(_)
            | GrowthArrowPrimaryLabels::AutoBelowTickGuard(_)
            | GrowthArrowPrimaryLabels::HorizontalBarDemands(_)
            | GrowthArrowPrimaryLabels::InsideBarFallback(_)
            | GrowthArrowPrimaryLabels::ReservedOrAbsent,
        ) => None,
    };
    let raw_auto_below = match (frame_spec.orientation, primary_labels) {
        (ChartOrientation::Vertical, GrowthArrowPrimaryLabels::AutoBelowTickGuard(demands))
            if !demands.is_empty() =>
        {
            Some(demands)
        }
        (
            ChartOrientation::Vertical | ChartOrientation::Horizontal,
            GrowthArrowPrimaryLabels::Unreserved
            | GrowthArrowPrimaryLabels::ExplicitVerticalBarDemands(_)
            | GrowthArrowPrimaryLabels::AutoMultilineVerticalBarDemands(_)
            | GrowthArrowPrimaryLabels::AutoBelowTickGuard(_)
            | GrowthArrowPrimaryLabels::HorizontalBarDemands(_)
            | GrowthArrowPrimaryLabels::InsideBarFallback(_)
            | GrowthArrowPrimaryLabels::ReservedOrAbsent,
        ) => None,
    };
    let raw_horizontal_demands = match (frame_spec.orientation, primary_labels) {
        (ChartOrientation::Horizontal, GrowthArrowPrimaryLabels::HorizontalBarDemands(demands))
            if !demands.is_empty() =>
        {
            Some(demands)
        }
        (
            ChartOrientation::Vertical | ChartOrientation::Horizontal,
            GrowthArrowPrimaryLabels::Unreserved
            | GrowthArrowPrimaryLabels::ExplicitVerticalBarDemands(_)
            | GrowthArrowPrimaryLabels::AutoMultilineVerticalBarDemands(_)
            | GrowthArrowPrimaryLabels::AutoBelowTickGuard(_)
            | GrowthArrowPrimaryLabels::HorizontalBarDemands(_)
            | GrowthArrowPrimaryLabels::InsideBarFallback(_)
            | GrowthArrowPrimaryLabels::ReservedOrAbsent,
        ) => None,
    };
    let raw_inside_probe = match primary_labels {
        GrowthArrowPrimaryLabels::InsideBarFallback(probe) if !probe.entries.is_empty() => {
            Some(probe)
        }
        GrowthArrowPrimaryLabels::Unreserved
        | GrowthArrowPrimaryLabels::ExplicitVerticalBarDemands(_)
        | GrowthArrowPrimaryLabels::AutoMultilineVerticalBarDemands(_)
        | GrowthArrowPrimaryLabels::AutoBelowTickGuard(_)
        | GrowthArrowPrimaryLabels::HorizontalBarDemands(_)
        | GrowthArrowPrimaryLabels::InsideBarFallback(_)
        | GrowthArrowPrimaryLabels::ReservedOrAbsent => None,
    };
    let has_growth_arrow = marks.iter().any(ChartMark::is_growth_arrow);
    if !has_growth_arrow
        && raw_explicit.is_none()
        && raw_auto_multiline.is_none()
        && raw_auto_below.is_none()
        && raw_horizontal_demands.is_none()
        && raw_inside_probe.is_none()
    {
        return Ok(());
    }

    let explicit_domain = match frame_spec.explicit_lim {
        Some((raw_min, raw_max)) => {
            if !is_valid_explicit_lim((raw_min, raw_max)) {
                return Ok(());
            }
            Some((normalize_f64_zero(raw_min), normalize_f64_zero(raw_max)))
        }
        None => None,
    };
    let active_vertical_demands = explicit_domain.and(raw_explicit).or_else(|| {
        explicit_domain
            .is_none()
            .then_some(raw_auto_multiline)
            .flatten()
    });

    let metrics = GrowthArrowMetrics::for_viewport(resolved_vp);
    let mut measured_arrows: Vec<(usize, &GrowthArrowMark, MeasuredPill, BracketSide)> = Vec::new();
    let mut max_pill_text_h = 0.0_f64;
    if has_growth_arrow {
        let family_refs: Vec<&str> = theme.font_families.iter().map(String::as_str).collect();
        for (idx, mark) in marks.iter().enumerate() {
            let ga = match mark {
                ChartMark::GrowthArrow(ga) => ga,
                ChartMark::ReferenceLine(_)
                | ChartMark::CategoryLine(_)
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
                ga.style,
                &family_refs,
                resolved_vp,
                metrics,
                fonts,
                premeasured_missing_glyphs,
            );
            max_pill_text_h = max_pill_text_h.max(pill.text_h);
            measured_arrows.push((idx, ga, pill, BracketSide::preferred(s, e)));
        }
    }

    if active_vertical_demands.is_none()
        && raw_auto_below.is_none()
        && raw_horizontal_demands.is_none()
        && raw_inside_probe.is_none()
        && measured_arrows.is_empty()
    {
        return Ok(());
    }

    let probe = if active_vertical_demands.is_some()
        || raw_horizontal_demands.is_some()
        || raw_inside_probe.is_some()
    {
        let orig_top = frame_spec.top_pad;
        let orig_bottom = frame_spec.bottom_pad;
        let orig_left = frame_spec.left_pad;
        let orig_right = frame_spec.right_pad;
        match frame_spec.orientation {
            ChartOrientation::Vertical => {
                frame_spec.top_pad = Pt::ZERO;
                frame_spec.bottom_pad = Pt::ZERO;
            }
            ChartOrientation::Horizontal => {
                frame_spec.left_pad = Pt::ZERO;
                frame_spec.right_pad = Pt::ZERO;
            }
        }
        let res = solve_plot_box_for_growth_arrows(frame_spec, resolved_vp.viewport, theme, fonts);
        frame_spec.top_pad = orig_top;
        frame_spec.bottom_pad = orig_bottom;
        frame_spec.left_pad = orig_left;
        frame_spec.right_pad = orig_right;
        res
    } else {
        solve_plot_box_for_growth_arrows(frame_spec, resolved_vp.viewport, theme, fonts)
    };
    let (solved, max_cat_above_cap) = probe?;

    let (high_pad_full, low_pad_full) = if measured_arrows.is_empty() {
        (0.0, 0.0)
    } else {
        let probe_band = match frame_spec.orientation {
            ChartOrientation::Vertical if solved.raw_plot_width > 0.0 => {
                let plot_right =
                    solved
                        .plot_box
                        .right()
                        .ok_or_else(|| ChartError::InvalidInput {
                            field: "plot_box",
                            message: "plot_box right edge overflowed f32".to_owned(),
                        })?;
                Some(BandScale::new(
                    &frame_spec.categories,
                    (solved.plot_box.x(), plot_right),
                    frame_spec.band_padding,
                )?)
            }
            ChartOrientation::Vertical | ChartOrientation::Horizontal => None,
        };

        let mut high_intervals: Vec<LaneInterval> = Vec::new();
        let mut low_intervals: Vec<LaneInterval> = Vec::new();
        for (idx, ga, pill, side) in measured_arrows {
            let layout = match &probe_band {
                Some(band) => match (
                    probe_anchor_cat_pos(
                        band,
                        ga.start_index,
                        ga.start_series_index,
                        clustered_series_count,
                    )?,
                    probe_anchor_cat_pos(
                        band,
                        ga.end_index,
                        ga.end_series_index,
                        clustered_series_count,
                    )?,
                ) {
                    (Some(sc), Some(ec)) => classify_bridge_layout(
                        frame_spec.orientation,
                        sc,
                        ec,
                        pill.straddle_w,
                        metrics,
                    ),
                    (None, _) | (_, None) => BridgeLayout::Outside,
                },
                None => BridgeLayout::Outside,
            };
            let lane = packed_lane_for_layout(frame_spec.orientation, layout, pill, metrics);
            let interval = LaneInterval {
                orig_idx: idx,
                lo: ga.start_index.min(ga.end_index),
                hi: ga.start_index.max(ga.end_index),
                lane,
            };
            match side {
                BracketSide::High => high_intervals.push(interval),
                BracketSide::Low => low_intervals.push(interval),
            }
        }

        let (high_lanes, _) = pack_lanes(&mut high_intervals);
        let (low_lanes, _) = pack_lanes(&mut low_intervals);
        (
            compute_side_pad(&high_lanes, metrics),
            compute_side_pad(&low_lanes, metrics),
        )
    };
    if active_vertical_demands.is_none()
        && raw_auto_below.is_none()
        && raw_horizontal_demands.is_none()
        && raw_inside_probe.is_none()
        && high_pad_full == 0.0
        && low_pad_full == 0.0
    {
        return Ok(());
    }

    let d_min = solved.domain.min;
    let d_max = solved.domain.max;
    let span = d_max - d_min;
    if span <= 0.0 || !span.is_finite() {
        return Ok(());
    }

    let mut f_hi = 0.0_f64;
    let mut f_lo = 0.0_f64;
    let mut overlay_demands: Vec<OverlayLabelDemand> = Vec::new();
    if high_pad_full > 0.0 || low_pad_full > 0.0 {
        for &v in &frame_spec.domain_values {
            update_domain_extrema(v, d_min, d_max, &mut f_hi, &mut f_lo);
        }

        let mut overlay_idx = 0_usize;
        for mark in marks {
            match mark {
                ChartMark::GrowthArrow(ga) => {
                    let s = normalize_f64_zero(ga.start_value);
                    let e = normalize_f64_zero(ga.end_value);
                    if s.is_finite()
                        && e.is_finite()
                        && s >= d_min
                        && s <= d_max
                        && e >= d_min
                        && e <= d_max
                    {
                        update_domain_extrema(s, d_min, d_max, &mut f_hi, &mut f_lo);
                        update_domain_extrema(e, d_min, d_max, &mut f_hi, &mut f_lo);
                    }
                }
                ChartMark::PointMarker(pm) => {
                    let v = normalize_f64_zero(pm.value);
                    if v.is_finite() && v >= d_min && v <= d_max {
                        update_domain_extrema(v, d_min, d_max, &mut f_hi, &mut f_lo);
                    }
                }
                ChartMark::Callout(co) => {
                    let v = normalize_f64_zero(co.value);
                    if v.is_finite() && v >= d_min && v <= d_max {
                        update_domain_extrema(v, d_min, d_max, &mut f_hi, &mut f_lo);
                    }
                }
                ChartMark::LineOverlay(lo) => {
                    let cur_idx = overlay_idx;
                    overlay_idx += 1;
                    let domain_pair = match lo.axis {
                        LineOverlayAxis::Primary => Some((d_min, d_max)),
                        LineOverlayAxis::Secondary { .. } => match frame_spec.orientation {
                            ChartOrientation::Vertical => {
                                solved.secondary_domain.as_ref().map(|d| (d.min, d.max))
                            }
                            ChartOrientation::Horizontal => None,
                        },
                    };
                    if let Some((ov_min, ov_max)) = domain_pair
                        && frame_spec.orientation == ChartOrientation::Vertical
                        && let Some((first_idx, last_idx)) = sparse_non_null_bounds(&lo.values)
                    {
                        let style = resolve_line_overlay_style(lo, cur_idx, theme);
                        let mut f_hi_marked = 0.0_f64;
                        let mut f_lo_marked = 0.0_f64;
                        let mut has_marked = false;
                        let mut f_hi_unmarked = 0.0_f64;
                        let mut f_lo_unmarked = 0.0_f64;
                        let mut has_unmarked = false;
                        for (v_idx, opt_val) in lo.values.iter().enumerate() {
                            let Some(raw) = opt_val else {
                                continue;
                            };
                            let v = normalize_f64_zero(*raw);
                            if !v.is_finite() || v < ov_min || v > ov_max {
                                continue;
                            }
                            let is_marked = style.marker.is_some()
                                && should_draw_series_marker(
                                    v_idx,
                                    first_idx,
                                    last_idx,
                                    style.marker_placement,
                                );
                            if is_marked {
                                update_domain_extrema(
                                    v,
                                    ov_min,
                                    ov_max,
                                    &mut f_hi_marked,
                                    &mut f_lo_marked,
                                );
                                has_marked = true;
                            } else {
                                update_domain_extrema(
                                    v,
                                    ov_min,
                                    ov_max,
                                    &mut f_hi_unmarked,
                                    &mut f_lo_unmarked,
                                );
                                has_unmarked = true;
                            }
                        }
                        let half_stroke = 0.5
                            * f64::from(resolved_vp.line_widths.for_emphasis(style.emphasis).get());
                        if has_marked && let Some(shape) = style.marker {
                            let overlay_ext = if lo.show_values {
                                line_overlay_label_offset_pt(
                                    Some(shape),
                                    style.emphasis,
                                    resolved_vp,
                                ) + max_pill_text_h
                            } else {
                                marker_obstacle_extent(
                                    shape,
                                    emphasis_marker_radius_pt(
                                        style.emphasis,
                                        resolved_vp.is_compact,
                                    ),
                                )
                                .max(half_stroke)
                            };
                            overlay_demands.push(OverlayLabelDemand {
                                f_hi: f_hi_marked,
                                f_lo: f_lo_marked,
                                overlay_ext,
                            });
                        }
                        if has_unmarked {
                            let overlay_ext = if lo.show_values {
                                line_overlay_label_offset_pt(None, style.emphasis, resolved_vp)
                                    + max_pill_text_h
                            } else {
                                half_stroke
                            };
                            overlay_demands.push(OverlayLabelDemand {
                                f_hi: f_hi_unmarked,
                                f_lo: f_lo_unmarked,
                                overlay_ext,
                            });
                        }
                    }
                }
                ChartMark::ReferenceLine(_) | ChartMark::CategoryLine(_) | ChartMark::Band(_) => {}
            }
        }
    }

    let (high_corner_legend, low_corner_legend) = match (frame_spec.orientation, solved.legend_loc)
    {
        (ChartOrientation::Vertical, ChartLegendLoc::UpperLeft | ChartLegendLoc::UpperRight) => {
            (true, false)
        }
        (ChartOrientation::Vertical, ChartLegendLoc::LowerLeft | ChartLegendLoc::LowerRight) => {
            (false, true)
        }
        (ChartOrientation::Horizontal, ChartLegendLoc::UpperRight | ChartLegendLoc::LowerRight) => {
            (true, false)
        }
        (ChartOrientation::Horizontal, ChartLegendLoc::UpperLeft | ChartLegendLoc::LowerLeft) => {
            (false, true)
        }
        (
            ChartOrientation::Vertical | ChartOrientation::Horizontal,
            ChartLegendLoc::None | ChartLegendLoc::Top | ChartLegendLoc::Bottom,
        ) => (false, false),
    };
    let high_floor = if high_corner_legend {
        high_pad_full
    } else {
        0.0
    };
    let low_floor = if low_corner_legend { low_pad_full } else { 0.0 };

    let mut high_demands: Vec<AxisPadDemand> = Vec::new();
    let mut low_demands: Vec<AxisPadDemand> = Vec::new();
    if high_pad_full > 0.0 {
        for ov in &overlay_demands {
            high_demands.push(AxisPadDemand {
                f: ov.f_hi,
                demand: high_pad_full + ov.overlay_ext,
                cap: high_pad_full,
            });
        }
    }
    if low_pad_full > 0.0 {
        for ov in &overlay_demands {
            low_demands.push(AxisPadDemand {
                f: ov.f_lo,
                demand: low_pad_full + ov.overlay_ext,
                cap: low_pad_full,
            });
        }
    }

    if let Some(probe_spec) = raw_inside_probe {
        if solved.too_small || solved.raw_plot_width <= 0.0 || solved.raw_plot_height <= 0.0 {
            return Ok(());
        }
        return solve_inside_bar_fallback_pads(InsideFallbackSolveCtx {
            frame_spec,
            probe_spec,
            marks,
            solved: &solved,
            max_cat_above_cap,
            d_min,
            d_max,
            span,
            f_hi,
            f_lo,
            high_pad_full,
            low_pad_full,
            high_floor,
            low_floor,
            high_demands,
            low_demands,
            resolved_vp,
            theme,
        });
    }

    if let Some(demands) = active_vertical_demands {
        for &entry in demands {
            let clamped = normalize_f64_zero(entry.anchor_val).clamp(d_min, d_max);
            match entry.placement {
                VerticalLabelPlacement::Above => {
                    let f = ((clamped - d_min) / span).clamp(0.0, 1.0);
                    let d = high_pad_full + entry.extent;
                    high_demands.push(AxisPadDemand {
                        f,
                        demand: d,
                        cap: d,
                    });
                }
                VerticalLabelPlacement::Below => {
                    let f = ((d_max - clamped) / span).clamp(0.0, 1.0);
                    let d = low_pad_full + entry.extent;
                    let cap = low_pad_full + entry.extent.max(entry.below_tick_shifted_extent);
                    low_demands.push(AxisPadDemand { f, demand: d, cap });
                }
            }
        }
        if high_pad_full > 0.0 {
            high_demands.push(AxisPadDemand {
                f: f_hi,
                demand: high_pad_full,
                cap: high_pad_full,
            });
        }
        if low_pad_full > 0.0 {
            low_demands.push(AxisPadDemand {
                f: f_lo,
                demand: low_pad_full,
                cap: low_pad_full,
            });
        }
        let (mut top_pad, mut bottom_pad) = solve_coupled_axis_pads(CoupledAxisPadInput {
            raw_span: solved.raw_plot_height,
            high_floor,
            low_floor,
            low_nonzero_jump: max_cat_above_cap,
            high_demands: &high_demands,
            low_demands: &low_demands,
        });
        let actual_jump = if bottom_pad > 0.0 {
            max_cat_above_cap
        } else {
            0.0
        };
        let h_est = (solved.raw_plot_height - top_pad - bottom_pad - actual_jump).max(0.0);
        let crossed_shifted_extent =
            max_crossed_below_tick_extent(demands, d_min, d_max, span, h_est);
        if crossed_shifted_extent > 0.0 {
            let raised_low_floor = low_floor.max(low_pad_full + crossed_shifted_extent);
            if raised_low_floor > low_floor {
                (top_pad, bottom_pad) = solve_coupled_axis_pads(CoupledAxisPadInput {
                    raw_span: solved.raw_plot_height,
                    high_floor,
                    low_floor: raised_low_floor,
                    low_nonzero_jump: max_cat_above_cap,
                    high_demands: &high_demands,
                    low_demands: &low_demands,
                });
            }
        }
        frame_spec.top_pad = pt_non_neg_from_f64("top_pad", top_pad)?;
        frame_spec.bottom_pad = pt_non_neg_from_f64("bottom_pad", bottom_pad)?;
        return Ok(());
    }

    if let Some(demands) = raw_horizontal_demands {
        for &entry in demands {
            let clamped = normalize_f64_zero(entry.anchor_val).clamp(d_min, d_max);
            match entry.placement {
                HorizontalLabelPlacement::Right => {
                    let f = ((clamped - d_min) / span).clamp(0.0, 1.0);
                    let d = high_pad_full + entry.extent;
                    high_demands.push(AxisPadDemand {
                        f,
                        demand: d,
                        cap: d,
                    });
                }
                HorizontalLabelPlacement::Left => {
                    let f = ((d_max - clamped) / span).clamp(0.0, 1.0);
                    let d = low_pad_full + entry.extent;
                    low_demands.push(AxisPadDemand {
                        f,
                        demand: d,
                        cap: d,
                    });
                }
            }
        }
        if high_pad_full > 0.0 {
            high_demands.push(AxisPadDemand {
                f: f_hi,
                demand: high_pad_full,
                cap: high_pad_full,
            });
        }
        if low_pad_full > 0.0 {
            low_demands.push(AxisPadDemand {
                f: f_lo,
                demand: low_pad_full,
                cap: low_pad_full,
            });
        }
        let (right_pad, left_pad) = solve_coupled_axis_pads(CoupledAxisPadInput {
            raw_span: solved.raw_plot_width,
            high_floor,
            low_floor,
            low_nonzero_jump: 0.0,
            high_demands: &high_demands,
            low_demands: &low_demands,
        });
        frame_spec.right_pad = pt_non_neg_from_f64("right_pad", right_pad)?;
        frame_spec.left_pad = pt_non_neg_from_f64("left_pad", left_pad)?;
        return Ok(());
    }

    let (raw_span, existing_high_pad, existing_low_pad) = match frame_spec.orientation {
        ChartOrientation::Vertical => (
            solved.raw_plot_height,
            f64::from(frame_spec.top_pad.get()),
            f64::from(frame_spec.bottom_pad.get()),
        ),
        ChartOrientation::Horizontal => (
            solved.raw_plot_width,
            f64::from(frame_spec.right_pad.get()),
            f64::from(frame_spec.left_pad.get()),
        ),
    };
    let bar_label_ext = match primary_labels {
        GrowthArrowPrimaryLabels::Unreserved | GrowthArrowPrimaryLabels::AutoBelowTickGuard(_) => {
            bar_label_gap_pt(resolved_vp) + max_pill_text_h
        }
        GrowthArrowPrimaryLabels::ExplicitVerticalBarDemands(_)
        | GrowthArrowPrimaryLabels::AutoMultilineVerticalBarDemands(_)
        | GrowthArrowPrimaryLabels::HorizontalBarDemands(_)
        | GrowthArrowPrimaryLabels::InsideBarFallback(_)
        | GrowthArrowPrimaryLabels::ReservedOrAbsent => 0.0,
    };
    let unreserved_high_bar_ext = (bar_label_ext - existing_high_pad).max(0.0);
    let unreserved_low_bar_ext = (bar_label_ext - existing_low_pad).max(0.0);
    if high_pad_full > 0.0 {
        let cap = high_pad_full + unreserved_high_bar_ext;
        high_demands.push(AxisPadDemand {
            f: f_hi,
            demand: cap,
            cap,
        });
    }
    if low_pad_full > 0.0 {
        let cap = low_pad_full + unreserved_low_bar_ext;
        low_demands.push(AxisPadDemand {
            f: f_lo,
            demand: cap,
            cap,
        });
    }
    let low_nonzero_jump = match frame_spec.orientation {
        ChartOrientation::Vertical if existing_low_pad == 0.0 => max_cat_above_cap,
        ChartOrientation::Vertical | ChartOrientation::Horizontal => 0.0,
    };
    let (mut high_pad, mut low_pad) = solve_coupled_axis_pads(CoupledAxisPadInput {
        raw_span,
        high_floor,
        low_floor,
        low_nonzero_jump,
        high_demands: &high_demands,
        low_demands: &low_demands,
    });

    if let Some(auto_below_demands) = raw_auto_below {
        let actual_jump = if low_pad > 0.0 { low_nonzero_jump } else { 0.0 };
        let h_est = (raw_span - high_pad - low_pad - actual_jump).max(0.0);
        let crossed_shifted_extent =
            max_crossed_below_tick_extent(auto_below_demands, d_min, d_max, span, h_est);
        if crossed_shifted_extent > 0.0 {
            let needed = (crossed_shifted_extent - existing_low_pad).max(0.0);
            let raised_low_floor = low_floor.max(low_pad_full + needed);
            if raised_low_floor > low_floor {
                (high_pad, low_pad) = solve_coupled_axis_pads(CoupledAxisPadInput {
                    raw_span,
                    high_floor,
                    low_floor: raised_low_floor,
                    low_nonzero_jump,
                    high_demands: &high_demands,
                    low_demands: &low_demands,
                });
            }
        }
    }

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

fn max_crossed_below_tick_extent(
    demands: &[VerticalLabelDemand],
    d_min: f64,
    d_max: f64,
    span: f64,
    h_est: f64,
) -> f64 {
    let mut max_shifted = 0.0_f64;
    for &entry in demands {
        if entry.placement == VerticalLabelPlacement::Below && entry.below_tick_shifted_extent > 0.0
        {
            let clamped = normalize_f64_zero(entry.anchor_val).clamp(d_min, d_max);
            let f = ((d_max - clamped) / span).clamp(0.0, 1.0);
            if entry.anchor_val <= d_min || (1.0 - f) * h_est < entry.extent {
                max_shifted = max_shifted.max(entry.below_tick_shifted_extent);
            }
        }
    }
    max_shifted
}

struct InsideFallbackSolveCtx<'a> {
    frame_spec: &'a mut CartesianFrameSpec,
    probe_spec: InsideBarFallbackProbe<'a>,
    marks: &'a [ChartMark],
    solved: &'a crate::charts::cartesian::SolvedPlotBox,
    max_cat_above_cap: f64,
    d_min: f64,
    d_max: f64,
    span: f64,
    f_hi: f64,
    f_lo: f64,
    high_pad_full: f64,
    low_pad_full: f64,
    high_floor: f64,
    low_floor: f64,
    high_demands: Vec<AxisPadDemand>,
    low_demands: Vec<AxisPadDemand>,
    resolved_vp: ResolvedChartViewport,
    theme: &'a ChartTheme,
}

fn shift_corner_legend_aabb(
    card: Option<Rect>,
    legend_loc: ChartLegendLoc,
    old_plot: Aabb,
    new_plot: Aabb,
) -> Option<Aabb> {
    let rect = card?;
    let base = Aabb::from_rect(rect);
    let (dx, dy) = match legend_loc {
        ChartLegendLoc::UpperLeft => (new_plot.left - old_plot.left, new_plot.top - old_plot.top),
        ChartLegendLoc::UpperRight => {
            (new_plot.right - old_plot.right, new_plot.top - old_plot.top)
        }
        ChartLegendLoc::LowerLeft => (
            new_plot.left - old_plot.left,
            new_plot.bottom - old_plot.bottom,
        ),
        ChartLegendLoc::LowerRight => (
            new_plot.right - old_plot.right,
            new_plot.bottom - old_plot.bottom,
        ),
        ChartLegendLoc::None | ChartLegendLoc::Top | ChartLegendLoc::Bottom => (0.0, 0.0),
    };
    Some(Aabb::from_ltrb(
        base.left + dx,
        base.top + dy,
        base.right + dx,
        base.bottom + dy,
    ))
}

fn probe_bar_visible_aabb(
    entry: InsideBarProbeEntry,
    orientation: ChartOrientation,
    plot_aabb: Aabb,
    band: &BandScale,
    cluster_layout: Option<ClusterSlotLayout>,
    primary_scale: &LinearScale,
) -> Result<Option<Aabb>, ChartError> {
    let Some((lo, hi)) = entry.span else {
        return Ok(None);
    };
    let (d_min, d_max) = primary_scale.domain();
    if hi <= lo || hi <= d_min || lo >= d_max {
        return Ok(None);
    }
    let Some(band_start) = band.start(entry.category_index) else {
        return Ok(None);
    };
    let (cross_start, cross_size) = match (entry.series_index, cluster_layout) {
        (Some(s_idx), Some(layout)) => (
            layout.bar_start(f64::from(band_start.get()), s_idx, "probe.bar_start")?,
            layout.bar_size,
        ),
        (None, _) => (band_start, band.band_width()),
        (Some(_), None) => return Ok(None),
    };
    if cross_size <= Pt::ZERO {
        return Ok(None);
    }

    match orientation {
        ChartOrientation::Vertical => {
            let plot_h = (plot_aabb.bottom - plot_aabb.top).max(0.0);
            if plot_h <= 0.0 {
                return Ok(None);
            }
            let clip_pad = plot_h.min(1.0);
            let map_y = |v: f64| -> Result<f64, ChartError> {
                if v > d_max {
                    Ok(plot_aabb.top - clip_pad)
                } else if v < d_min {
                    Ok(plot_aabb.bottom + clip_pad)
                } else {
                    Ok(f64::from(primary_scale.map(v)?.get())
                        .clamp(plot_aabb.top - clip_pad, plot_aabb.bottom + clip_pad))
                }
            };
            let y_lo = map_y(lo)?;
            let y_hi = map_y(hi)?;
            let top = y_lo.min(y_hi);
            let bot = y_lo.max(y_hi);
            let height = pt_non_neg_from_f64("probe.bar_h", (bot - top).max(0.0))?;
            let vis_top = top.clamp(plot_aabb.top, plot_aabb.bottom);
            let vis_bot = bot.clamp(plot_aabb.top, plot_aabb.bottom);
            if height <= Pt::ZERO || vis_bot <= vis_top {
                return Ok(None);
            }
            let x_f64 = f64::from(cross_start.get());
            let w_f64 = f64::from(cross_size.get());
            Ok(Some(Aabb::from_ltrb(
                x_f64,
                vis_top,
                x_f64 + w_f64,
                vis_bot,
            )))
        }
        ChartOrientation::Horizontal => {
            let plot_w = (plot_aabb.right - plot_aabb.left).max(0.0);
            if plot_w <= 0.0 {
                return Ok(None);
            }
            let clip_pad = plot_w.min(1.0);
            let map_x = |v: f64| -> Result<f64, ChartError> {
                if v < d_min {
                    Ok(plot_aabb.left - clip_pad)
                } else if v > d_max {
                    Ok(plot_aabb.right + clip_pad)
                } else {
                    Ok(f64::from(primary_scale.map(v)?.get())
                        .clamp(plot_aabb.left - clip_pad, plot_aabb.right + clip_pad))
                }
            };
            let x_lo = map_x(lo)?;
            let x_hi = map_x(hi)?;
            let left = x_lo.min(x_hi);
            let right = x_lo.max(x_hi);
            let width = pt_non_neg_from_f64("probe.bar_w", (right - left).max(0.0))?;
            let vis_left = left.clamp(plot_aabb.left, plot_aabb.right);
            let vis_right = right.clamp(plot_aabb.left, plot_aabb.right);
            if width <= Pt::ZERO || vis_right <= vis_left {
                return Ok(None);
            }
            let y_f64 = f64::from(cross_start.get());
            let h_f64 = f64::from(cross_size.get());
            Ok(Some(Aabb::from_ltrb(
                vis_left,
                y_f64,
                vis_right,
                y_f64 + h_f64,
            )))
        }
    }
}

#[derive(Clone, Copy)]
struct ProbeBarEvalEnv<'a> {
    mode: ValueLabelMode,
    orientation: ChartOrientation,
    resolved_vp: ResolvedChartViewport,
    plot_aabb: Aabb,
    band: &'a BandScale,
    cluster_layout: Option<ClusterSlotLayout>,
    primary_scale: &'a LinearScale,
    occluders: &'a [Aabb],
}

fn eval_probe_entry_fits(
    entry: InsideBarProbeEntry,
    env: ProbeBarEvalEnv<'_>,
) -> Result<bool, ChartError> {
    let Some(bar_aabb) = probe_bar_visible_aabb(
        entry,
        env.orientation,
        env.plot_aabb,
        env.band,
        env.cluster_layout,
        env.primary_scale,
    )?
    else {
        return Ok(false);
    };
    let inside_placement = match (env.mode, entry.side) {
        (ValueLabelMode::InsideCenter, _) => InsideBarLabelPlacement::Center,
        (ValueLabelMode::InsideEnd, InsideBarProbeSide::Vertical(v)) => {
            InsideBarLabelPlacement::VerticalEnd(v)
        }
        (ValueLabelMode::InsideEnd, InsideBarProbeSide::Horizontal(h)) => {
            InsideBarLabelPlacement::HorizontalEnd(h)
        }
        (ValueLabelMode::None | ValueLabelMode::Outside, _) => return Ok(false),
    };
    let Some((_, _, _, rect)) = compute_inside_bar_label(
        bar_aabb,
        entry.metrics,
        inside_placement,
        env.orientation,
        env.resolved_vp,
        None,
    )?
    else {
        return Ok(false);
    };
    let cand = Aabb::from_rect(rect);
    Ok(!env.occluders.iter().any(|&occ| cand.overlaps(occ)))
}

struct OutsideFallbackPushArgs {
    d_min: f64,
    d_max: f64,
    span: f64,
    label_gap: f64,
    bottom_tick_mark_len: f64,
    high_pad_full: f64,
    low_pad_full: f64,
}

fn push_inside_fallback_demand(
    entry: InsideBarProbeEntry,
    args: &OutsideFallbackPushArgs,
    high_demands: &mut Vec<AxisPadDemand>,
    low_demands: &mut Vec<AxisPadDemand>,
    vertical_demands: &mut Vec<VerticalLabelDemand>,
) {
    let clamped = normalize_f64_zero(entry.anchor_val).clamp(args.d_min, args.d_max);
    let block = entry.metrics;
    let total_h = block.total_height_f64();
    let above_h = block.above_baseline_height_pt();
    let below_h = block.hanging_below_height_pt();
    let block_w = f64::from(block.width.get());

    match entry.side {
        InsideBarProbeSide::Vertical(VerticalLabelPlacement::Above) => {
            let f = ((clamped - args.d_min) / args.span).clamp(0.0, 1.0);
            let extent = args.label_gap + above_h;
            let d = args.high_pad_full + extent;
            high_demands.push(AxisPadDemand {
                f,
                demand: d,
                cap: d,
            });
            vertical_demands.push(VerticalLabelDemand {
                anchor_val: entry.anchor_val,
                placement: VerticalLabelPlacement::Above,
                extent,
                below_tick_shifted_extent: 0.0,
            });
        }
        InsideBarProbeSide::Vertical(VerticalLabelPlacement::Below) => {
            let f = ((args.d_max - clamped) / args.span).clamp(0.0, 1.0);
            let extent = args.label_gap + below_h;
            let below_tick_shifted_extent = if args.bottom_tick_mark_len > 0.0 {
                args.bottom_tick_mark_len + args.label_gap + total_h
            } else {
                0.0
            };
            let d = args.low_pad_full + extent;
            let cap = args.low_pad_full + extent.max(below_tick_shifted_extent);
            low_demands.push(AxisPadDemand { f, demand: d, cap });
            vertical_demands.push(VerticalLabelDemand {
                anchor_val: entry.anchor_val,
                placement: VerticalLabelPlacement::Below,
                extent,
                below_tick_shifted_extent,
            });
        }
        InsideBarProbeSide::Horizontal(HorizontalLabelPlacement::Right) => {
            let f = ((clamped - args.d_min) / args.span).clamp(0.0, 1.0);
            let extent = args.label_gap + block_w;
            let d = args.high_pad_full + extent;
            high_demands.push(AxisPadDemand {
                f,
                demand: d,
                cap: d,
            });
        }
        InsideBarProbeSide::Horizontal(HorizontalLabelPlacement::Left) => {
            let f = ((args.d_max - clamped) / args.span).clamp(0.0, 1.0);
            let extent = args.label_gap + block_w;
            let d = args.low_pad_full + extent;
            low_demands.push(AxisPadDemand {
                f,
                demand: d,
                cap: d,
            });
        }
    }
}

fn solve_inside_bar_fallback_pads(mut ctx: InsideFallbackSolveCtx<'_>) -> Result<(), ChartError> {
    let orientation = ctx.frame_spec.orientation;
    let probe_plot = Aabb::from_rect(ctx.solved.plot_box);
    let plot_left_pt = ctx.solved.plot_box.x();
    let plot_top_pt = ctx.solved.plot_box.y();
    let plot_right_pt = ctx
        .solved
        .plot_box
        .right()
        .ok_or_else(|| ChartError::InvalidInput {
            field: "plot_box",
            message: "plot_box right edge overflowed f32".to_owned(),
        })?;
    let plot_bottom_pt = ctx
        .solved
        .plot_box
        .bottom()
        .ok_or_else(|| ChartError::InvalidInput {
            field: "plot_box",
            message: "plot_box bottom edge overflowed f32".to_owned(),
        })?;

    let band_range = match orientation {
        ChartOrientation::Vertical => (plot_left_pt, plot_right_pt),
        ChartOrientation::Horizontal => (plot_top_pt, plot_bottom_pt),
    };
    let probe_band = BandScale::new(
        &ctx.frame_spec.categories,
        band_range,
        ctx.frame_spec.band_padding,
    )?;
    let cluster_layout = match ctx.probe_spec.clustered_inner_fill_ratio {
        Some((series_count, fill_ratio)) => Some(compute_cluster_slot_layout(
            probe_band.band_width(),
            series_count,
            fill_ratio,
            "probe.bar_size",
        )?),
        None => None,
    };

    let build_scales_and_occluders = |plot_aabb: Aabb,
                                      legend_aabb: Option<Aabb>|
     -> Result<(LinearScale, Vec<Aabb>), ChartError> {
        let primary_range = match orientation {
            ChartOrientation::Vertical => (
                pt_from_f64("probe.plot_bottom", plot_aabb.bottom)?,
                pt_from_f64("probe.plot_top", plot_aabb.top)?,
            ),
            ChartOrientation::Horizontal => (
                pt_from_f64("probe.plot_left", plot_aabb.left)?,
                pt_from_f64("probe.plot_right", plot_aabb.right)?,
            ),
        };
        let primary_scale = LinearScale::new((ctx.d_min, ctx.d_max), primary_range)?;
        let secondary_scale = match (orientation, ctx.solved.secondary_domain.as_ref()) {
            (ChartOrientation::Vertical, Some(sec)) => {
                Some(LinearScale::new((sec.min, sec.max), primary_range)?)
            }
            (ChartOrientation::Vertical, None) | (ChartOrientation::Horizontal, _) => None,
        };
        let mut occluders = collect_fixed_mark_marker_obstacles_from_scales(
            FixedMarkObstacleScales {
                orientation,
                is_compact: ctx.resolved_vp.is_compact,
                theme: ctx.theme,
                plot_aabb,
                category_scale: &probe_band,
                primary_scale: &primary_scale,
                secondary_scale: secondary_scale.as_ref(),
            },
            ctx.marks,
        )?;
        if let Some(card) = legend_aabb {
            occluders.push(card);
        }
        Ok((primary_scale, occluders))
    };

    let (probe_primary_scale, probe_occluders) =
        build_scales_and_occluders(probe_plot, ctx.solved.legend_card_box.map(Aabb::from_rect))?;

    let push_args = OutsideFallbackPushArgs {
        d_min: ctx.d_min,
        d_max: ctx.d_max,
        span: ctx.span,
        label_gap: bar_label_gap_pt(ctx.resolved_vp),
        bottom_tick_mark_len: ctx.probe_spec.bottom_tick_mark_len,
        high_pad_full: ctx.high_pad_full,
        low_pad_full: ctx.low_pad_full,
    };

    // Pass A: test inside-bar fit on unpadded probe geometry and collect outside fallback demands.
    let mut pass_a_fitted = Vec::with_capacity(ctx.probe_spec.entries.len());
    let mut vertical_demands = Vec::new();
    let pass_a_env = ProbeBarEvalEnv {
        mode: ctx.probe_spec.mode,
        orientation,
        resolved_vp: ctx.resolved_vp,
        plot_aabb: probe_plot,
        band: &probe_band,
        cluster_layout,
        primary_scale: &probe_primary_scale,
        occluders: &probe_occluders,
    };
    for &entry in ctx.probe_spec.entries {
        let fits = eval_probe_entry_fits(entry, pass_a_env)?;
        pass_a_fitted.push(fits);
        if !fits {
            push_inside_fallback_demand(
                entry,
                &push_args,
                &mut ctx.high_demands,
                &mut ctx.low_demands,
                &mut vertical_demands,
            );
        }
    }

    if ctx.high_pad_full > 0.0 {
        ctx.high_demands.push(AxisPadDemand {
            f: ctx.f_hi,
            demand: ctx.high_pad_full,
            cap: ctx.high_pad_full,
        });
    }
    if ctx.low_pad_full > 0.0 {
        ctx.low_demands.push(AxisPadDemand {
            f: ctx.f_lo,
            demand: ctx.low_pad_full,
            cap: ctx.low_pad_full,
        });
    }

    let (raw_span, low_nonzero_jump) = match orientation {
        ChartOrientation::Vertical => (ctx.solved.raw_plot_height, ctx.max_cat_above_cap),
        ChartOrientation::Horizontal => (ctx.solved.raw_plot_width, 0.0),
    };

    let solve_with_below_tick_guard = |high_demands: &[AxisPadDemand],
                                       low_demands: &[AxisPadDemand],
                                       v_demands: &[VerticalLabelDemand]|
     -> (f64, f64) {
        let (mut high_pad, mut low_pad) = solve_coupled_axis_pads(CoupledAxisPadInput {
            raw_span,
            high_floor: ctx.high_floor,
            low_floor: ctx.low_floor,
            low_nonzero_jump,
            high_demands,
            low_demands,
        });
        if orientation == ChartOrientation::Vertical && !v_demands.is_empty() {
            let actual_jump = if low_pad > 0.0 { low_nonzero_jump } else { 0.0 };
            let h_est = (raw_span - high_pad - low_pad - actual_jump).max(0.0);
            let crossed =
                max_crossed_below_tick_extent(v_demands, ctx.d_min, ctx.d_max, ctx.span, h_est);
            if crossed > 0.0 {
                let raised_low_floor = ctx.low_floor.max(ctx.low_pad_full + crossed);
                if raised_low_floor > ctx.low_floor {
                    (high_pad, low_pad) = solve_coupled_axis_pads(CoupledAxisPadInput {
                        raw_span,
                        high_floor: ctx.high_floor,
                        low_floor: raised_low_floor,
                        low_nonzero_jump,
                        high_demands,
                        low_demands,
                    });
                }
            }
        }
        (high_pad, low_pad)
    };

    let (mut high_pad, mut low_pad) =
        solve_with_below_tick_guard(&ctx.high_demands, &ctx.low_demands, &vertical_demands);

    // Pass B (zero extra `solve_plot_box` probes): re-project bars at the shrunk post-pad value
    // axis span and add outside demands for any borderline bar pushed below inside-fit dimensions.
    if (high_pad > 0.0 || low_pad > 0.0) && pass_a_fitted.iter().any(|&fit| fit) {
        let actual_jump = if low_pad > 0.0 { low_nonzero_jump } else { 0.0 };
        let post_span = (raw_span - high_pad - low_pad - actual_jump).max(0.0);
        let mut pass_b_added = false;
        if post_span <= 0.0 {
            for (&entry, &was_fit) in ctx.probe_spec.entries.iter().zip(&pass_a_fitted) {
                if was_fit {
                    push_inside_fallback_demand(
                        entry,
                        &push_args,
                        &mut ctx.high_demands,
                        &mut ctx.low_demands,
                        &mut vertical_demands,
                    );
                    pass_b_added = true;
                }
            }
        } else {
            let post_plot = match orientation {
                ChartOrientation::Vertical => {
                    let post_top = probe_plot.top + high_pad;
                    Aabb::from_ltrb(
                        probe_plot.left,
                        post_top,
                        probe_plot.right,
                        post_top + post_span,
                    )
                }
                ChartOrientation::Horizontal => {
                    let post_left = probe_plot.left + low_pad;
                    Aabb::from_ltrb(
                        post_left,
                        probe_plot.top,
                        post_left + post_span,
                        probe_plot.bottom,
                    )
                }
            };
            let shifted_legend = shift_corner_legend_aabb(
                ctx.solved.legend_card_box,
                ctx.solved.legend_loc,
                probe_plot,
                post_plot,
            );
            let (post_primary_scale, post_occluders) =
                build_scales_and_occluders(post_plot, shifted_legend)?;
            let pass_b_env = ProbeBarEvalEnv {
                mode: ctx.probe_spec.mode,
                orientation,
                resolved_vp: ctx.resolved_vp,
                plot_aabb: post_plot,
                band: &probe_band,
                cluster_layout,
                primary_scale: &post_primary_scale,
                occluders: &post_occluders,
            };
            for (&entry, &was_fit) in ctx.probe_spec.entries.iter().zip(&pass_a_fitted) {
                if !was_fit {
                    continue;
                }
                let still_fits = eval_probe_entry_fits(entry, pass_b_env)?;
                if !still_fits {
                    push_inside_fallback_demand(
                        entry,
                        &push_args,
                        &mut ctx.high_demands,
                        &mut ctx.low_demands,
                        &mut vertical_demands,
                    );
                    pass_b_added = true;
                }
            }
        }
        if pass_b_added {
            (high_pad, low_pad) =
                solve_with_below_tick_guard(&ctx.high_demands, &ctx.low_demands, &vertical_demands);
        }
    }

    match orientation {
        ChartOrientation::Vertical => {
            ctx.frame_spec.top_pad = pt_non_neg_from_f64("top_pad", high_pad)?;
            ctx.frame_spec.bottom_pad = pt_non_neg_from_f64("bottom_pad", low_pad)?;
        }
        ChartOrientation::Horizontal => {
            ctx.frame_spec.right_pad = pt_non_neg_from_f64("right_pad", high_pad)?;
            ctx.frame_spec.left_pad = pt_non_neg_from_f64("left_pad", low_pad)?;
        }
    }
    Ok(())
}

#[derive(Debug, Clone, Copy)]
enum BracketSegments {
    Continuous([Segment2D; 3]),
    Straddle([Segment2D; 4]),
}

impl BracketSegments {
    fn from_three(a: Segment2D, b: Segment2D, c: Segment2D) -> Self {
        Self::Continuous([a, b, c])
    }

    fn from_four(a: Segment2D, b: Segment2D, c: Segment2D, d: Segment2D) -> Self {
        Self::Straddle([a, b, c, d])
    }

    fn as_slice(&self) -> &[Segment2D] {
        match self {
            Self::Continuous(segs) => segs.as_slice(),
            Self::Straddle(segs) => segs.as_slice(),
        }
    }

    fn stems(&self) -> [Segment2D; 2] {
        match *self {
            Self::Continuous([start, _, end]) => [start, end],
            Self::Straddle([start, _, _, end]) => [start, end],
        }
    }

    fn bridges(&self) -> &[Segment2D] {
        match self {
            Self::Continuous([_, mid, _]) => std::slice::from_ref(mid),
            Self::Straddle([_, mid @ .., _]) => mid,
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct GrowthArrowScore {
    viewport_overflow_area: f64,
    pill_hard_overlap_area: f64,
    pill_series_overlap_score: f64,
    bridge_hard_crossings: usize,
    bridge_series_rect_crossings: usize,
    side_rank: usize,
    stem_hard_crossings: usize,
    other_series_crossings: usize,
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
                normalize_f64_zero(self.pill_series_overlap_score)
                    .total_cmp(&normalize_f64_zero(other.pill_series_overlap_score))
            })
            .then_with(|| self.bridge_hard_crossings.cmp(&other.bridge_hard_crossings))
            .then_with(|| {
                self.bridge_series_rect_crossings
                    .cmp(&other.bridge_series_rect_crossings)
            })
            .then_with(|| self.side_rank.cmp(&other.side_rank))
            .then_with(|| self.stem_hard_crossings.cmp(&other.stem_hard_crossings))
            .then_with(|| {
                self.other_series_crossings
                    .cmp(&other.other_series_crossings)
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
    layout: BridgeLayout,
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
    mark_index: usize,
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
    primary_labels: &[PrimaryLabelEntry],
    resolved_vp: ResolvedChartViewport,
    metrics: GrowthArrowMetrics,
) -> f64 {
    let dir = side.outward_sign(orientation);
    let mut tip = val_pos + dir * metrics.tip_gap;
    let max_near_dist = bar_label_gap_pt(resolved_vp) + PRIMARY_LABEL_NEAR_EXTRA_PT;

    for entry in primary_labels {
        let aabb = Aabb::from_rect(entry.rect);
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
            for entry in ctx.external_legend_boxes {
                let b = Aabb::from_rect(entry.rect);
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
            for entry in ctx.external_legend_boxes {
                let b = Aabb::from_rect(entry.rect);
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
            cand_ctx.metrics.pill_gap + arrow.pill.outside_w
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
                    let pill_w = arrow.pill.width_for(query.layout);
                    let pill_aabb = Aabb::from_ltrb(
                        cross_center - 0.5 * pill_w,
                        bridge - 0.5 * arrow.pill.pill_h,
                        cross_center + 0.5 * pill_w,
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
                    let pill_w = arrow.pill.width_for(query.layout);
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
                        cross_center - 0.5 * pill_w,
                        pill_top,
                        cross_center + 0.5 * pill_w,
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
                    (left, left + arrow.pill.outside_w)
                }
                BracketSide::Low => {
                    let right = bridge - m.pill_gap;
                    (right - arrow.pill.outside_w, right)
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

    let stems = segments.stems();
    let bridges = segments.bridges();
    let bridge_hard_crossings = cand_ctx
        .hard_obstacles
        .iter()
        .filter(|&&obs| bridges.iter().any(|&seg| segment_intersects_aabb(seg, obs)))
        .count();
    let stem_hard_crossings = cand_ctx
        .hard_obstacles
        .iter()
        .filter(|&&obs| stems.iter().any(|&seg| segment_intersects_aabb(seg, obs)))
        .count();

    let bridge_series_rect_crossings = cand_ctx
        .series_obstacles
        .rects
        .iter()
        .filter(|&&rect| {
            bridges
                .iter()
                .any(|&seg| segment_interior_overlap_length(seg, rect) > 0.0)
        })
        .count();
    let stem_series_rect_crossings = cand_ctx
        .series_obstacles
        .rects
        .iter()
        .filter(|&&rect| {
            stems
                .iter()
                .any(|&seg| segment_interior_overlap_length(seg, rect) > 0.0)
        })
        .count();
    let total_series_segment_crossings = cand_ctx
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
        pill_series_overlap_score: compute_series_overlap_score(
            pill_aabb,
            cand_ctx.series_obstacles,
        ),
        bridge_hard_crossings,
        bridge_series_rect_crossings,
        side_rank: query.side_rank,
        stem_hard_crossings,
        other_series_crossings: stem_series_rect_crossings + total_series_segment_crossings,
        outside_plot_area: pill_aabb.outside_area(cand_ctx.env.plot_aabb),
        bridge_distance: (bridge - side_geom.base_bridge).abs(),
        cand_idx: query.cand_idx,
    };

    EvaluatedCandidate {
        layout: query.layout,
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

#[derive(Debug, Clone, Copy)]
struct AxisAlignedSpan {
    orientation: AxisSpanOrientation,
    fixed: f64,
    start: f64,
    end: f64,
}

fn make_axis_point(orientation: AxisSpanOrientation, fixed_pt: Pt, along_pt: Pt) -> Point {
    match orientation {
        AxisSpanOrientation::Horizontal => Point {
            x: along_pt,
            y: fixed_pt,
        },
        AxisSpanOrientation::Vertical => Point {
            x: fixed_pt,
            y: along_pt,
        },
    }
}

fn push_axis_piece(
    commands: &mut Vec<PathCommand>,
    cur_end: &mut Option<Point>,
    orientation: AxisSpanOrientation,
    fixed_pt: Pt,
    p0: Pt,
    p1: Pt,
) {
    let piece_start = make_axis_point(orientation, fixed_pt, p0);
    let piece_end = make_axis_point(orientation, fixed_pt, p1);
    if *cur_end == Some(piece_start) {
        commands.push(PathCommand::LineTo(piece_end));
    } else {
        commands.push(PathCommand::MoveTo(piece_start));
        commands.push(PathCommand::LineTo(piece_end));
    }
    *cur_end = Some(piece_end);
}

fn emit_broken_bracket_arm(
    primitives: &mut Vec<ChartPrimitive>,
    mark_index: usize,
    spans: &[AxisAlignedSpan],
    stroke: ChartStroke,
    hard_obstacles: &[Aabb],
    marker_obstacles: &[Aabb],
    own_hard_obs_idx: usize,
) -> Result<(), ChartError> {
    let stroke_w = f64::from(stroke.width.get());
    let mut commands = Vec::with_capacity(spans.len() + 1);
    let mut cur_end: Option<Point> = None;

    for &span in spans {
        let fixed_pt = pt_from_f64("growth_arrow.coord", span.fixed)?;
        let obstacles = hard_obstacles
            .iter()
            .enumerate()
            .filter_map(|(idx, &aabb)| (idx != own_hard_obs_idx).then_some(aabb))
            .chain(marker_obstacles.iter().copied());
        let intervals = break_axis_aligned_intervals(
            span.orientation,
            span.start,
            span.end,
            f64::from(fixed_pt.get()),
            stroke_w,
            obstacles,
        )?;
        if span.start <= span.end {
            for (a, b) in intervals {
                push_axis_piece(
                    &mut commands,
                    &mut cur_end,
                    span.orientation,
                    fixed_pt,
                    a,
                    b,
                );
            }
        } else {
            for (a, b) in intervals.into_iter().rev() {
                push_axis_piece(
                    &mut commands,
                    &mut cur_end,
                    span.orientation,
                    fixed_pt,
                    b,
                    a,
                );
            }
        }
    }

    if !commands.is_empty() {
        primitives.push(ChartPrimitive::tagged_one(
            ChartTag::target(ChartTarget::Mark { mark_index }, ChartPart::Stroke, None),
            ChartPrimitive::Path {
                commands,
                fill: None,
                stroke: Some(stroke),
            },
        ));
    }
    Ok(())
}

struct PlacedGrowthArrow<'a> {
    arrow: ResolvedArrow<'a>,
    chosen: EvaluatedCandidate,
    pill_rect: Rect,
    own_hard_obs_idx: usize,
}

/// Deferred `growthArrow` placement output spliced into `ctx.unclipped_primitives` after
/// `render_callouts` so bracket gap breaking sees final relocated primary bar labels.
pub(super) struct PendingGrowthArrows<'a> {
    insert_idx: usize,
    placed_arrows: Vec<PlacedGrowthArrow<'a>>,
    metrics: GrowthArrowMetrics,
    pub(super) arrowhead_aabbs: Vec<Aabb>,
}

#[derive(Clone, Copy)]
struct GrowthArrowEmitStyle<'a> {
    orientation: ChartOrientation,
    theme: &'a ChartTheme,
    value_size: Pt,
    metrics: GrowthArrowMetrics,
}

fn emit_growth_arrow(
    out: &mut Vec<ChartPrimitive>,
    style: GrowthArrowEmitStyle<'_>,
    placed: &PlacedGrowthArrow<'_>,
    hard_obstacles: &[Aabb],
    marker_obstacles: &[Aabb],
) -> Result<(), ChartError> {
    let arrow = &placed.arrow;
    let chosen = &placed.chosen;
    let metrics = style.metrics;
    let accent = resolve_growth_arrow_color(
        arrow.mark.color,
        arrow.mark.start_value,
        arrow.mark.end_value,
        style.theme,
    );
    let bracket_stroke = ChartStroke {
        color: accent,
        width: pt_non_neg_from_f64("growth_arrow.stroke_width", metrics.bracket_stroke)?,
        style: StrokeStyle::Solid,
    };
    let sc = arrow.start_cat;
    let ec = arrow.end_cat;

    let mark_index = arrow.mark_index;
    let target = ChartTarget::Mark { mark_index };

    // 1. Mitered stepped bracket `Path`(s), gap-broken against finalized hard obstacles (minus
    //    self) and point-like marker AABBs (never bar rects).
    match (style.orientation, chosen.kind) {
        (
            ChartOrientation::Vertical,
            CandidateKind::VerticalStraddle {
                start_pill_x,
                end_pill_x,
            },
        ) => {
            emit_broken_bracket_arm(
                out,
                mark_index,
                &[
                    AxisAlignedSpan {
                        orientation: AxisSpanOrientation::Vertical,
                        fixed: sc,
                        start: chosen.start_tip,
                        end: chosen.bridge,
                    },
                    AxisAlignedSpan {
                        orientation: AxisSpanOrientation::Horizontal,
                        fixed: chosen.bridge,
                        start: sc,
                        end: start_pill_x,
                    },
                ],
                bracket_stroke,
                hard_obstacles,
                marker_obstacles,
                placed.own_hard_obs_idx,
            )?;
            emit_broken_bracket_arm(
                out,
                mark_index,
                &[
                    AxisAlignedSpan {
                        orientation: AxisSpanOrientation::Horizontal,
                        fixed: chosen.bridge,
                        start: end_pill_x,
                        end: ec,
                    },
                    AxisAlignedSpan {
                        orientation: AxisSpanOrientation::Vertical,
                        fixed: ec,
                        start: chosen.bridge,
                        end: chosen.arrow_base,
                    },
                ],
                bracket_stroke,
                hard_obstacles,
                marker_obstacles,
                placed.own_hard_obs_idx,
            )?;
        }
        (ChartOrientation::Vertical, CandidateKind::Continuous) => {
            emit_broken_bracket_arm(
                out,
                mark_index,
                &[
                    AxisAlignedSpan {
                        orientation: AxisSpanOrientation::Vertical,
                        fixed: sc,
                        start: chosen.start_tip,
                        end: chosen.bridge,
                    },
                    AxisAlignedSpan {
                        orientation: AxisSpanOrientation::Horizontal,
                        fixed: chosen.bridge,
                        start: sc,
                        end: ec,
                    },
                    AxisAlignedSpan {
                        orientation: AxisSpanOrientation::Vertical,
                        fixed: ec,
                        start: chosen.bridge,
                        end: chosen.arrow_base,
                    },
                ],
                bracket_stroke,
                hard_obstacles,
                marker_obstacles,
                placed.own_hard_obs_idx,
            )?;
        }
        (
            ChartOrientation::Horizontal,
            CandidateKind::Continuous | CandidateKind::VerticalStraddle { .. },
        ) => {
            emit_broken_bracket_arm(
                out,
                mark_index,
                &[
                    AxisAlignedSpan {
                        orientation: AxisSpanOrientation::Horizontal,
                        fixed: sc,
                        start: chosen.start_tip,
                        end: chosen.bridge,
                    },
                    AxisAlignedSpan {
                        orientation: AxisSpanOrientation::Vertical,
                        fixed: chosen.bridge,
                        start: sc,
                        end: ec,
                    },
                    AxisAlignedSpan {
                        orientation: AxisSpanOrientation::Horizontal,
                        fixed: ec,
                        start: chosen.bridge,
                        end: chosen.arrow_base,
                    },
                ],
                bracket_stroke,
                hard_obstacles,
                marker_obstacles,
                placed.own_hard_obs_idx,
            )?;
        }
    }

    // 2. Filled unstroked triangular arrowhead `Polygon`.
    let [v0, v1, v2] = chosen.arrow_vertices;
    out.push(ChartPrimitive::tagged_one(
        ChartTag::target(target.clone(), ChartPart::Arrowhead, None),
        ChartPrimitive::Polygon {
            points: vec![
                point_from_f64("growth_arrow.arrow_tip", v0.0, v0.1)?,
                point_from_f64("growth_arrow.arrow_base_a", v1.0, v1.1)?,
                point_from_f64("growth_arrow.arrow_base_b", v2.0, v2.1)?,
            ],
            fill: Some(accent),
            stroke: None,
        },
    ));

    // 3. Optional opaque bordered pill `Rect` (omitted for `GrowthArrowStyle::Plain`).
    match arrow.mark.style {
        GrowthArrowStyle::Pill => {
            out.push(ChartPrimitive::tagged_one(
                ChartTag::target(target.clone(), ChartPart::Backdrop, None),
                ChartPrimitive::Rect {
                    rect: placed.pill_rect,
                    radius: pt_non_neg_from_f64("growth_arrow.pill_radius", PILL_RADIUS_PT)?,
                    fill: Some(style.theme.callout_fill),
                    stroke: Some(ChartStroke {
                        color: accent,
                        width: pt_non_neg_from_f64("growth_arrow.pill_stroke", PILL_STROKE_PT)?,
                        style: StrokeStyle::Solid,
                    }),
                },
            ));
        }
        GrowthArrowStyle::Plain => {}
    }

    // 4. Contrast-gated tabular pill/plain `Text`.
    let text_bg = match arrow.mark.style {
        GrowthArrowStyle::Pill => style.theme.callout_fill,
        GrowthArrowStyle::Plain => style.theme.marker_halo_color,
    };
    let text_color = resolve_legible_label_color(accent, text_bg, style.theme.label_color);
    let text_x = chosen.pill_aabb.left + 0.5 * arrow.pill.width_for(chosen.layout);
    let text_y = chosen.pill_aabb.top + arrow.pill.pad_y + arrow.pill.asc - 0.5 * arrow.pill.cap_h;
    out.push(ChartPrimitive::tagged_one(
        ChartTag::target(target, ChartPart::Label, None),
        ChartPrimitive::Text(ChartText {
            content: arrow.mark.label.clone(),
            position: point_from_f64("growth_arrow.text", text_x, text_y)?,
            anchor: ChartTextAnchor::Middle,
            baseline: ChartTextBaseline::CapCenter,
            size: style.value_size,
            weight: PILL_TEXT_WEIGHT,
            italic: false,
            tnum: true,
            color: text_color,
            #[cfg(any(feature = "raster", test))]
            numeric: None,
        }),
    ));

    Ok(())
}

/// Splices deferred gap-broken `growthArrow` brackets, arrowheads, pills, and text into
/// `ctx.unclipped_primitives` at `pending.insert_idx` once all primary-label relocations
/// (`lineOverlay` and `callout`) are finalized, preserving exact `growthArrow -> callout` z-order.
pub(super) fn splice_growth_arrows(
    ctx: &mut CartesianPlotContext<'_>,
    pending: PendingGrowthArrows<'_>,
    hard_obstacles: &[Aabb],
    marker_obstacles: &[Aabb],
) -> Result<(), ChartError> {
    if pending.placed_arrows.is_empty() {
        return Ok(());
    }
    let style = GrowthArrowEmitStyle {
        orientation: ctx.orientation,
        theme: ctx.theme,
        value_size: ctx.resolved_viewport.typography.value_size,
        metrics: pending.metrics,
    };
    let mut arrow_prims = Vec::with_capacity(pending.placed_arrows.len() * 5);
    for placed in &pending.placed_arrows {
        emit_growth_arrow(
            &mut arrow_prims,
            style,
            placed,
            hard_obstacles,
            marker_obstacles,
        )?;
    }
    ctx.unclipped_primitives
        .splice(pending.insert_idx..pending.insert_idx, arrow_prims);
    Ok(())
}

fn resolve_growth_arrow_anchor(
    ctx: &CartesianPlotContext<'_>,
    cluster_layout: Option<ClusterSlotLayout>,
    category_index: usize,
    series_index: Option<usize>,
    raw_value: f64,
    outcome: &mut OverlayMarksOutcome,
) -> Result<Option<(Pt, Pt)>, ChartError> {
    let Some(s_idx) = series_index else {
        return resolve_mark_anchor(ctx, "growthArrow", category_index, raw_value, outcome);
    };
    let (d_min, d_max) = ctx.value_scale.domain();
    let val = normalize_f64_zero(raw_value);
    if val < d_min || val > d_max {
        outcome.clip_state = ChartClipState::Clipped;
        return Ok(None);
    }
    let layout = cluster_layout.ok_or_else(|| ChartError::InvalidInput {
        field: "marks",
        message:
            "growthArrow series_index is only supported on groupedBars and groupedHorizontalBars"
                .to_owned(),
    })?;
    let band_start =
        ctx.category_scale
            .start(category_index)
            .ok_or_else(|| ChartError::InvalidInput {
                field: "marks",
                message: format!(
                    "growthArrow category_index {category_index} out of band scale bounds"
                ),
            })?;
    let cat_pos_pt = layout.bar_center(
        f64::from(band_start.get()),
        s_idx,
        "growth_arrow.series_center",
    )?;
    let val_pos_pt = ctx.value_scale.map(val)?;
    let anchor = match ctx.orientation {
        ChartOrientation::Vertical => (cat_pos_pt, val_pos_pt),
        ChartOrientation::Horizontal => (val_pos_pt, cat_pos_pt),
    };
    Ok(Some(anchor))
}

/// Step 7: places `growthArrow` stepped brackets, arrowheads, and opaque bordered pill labels
/// (registering pills into `outcome.mark_label_boxes`/`hard_obstacles` and bracket/arrowhead
/// geometry into `active_obstacles`), returning `PendingGrowthArrows` for deferred gap-broken
/// emission in Step 9 after `render_callouts` finalizes primary-label relocations.
pub(super) fn render_growth_arrows<'a>(
    ctx: &mut CartesianPlotContext<'_>,
    growth_arrows: &[(usize, &'a GrowthArrowMark)],
    env: &MarkRenderEnv<'_>,
    primary_labels: &[PrimaryLabelEntry],
    active_obstacles: &mut Option<SeriesObstacles>,
    hard_obstacles: &mut Vec<Aabb>,
    outcome: &mut OverlayMarksOutcome,
) -> Result<PendingGrowthArrows<'a>, ChartError> {
    let metrics = GrowthArrowMetrics::for_viewport(ctx.resolved_viewport);
    let insert_idx = ctx.unclipped_primitives.len();
    if growth_arrows.is_empty() {
        return Ok(PendingGrowthArrows {
            insert_idx,
            placed_arrows: Vec::new(),
            metrics,
            arrowhead_aabbs: Vec::new(),
        });
    }

    let mut resolved = Vec::with_capacity(growth_arrows.len());
    let mut high_intervals = Vec::new();
    let mut low_intervals = Vec::new();

    for &(mark_index, ga) in growth_arrows {
        let Some((sx, sy)) = resolve_growth_arrow_anchor(
            ctx,
            env.overlay_ctx.cluster_layout,
            ga.start_index,
            ga.start_series_index,
            ga.start_value,
            outcome,
        )?
        else {
            continue;
        };
        let Some((ex, ey)) = resolve_growth_arrow_anchor(
            ctx,
            env.overlay_ctx.cluster_layout,
            ga.end_index,
            ga.end_series_index,
            ga.end_value,
            outcome,
        )?
        else {
            continue;
        };
        let pill = measure_pill_label(
            &ga.label,
            ga.style,
            env.family_refs,
            ctx.resolved_viewport,
            metrics,
            ctx.fonts,
            &mut ctx.missing_glyphs,
        );
        let (start_cat, start_val, end_cat, end_val) = match ctx.orientation {
            ChartOrientation::Vertical => (
                f64::from(sx.get()),
                f64::from(sy.get()),
                f64::from(ex.get()),
                f64::from(ey.get()),
            ),
            ChartOrientation::Horizontal => (
                f64::from(sy.get()),
                f64::from(sx.get()),
                f64::from(ey.get()),
                f64::from(ex.get()),
            ),
        };
        let layout = classify_bridge_layout(
            ctx.orientation,
            start_cat,
            end_cat,
            pill.straddle_w,
            metrics,
        );
        let lane = packed_lane_for_layout(ctx.orientation, layout, pill, metrics);
        let preferred_side = BracketSide::preferred(ga.start_value, ga.end_value);
        let orig_idx = resolved.len();
        let interval = LaneInterval {
            orig_idx,
            lo: ga.start_index.min(ga.end_index),
            hi: ga.start_index.max(ga.end_index),
            lane,
        };
        match preferred_side {
            BracketSide::High => high_intervals.push(interval),
            BracketSide::Low => low_intervals.push(interval),
        }
        resolved.push(ResolvedArrow {
            mark_index,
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

    let (high_lanes, high_assign) = pack_lanes(&mut high_intervals);
    for (orig_idx, lane_idx) in high_assign {
        if let Some(entry) = resolved.get_mut(orig_idx) {
            entry.reserved_lane_offset = lane_bridge_offset(&high_lanes, lane_idx, metrics);
        }
    }
    let (low_lanes, low_assign) = pack_lanes(&mut low_intervals);
    for (orig_idx, lane_idx) in low_assign {
        if let Some(entry) = resolved.get_mut(orig_idx) {
            entry.reserved_lane_offset = lane_bridge_offset(&low_lanes, lane_idx, metrics);
        }
    }

    let mut placed_arrows = Vec::with_capacity(resolved.len());
    let mut arrowhead_aabbs = Vec::with_capacity(resolved.len());
    for arrow in resolved {
        let layout = classify_bridge_layout(
            ctx.orientation,
            arrow.start_cat,
            arrow.end_cat,
            arrow.pill.straddle_w,
            metrics,
        );
        let shift = match layout {
            BridgeLayout::Straddle => CrossAxisShift::Locked,
            BridgeLayout::Outside => CrossAxisShift::ClampToViewport,
        };
        let mid_cross = 0.5 * (arrow.start_cat + arrow.end_cat);
        let (pill_cross, vp_cross_min, vp_cross_max) = match ctx.orientation {
            ChartOrientation::Vertical => (
                arrow.pill.width_for(layout),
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
                primary_labels,
                ctx.resolved_viewport,
                metrics,
            );
            let end_tip = advance_endpoint_tip(
                ctx.orientation,
                side,
                arrow.end_cat,
                arrow.end_val,
                primary_labels,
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
                build_bridge_candidates(&cand_ctx, &arrow, &side_geom, layout, (env_min, env_max));
            for bridge in bridges {
                for cross_center in cross_centers.into_iter().flatten() {
                    let cand = evaluate_candidate(
                        &cand_ctx,
                        &arrow,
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
            let pill_rect = chosen.pill_aabb.to_rect("growth_arrow.pill")?;
            let own_hard_obs_idx = hard_obstacles.len();
            outcome.mark_label_boxes.push(LabeledRect {
                rect: pill_rect,
                text: arrow.mark.label.to_owned(),
            });
            hard_obstacles.push(Aabb::from_rect(pill_rect));
            let obs = active_obstacles.get_or_insert_with(|| env.series_obstacles.clone());
            obs.segments.extend_from_slice(chosen.segments.as_slice());
            obs.rects.push(chosen.arrowhead_aabb);
            arrowhead_aabbs.push(chosen.arrowhead_aabb);
            placed_arrows.push(PlacedGrowthArrow {
                arrow,
                chosen,
                pill_rect,
                own_hard_obs_idx,
            });
        }
    }

    Ok(PendingGrowthArrows {
        insert_idx,
        placed_arrows,
        metrics,
        arrowhead_aabbs,
    })
}
