//! Pass 1 validation and lowering for `ChartThemeSpec` and `ChartNodeSpec`.

mod common;
mod horizontal;
mod marks;
mod polar;
mod sankey;
mod theme;
mod treemap;
mod vertical;
mod xy;

use std::num::NonZeroUsize;

use self::horizontal::{
    validate_football_field, validate_grouped_horizontal_bars, validate_horizontal_bars,
    validate_stacked_horizontal_bars,
};
use self::polar::{validate_donut, validate_pie};
use self::sankey::validate_sankey;
pub(super) use self::theme::validate_chart_theme;
use self::treemap::{validate_grouped_treemap, validate_treemap};
use self::vertical::{
    validate_grouped_bars, validate_multi_scenario_lines, validate_stacked_area,
    validate_stacked_timeline_bars, validate_timeline_bars, validate_variance_bridge,
};
use self::xy::{validate_bubble, validate_scatter, validate_xy_lines};
use crate::charts::{
    CartesianChrome, ChartCompactThresholds, ChartLineWidths, ChartMinPlotSize, ChartTypography,
    ValueDomainMode, ValueLabelMode, XyChrome,
};
use crate::compiler::ingest::validate::{ActiveTheme, validate_optional_label};
use crate::error::F10Error;
use crate::format::ValueFormatSpec;
use crate::spec::{
    BarColorMode, BarStyle, BridgeStepKind, BubbleSizeLegendLoc, BubbleSizeLegendStyle,
    CalloutLeaderStyle, CalloutPointer, CalloutStyle, CategoryLinePosition, ChartLegendLoc,
    ChartMarkerShape, ChartNodeSpec, ChartSpec, ColorSpec, EndLabelMode, FontRoleId,
    FootballFieldStyle, GrowthArrowStyle, LineGapMode, LineInterpolation, MarkLabelPlacement,
    MarkerPlacement, NumericScaleKind, PieLegendLoc, SankeyLinkColorMode, SankeyNodeLabelMode,
    SegmentLabelMode, SeriesEmphasis, SeriesMarker, SliceLabelMode, SliceLabelPlacement, StackMode,
    StrokeStyle, TreemapLabelMode, TreemapLegendLoc, TreemapPercentBase, TreemapSort,
    TreemapTiling, XyAxis,
};

/// Validated Pass 1 chart theme (`ThemeSpec.chart`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ValidatedChartTheme {
    pub font_role: FontRoleId,
    pub series: Vec<ColorSpec>,
    pub actual_color: ColorSpec,
    pub forecast_color: ColorSpec,
    pub positive_color: ColorSpec,
    pub negative_color: ColorSpec,
    pub muted_bar_color: ColorSpec,
    pub axis_color: ColorSpec,
    pub grid_color: ColorSpec,
    pub label_color: ColorSpec,
    pub muted_label_color: ColorSpec,
    pub forecast_zone_fill: ColorSpec,
    pub legend_card_fill: ColorSpec,
    pub legend_card_border: ColorSpec,
    pub callout_fill: ColorSpec,
    pub reference_line_color: ColorSpec,
    pub marker_halo_color: ColorSpec,
    pub compact_thresholds: ChartCompactThresholds,
    pub min_plot_size: ChartMinPlotSize,
    pub typography: ChartTypography,
    pub line_widths: ChartLineWidths,
}

/// Validated Pass 1 value-axis reference-line overlay mark (horizontal on vertical charts,
/// vertical on horizontal charts).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ValidatedReferenceLineMark {
    pub value: f64,
    pub label: Option<String>,
    pub label_placement: Option<MarkLabelPlacement>,
    pub color: Option<ColorSpec>,
    pub line_style: Option<StrokeStyle>,
}

/// Validated Pass 1 category-axis reference-line overlay mark (vertical on vertical charts,
/// horizontal on horizontal charts).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ValidatedCategoryLineMark {
    pub category_index: usize,
    pub position: CategoryLinePosition,
    pub label: Option<String>,
    pub label_placement: Option<MarkLabelPlacement>,
    pub color: Option<ColorSpec>,
    pub line_style: Option<StrokeStyle>,
}

/// Validated Pass 1 span covered by a `band` overlay mark.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum ValidatedBandSpan {
    Value {
        start: f64,
        end: f64,
    },
    Category {
        start_index: usize,
        end_index: usize,
    },
}

/// Validated Pass 1 shaded `band` overlay mark.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ValidatedBandMark {
    pub span: ValidatedBandSpan,
    pub label: Option<String>,
    pub label_placement: Option<MarkLabelPlacement>,
    pub color: Option<ColorSpec>,
    pub opacity: Option<f32>,
    pub edge_style: Option<StrokeStyle>,
}

/// Validated Pass 1 standalone `pointMarker` overlay mark.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ValidatedPointMarkerMark {
    pub category_index: usize,
    pub value: f64,
    pub shape: Option<ChartMarkerShape>,
    pub label: Option<String>,
    pub label_placement: Option<MarkLabelPlacement>,
    pub color: Option<ColorSpec>,
}

/// Validated Pass 1 targeted point callout overlay mark.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ValidatedCalloutMark {
    pub category_index: usize,
    pub value: f64,
    pub text: String,
    pub color: Option<ColorSpec>,
    pub style: CalloutStyle,
    pub leader_style: CalloutLeaderStyle,
    pub pointer: CalloutPointer,
}

/// Validated Pass 1 stepped `growthArrow` overlay mark.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ValidatedGrowthArrowMark {
    pub start_index: usize,
    pub end_index: usize,
    pub start_series_index: Option<usize>,
    pub end_series_index: Option<usize>,
    pub start_value: f64,
    pub end_value: f64,
    pub label: String,
    pub color: Option<ColorSpec>,
    pub style: GrowthArrowStyle,
}

/// Validated Pass 1 axis binding for a `lineOverlay` mark.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum ValidatedLineOverlayAxis {
    Primary,
    Secondary {
        axis_label: Option<String>,
        value_fmt: Option<ValueFormatSpec>,
        y_lim: Option<(f64, f64)>,
        domain_mode: Option<ValueDomainMode>,
    },
}

/// Validated Pass 1 sparse `lineOverlay` mark.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ValidatedLineOverlayMark {
    pub values: Vec<Option<f64>>,
    pub axis: ValidatedLineOverlayAxis,
    pub label: Option<String>,
    pub color: Option<ColorSpec>,
    pub line_style: Option<StrokeStyle>,
    pub marker: SeriesMarker,
    pub emphasis: SeriesEmphasis,
    pub marker_placement: Option<MarkerPlacement>,
    pub interpolation: LineInterpolation,
    pub show_values: bool,
}

/// Validated Pass 1 Cartesian overlay mark.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum ValidatedChartMark {
    ReferenceLine(ValidatedReferenceLineMark),
    CategoryLine(ValidatedCategoryLineMark),
    Band(ValidatedBandMark),
    PointMarker(ValidatedPointMarkerMark),
    Callout(ValidatedCalloutMark),
    GrowthArrow(ValidatedGrowthArrowMark),
    LineOverlay(ValidatedLineOverlayMark),
}

/// Validated Pass 1 dense area series inside `ValidatedStackedArea`.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ValidatedAreaSeries {
    pub name: String,
    pub values: Vec<f64>,
    pub color: Option<ColorSpec>,
}

/// Validated Pass 1 dense bar series inside `ValidatedStackedTimelineBars`,
/// `ValidatedStackedHorizontalBars`, `ValidatedGroupedBars`, and `ValidatedGroupedHorizontalBars`.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ValidatedBarSeries {
    pub name: String,
    pub values: Vec<f64>,
    pub color: Option<ColorSpec>,
    pub value_labels: Option<Vec<Option<String>>>,
}

/// Validated Pass 1 sparse line series inside `ValidatedMultiScenarioLines`.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ValidatedLineSeries {
    pub name: String,
    pub values: Vec<Option<f64>>,
    pub color: Option<ColorSpec>,
    pub line_style: Option<StrokeStyle>,
    pub marker: SeriesMarker,
    pub emphasis: SeriesEmphasis,
    pub marker_placement: Option<MarkerPlacement>,
}

/// Validated Pass 1 highlight group inside `ValidatedTimelineBars`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ValidatedBarHighlight {
    pub indices: Vec<usize>,
    pub color: ColorSpec,
    pub label: Option<String>,
}

/// Validated Pass 1 `timelineBars` preset specification.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ValidatedTimelineBars {
    pub categories: Vec<String>,
    pub values: Vec<f64>,
    pub style: BarStyle,
    pub forecast_start: Option<usize>,
    pub actual_color: Option<ColorSpec>,
    pub forecast_color: Option<ColorSpec>,
    pub actual_label: Option<String>,
    pub forecast_label: Option<String>,
    pub highlights: Vec<ValidatedBarHighlight>,
    pub axis_label: Option<String>,
    pub value_fmt: Option<ValueFormatSpec>,
    pub y_lim: Option<(f64, f64)>,
    pub value_label_mode: ValueLabelMode,
    pub value_labels: Option<Vec<Option<String>>>,
    pub category_tick_step: Option<NonZeroUsize>,
    pub legend_loc: Option<ChartLegendLoc>,
    pub legend_ncol: Option<NonZeroUsize>,
    pub chrome: CartesianChrome,
    pub marks: Vec<ValidatedChartMark>,
}

/// Validated Pass 1 `stackedTimelineBars` preset specification.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ValidatedStackedTimelineBars {
    pub categories: Vec<String>,
    pub series: Vec<ValidatedBarSeries>,
    pub forecast_start: Option<usize>,
    pub axis_label: Option<String>,
    pub value_fmt: Option<ValueFormatSpec>,
    pub y_lim: Option<(f64, f64)>,
    pub show_totals: bool,
    pub total_labels: Option<Vec<Option<String>>>,
    pub segment_labels: SegmentLabelMode,
    pub end_labels: EndLabelMode,
    pub category_tick_step: Option<NonZeroUsize>,
    pub legend_loc: Option<ChartLegendLoc>,
    pub legend_ncol: Option<NonZeroUsize>,
    pub chrome: CartesianChrome,
    pub marks: Vec<ValidatedChartMark>,
}

/// Validated Pass 1 `groupedBars` preset specification.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ValidatedGroupedBars {
    pub categories: Vec<String>,
    pub series: Vec<ValidatedBarSeries>,
    pub axis_label: Option<String>,
    pub value_fmt: Option<ValueFormatSpec>,
    pub y_lim: Option<(f64, f64)>,
    pub value_label_mode: ValueLabelMode,
    pub category_tick_step: Option<NonZeroUsize>,
    pub legend_loc: Option<ChartLegendLoc>,
    pub legend_ncol: Option<NonZeroUsize>,
    pub chrome: CartesianChrome,
    pub marks: Vec<ValidatedChartMark>,
}

/// Validated Pass 1 `multiScenarioLines` preset specification.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ValidatedMultiScenarioLines {
    pub categories: Vec<String>,
    pub series: Vec<ValidatedLineSeries>,
    pub forecast_start: Option<usize>,
    pub axis_label: Option<String>,
    pub value_fmt: Option<ValueFormatSpec>,
    pub y_lim: Option<(f64, f64)>,
    pub domain_mode: Option<ValueDomainMode>,
    pub gap_mode: LineGapMode,
    pub interpolation: LineInterpolation,
    pub end_labels: EndLabelMode,
    pub category_tick_step: Option<NonZeroUsize>,
    pub legend_loc: Option<ChartLegendLoc>,
    pub legend_ncol: Option<NonZeroUsize>,
    pub chrome: CartesianChrome,
    pub marks: Vec<ValidatedChartMark>,
}

/// Validated Pass 1 `stackedArea` preset specification.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ValidatedStackedArea {
    pub categories: Vec<String>,
    pub series: Vec<ValidatedAreaSeries>,
    pub forecast_start: Option<usize>,
    pub axis_label: Option<String>,
    pub value_fmt: Option<ValueFormatSpec>,
    pub y_lim: Option<(f64, f64)>,
    pub fill_opacity: Option<f32>,
    pub stack_mode: StackMode,
    pub end_labels: EndLabelMode,
    pub category_tick_step: Option<NonZeroUsize>,
    pub legend_loc: Option<ChartLegendLoc>,
    pub legend_ncol: Option<NonZeroUsize>,
    pub chrome: CartesianChrome,
    pub marks: Vec<ValidatedChartMark>,
}

/// Validated Pass 1 step inside `ValidatedVarianceBridge`.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ValidatedVarianceBridgeStep {
    pub label: String,
    pub kind: BridgeStepKind,
    pub value: f64,
    pub color: Option<ColorSpec>,
    pub value_label: Option<String>,
}

/// Validated Pass 1 `varianceBridge` preset specification.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ValidatedVarianceBridge {
    pub steps: Vec<ValidatedVarianceBridgeStep>,
    pub total_color: Option<ColorSpec>,
    pub positive_color: Option<ColorSpec>,
    pub negative_color: Option<ColorSpec>,
    pub total_label: Option<String>,
    pub positive_label: Option<String>,
    pub negative_label: Option<String>,
    pub axis_label: Option<String>,
    pub value_fmt: Option<ValueFormatSpec>,
    pub y_lim: Option<(f64, f64)>,
    pub value_label_mode: ValueLabelMode,
    pub category_tick_step: Option<NonZeroUsize>,
    pub legend_loc: Option<ChartLegendLoc>,
    pub legend_ncol: Option<NonZeroUsize>,
    pub chrome: CartesianChrome,
    pub marks: Vec<ValidatedChartMark>,
}

/// Validated Pass 1 `horizontalBars` preset specification.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ValidatedHorizontalBars {
    pub categories: Vec<String>,
    pub values: Vec<f64>,
    pub style: BarStyle,
    pub color_mode: BarColorMode,
    pub highlight_index: Option<usize>,
    pub bar_color: Option<ColorSpec>,
    pub positive_color: Option<ColorSpec>,
    pub negative_color: Option<ColorSpec>,
    pub highlight_color: Option<ColorSpec>,
    pub bar_label: Option<String>,
    pub positive_label: Option<String>,
    pub negative_label: Option<String>,
    pub highlight_label: Option<String>,
    pub axis_label: Option<String>,
    pub value_fmt: Option<ValueFormatSpec>,
    pub x_lim: Option<(f64, f64)>,
    pub value_label_mode: ValueLabelMode,
    pub value_labels: Option<Vec<Option<String>>>,
    pub legend_loc: Option<ChartLegendLoc>,
    pub legend_ncol: Option<NonZeroUsize>,
    pub chrome: CartesianChrome,
    pub marks: Vec<ValidatedChartMark>,
}

/// Validated Pass 1 `groupedHorizontalBars` preset specification.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ValidatedGroupedHorizontalBars {
    pub categories: Vec<String>,
    pub series: Vec<ValidatedBarSeries>,
    pub axis_label: Option<String>,
    pub value_fmt: Option<ValueFormatSpec>,
    pub x_lim: Option<(f64, f64)>,
    pub value_label_mode: ValueLabelMode,
    pub legend_loc: Option<ChartLegendLoc>,
    pub legend_ncol: Option<NonZeroUsize>,
    pub chrome: CartesianChrome,
    pub marks: Vec<ValidatedChartMark>,
}

/// Validated Pass 1 `stackedHorizontalBars` preset specification.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ValidatedStackedHorizontalBars {
    pub categories: Vec<String>,
    pub series: Vec<ValidatedBarSeries>,
    pub axis_label: Option<String>,
    pub value_fmt: Option<ValueFormatSpec>,
    pub x_lim: Option<(f64, f64)>,
    pub show_totals: bool,
    pub total_labels: Option<Vec<Option<String>>>,
    pub segment_labels: SegmentLabelMode,
    pub legend_loc: Option<ChartLegendLoc>,
    pub legend_ncol: Option<NonZeroUsize>,
    pub chrome: CartesianChrome,
    pub marks: Vec<ValidatedChartMark>,
}

/// Validated Pass 1 range row inside `ValidatedFootballFieldMode::Uniform`.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ValidatedFootballFieldRange {
    pub label: String,
    pub low: f64,
    pub high: f64,
    pub midpoint: Option<f64>,
    pub color: Option<ColorSpec>,
}

/// Validated Pass 1 range row inside `ValidatedFootballFieldMode::Diverging`.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ValidatedDivergingFootballFieldRange {
    pub label: String,
    pub low: f64,
    pub high: f64,
    pub midpoint: f64,
    pub low_color: Option<ColorSpec>,
    pub high_color: Option<ColorSpec>,
}

/// Validated Pass 1 color-mode-specific payload for `ValidatedFootballField`.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum ValidatedFootballFieldMode {
    Uniform {
        ranges: Vec<ValidatedFootballFieldRange>,
        bar_color: Option<ColorSpec>,
        range_label: Option<String>,
    },
    Diverging {
        ranges: Vec<ValidatedDivergingFootballFieldRange>,
        low_color: Option<ColorSpec>,
        high_color: Option<ColorSpec>,
        low_label: Option<String>,
        high_label: Option<String>,
    },
}

/// Validated Pass 1 `footballField` preset specification.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ValidatedFootballField {
    pub style: FootballFieldStyle,
    pub mode: ValidatedFootballFieldMode,
    pub midpoint_color: Option<ColorSpec>,
    pub midpoint_label: Option<String>,
    pub axis_label: Option<String>,
    pub value_fmt: Option<ValueFormatSpec>,
    pub x_lim: Option<(f64, f64)>,
    pub domain_mode: Option<ValueDomainMode>,
    pub show_values: bool,
    pub legend_loc: Option<ChartLegendLoc>,
    pub legend_ncol: Option<NonZeroUsize>,
    pub chrome: CartesianChrome,
    pub marks: Vec<ValidatedChartMark>,
}

/// Validated Pass 1 span covered by an XY `band` overlay mark.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum ValidatedXyBandSpan {
    X { start: f64, end: f64 },
    Y { start: f64, end: f64 },
}

/// Validated Pass 1 numeric-axis XY `referenceLine` overlay mark.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ValidatedXyReferenceLineMark {
    pub axis: XyAxis,
    pub value: f64,
    pub label: Option<String>,
    pub label_placement: Option<MarkLabelPlacement>,
    pub color: Option<ColorSpec>,
    pub line_style: Option<StrokeStyle>,
}

/// Validated Pass 1 shaded XY `band` overlay mark.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ValidatedXyBandMark {
    pub span: ValidatedXyBandSpan,
    pub label: Option<String>,
    pub label_placement: Option<MarkLabelPlacement>,
    pub color: Option<ColorSpec>,
    pub opacity: Option<f32>,
    pub edge_style: Option<StrokeStyle>,
}

/// Validated Pass 1 XY `pointMarker` overlay mark.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ValidatedXyPointMarkerMark {
    pub x: f64,
    pub y: f64,
    pub shape: Option<ChartMarkerShape>,
    pub label: Option<String>,
    pub label_placement: Option<MarkLabelPlacement>,
    pub color: Option<ColorSpec>,
}

/// Validated Pass 1 XY `callout` overlay mark.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ValidatedXyCalloutMark {
    pub x: f64,
    pub y: f64,
    pub text: String,
    pub color: Option<ColorSpec>,
    pub style: CalloutStyle,
    pub leader_style: CalloutLeaderStyle,
    pub pointer: CalloutPointer,
}

/// Validated Pass 1 dual-linear XY overlay mark union.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum ValidatedXyChartMark {
    ReferenceLine(ValidatedXyReferenceLineMark),
    Band(ValidatedXyBandMark),
    PointMarker(ValidatedXyPointMarkerMark),
    Callout(ValidatedXyCalloutMark),
}

/// Validated Pass 1 `(x, y)` datum inside `ValidatedScatterSeries`.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ValidatedScatterPoint {
    pub x: f64,
    pub y: f64,
    pub label: Option<String>,
}

/// Validated Pass 1 series inside `ValidatedScatter`.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ValidatedScatterSeries {
    pub name: String,
    pub points: Vec<ValidatedScatterPoint>,
    pub color: Option<ColorSpec>,
    pub shape: Option<ChartMarkerShape>,
}

/// Validated Pass 1 `scatter` preset specification.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ValidatedScatter {
    pub series: Vec<ValidatedScatterSeries>,
    pub x_axis_label: Option<String>,
    pub y_axis_label: Option<String>,
    pub x_value_fmt: Option<ValueFormatSpec>,
    pub y_value_fmt: Option<ValueFormatSpec>,
    pub x_lim: Option<(f64, f64)>,
    pub y_lim: Option<(f64, f64)>,
    pub x_domain_mode: Option<ValueDomainMode>,
    pub y_domain_mode: Option<ValueDomainMode>,
    pub x_scale: NumericScaleKind,
    pub y_scale: NumericScaleKind,
    pub legend_loc: Option<ChartLegendLoc>,
    pub legend_ncol: Option<NonZeroUsize>,
    pub chrome: XyChrome,
    pub marks: Vec<ValidatedXyChartMark>,
}

/// Validated Pass 1 `(x, y, size)` datum inside `ValidatedBubbleSeries`.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ValidatedBubblePoint {
    pub x: f64,
    pub y: f64,
    pub size: f64,
    pub label: Option<String>,
}

/// Validated Pass 1 series inside `ValidatedBubble`.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ValidatedBubbleSeries {
    pub name: String,
    pub points: Vec<ValidatedBubblePoint>,
    pub color: Option<ColorSpec>,
}

/// Validated Pass 1 `bubble` preset specification.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ValidatedBubble {
    pub series: Vec<ValidatedBubbleSeries>,
    pub x_axis_label: Option<String>,
    pub y_axis_label: Option<String>,
    pub x_value_fmt: Option<ValueFormatSpec>,
    pub y_value_fmt: Option<ValueFormatSpec>,
    pub x_lim: Option<(f64, f64)>,
    pub y_lim: Option<(f64, f64)>,
    pub x_domain_mode: Option<ValueDomainMode>,
    pub y_domain_mode: Option<ValueDomainMode>,
    pub x_scale: NumericScaleKind,
    pub y_scale: NumericScaleKind,
    pub size_label: Option<String>,
    pub size_fmt: Option<ValueFormatSpec>,
    pub size_max: Option<f64>,
    pub size_legend_loc: Option<BubbleSizeLegendLoc>,
    pub size_legend_style: Option<BubbleSizeLegendStyle>,
    pub fill_opacity: Option<f32>,
    pub legend_loc: Option<ChartLegendLoc>,
    pub legend_ncol: Option<NonZeroUsize>,
    pub chrome: XyChrome,
    pub marks: Vec<ValidatedXyChartMark>,
}

/// Validated Pass 1 `(x, y)` datum inside `ValidatedXyLineSeries`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct ValidatedXyLinePoint {
    pub x: f64,
    pub y: f64,
}

/// Validated Pass 1 numeric-X line series inside `ValidatedXyLines`.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ValidatedXyLineSeries {
    pub name: String,
    pub points: Vec<ValidatedXyLinePoint>,
    pub color: Option<ColorSpec>,
    pub line_style: Option<StrokeStyle>,
    pub marker: SeriesMarker,
    pub emphasis: SeriesEmphasis,
    pub marker_placement: Option<MarkerPlacement>,
}

/// Validated Pass 1 `xyLines` preset specification.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ValidatedXyLines {
    pub series: Vec<ValidatedXyLineSeries>,
    pub x_axis_label: Option<String>,
    pub y_axis_label: Option<String>,
    pub x_value_fmt: Option<ValueFormatSpec>,
    pub y_value_fmt: Option<ValueFormatSpec>,
    pub x_lim: Option<(f64, f64)>,
    pub y_lim: Option<(f64, f64)>,
    pub x_domain_mode: Option<ValueDomainMode>,
    pub y_domain_mode: Option<ValueDomainMode>,
    pub x_scale: NumericScaleKind,
    pub y_scale: NumericScaleKind,
    pub interpolation: LineInterpolation,
    pub end_labels: EndLabelMode,
    pub legend_loc: Option<ChartLegendLoc>,
    pub legend_ncol: Option<NonZeroUsize>,
    pub chrome: XyChrome,
    pub marks: Vec<ValidatedXyChartMark>,
}

/// Validated Pass 1 slice inside `ValidatedPie` and `ValidatedDonut`.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ValidatedPieSlice {
    pub label: String,
    pub value: f64,
    pub color: Option<ColorSpec>,
}

/// Validated Pass 1 `pie` preset specification.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ValidatedPie {
    pub slices: Vec<ValidatedPieSlice>,
    pub value_fmt: Option<ValueFormatSpec>,
    pub percent_fmt: Option<ValueFormatSpec>,
    pub slice_labels: SliceLabelMode,
    pub label_placement: SliceLabelPlacement,
    pub legend_loc: Option<PieLegendLoc>,
    pub legend_ncol: Option<NonZeroUsize>,
}

/// Validated Pass 1 `donut` preset specification.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ValidatedDonut {
    pub slices: Vec<ValidatedPieSlice>,
    pub inner_radius_ratio: Option<f32>,
    pub center_value: Option<String>,
    pub center_label: Option<String>,
    pub value_fmt: Option<ValueFormatSpec>,
    pub percent_fmt: Option<ValueFormatSpec>,
    pub slice_labels: SliceLabelMode,
    pub label_placement: SliceLabelPlacement,
    pub legend_loc: Option<PieLegendLoc>,
    pub legend_ncol: Option<NonZeroUsize>,
}

/// Validated Pass 1 node inside `ValidatedSankeyStage`.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ValidatedSankeyNode {
    pub id: String,
    pub label: String,
    pub color: Option<ColorSpec>,
    pub value: Option<f64>,
}

/// Validated Pass 1 stage column inside `ValidatedSankey`.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ValidatedSankeyStage {
    pub label: Option<String>,
    pub nodes: Vec<ValidatedSankeyNode>,
}

/// Validated Pass 1 flow link inside `ValidatedSankey`.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ValidatedSankeyLink {
    pub source: String,
    pub target: String,
    pub value: f64,
    pub color: Option<ColorSpec>,
}

/// Validated Pass 1 `sankey` preset specification.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ValidatedSankey {
    pub stages: Vec<ValidatedSankeyStage>,
    pub links: Vec<ValidatedSankeyLink>,
    pub value_fmt: Option<ValueFormatSpec>,
    pub percent_fmt: Option<ValueFormatSpec>,
    pub node_labels: SankeyNodeLabelMode,
    pub link_color_mode: SankeyLinkColorMode,
    pub fill_opacity: Option<f32>,
}

/// Validated Pass 1 item inside `ValidatedTreemap` and `ValidatedTreemapGroup`.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ValidatedTreemapItem {
    pub label: String,
    pub value: f64,
    pub color: Option<ColorSpec>,
}

/// Validated Pass 1 group inside `ValidatedGroupedTreemap`.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ValidatedTreemapGroup {
    pub label: String,
    pub items: Vec<ValidatedTreemapItem>,
    pub color: Option<ColorSpec>,
}

/// Validated Pass 1 `treemap` preset specification.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ValidatedTreemap {
    pub items: Vec<ValidatedTreemapItem>,
    pub sort: TreemapSort,
    pub value_fmt: Option<ValueFormatSpec>,
    pub percent_fmt: Option<ValueFormatSpec>,
    pub tile_labels: TreemapLabelMode,
    pub legend_loc: Option<TreemapLegendLoc>,
    pub legend_ncol: Option<NonZeroUsize>,
}

/// Validated Pass 1 `groupedTreemap` preset specification.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ValidatedGroupedTreemap {
    pub groups: Vec<ValidatedTreemapGroup>,
    pub tiling: TreemapTiling,
    pub sort: TreemapSort,
    pub value_fmt: Option<ValueFormatSpec>,
    pub percent_fmt: Option<ValueFormatSpec>,
    pub tile_labels: TreemapLabelMode,
    pub tile_percent_base: TreemapPercentBase,
    pub group_labels: TreemapLabelMode,
    pub show_group_totals: bool,
    pub legend_loc: Option<TreemapLegendLoc>,
    pub legend_ncol: Option<NonZeroUsize>,
}

/// Validated Pass 1 chart preset union.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum ValidatedChartSpec {
    TimelineBars(ValidatedTimelineBars),
    StackedTimelineBars(ValidatedStackedTimelineBars),
    GroupedBars(ValidatedGroupedBars),
    MultiScenarioLines(ValidatedMultiScenarioLines),
    StackedArea(ValidatedStackedArea),
    VarianceBridge(ValidatedVarianceBridge),
    HorizontalBars(ValidatedHorizontalBars),
    GroupedHorizontalBars(ValidatedGroupedHorizontalBars),
    StackedHorizontalBars(ValidatedStackedHorizontalBars),
    FootballField(ValidatedFootballField),
    Scatter(ValidatedScatter),
    Bubble(ValidatedBubble),
    XyLines(ValidatedXyLines),
    Pie(ValidatedPie),
    Donut(ValidatedDonut),
    Sankey(ValidatedSankey),
    Treemap(ValidatedTreemap),
    GroupedTreemap(ValidatedGroupedTreemap),
}

/// Validated Pass 1 `chart` leaf node payload.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ValidatedChart {
    pub spec: ValidatedChartSpec,
}

/// Validates a canonical `ChartNodeSpec` under its lexical `active_theme`.
pub(super) fn validate_chart(
    node: &ChartNodeSpec,
    ast_path: &str,
    active_theme: ActiveTheme<'_>,
) -> Result<(Option<String>, ValidatedChart), F10Error> {
    let label = validate_optional_label(node.label.as_deref(), ast_path)?;

    if active_theme.theme.chart.is_none() {
        return Err(F10Error::MissingChartTheme {
            ast_path: ast_path.to_owned(),
            theme: active_theme.id.as_str().to_owned(),
        });
    }

    let spec_path = format!("{ast_path}.spec");
    let spec = match &node.spec {
        ChartSpec::TimelineBars(tb) => {
            ValidatedChartSpec::TimelineBars(validate_timeline_bars(tb, &spec_path, active_theme)?)
        }
        ChartSpec::StackedTimelineBars(stb) => ValidatedChartSpec::StackedTimelineBars(
            validate_stacked_timeline_bars(stb, &spec_path, active_theme)?,
        ),
        ChartSpec::GroupedBars(gb) => {
            ValidatedChartSpec::GroupedBars(validate_grouped_bars(gb, &spec_path, active_theme)?)
        }
        ChartSpec::MultiScenarioLines(msl) => ValidatedChartSpec::MultiScenarioLines(
            validate_multi_scenario_lines(msl, &spec_path, active_theme)?,
        ),
        ChartSpec::StackedArea(sa) => {
            ValidatedChartSpec::StackedArea(validate_stacked_area(sa, &spec_path, active_theme)?)
        }
        ChartSpec::VarianceBridge(vb) => ValidatedChartSpec::VarianceBridge(
            validate_variance_bridge(vb, &spec_path, active_theme)?,
        ),
        ChartSpec::HorizontalBars(hb) => ValidatedChartSpec::HorizontalBars(
            validate_horizontal_bars(hb, &spec_path, active_theme)?,
        ),
        ChartSpec::GroupedHorizontalBars(ghb) => ValidatedChartSpec::GroupedHorizontalBars(
            validate_grouped_horizontal_bars(ghb, &spec_path, active_theme)?,
        ),
        ChartSpec::StackedHorizontalBars(shb) => ValidatedChartSpec::StackedHorizontalBars(
            validate_stacked_horizontal_bars(shb, &spec_path, active_theme)?,
        ),
        ChartSpec::FootballField(ff) => ValidatedChartSpec::FootballField(validate_football_field(
            ff,
            &spec_path,
            active_theme,
        )?),
        ChartSpec::Scatter(sc) => {
            ValidatedChartSpec::Scatter(validate_scatter(sc, &spec_path, active_theme)?)
        }
        ChartSpec::Bubble(bb) => {
            ValidatedChartSpec::Bubble(validate_bubble(bb, &spec_path, active_theme)?)
        }
        ChartSpec::XyLines(xl) => {
            ValidatedChartSpec::XyLines(validate_xy_lines(xl, &spec_path, active_theme)?)
        }
        ChartSpec::Pie(pie) => {
            ValidatedChartSpec::Pie(validate_pie(pie, &spec_path, active_theme)?)
        }
        ChartSpec::Donut(donut) => {
            ValidatedChartSpec::Donut(validate_donut(donut, &spec_path, active_theme)?)
        }
        ChartSpec::Sankey(sankey) => {
            ValidatedChartSpec::Sankey(validate_sankey(sankey, &spec_path, active_theme)?)
        }
        ChartSpec::Treemap(tm) => {
            ValidatedChartSpec::Treemap(validate_treemap(tm, &spec_path, active_theme)?)
        }
        ChartSpec::GroupedTreemap(gtm) => ValidatedChartSpec::GroupedTreemap(
            validate_grouped_treemap(gtm, &spec_path, active_theme)?,
        ),
    };

    Ok((label, ValidatedChart { spec }))
}
