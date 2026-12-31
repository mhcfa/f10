//! Pure-Rust `footballField` horizontal valuation range-bar chart preset.

use std::cmp::Ordering;
use std::num::NonZeroUsize;

use crate::charts::bars::{
    DOT_MAX_BAND_RATIO, DOT_STROKE_WIDTH_PT, HorizontalBarAnchor, HorizontalBarRect,
    HorizontalLabelPads, HorizontalLabelPlacement, HorizontalPlotBounds,
    PremeasureHorizontalLabelEntry, PremeasuredLabel, STEM_WIDTH_REGULAR, VALUE_LABEL_WEIGHT,
    bar_label_gap_pt, format_bare_numeric_label, premeasure_horizontal_bar_labels,
    resolve_bar_label, resolve_stem_dot_radius, stem_width_pt,
};
use crate::charts::cartesian::{
    CartesianChrome, CartesianFrameSpec, CartesianPlotContext, ChartLegendLoc, ChartOrientation,
    LegendEntry, LegendLineStroke, LegendSwatch, ValueDomainMode, ZeroBaselinePolicy,
    render_cartesian_frame_with_premeasured,
};
use crate::charts::marks::{
    Aabb, AxisLimitKind, BarHostRect, BarLabelHost, BarLabelPlacement, BarObstacleSpan, ChartMark,
    GrowthArrowPadOptions, GrowthArrowPrimaryLabels, PresetLegendDefault, PrimaryBarLabelHost,
    PrimaryLabelEntry, PrimaryOverlayContext, REF_LINE_AVOID_PAD_PT, Segment2D, SeriesObstacles,
    apply_growth_arrow_frame_pads, collect_hard_obstacles, collect_mark_domain_values,
    compute_hard_overlap_area, count_vertical_ref_line_crossings,
    finalize_overlay_marks_and_collisions, ref_line_stroke_width_pt, resolve_chart_legend,
    validate_marks,
};
use crate::charts::scales::{
    normalize_f64_zero, validate_multiline_chart_text, validate_optional_chart_text,
};
use crate::charts::scene::{
    ChartClipState, ChartError, ChartMarkerShape, ChartOutput, ChartPrimitive, ChartStroke,
    ChartText, ChartTextAnchor, ChartTextBaseline, ChartViewport, MeasuredMultilineText,
    TextBoxMetrics, chart_text_aabb, marker_optical_half_extent, marker_primitive, pt_from_f64,
    pt_non_neg_from_f64,
};
use crate::charts::tag::{ChartGeometryAnchor, ChartPart, ChartTag, ChartTarget};
use crate::charts::theme::{ChartTheme, ResolvedChartViewport, choose_contrasting_color};
use crate::format::{NumericSignMode, ValueFormatSpec};
use crate::geometry::{Point, Pt, Rect};
use crate::spec::{FootballFieldStyle, Rgba, StrokeStyle};
use crate::text::{FontMeasurer, TextMeasureStyle};

/// Categorical band padding fraction (`bar_height = step * (1 - 0.34)`).
pub const FOOTBALL_FIELD_BAND_PADDING: f64 = 0.34;

const MIDPOINT_RADIUS_REGULAR_PT: f64 = 3.25;
const MIDPOINT_RADIUS_COMPACT_PT: f64 = 2.5;
const MIDPOINT_STROKE_WIDTH_PT: f64 = 0.75;

const POINT_TICK_WIDTH_REGULAR_PT: f64 = 1.5;
const POINT_TICK_WIDTH_COMPACT_PT: f64 = 1.25;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PointTickPolicy {
    WithoutMidpointOnly,
    IncludeOmittedMidpoints,
}

/// Single labeled valuation/sensitivity interval inside `FootballFieldMode::Uniform`.
#[derive(Debug, Clone, PartialEq)]
pub struct FootballFieldRangeInput {
    pub label: String,
    pub low: f64,
    pub high: f64,
    pub midpoint: Option<f64>,
    pub color: Option<Rgba>,
}

/// Single labeled sensitivity interval inside `FootballFieldMode::Diverging`.
#[derive(Debug, Clone, PartialEq)]
pub struct DivergingFootballFieldRangeInput {
    pub label: String,
    pub low: f64,
    pub high: f64,
    pub midpoint: f64,
    pub low_color: Option<Rgba>,
    pub high_color: Option<Rgba>,
}

/// Typed color-mode payload for `FootballFieldInput`.
#[derive(Debug, Clone, PartialEq)]
pub enum FootballFieldMode {
    Uniform {
        ranges: Vec<FootballFieldRangeInput>,
        bar_color: Option<Rgba>,
        range_label: Option<String>,
    },
    Diverging {
        ranges: Vec<DivergingFootballFieldRangeInput>,
        low_color: Option<Rgba>,
        high_color: Option<Rgba>,
        low_label: Option<String>,
        high_label: Option<String>,
    },
}

/// Bound, theme-token-free input for the `footballField` chart preset.
#[derive(Debug, Clone, PartialEq)]
pub struct FootballFieldInput {
    pub style: FootballFieldStyle,
    pub mode: FootballFieldMode,
    pub midpoint_color: Option<Rgba>,
    pub midpoint_label: Option<String>,
    pub axis_label: Option<String>,
    pub value_fmt: Option<ValueFormatSpec>,
    pub x_lim: Option<(f64, f64)>,
    pub domain_mode: Option<ValueDomainMode>,
    pub show_values: bool,
    pub legend_loc: Option<ChartLegendLoc>,
    pub legend_ncol: Option<NonZeroUsize>,
    pub chrome: CartesianChrome,
    pub marks: Vec<ChartMark>,
}

impl FootballFieldInput {
    /// Returns the number of authored valuation/sensitivity ranges.
    #[cfg(any(feature = "raster", test))]
    pub(crate) fn range_count(&self) -> usize {
        match &self.mode {
            FootballFieldMode::Uniform { ranges, .. } => ranges.len(),
            FootballFieldMode::Diverging { ranges, .. } => ranges.len(),
        }
    }

    /// Collects authored range labels in declaration order.
    pub(crate) fn range_labels(&self) -> Vec<String> {
        match &self.mode {
            FootballFieldMode::Uniform { ranges, .. } => {
                ranges.iter().map(|r| r.label.clone()).collect()
            }
            FootballFieldMode::Diverging { ranges, .. } => {
                ranges.iter().map(|r| r.label.clone()).collect()
            }
        }
    }
}

#[derive(Debug, Clone, Copy)]
enum PreparedRangeStyle {
    Uniform {
        midpoint: Option<f64>,
        color: Rgba,
    },
    Diverging {
        midpoint: f64,
        low_color: Rgba,
        high_color: Rgba,
    },
}

struct PreparedRange {
    low: f64,
    high: f64,
    style: PreparedRangeStyle,
}

impl PreparedRange {
    const fn midpoint(&self) -> Option<f64> {
        match self.style {
            PreparedRangeStyle::Uniform { midpoint, .. } => midpoint,
            PreparedRangeStyle::Diverging { midpoint, .. } => Some(midpoint),
        }
    }

    const fn low_color(&self) -> Rgba {
        match self.style {
            PreparedRangeStyle::Uniform { color, .. } => color,
            PreparedRangeStyle::Diverging { low_color, .. } => low_color,
        }
    }

    const fn high_color(&self) -> Rgba {
        match self.style {
            PreparedRangeStyle::Uniform { color, .. } => color,
            PreparedRangeStyle::Diverging { high_color, .. } => high_color,
        }
    }

    fn point_tick_color(&self, explicit_midpoint_color: Option<Rgba>, theme: &ChartTheme) -> Rgba {
        match self.style {
            PreparedRangeStyle::Uniform { color, .. } => color,
            PreparedRangeStyle::Diverging { .. } => {
                explicit_midpoint_color.unwrap_or(theme.label_color)
            }
        }
    }
}

#[derive(Debug, Clone, Copy)]
enum RowLabelSlot {
    Point { low_idx: usize },
    Range { low_idx: usize, high_idx: usize },
}

#[derive(Debug, Clone, Copy)]
struct RowGeometry {
    bar_y: Pt,
    bar_cy: Pt,
    low_vis_bar: Option<Aabb>,
    low_obs: BarObstacleSpan,
    high_vis_bar: Option<Aabb>,
    high_obs: BarObstacleSpan,
    tick_vis_x: Option<(f64, f64)>,
    diamond_vis_x: Option<(f64, f64)>,
    low_dot_vis_x: Option<(f64, f64)>,
    high_dot_vis_x: Option<(f64, f64)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum EndpointSide {
    Low,
    High,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum EndpointPlacement {
    Out,
    In,
}

#[derive(Debug, Clone, Copy)]
struct LabelCandidate {
    position: Point,
    anchor: ChartTextAnchor,
    color: Rgba,
    rect: Rect,
    aabb: Aabb,
}

#[derive(Debug, Clone, Copy)]
struct RangeLabelComboScore {
    viewport_overflow_area: f64,
    hard_obstacle_overlap_area: f64,
    ref_line_crossings: usize,
    inside_count: usize,
    combo_idx: usize,
}

impl RangeLabelComboScore {
    fn cmp_lex(&self, other: &Self) -> Ordering {
        normalize_f64_zero(self.viewport_overflow_area)
            .total_cmp(&normalize_f64_zero(other.viewport_overflow_area))
            .then_with(|| {
                normalize_f64_zero(self.hard_obstacle_overlap_area)
                    .total_cmp(&normalize_f64_zero(other.hard_obstacle_overlap_area))
            })
            .then_with(|| self.ref_line_crossings.cmp(&other.ref_line_crossings))
            .then_with(|| self.inside_count.cmp(&other.inside_count))
            .then_with(|| self.combo_idx.cmp(&other.combo_idx))
    }
}

#[derive(Debug, Clone, Copy)]
struct PointLabelScore {
    viewport_overflow_area: f64,
    hard_obstacle_overlap_area: f64,
    ref_line_crossings: usize,
    side_idx: usize,
}

impl PointLabelScore {
    fn cmp_lex(&self, other: &Self) -> Ordering {
        normalize_f64_zero(self.viewport_overflow_area)
            .total_cmp(&normalize_f64_zero(other.viewport_overflow_area))
            .then_with(|| {
                normalize_f64_zero(self.hard_obstacle_overlap_area)
                    .total_cmp(&normalize_f64_zero(other.hard_obstacle_overlap_area))
            })
            .then_with(|| self.ref_line_crossings.cmp(&other.ref_line_crossings))
            .then_with(|| self.side_idx.cmp(&other.side_idx))
    }
}

fn resolve_midpoint_colors(
    explicit_midpoint_color: Option<Rgba>,
    bar_color: Rgba,
    theme: &ChartTheme,
) -> (Rgba, Rgba) {
    match explicit_midpoint_color {
        Some(color) => (color, theme.marker_halo_color),
        None => (
            choose_contrasting_color(
                bar_color,
                theme.marker_halo_color,
                theme.label_color,
                theme.marker_halo_color,
            ),
            bar_color,
        ),
    }
}

fn resolve_diverging_midpoint_colors(
    explicit_midpoint_color: Option<Rgba>,
    theme: &ChartTheme,
) -> (Rgba, Rgba) {
    (
        explicit_midpoint_color.unwrap_or(theme.label_color),
        theme.marker_halo_color,
    )
}

fn resolve_midpoint_diamond_radius(
    resolved_vp: ResolvedChartViewport,
    bar_h: Pt,
) -> Result<Pt, ChartError> {
    let base_r = if resolved_vp.is_compact {
        MIDPOINT_RADIUS_COMPACT_PT
    } else {
        MIDPOINT_RADIUS_REGULAR_PT
    };
    let diamond_scale = marker_optical_half_extent(ChartMarkerShape::Diamond, 1.0);
    let cap_extent = DOT_MAX_BAND_RATIO * f64::from(bar_h.get());
    let max_r = ((cap_extent - 0.5 * MIDPOINT_STROKE_WIDTH_PT) / diamond_scale).max(0.0);
    let mut r_f32 = base_r.min(max_r) as f32;
    if r_f32 > 0.0
        && marker_optical_half_extent(ChartMarkerShape::Diamond, f64::from(r_f32))
            + 0.5 * MIDPOINT_STROKE_WIDTH_PT
            > cap_extent
    {
        r_f32 = f32::from_bits(r_f32.to_bits().saturating_sub(1));
    }
    pt_non_neg_from_f64("midpoint.radius", f64::from(r_f32))
}

fn build_legend_entries(
    spec: &FootballFieldInput,
    prepared_ranges: &[PreparedRange],
    theme: &ChartTheme,
) -> Vec<LegendEntry> {
    match &spec.mode {
        FootballFieldMode::Uniform {
            bar_color,
            range_label,
            ..
        } => {
            let default_bar_color = bar_color.unwrap_or(theme.actual_color);
            let has_any_midpoint = prepared_ranges.iter().any(|r| r.midpoint().is_some());
            let mut entries = Vec::with_capacity(2);
            if let Some(range_label) = range_label {
                let swatch = match spec.style {
                    FootballFieldStyle::Bar => LegendSwatch::Box,
                    FootballFieldStyle::Dumbbell => LegendSwatch::Line {
                        style: StrokeStyle::Solid,
                        marker: Some(ChartMarkerShape::Circle),
                        stroke: LegendLineStroke::Fixed(STEM_WIDTH_REGULAR),
                    },
                };
                entries.push(LegendEntry {
                    label: range_label.clone(),
                    color: default_bar_color,
                    swatch,
                });
            }
            if has_any_midpoint && let Some(midpoint_label) = &spec.midpoint_label {
                let (fill, stroke) = match spec.style {
                    FootballFieldStyle::Bar => {
                        resolve_midpoint_colors(spec.midpoint_color, default_bar_color, theme)
                    }
                    FootballFieldStyle::Dumbbell => {
                        resolve_diverging_midpoint_colors(spec.midpoint_color, theme)
                    }
                };
                entries.push(LegendEntry {
                    label: midpoint_label.clone(),
                    color: fill,
                    swatch: LegendSwatch::Marker {
                        shape: ChartMarkerShape::Diamond,
                        stroke: Some(stroke),
                    },
                });
            }
            entries
        }
        FootballFieldMode::Diverging {
            low_color,
            high_color,
            low_label,
            high_label,
            ..
        } => {
            let chart_low_color = low_color.unwrap_or(theme.negative_color);
            let chart_high_color = high_color.unwrap_or(theme.positive_color);
            let has_low_span = prepared_ranges.iter().any(|r| match r.style {
                PreparedRangeStyle::Diverging { midpoint, .. } => r.low < midpoint,
                PreparedRangeStyle::Uniform { .. } => false,
            });
            let has_high_span = prepared_ranges.iter().any(|r| match r.style {
                PreparedRangeStyle::Diverging { midpoint, .. } => midpoint < r.high,
                PreparedRangeStyle::Uniform { .. } => false,
            });
            let endpoint_swatch = match spec.style {
                FootballFieldStyle::Bar => LegendSwatch::Box,
                FootballFieldStyle::Dumbbell => LegendSwatch::Marker {
                    shape: ChartMarkerShape::Circle,
                    stroke: Some(theme.marker_halo_color),
                },
            };
            let mut entries = Vec::with_capacity(3);
            if has_low_span && let Some(low_label) = low_label {
                entries.push(LegendEntry {
                    label: low_label.clone(),
                    color: chart_low_color,
                    swatch: endpoint_swatch,
                });
            }
            if has_high_span && let Some(high_label) = high_label {
                entries.push(LegendEntry {
                    label: high_label.clone(),
                    color: chart_high_color,
                    swatch: endpoint_swatch,
                });
            }
            if let Some(midpoint_label) = &spec.midpoint_label {
                let (fill, stroke) = resolve_diverging_midpoint_colors(spec.midpoint_color, theme);
                entries.push(LegendEntry {
                    label: midpoint_label.clone(),
                    color: fill,
                    swatch: LegendSwatch::Marker {
                        shape: ChartMarkerShape::Diamond,
                        stroke: Some(stroke),
                    },
                });
            }
            entries
        }
    }
}

fn make_label_candidate(
    x_f64: f64,
    y: Pt,
    anchor: ChartTextAnchor,
    color: Rgba,
    metrics: TextBoxMetrics,
) -> Result<LabelCandidate, ChartError> {
    let position = Point {
        x: pt_from_f64("value_label.x", x_f64)?,
        y,
    };
    let rect = chart_text_aabb(position, anchor, ChartTextBaseline::CapCenter, metrics)?;
    Ok(LabelCandidate {
        position,
        anchor,
        color,
        rect,
        aabb: Aabb::from_rect(rect),
    })
}

fn is_inside_label_feasible(
    aabb: Aabb,
    vis_bar: Aabb,
    side: EndpointSide,
    inside_pad_x: f64,
    diamond_vis_x: Option<(f64, f64)>,
) -> bool {
    if aabb.top < vis_bar.top || aabb.bottom > vis_bar.bottom {
        return false;
    }
    let horiz_fits = match side {
        EndpointSide::Low => {
            aabb.left >= vis_bar.left && aabb.right + inside_pad_x <= vis_bar.right
        }
        EndpointSide::High => {
            aabb.left >= vis_bar.left + inside_pad_x && aabb.right <= vis_bar.right
        }
    };
    if !horiz_fits {
        return false;
    }
    if let Some((d_left, d_right)) = diamond_vis_x {
        let clears_left = aabb.right + inside_pad_x <= d_left;
        let clears_right = aabb.left >= d_right + inside_pad_x;
        if !clears_left && !clears_right {
            return false;
        }
    }
    true
}

fn push_endpoint_text(
    ctx: &mut CartesianPlotContext<'_>,
    measured: MeasuredMultilineText,
    cand: LabelCandidate,
    target: ChartTarget,
    label_boxes: &mut Vec<PrimaryLabelEntry>,
    hard_obstacles: &mut Vec<Aabb>,
) {
    #[cfg(any(feature = "raster", test))]
    let numeric = measured
        .lines
        .into_iter()
        .next()
        .and_then(|line| line.numeric)
        .map(Box::new);
    let content = measured.text;
    hard_obstacles.push(cand.aabb);
    let text_prim_idx = ctx.unclipped_primitives.len();
    label_boxes.push(PrimaryLabelEntry::new(
        cand.rect,
        text_prim_idx,
        content.clone(),
        target.clone(),
    ));
    ctx.unclipped_primitives.push(ChartPrimitive::tagged_one(
        ChartTag::target(target, ChartPart::Label, None),
        ChartPrimitive::Text(ChartText {
            content,
            position: cand.position,
            anchor: cand.anchor,
            baseline: ChartTextBaseline::CapCenter,
            size: ctx.resolved_viewport.typography.value_size,
            weight: VALUE_LABEL_WEIGHT,
            italic: false,
            tnum: true,
            color: cand.color,
            #[cfg(any(feature = "raster", test))]
            numeric,
        }),
    ));
}

struct PreparedFootballFieldRanges {
    categories: Vec<String>,
    ranges: Vec<PreparedRange>,
    domain_values: Vec<f64>,
}

fn prepare_ranges(
    mode: &FootballFieldMode,
    theme: &ChartTheme,
) -> Result<PreparedFootballFieldRanges, ChartError> {
    match mode {
        FootballFieldMode::Uniform {
            ranges, bar_color, ..
        } => {
            if ranges.is_empty() {
                return Err(ChartError::InvalidInput {
                    field: "ranges",
                    message: "ranges must not be empty".to_owned(),
                });
            }
            let default_bar_color = bar_color.unwrap_or(theme.actual_color);
            let mut categories = Vec::with_capacity(ranges.len());
            let mut prepared = Vec::with_capacity(ranges.len());
            let mut domain_values = Vec::with_capacity(ranges.len().saturating_mul(2));

            for (idx, range) in ranges.iter().enumerate() {
                validate_multiline_chart_text(
                    "ranges",
                    &format!("ranges[{idx}].label"),
                    &range.label,
                )?;
                if !range.low.is_finite() {
                    return Err(ChartError::InvalidInput {
                        field: "ranges",
                        message: format!("ranges[{idx}].low must be finite (got {})", range.low),
                    });
                }
                if !range.high.is_finite() {
                    return Err(ChartError::InvalidInput {
                        field: "ranges",
                        message: format!("ranges[{idx}].high must be finite (got {})", range.high),
                    });
                }
                let low = normalize_f64_zero(range.low);
                let high = normalize_f64_zero(range.high);
                if low > high {
                    return Err(ChartError::InvalidInput {
                        field: "ranges",
                        message: format!("ranges[{idx}].low ({low}) must be <= high ({high})"),
                    });
                }
                let midpoint = match range.midpoint {
                    Some(raw_mid) => {
                        if !raw_mid.is_finite() {
                            return Err(ChartError::InvalidInput {
                                field: "ranges",
                                message: format!(
                                    "ranges[{idx}].midpoint must be finite (got {raw_mid})"
                                ),
                            });
                        }
                        let mid = normalize_f64_zero(raw_mid);
                        if mid < low || mid > high {
                            return Err(ChartError::InvalidInput {
                                field: "ranges",
                                message: format!(
                                    "ranges[{idx}].midpoint ({mid}) must lie within [{low}, {high}]"
                                ),
                            });
                        }
                        Some(mid)
                    }
                    None => None,
                };
                categories.push(range.label.clone());
                domain_values.push(low);
                domain_values.push(high);
                prepared.push(PreparedRange {
                    low,
                    high,
                    style: PreparedRangeStyle::Uniform {
                        midpoint,
                        color: range.color.unwrap_or(default_bar_color),
                    },
                });
            }

            Ok(PreparedFootballFieldRanges {
                categories,
                ranges: prepared,
                domain_values,
            })
        }
        FootballFieldMode::Diverging {
            ranges,
            low_color,
            high_color,
            ..
        } => {
            if ranges.is_empty() {
                return Err(ChartError::InvalidInput {
                    field: "ranges",
                    message: "ranges must not be empty".to_owned(),
                });
            }
            let chart_low_color = low_color.unwrap_or(theme.negative_color);
            let chart_high_color = high_color.unwrap_or(theme.positive_color);
            let mut categories = Vec::with_capacity(ranges.len());
            let mut prepared = Vec::with_capacity(ranges.len());
            let mut domain_values = Vec::with_capacity(ranges.len().saturating_mul(2));

            for (idx, range) in ranges.iter().enumerate() {
                validate_multiline_chart_text(
                    "ranges",
                    &format!("ranges[{idx}].label"),
                    &range.label,
                )?;
                if !range.low.is_finite() {
                    return Err(ChartError::InvalidInput {
                        field: "ranges",
                        message: format!("ranges[{idx}].low must be finite (got {})", range.low),
                    });
                }
                if !range.high.is_finite() {
                    return Err(ChartError::InvalidInput {
                        field: "ranges",
                        message: format!("ranges[{idx}].high must be finite (got {})", range.high),
                    });
                }
                let low = normalize_f64_zero(range.low);
                let high = normalize_f64_zero(range.high);
                if low > high {
                    return Err(ChartError::InvalidInput {
                        field: "ranges",
                        message: format!("ranges[{idx}].low ({low}) must be <= high ({high})"),
                    });
                }
                if !range.midpoint.is_finite() {
                    return Err(ChartError::InvalidInput {
                        field: "ranges",
                        message: format!(
                            "ranges[{idx}].midpoint must be finite (got {})",
                            range.midpoint
                        ),
                    });
                }
                let midpoint = normalize_f64_zero(range.midpoint);
                if midpoint < low || midpoint > high {
                    return Err(ChartError::InvalidInput {
                        field: "ranges",
                        message: format!(
                            "ranges[{idx}].midpoint ({midpoint}) must lie within [{low}, {high}]"
                        ),
                    });
                }
                categories.push(range.label.clone());
                domain_values.push(low);
                domain_values.push(high);
                prepared.push(PreparedRange {
                    low,
                    high,
                    style: PreparedRangeStyle::Diverging {
                        midpoint,
                        low_color: range.low_color.unwrap_or(chart_low_color),
                        high_color: range.high_color.unwrap_or(chart_high_color),
                    },
                });
            }

            Ok(PreparedFootballFieldRanges {
                categories,
                ranges: prepared,
                domain_values,
            })
        }
    }
}

fn emit_range_bars(
    ctx: &mut CartesianPlotContext<'_>,
    prepared_ranges: &[PreparedRange],
    bounds: HorizontalPlotBounds,
    bar_h: Pt,
    explicit_xlim: Option<(f64, f64)>,
    series_obstacles: &mut SeriesObstacles,
) -> Result<Vec<RowGeometry>, ChartError> {
    let has_explicit_xlim = explicit_xlim.is_some();
    let mut row_geoms = Vec::with_capacity(prepared_ranges.len());

    for (idx, range) in prepared_ranges.iter().enumerate() {
        let bar_y = ctx
            .category_scale
            .start(idx)
            .ok_or_else(|| ChartError::InvalidInput {
                field: "ranges",
                message: format!("range index {idx} out of band scale bounds"),
            })?;
        let bar_cy = ctx
            .category_scale
            .center(idx)
            .ok_or_else(|| ChartError::InvalidInput {
                field: "ranges",
                message: format!("range index {idx} out of band scale bounds"),
            })?;

        if has_explicit_xlim && (range.low < bounds.d_min || range.high > bounds.d_max) {
            ctx.clip_state = ChartClipState::Clipped;
        }

        let (low_vis_bar, low_obs, high_vis_bar, high_obs) = match range.style {
            PreparedRangeStyle::Uniform { color, .. } => {
                let obs_start = series_obstacles.rects.len();
                let vis_bar = if range.low < range.high {
                    bounds.emit_bar_rect(
                        ctx,
                        HorizontalBarRect {
                            y: bar_y,
                            height: bar_h,
                            lo: range.low,
                            hi: range.high,
                            color,
                            target: ChartTarget::Range { range_index: idx },
                            anchor: HorizontalBarAnchor::RectCenter,
                        },
                        series_obstacles,
                    )?
                } else {
                    None
                };
                let bar_obs = BarObstacleSpan::new(obs_start, series_obstacles.rects.len());
                (vis_bar, bar_obs, vis_bar, bar_obs)
            }
            PreparedRangeStyle::Diverging {
                midpoint,
                low_color,
                high_color,
            } => {
                let x_mid = bounds.map_clamped_x(ctx.value_scale, midpoint)?;
                let x_mid_pt = pt_from_f64("bar.x_mid", x_mid)?;
                let x_mid_clamped = ctx
                    .value_scale
                    .map(midpoint.clamp(bounds.d_min, bounds.d_max))?;
                let mut half_prims = Vec::with_capacity(2);

                let low_half = if range.low < midpoint
                    && midpoint > bounds.d_min
                    && range.low < bounds.d_max
                    && bar_h > Pt::ZERO
                {
                    let x_low = bounds.map_clamped_x(ctx.value_scale, range.low)?;
                    let low_x = pt_from_f64("bar.x", x_low)?;
                    let low_w = pt_non_neg_from_f64(
                        "bar.width",
                        (f64::from(x_mid_pt.get()) - f64::from(low_x.get())).max(0.0),
                    )?;
                    bounds.build_quantized_bar_rect(low_x, bar_y, low_w, bar_h)?
                } else {
                    None
                };
                let (low_vis_bar, low_obs, seam_pt) = match low_half {
                    Some((low_rect, low_right, low_vis_aabb)) => {
                        let obs_idx = series_obstacles.rects.len();
                        series_obstacles.rects.push(low_vis_aabb);
                        half_prims.push(ChartPrimitive::Rect {
                            rect: low_rect,
                            radius: Pt::ZERO,
                            fill: Some(low_color),
                            stroke: None,
                        });
                        (
                            Some(low_vis_aabb),
                            BarObstacleSpan::new(obs_idx, obs_idx + 1),
                            low_right,
                        )
                    }
                    None => (None, BarObstacleSpan::default(), x_mid_pt),
                };

                let high_half = if midpoint < range.high
                    && range.high > bounds.d_min
                    && midpoint < bounds.d_max
                    && bar_h > Pt::ZERO
                {
                    let x_high = bounds.map_clamped_x(ctx.value_scale, range.high)?;
                    let high_w = pt_non_neg_from_f64(
                        "bar.width",
                        (x_high - f64::from(seam_pt.get())).max(0.0),
                    )?;
                    bounds.build_quantized_bar_rect(seam_pt, bar_y, high_w, bar_h)?
                } else {
                    None
                };
                let (high_vis_bar, high_obs) = match high_half {
                    Some((high_rect, _, high_vis_aabb)) => {
                        let obs_idx = series_obstacles.rects.len();
                        series_obstacles.rects.push(high_vis_aabb);
                        half_prims.push(ChartPrimitive::Rect {
                            rect: high_rect,
                            radius: Pt::ZERO,
                            fill: Some(high_color),
                            stroke: None,
                        });
                        (
                            Some(high_vis_aabb),
                            BarObstacleSpan::new(obs_idx, obs_idx + 1),
                        )
                    }
                    None => (None, BarObstacleSpan::default()),
                };

                ChartPrimitive::push_tagged(
                    &mut ctx.clipped_primitives,
                    ChartTag::target(
                        ChartTarget::Range { range_index: idx },
                        ChartPart::Shape,
                        Some(ChartGeometryAnchor::BaselineX(x_mid_clamped)),
                    ),
                    half_prims,
                );

                (low_vis_bar, low_obs, high_vis_bar, high_obs)
            }
        };

        row_geoms.push(RowGeometry {
            bar_y,
            bar_cy,
            low_vis_bar,
            low_obs,
            high_vis_bar,
            high_obs,
            tick_vis_x: None,
            diamond_vis_x: None,
            low_dot_vis_x: None,
            high_dot_vis_x: None,
        });
    }

    Ok(row_geoms)
}

fn emit_dumbbell_stems(
    ctx: &mut CartesianPlotContext<'_>,
    prepared_ranges: &[PreparedRange],
    bounds: HorizontalPlotBounds,
    explicit_xlim: Option<(f64, f64)>,
    series_obstacles: &mut SeriesObstacles,
) -> Result<Vec<RowGeometry>, ChartError> {
    let has_explicit_xlim = explicit_xlim.is_some();
    let stem_w_pt = stem_width_pt(ctx.resolved_viewport);
    let mut row_geoms = Vec::with_capacity(prepared_ranges.len());

    for (idx, range) in prepared_ranges.iter().enumerate() {
        let bar_y = ctx
            .category_scale
            .start(idx)
            .ok_or_else(|| ChartError::InvalidInput {
                field: "ranges",
                message: format!("range index {idx} out of band scale bounds"),
            })?;
        let bar_cy = ctx
            .category_scale
            .center(idx)
            .ok_or_else(|| ChartError::InvalidInput {
                field: "ranges",
                message: format!("range index {idx} out of band scale bounds"),
            })?;
        let cy_f64 = f64::from(bar_cy.get());

        if has_explicit_xlim && (range.low < bounds.d_min || range.high > bounds.d_max) {
            ctx.clip_state = ChartClipState::Clipped;
        }

        match range.style {
            PreparedRangeStyle::Uniform { color, .. } => {
                let vis_lo = range.low.clamp(bounds.d_min, bounds.d_max);
                let vis_hi = range.high.clamp(bounds.d_min, bounds.d_max);
                if vis_hi > vis_lo {
                    let x0 = ctx.value_scale.map(vis_lo)?;
                    let x1 = ctx.value_scale.map(vis_hi)?;
                    let x0_f64 = f64::from(x0.get());
                    let x1_f64 = f64::from(x1.get());
                    let mid_pt = Point {
                        x: pt_from_f64("dumbbell.stem.mid_x", 0.5 * (x0_f64 + x1_f64))?,
                        y: bar_cy,
                    };
                    ctx.clipped_primitives.push(ChartPrimitive::tagged_one(
                        ChartTag::target(
                            ChartTarget::Range { range_index: idx },
                            ChartPart::Shape,
                            Some(ChartGeometryAnchor::Center(mid_pt)),
                        ),
                        ChartPrimitive::Line {
                            start: Point { x: x0, y: bar_cy },
                            end: Point { x: x1, y: bar_cy },
                            stroke: ChartStroke {
                                color,
                                width: stem_w_pt,
                                style: StrokeStyle::Solid,
                            },
                        },
                    ));
                    series_obstacles.segments.push(Segment2D {
                        x1: x0_f64,
                        y1: cy_f64,
                        x2: x1_f64,
                        y2: cy_f64,
                    });
                }
            }
            PreparedRangeStyle::Diverging {
                midpoint,
                low_color,
                high_color,
            } => {
                let x_mid_clamped = ctx
                    .value_scale
                    .map(midpoint.clamp(bounds.d_min, bounds.d_max))?;
                let mut half_prims = Vec::with_capacity(2);

                let low_lo = range.low.clamp(bounds.d_min, bounds.d_max);
                let low_hi = midpoint.clamp(bounds.d_min, bounds.d_max);
                if low_hi > low_lo {
                    let x0 = ctx.value_scale.map(low_lo)?;
                    let x1 = ctx.value_scale.map(low_hi)?;
                    half_prims.push(ChartPrimitive::Line {
                        start: Point { x: x0, y: bar_cy },
                        end: Point { x: x1, y: bar_cy },
                        stroke: ChartStroke {
                            color: low_color,
                            width: stem_w_pt,
                            style: StrokeStyle::Solid,
                        },
                    });
                    series_obstacles.segments.push(Segment2D {
                        x1: f64::from(x0.get()),
                        y1: cy_f64,
                        x2: f64::from(x1.get()),
                        y2: cy_f64,
                    });
                }

                let high_lo = midpoint.clamp(bounds.d_min, bounds.d_max);
                let high_hi = range.high.clamp(bounds.d_min, bounds.d_max);
                if high_hi > high_lo {
                    let x0 = ctx.value_scale.map(high_lo)?;
                    let x1 = ctx.value_scale.map(high_hi)?;
                    half_prims.push(ChartPrimitive::Line {
                        start: Point { x: x0, y: bar_cy },
                        end: Point { x: x1, y: bar_cy },
                        stroke: ChartStroke {
                            color: high_color,
                            width: stem_w_pt,
                            style: StrokeStyle::Solid,
                        },
                    });
                    series_obstacles.segments.push(Segment2D {
                        x1: f64::from(x0.get()),
                        y1: cy_f64,
                        x2: f64::from(x1.get()),
                        y2: cy_f64,
                    });
                }

                ChartPrimitive::push_tagged(
                    &mut ctx.clipped_primitives,
                    ChartTag::target(
                        ChartTarget::Range { range_index: idx },
                        ChartPart::Shape,
                        Some(ChartGeometryAnchor::BaselineX(x_mid_clamped)),
                    ),
                    half_prims,
                );
            }
        }

        row_geoms.push(RowGeometry {
            bar_y,
            bar_cy,
            low_vis_bar: None,
            low_obs: BarObstacleSpan::default(),
            high_vis_bar: None,
            high_obs: BarObstacleSpan::default(),
            tick_vis_x: None,
            diamond_vis_x: None,
            low_dot_vis_x: None,
            high_dot_vis_x: None,
        });
    }

    Ok(row_geoms)
}

fn emit_dumbbell_dots(
    ctx: &mut CartesianPlotContext<'_>,
    prepared_ranges: &[PreparedRange],
    row_geoms: &mut [RowGeometry],
    bounds: HorizontalPlotBounds,
    dot_r_pt: Pt,
    explicit_midpoint_color: Option<Rgba>,
    series_obstacles: &mut SeriesObstacles,
) -> Result<(), ChartError> {
    if !dot_r_pt.is_positive() {
        return Ok(());
    }

    let plot_top = f64::from(ctx.plot_box.y().get());
    let plot_bottom = plot_top + f64::from(ctx.plot_box.height().get());
    let halo_stroke = ChartStroke {
        color: ctx.theme.marker_halo_color,
        width: pt_non_neg_from_f64("dumbbell.dot_stroke_width", DOT_STROKE_WIDTH_PT)?,
        style: StrokeStyle::Solid,
    };
    let outer_r = f64::from(dot_r_pt.get()) + 0.5 * DOT_STROKE_WIDTH_PT;

    for (range_index, (range, geom)) in prepared_ranges.iter().zip(row_geoms.iter_mut()).enumerate()
    {
        let obs_start = series_obstacles.rects.len();
        let emit_one = |ctx: &mut CartesianPlotContext<'_>,
                        val: f64,
                        fill_color: Rgba,
                        obs: &mut SeriesObstacles|
         -> Result<Option<(f64, f64)>, ChartError> {
            if val < bounds.d_min || val > bounds.d_max {
                return Ok(None);
            }
            let cx_pt = ctx.value_scale.map(val)?;
            let center = Point {
                x: cx_pt,
                y: geom.bar_cy,
            };
            ctx.clipped_primitives.push(ChartPrimitive::tagged_one(
                ChartTag::target(
                    ChartTarget::Range { range_index },
                    ChartPart::Marker,
                    Some(ChartGeometryAnchor::Center(center)),
                ),
                ChartPrimitive::Circle {
                    center,
                    radius: dot_r_pt,
                    fill: Some(fill_color),
                    stroke: Some(halo_stroke),
                },
            ));
            let cx = f64::from(cx_pt.get());
            let cy = f64::from(geom.bar_cy.get());
            let vis_l = (cx - outer_r).clamp(bounds.plot_left, bounds.plot_right);
            let vis_r = (cx + outer_r).clamp(bounds.plot_left, bounds.plot_right);
            let vis_t = (cy - outer_r).clamp(plot_top, plot_bottom);
            let vis_b = (cy + outer_r).clamp(plot_top, plot_bottom);
            if vis_r > vis_l && vis_b > vis_t {
                obs.rects.push(Aabb::from_ltrb(vis_l, vis_t, vis_r, vis_b));
            }
            Ok(Some((vis_l, vis_r)))
        };

        if range.low == range.high {
            if geom.diamond_vis_x.is_none() {
                let fill_color = match range.style {
                    PreparedRangeStyle::Uniform { color, .. } => color,
                    PreparedRangeStyle::Diverging { .. } => {
                        resolve_diverging_midpoint_colors(explicit_midpoint_color, ctx.theme).0
                    }
                };
                let span = emit_one(ctx, range.low, fill_color, series_obstacles)?;
                geom.low_dot_vis_x = span;
                geom.high_dot_vis_x = span;
            }
        } else {
            let mid_drew_at_low =
                geom.diamond_vis_x.is_some() && range.midpoint() == Some(range.low);
            let mid_drew_at_high =
                geom.diamond_vis_x.is_some() && range.midpoint() == Some(range.high);
            if !mid_drew_at_low {
                geom.low_dot_vis_x = emit_one(ctx, range.low, range.low_color(), series_obstacles)?;
            }
            if !mid_drew_at_high {
                geom.high_dot_vis_x =
                    emit_one(ctx, range.high, range.high_color(), series_obstacles)?;
            }
        }

        let dot_obs = BarObstacleSpan::new(obs_start, series_obstacles.rects.len());
        geom.low_obs = dot_obs;
        geom.high_obs = dot_obs;
    }

    Ok(())
}

fn emit_point_ticks(
    ctx: &mut CartesianPlotContext<'_>,
    prepared_ranges: &[PreparedRange],
    row_geoms: &mut [RowGeometry],
    bounds: HorizontalPlotBounds,
    tick_policy: PointTickPolicy,
    explicit_midpoint_color: Option<Rgba>,
    series_obstacles: &mut SeriesObstacles,
) -> Result<(), ChartError> {
    let bar_h = ctx.category_scale.band_width();
    if bar_h <= Pt::ZERO {
        return Ok(());
    }
    let bar_h_f64 = f64::from(bar_h.get());
    let tick_w_f64 = if ctx.resolved_viewport.is_compact {
        POINT_TICK_WIDTH_COMPACT_PT
    } else {
        POINT_TICK_WIDTH_REGULAR_PT
    };
    let tick_w_pt = pt_non_neg_from_f64("point_tick.width", tick_w_f64)?;
    let tick_half_w = 0.5 * tick_w_f64;

    for (range_index, (range, geom)) in prepared_ranges.iter().zip(row_geoms.iter_mut()).enumerate()
    {
        let needs_tick = match tick_policy {
            PointTickPolicy::WithoutMidpointOnly => range.midpoint().is_none(),
            PointTickPolicy::IncludeOmittedMidpoints => true,
        };
        if range.low == range.high
            && needs_tick
            && range.low >= bounds.d_min
            && range.low <= bounds.d_max
        {
            let x_pt = ctx.value_scale.map(range.low)?;
            let bar_y_f64 = f64::from(geom.bar_y.get());
            let end_y = pt_from_f64("point_tick.y1", bar_y_f64 + bar_h_f64)?;
            let center = Point {
                x: x_pt,
                y: geom.bar_cy,
            };
            ctx.clipped_primitives.push(ChartPrimitive::tagged_one(
                ChartTag::target(
                    ChartTarget::Range { range_index },
                    ChartPart::Shape,
                    Some(ChartGeometryAnchor::Center(center)),
                ),
                ChartPrimitive::Line {
                    start: Point {
                        x: x_pt,
                        y: geom.bar_y,
                    },
                    end: Point { x: x_pt, y: end_y },
                    stroke: ChartStroke {
                        color: range.point_tick_color(explicit_midpoint_color, ctx.theme),
                        width: tick_w_pt,
                        style: StrokeStyle::Solid,
                    },
                },
            ));
            let tx = f64::from(x_pt.get());
            series_obstacles.segments.push(Segment2D {
                x1: tx,
                y1: bar_y_f64,
                x2: tx,
                y2: f64::from(end_y.get()),
            });
            geom.tick_vis_x = Some((
                (tx - tick_half_w).clamp(bounds.plot_left, bounds.plot_right),
                (tx + tick_half_w).clamp(bounds.plot_left, bounds.plot_right),
            ));
        }
    }

    Ok(())
}

#[derive(Debug, Clone, Copy)]
struct MidpointDiamondConfig {
    style: FootballFieldStyle,
    diamond_r_pt: Pt,
    explicit_color: Option<Rgba>,
}

fn emit_midpoint_diamonds(
    ctx: &mut CartesianPlotContext<'_>,
    prepared_ranges: &[PreparedRange],
    row_geoms: &mut [RowGeometry],
    bounds: HorizontalPlotBounds,
    config: MidpointDiamondConfig,
    series_obstacles: &mut SeriesObstacles,
) -> Result<(), ChartError> {
    let style = config.style;
    let diamond_r_pt = config.diamond_r_pt;
    let explicit_midpoint_color = config.explicit_color;
    if !diamond_r_pt.is_positive() {
        return Ok(());
    }

    let plot_top = f64::from(ctx.plot_box.y().get());
    let plot_bottom = plot_top + f64::from(ctx.plot_box.height().get());
    let stroke_w_pt = pt_non_neg_from_f64("midpoint.stroke_width", MIDPOINT_STROKE_WIDTH_PT)?;
    let half_extent =
        marker_optical_half_extent(ChartMarkerShape::Diamond, f64::from(diamond_r_pt.get()))
            + 0.5 * MIDPOINT_STROKE_WIDTH_PT;

    for (range_index, (range, geom)) in prepared_ranges.iter().zip(row_geoms.iter_mut()).enumerate()
    {
        let (mid, fill, stroke_color) = match range.style {
            PreparedRangeStyle::Uniform {
                midpoint: Some(mid),
                color,
            } => {
                let (fill, stroke) = match style {
                    FootballFieldStyle::Dumbbell => {
                        resolve_diverging_midpoint_colors(explicit_midpoint_color, ctx.theme)
                    }
                    FootballFieldStyle::Bar => {
                        if range.low == range.high && explicit_midpoint_color.is_none() {
                            (color, ctx.theme.marker_halo_color)
                        } else {
                            resolve_midpoint_colors(explicit_midpoint_color, color, ctx.theme)
                        }
                    }
                };
                (mid, fill, stroke)
            }
            PreparedRangeStyle::Uniform { midpoint: None, .. } => continue,
            PreparedRangeStyle::Diverging { midpoint, .. } => {
                let (fill, stroke) =
                    resolve_diverging_midpoint_colors(explicit_midpoint_color, ctx.theme);
                (midpoint, fill, stroke)
            }
        };
        if mid < bounds.d_min || mid > bounds.d_max {
            continue;
        }
        let mx_pt = ctx.value_scale.map(mid)?;
        let center = Point {
            x: mx_pt,
            y: geom.bar_cy,
        };
        ctx.clipped_primitives.push(ChartPrimitive::tagged_one(
            ChartTag::target(
                ChartTarget::Range { range_index },
                ChartPart::Marker,
                Some(ChartGeometryAnchor::Center(center)),
            ),
            marker_primitive(
                ChartMarkerShape::Diamond,
                center,
                diamond_r_pt,
                fill,
                Some(ChartStroke {
                    color: stroke_color,
                    width: stroke_w_pt,
                    style: StrokeStyle::Solid,
                }),
            )?,
        ));
        let mx = f64::from(mx_pt.get());
        let my = f64::from(geom.bar_cy.get());
        let vis_l = (mx - half_extent).clamp(bounds.plot_left, bounds.plot_right);
        let vis_r = (mx + half_extent).clamp(bounds.plot_left, bounds.plot_right);
        let vis_t = (my - half_extent).clamp(plot_top, plot_bottom);
        let vis_b = (my + half_extent).clamp(plot_top, plot_bottom);
        if vis_r > vis_l && vis_b > vis_t {
            series_obstacles
                .rects
                .push(Aabb::from_ltrb(vis_l, vis_t, vis_r, vis_b));
        }
        geom.diamond_vis_x = Some((vis_l, vis_r));
    }

    Ok(())
}

struct EndpointScoringContext<'a> {
    viewport_aabb: Aabb,
    in_range_ref_xs: &'a [f64],
    ref_half_band: f64,
    label_gap: f64,
}

struct ChosenRangeLabels {
    low: LabelCandidate,
    low_placement: EndpointPlacement,
    high: LabelCandidate,
    high_placement: EndpointPlacement,
}

fn choose_range_label_pair(
    low_out: LabelCandidate,
    high_out: LabelCandidate,
    low_in: Option<LabelCandidate>,
    high_in: Option<LabelCandidate>,
    scoring: &EndpointScoringContext<'_>,
    hard_obstacles: &[Aabb],
) -> ChosenRangeLabels {
    const COMBOS: [(EndpointPlacement, EndpointPlacement); 4] = [
        (EndpointPlacement::Out, EndpointPlacement::Out),
        (EndpointPlacement::In, EndpointPlacement::Out),
        (EndpointPlacement::Out, EndpointPlacement::In),
        (EndpointPlacement::In, EndpointPlacement::In),
    ];

    let mut best: Option<(ChosenRangeLabels, RangeLabelComboScore)> = None;
    for (combo_idx, (lp, hp)) in COMBOS.into_iter().enumerate() {
        let lc = match lp {
            EndpointPlacement::Out => low_out,
            EndpointPlacement::In => {
                let Some(cand) = low_in else { continue };
                cand
            }
        };
        let hc = match hp {
            EndpointPlacement::Out => high_out,
            EndpointPlacement::In => {
                let Some(cand) = high_in else { continue };
                cand
            }
        };
        if lp == EndpointPlacement::In
            && hp == EndpointPlacement::In
            && lc.aabb.right + scoring.label_gap > hc.aabb.left
        {
            continue;
        }
        let inside_count =
            usize::from(lp == EndpointPlacement::In) + usize::from(hp == EndpointPlacement::In);
        let score = RangeLabelComboScore {
            viewport_overflow_area: lc.aabb.outside_area(scoring.viewport_aabb)
                + hc.aabb.outside_area(scoring.viewport_aabb),
            hard_obstacle_overlap_area: compute_hard_overlap_area(lc.aabb, hard_obstacles)
                + compute_hard_overlap_area(hc.aabb, hard_obstacles),
            ref_line_crossings: count_vertical_ref_line_crossings(
                lc.aabb,
                scoring.in_range_ref_xs,
                scoring.ref_half_band,
            ) + count_vertical_ref_line_crossings(
                hc.aabb,
                scoring.in_range_ref_xs,
                scoring.ref_half_band,
            ),
            inside_count,
            combo_idx,
        };
        if best
            .as_ref()
            .is_none_or(|(_, b)| score.cmp_lex(b) == Ordering::Less)
        {
            best = Some((
                ChosenRangeLabels {
                    low: lc,
                    low_placement: lp,
                    high: hc,
                    high_placement: hp,
                },
                score,
            ));
        }
    }

    match best {
        Some((chosen, _)) => chosen,
        None => ChosenRangeLabels {
            low: low_out,
            low_placement: EndpointPlacement::Out,
            high: high_out,
            high_placement: EndpointPlacement::Out,
        },
    }
}

fn choose_point_label(
    right_cand: LabelCandidate,
    left_cand: LabelCandidate,
    scoring: &EndpointScoringContext<'_>,
    hard_obstacles: &[Aabb],
) -> (LabelCandidate, HorizontalLabelPlacement) {
    let candidates = [
        (right_cand, HorizontalLabelPlacement::Right),
        (left_cand, HorizontalLabelPlacement::Left),
    ];
    let mut best: Option<(LabelCandidate, HorizontalLabelPlacement, PointLabelScore)> = None;
    for (side_idx, (cand, side)) in candidates.into_iter().enumerate() {
        let score = PointLabelScore {
            viewport_overflow_area: cand.aabb.outside_area(scoring.viewport_aabb),
            hard_obstacle_overlap_area: compute_hard_overlap_area(cand.aabb, hard_obstacles),
            ref_line_crossings: count_vertical_ref_line_crossings(
                cand.aabb,
                scoring.in_range_ref_xs,
                scoring.ref_half_band,
            ),
            side_idx,
        };
        if best
            .as_ref()
            .is_none_or(|(_, _, b)| score.cmp_lex(b) == Ordering::Less)
        {
            best = Some((cand, side, score));
        }
    }
    match best {
        Some((cand, side, _)) => (cand, side),
        None => (right_cand, HorizontalLabelPlacement::Right),
    }
}

fn emit_endpoint_labels(
    ctx: &mut CartesianPlotContext<'_>,
    spec: &FootballFieldInput,
    prepared_ranges: &[PreparedRange],
    row_geoms: &[RowGeometry],
    label_slots: &[RowLabelSlot],
    premeasured_labels: &[PremeasuredLabel],
    bounds: HorizontalPlotBounds,
) -> Result<(Vec<PrimaryLabelEntry>, Vec<PrimaryBarLabelHost>), ChartError> {
    let mut label_boxes: Vec<PrimaryLabelEntry> = Vec::with_capacity(premeasured_labels.len());
    let mut label_hosts: Vec<PrimaryBarLabelHost> = Vec::with_capacity(premeasured_labels.len());
    if !spec.show_values {
        return Ok((label_boxes, label_hosts));
    }

    let mut in_range_ref_xs = Vec::new();
    for mark in &spec.marks {
        match mark {
            ChartMark::ReferenceLine(rl) => {
                let val = normalize_f64_zero(rl.value);
                if val >= bounds.d_min && val <= bounds.d_max {
                    in_range_ref_xs.push(f64::from(ctx.value_scale.map(val)?.get()));
                }
            }
            ChartMark::CategoryLine(_)
            | ChartMark::Band(_)
            | ChartMark::PointMarker(_)
            | ChartMark::Callout(_)
            | ChartMark::GrowthArrow(_)
            | ChartMark::LineOverlay(_) => {}
        }
    }
    let scoring = EndpointScoringContext {
        viewport_aabb: Aabb::from_viewport(ctx.resolved_viewport.viewport),
        in_range_ref_xs: &in_range_ref_xs,
        ref_half_band: ref_line_stroke_width_pt(ctx.resolved_viewport) * 0.5
            + REF_LINE_AVOID_PAD_PT,
        label_gap: bar_label_gap_pt(ctx.resolved_viewport),
    };

    let mut hard_obstacles = collect_hard_obstacles(ctx, &[], premeasured_labels.len());

    let family_refs: Vec<&str> = ctx.theme.font_families.iter().map(String::as_str).collect();
    let value_label_style = TextMeasureStyle {
        families: &family_refs,
        size: ctx.resolved_viewport.typography.value_size,
        weight: VALUE_LABEL_WEIGHT,
        italic: false,
        letter_spacing: Pt::ZERO,
        tnum: true,
    };

    for (range_index, ((range, geom), &slot)) in prepared_ranges
        .iter()
        .zip(row_geoms.iter())
        .zip(label_slots.iter())
        .enumerate()
    {
        let mut out_left = f64::from(
            ctx.value_scale
                .map(range.low.clamp(bounds.d_min, bounds.d_max))?
                .get(),
        );
        let mut out_right = f64::from(
            ctx.value_scale
                .map(range.high.clamp(bounds.d_min, bounds.d_max))?
                .get(),
        );
        if let Some((tl, tr)) = geom.tick_vis_x {
            out_left = out_left.min(tl);
            out_right = out_right.max(tr);
        }
        if let Some((dl, dr)) = geom.diamond_vis_x {
            out_left = out_left.min(dl);
            out_right = out_right.max(dr);
        }
        if let Some((dl, dr)) = geom.low_dot_vis_x {
            out_left = out_left.min(dl);
            out_right = out_right.max(dr);
        }
        if let Some((dl, dr)) = geom.high_dot_vis_x {
            out_left = out_left.min(dl);
            out_right = out_right.max(dr);
        }
        out_left = out_left.clamp(bounds.plot_left, bounds.plot_right);
        out_right = out_right.clamp(bounds.plot_left, bounds.plot_right);

        match slot {
            RowLabelSlot::Range { low_idx, high_idx } => {
                let low_measured = resolve_bar_label(
                    premeasured_labels.get(low_idx),
                    || {
                        format_bare_numeric_label(
                            range.low,
                            spec.value_fmt.as_ref(),
                            NumericSignMode::Standard,
                        )
                    },
                    ctx,
                    &value_label_style,
                )?;
                let high_measured = resolve_bar_label(
                    premeasured_labels.get(high_idx),
                    || {
                        format_bare_numeric_label(
                            range.high,
                            spec.value_fmt.as_ref(),
                            NumericSignMode::Standard,
                        )
                    },
                    ctx,
                    &value_label_style,
                )?;
                let low_block = low_measured.block;
                let low_metrics = low_block.single_line_box();
                let high_block = high_measured.block;
                let high_metrics = high_block.single_line_box();

                let low_out = make_label_candidate(
                    out_left - scoring.label_gap,
                    geom.bar_cy,
                    ChartTextAnchor::End,
                    ctx.theme.label_color,
                    low_metrics,
                )?;
                let high_out = make_label_candidate(
                    out_right + scoring.label_gap,
                    geom.bar_cy,
                    ChartTextAnchor::Start,
                    ctx.theme.label_color,
                    high_metrics,
                )?;

                let low_in = if let Some(vis_bar) = geom.low_vis_bar {
                    let inside_color = choose_contrasting_color(
                        range.low_color(),
                        ctx.theme.marker_halo_color,
                        ctx.theme.label_color,
                        ctx.theme.marker_halo_color,
                    );
                    let li = make_label_candidate(
                        vis_bar.left + scoring.label_gap,
                        geom.bar_cy,
                        ChartTextAnchor::Start,
                        inside_color,
                        low_metrics,
                    )?;
                    is_inside_label_feasible(
                        li.aabb,
                        vis_bar,
                        EndpointSide::Low,
                        scoring.label_gap,
                        geom.diamond_vis_x,
                    )
                    .then_some(li)
                } else {
                    None
                };

                let high_in = if let Some(vis_bar) = geom.high_vis_bar {
                    let inside_color = choose_contrasting_color(
                        range.high_color(),
                        ctx.theme.marker_halo_color,
                        ctx.theme.label_color,
                        ctx.theme.marker_halo_color,
                    );
                    let hi = make_label_candidate(
                        vis_bar.right - scoring.label_gap,
                        geom.bar_cy,
                        ChartTextAnchor::End,
                        inside_color,
                        high_metrics,
                    )?;
                    is_inside_label_feasible(
                        hi.aabb,
                        vis_bar,
                        EndpointSide::High,
                        scoring.label_gap,
                        geom.diamond_vis_x,
                    )
                    .then_some(hi)
                } else {
                    None
                };

                let chosen = choose_range_label_pair(
                    low_out,
                    high_out,
                    low_in,
                    high_in,
                    &scoring,
                    &hard_obstacles,
                );
                let low_host = match chosen.low_placement {
                    EndpointPlacement::In => PrimaryBarLabelHost::FixedInside {
                        own_rects: geom.low_obs,
                    },
                    EndpointPlacement::Out => PrimaryBarLabelHost::Relocatable(BarLabelHost {
                        bar_rect: BarHostRect::from_option(geom.low_vis_bar),
                        own_rects: geom.low_obs,
                        bar_color: range.low_color(),
                        placement: BarLabelPlacement::Horizontal {
                            placement: HorizontalLabelPlacement::Left,
                            y: geom.bar_cy,
                            inner_obstacle_x: geom.diamond_vis_x.or_else(|| {
                                (chosen.high_placement == EndpointPlacement::In)
                                    .then_some((chosen.high.aabb.left, chosen.high.aabb.right))
                            }),
                        },
                        metrics: low_block,
                        color: ctx.theme.label_color,
                    }),
                };
                let high_host = match chosen.high_placement {
                    EndpointPlacement::In => PrimaryBarLabelHost::FixedInside {
                        own_rects: geom.high_obs,
                    },
                    EndpointPlacement::Out => PrimaryBarLabelHost::Relocatable(BarLabelHost {
                        bar_rect: BarHostRect::from_option(geom.high_vis_bar),
                        own_rects: geom.high_obs,
                        bar_color: range.high_color(),
                        placement: BarLabelPlacement::Horizontal {
                            placement: HorizontalLabelPlacement::Right,
                            y: geom.bar_cy,
                            inner_obstacle_x: geom.diamond_vis_x.or_else(|| {
                                (chosen.low_placement == EndpointPlacement::In)
                                    .then_some((chosen.low.aabb.left, chosen.low.aabb.right))
                            }),
                        },
                        metrics: high_block,
                        color: ctx.theme.label_color,
                    }),
                };
                push_endpoint_text(
                    ctx,
                    low_measured,
                    chosen.low,
                    ChartTarget::Range { range_index },
                    &mut label_boxes,
                    &mut hard_obstacles,
                );
                label_hosts.push(low_host);
                push_endpoint_text(
                    ctx,
                    high_measured,
                    chosen.high,
                    ChartTarget::Range { range_index },
                    &mut label_boxes,
                    &mut hard_obstacles,
                );
                label_hosts.push(high_host);
            }
            RowLabelSlot::Point { low_idx } => {
                let measured = resolve_bar_label(
                    premeasured_labels.get(low_idx),
                    || {
                        format_bare_numeric_label(
                            range.low,
                            spec.value_fmt.as_ref(),
                            NumericSignMode::Standard,
                        )
                    },
                    ctx,
                    &value_label_style,
                )?;
                let block = measured.block;
                let metrics = block.single_line_box();
                let right_cand = make_label_candidate(
                    out_right + scoring.label_gap,
                    geom.bar_cy,
                    ChartTextAnchor::Start,
                    ctx.theme.label_color,
                    metrics,
                )?;
                let left_cand = make_label_candidate(
                    out_left - scoring.label_gap,
                    geom.bar_cy,
                    ChartTextAnchor::End,
                    ctx.theme.label_color,
                    metrics,
                )?;
                let (chosen, chosen_side) =
                    choose_point_label(right_cand, left_cand, &scoring, &hard_obstacles);
                push_endpoint_text(
                    ctx,
                    measured,
                    chosen,
                    ChartTarget::Range { range_index },
                    &mut label_boxes,
                    &mut hard_obstacles,
                );
                label_hosts.push(PrimaryBarLabelHost::Relocatable(BarLabelHost {
                    bar_rect: BarHostRect::Absent,
                    own_rects: geom.low_obs,
                    bar_color: range.point_tick_color(spec.midpoint_color, ctx.theme),
                    placement: BarLabelPlacement::Horizontal {
                        placement: chosen_side,
                        y: geom.bar_cy,
                        inner_obstacle_x: geom.diamond_vis_x,
                    },
                    metrics: block,
                    color: ctx.theme.label_color,
                }));
            }
        }
    }

    Ok((label_boxes, label_hosts))
}

/// Renders a horizontal `footballField` valuation range-bar chart at the resolved `viewport`.
pub fn render_football_field(
    spec: &FootballFieldInput,
    viewport: ChartViewport,
    theme: &ChartTheme,
    fonts: &dyn FontMeasurer,
) -> Result<ChartOutput, ChartError> {
    let PreparedFootballFieldRanges {
        categories,
        ranges: prepared_ranges,
        domain_values,
    } = prepare_ranges(&spec.mode, theme)?;
    match &spec.mode {
        FootballFieldMode::Uniform { range_label, .. } => {
            validate_optional_chart_text("range_label", range_label.as_deref())?;
        }
        FootballFieldMode::Diverging {
            low_label,
            high_label,
            ..
        } => {
            validate_optional_chart_text("low_label", low_label.as_deref())?;
            validate_optional_chart_text("high_label", high_label.as_deref())?;
        }
    }
    validate_optional_chart_text("midpoint_label", spec.midpoint_label.as_deref())?;
    validate_marks(
        &spec.marks,
        prepared_ranges.len(),
        ChartOrientation::Horizontal,
        None,
    )?;

    let extra_domain_values = if spec.x_lim.is_some() {
        Vec::new()
    } else {
        collect_mark_domain_values(&spec.marks)?
    };

    let resolved_vp = theme.resolve_viewport(viewport)?;

    let mut label_slots = Vec::with_capacity(if spec.show_values {
        prepared_ranges.len()
    } else {
        0
    });
    let mut total_labels = 0_usize;
    if spec.show_values {
        for range in &prepared_ranges {
            if range.low < range.high {
                label_slots.push(RowLabelSlot::Range {
                    low_idx: total_labels,
                    high_idx: total_labels + 1,
                });
                total_labels += 2;
            } else {
                label_slots.push(RowLabelSlot::Point {
                    low_idx: total_labels,
                });
                total_labels += 1;
            }
        }
    }

    let HorizontalLabelPads {
        left_pad,
        right_pad,
        labels: premeasured_labels,
        demands: _,
        missing_glyphs: mut premeasured_missing_glyphs,
    } = if spec.show_values {
        premeasure_horizontal_bar_labels(
            spec.x_lim,
            0.0,
            total_labels,
            resolved_vp,
            theme,
            fonts,
            |_| {
                let value_fmt = spec.value_fmt.as_ref();
                let ranges_ref = prepared_ranges.as_slice();
                ranges_ref.iter().flat_map(move |range| {
                    let first =
                        format_bare_numeric_label(range.low, value_fmt, NumericSignMode::Standard)
                            .map(|label| {
                                let placement = if range.low < range.high {
                                    HorizontalLabelPlacement::Left
                                } else {
                                    HorizontalLabelPlacement::Right
                                };
                                PremeasureHorizontalLabelEntry {
                                    label,
                                    anchor_val: range.low,
                                    placement,
                                    weight: VALUE_LABEL_WEIGHT,
                                }
                            });
                    let second = if range.low < range.high {
                        Some(
                            format_bare_numeric_label(
                                range.high,
                                value_fmt,
                                NumericSignMode::Standard,
                            )
                            .map(|label| {
                                PremeasureHorizontalLabelEntry {
                                    label,
                                    anchor_val: range.high,
                                    placement: HorizontalLabelPlacement::Right,
                                    weight: VALUE_LABEL_WEIGHT,
                                }
                            }),
                        )
                    } else {
                        None
                    };
                    std::iter::once(first).chain(second)
                })
            },
        )?
    } else {
        HorizontalLabelPads::default()
    };

    let preset_legend_entries = build_legend_entries(spec, &prepared_ranges, theme);
    let (legend_entries, legend_loc) = resolve_chart_legend(
        preset_legend_entries,
        &spec.marks,
        spec.legend_loc,
        PresetLegendDefault::ShowWhenNonEmpty,
        theme,
    );
    let domain_mode = spec.domain_mode.unwrap_or(ValueDomainMode::AutoFit);

    let mut frame_spec = CartesianFrameSpec {
        orientation: ChartOrientation::Horizontal,
        categories,
        domain_values,
        extra_domain_values,
        domain_mode,
        explicit_lim: spec.x_lim,
        band_padding: FOOTBALL_FIELD_BAND_PADDING,
        axis_label: spec.axis_label.clone(),
        value_fmt: spec.value_fmt.clone(),
        secondary_axis: None,
        forecast_start: None,
        forecast_tick_color: None,
        category_tick_step: None,
        legend_entries,
        legend_loc,
        legend_ncol: spec.legend_ncol,
        chrome: spec.chrome,
        top_pad: Pt::ZERO,
        bottom_pad: Pt::ZERO,
        right_pad,
        left_pad,
    };
    apply_growth_arrow_frame_pads(
        &mut frame_spec,
        &spec.marks,
        GrowthArrowPadOptions {
            primary_labels: GrowthArrowPrimaryLabels::ReservedOrAbsent,
            clustered_series_count: None,
        },
        resolved_vp,
        theme,
        fonts,
        &mut premeasured_missing_glyphs,
    )?;

    render_cartesian_frame_with_premeasured(
        &frame_spec,
        viewport,
        theme,
        fonts,
        &premeasured_missing_glyphs,
        ZeroBaselinePolicy::InDomainOnly,
        |ctx| {
            let bounds = HorizontalPlotBounds::from_context(ctx);
            let bar_h = ctx.category_scale.band_width();
            let mut series_obstacles = SeriesObstacles::default();

            let diamond_r_pt = resolve_midpoint_diamond_radius(ctx.resolved_viewport, bar_h)?;
            let row_geoms = match spec.style {
                FootballFieldStyle::Bar => {
                    let mut geoms = emit_range_bars(
                        ctx,
                        &prepared_ranges,
                        bounds,
                        bar_h,
                        spec.x_lim,
                        &mut series_obstacles,
                    )?;
                    let tick_policy = if diamond_r_pt.is_positive() {
                        PointTickPolicy::WithoutMidpointOnly
                    } else {
                        PointTickPolicy::IncludeOmittedMidpoints
                    };
                    emit_point_ticks(
                        ctx,
                        &prepared_ranges,
                        &mut geoms,
                        bounds,
                        tick_policy,
                        spec.midpoint_color,
                        &mut series_obstacles,
                    )?;
                    emit_midpoint_diamonds(
                        ctx,
                        &prepared_ranges,
                        &mut geoms,
                        bounds,
                        MidpointDiamondConfig {
                            style: spec.style,
                            diamond_r_pt,
                            explicit_color: spec.midpoint_color,
                        },
                        &mut series_obstacles,
                    )?;
                    geoms
                }
                FootballFieldStyle::Dumbbell => {
                    let mut geoms = emit_dumbbell_stems(
                        ctx,
                        &prepared_ranges,
                        bounds,
                        spec.x_lim,
                        &mut series_obstacles,
                    )?;
                    emit_midpoint_diamonds(
                        ctx,
                        &prepared_ranges,
                        &mut geoms,
                        bounds,
                        MidpointDiamondConfig {
                            style: spec.style,
                            diamond_r_pt,
                            explicit_color: spec.midpoint_color,
                        },
                        &mut series_obstacles,
                    )?;
                    let dot_r_pt = resolve_stem_dot_radius(
                        ctx.resolved_viewport,
                        bar_h,
                        "dumbbell.dot_radius",
                    )?;
                    emit_dumbbell_dots(
                        ctx,
                        &prepared_ranges,
                        &mut geoms,
                        bounds,
                        dot_r_pt,
                        spec.midpoint_color,
                        &mut series_obstacles,
                    )?;
                    geoms
                }
            };
            let (mut label_boxes, label_hosts) = emit_endpoint_labels(
                ctx,
                spec,
                &prepared_ranges,
                &row_geoms,
                &label_slots,
                &premeasured_labels,
                bounds,
            )?;

            let collision_prefix = if spec.show_values {
                "chart value labels overlap"
            } else {
                "chart labels overlap"
            };
            finalize_overlay_marks_and_collisions(
                ctx,
                &spec.marks,
                AxisLimitKind::from_explicit(spec.x_lim),
                collision_prefix,
                &mut label_boxes,
                &series_obstacles,
                PrimaryOverlayContext {
                    bar_label_hosts: spec.show_values.then_some(label_hosts.as_slice()),
                    ..PrimaryOverlayContext::default()
                },
            )
        },
    )
}
