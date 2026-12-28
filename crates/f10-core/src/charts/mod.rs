//! Grid-decoupled, backend-neutral `1pt = 1pt` chart engine (`ChartScene` & Cartesian framing).
//!
//! Strictly decoupled from `crate::compiler::*`, `krilla`, `parley`, and `usvg`.

pub(crate) mod bars;
pub(crate) mod cartesian;
pub(crate) mod curves;
pub(crate) mod football_field;
pub(crate) mod grouped_bars;
pub(crate) mod grouped_horizontal_bars;
pub(crate) mod horizontal_bars;
pub(crate) mod legend;
pub(crate) mod marks;
pub(crate) mod multi_scenario_lines;
pub(crate) mod polar;
pub(crate) mod sankey;
pub(crate) mod scales;
pub(crate) mod scene;
pub(crate) mod stacked_area;
pub(crate) mod stacked_horizontal_bars;
pub(crate) mod stacked_timeline_bars;
pub(crate) mod tag;
pub(crate) mod theme;
pub(crate) mod timeline_bars;
pub(crate) mod treemap;
pub(crate) mod variance_bridge;
pub(crate) mod xy;

#[cfg(test)]
mod tests;

use crate::text::FontMeasurer;

#[cfg(test)]
pub(crate) use crate::spec::{
    BarColorMode, BarStyle, BridgeStepKind, BubbleSizeLegendLoc, BubbleSizeLegendStyle,
    CategoryLinePosition, ChartVisibility, EndLabelMode, FootballFieldStyle, LineGapMode,
    LineInterpolation, MarkLabelPlacement, MarkerPlacement, PieLegendLoc, SankeyLinkColorMode,
    SankeyNodeLabelMode, SegmentLabelMode, SeriesEmphasis, SeriesMarker, SliceLabelMode,
    SliceLabelPlacement, StackMode, TickUnitMode, TreemapLabelMode, TreemapLegendLoc,
    TreemapPercentBase, TreemapSort, TreemapTiling, XAxisPosition, XyAxis, XyGridlinesMode,
    XyTickMarksMode, XyZeroBaselineMode,
};
pub(crate) use bars::{BarSeriesInput, ValueLabelMode};
#[cfg(test)]
pub(crate) use cartesian::{
    BubbleSizeLegendSample, BubbleSizeLegendSpec, CartesianFrameSpec, ChartLegendLoc, LegendEntry,
    LegendLineStroke, LegendSwatch, SecondaryValueAxisSpec, XyCartesianFrameSpec,
    render_cartesian_frame, render_cartesian_frame_with, render_xy_cartesian_frame,
    render_xy_cartesian_frame_with, solve_plot_box, solve_value_domain, solve_xy_plot_box,
};
pub(crate) use cartesian::{
    CartesianChrome, ChartOrientation, ValueDomainMode, XyChrome, solve_axis_domain,
};
#[cfg(test)]
pub(crate) use football_field::FOOTBALL_FIELD_BAND_PADDING;
pub(crate) use football_field::{
    DivergingFootballFieldRangeInput, FootballFieldInput, FootballFieldMode,
    FootballFieldRangeInput, render_football_field,
};
#[cfg(test)]
pub(crate) use grouped_bars::{GROUPED_BARS_BAND_PADDING, GROUPED_BARS_INNER_FILL_RATIO};
pub(crate) use grouped_bars::{GroupedBarsInput, render_grouped_bars};
#[cfg(test)]
pub(crate) use grouped_horizontal_bars::{
    GROUPED_HORIZONTAL_BARS_BAND_PADDING, GROUPED_HORIZONTAL_BARS_INNER_FILL_RATIO,
};
pub(crate) use grouped_horizontal_bars::{
    GroupedHorizontalBarsInput, render_grouped_horizontal_bars,
};
#[cfg(test)]
pub(crate) use horizontal_bars::HORIZONTAL_BARS_BAND_PADDING;
pub(crate) use horizontal_bars::{HorizontalBarsInput, render_horizontal_bars};
pub(crate) use marks::{
    BandMark, BandSpan, CalloutMark, CategoryLineMark, ChartMark, GrowthArrowMark, LineOverlayAxis,
    LineOverlayMark, PointMarkerMark, ReferenceLineMark, XyBandMark, XyBandSpan, XyCalloutMark,
    XyChartMark, XyPointMarkerMark, XyReferenceLineMark,
};
#[cfg(test)]
pub(crate) use marks::{
    DEFAULT_BAND_OPACITY, DEFAULT_POINT_MARKER_SHAPE, collect_mark_domain_values,
    collect_mark_legend_entries, collect_xy_mark_domain_values, collect_xy_mark_legend_entries,
    extract_secondary_axis_spec,
};
pub(crate) use multi_scenario_lines::{
    LineSeriesInput, MultiScenarioLinesInput, render_multi_scenario_lines,
};
pub(crate) use polar::{DonutInput, PieInput, PieSliceInput, render_donut, render_pie};
#[cfg(test)]
pub(crate) use sankey::DEFAULT_SANKEY_FILL_OPACITY;
pub(crate) use sankey::{
    SankeyInput, SankeyLinkInput, SankeyNodeInput, SankeyStageInput, render_sankey,
};
pub(crate) use scales::format_axis_ticks_with_mode;
#[cfg(test)]
pub(crate) use scales::{BandScale, LinearScale};
pub(crate) use scene::{
    ChartAxisBounds, ChartClipState, ChartCompactMode, ChartCornerLegendLoc, ChartError,
    ChartExternalLegendLoc, ChartLegendStats, ChartOutput, ChartPrimitive, ChartResolvedDomains,
    ChartScene, ChartStroke, ChartText, ChartTextAnchor, ChartTreemapLabelBreakdown, ChartViewport,
    CollisionDetailList, MAX_COLLISION_TEXT_CHARS, PathCommand, quote_collision_text,
    resolve_baseline_y, truncate_inline_text,
};
#[cfg(test)]
pub(crate) use scene::{
    ChartCategoryTickStats, ChartDiagnostic, ChartEndLabelStats, ChartMarkerShape, ChartPolarStats,
    ChartSankeyDisplacedStats, ChartSankeyStats, ChartSegmentLabelStats, ChartSliceLabelStats,
    ChartStackedAreaStats, ChartTextBaseline, ChartTreemapOmittedLabel, ChartTreemapStats,
};
#[cfg(test)]
pub(crate) use stacked_area::DEFAULT_STACKED_AREA_FILL_OPACITY;
pub(crate) use stacked_area::{AreaSeriesInput, StackedAreaInput, render_stacked_area};
#[cfg(test)]
pub(crate) use stacked_horizontal_bars::STACKED_HORIZONTAL_BARS_BAND_PADDING;
pub(crate) use stacked_horizontal_bars::{
    StackedHorizontalBarsInput, render_stacked_horizontal_bars,
};
#[cfg(test)]
pub(crate) use stacked_timeline_bars::STACKED_TIMELINE_BARS_BAND_PADDING;
pub(crate) use stacked_timeline_bars::{StackedTimelineBarsInput, render_stacked_timeline_bars};
pub(crate) use tag::{ChartPart, ChartRole, ChartTag, ChartTarget};
pub(crate) use theme::{
    ChartCompactThresholds, ChartLineWidthScale, ChartLineWidths, ChartMinPlotSize, ChartTheme,
    ChartTypography, ChartTypographyScale,
};
#[cfg(test)]
pub(crate) use timeline_bars::TIMELINE_BARS_BAND_PADDING;
pub(crate) use timeline_bars::{BarHighlightInput, TimelineBarsInput, render_timeline_bars};
pub(crate) use treemap::{
    GroupedTreemapInput, TreemapGroupInput, TreemapInput, TreemapItemInput, render_grouped_treemap,
    render_treemap, treemap_layout_ranks,
};
pub(crate) use variance_bridge::{
    VarianceBridgeInput, VarianceBridgeStepInput, render_variance_bridge,
};
#[cfg(test)]
pub(crate) use xy::bubble::DEFAULT_BUBBLE_FILL_OPACITY;
pub(crate) use xy::bubble::{BubbleInput, BubblePointInput, BubbleSeriesInput, render_bubble};
#[cfg(test)]
pub(crate) use xy::lines::clip_segment_2d;
pub(crate) use xy::lines::{XyLinePointInput, XyLineSeriesInput, XyLinesInput, render_xy_lines};
pub(crate) use xy::scatter::{ScatterInput, ScatterPointInput, ScatterSeriesInput, render_scatter};

/// Bound chart preset union dispatched by `render_chart`.
#[derive(Debug, Clone, PartialEq)]
pub enum ChartRenderSpec {
    TimelineBars(TimelineBarsInput),
    StackedTimelineBars(StackedTimelineBarsInput),
    GroupedBars(GroupedBarsInput),
    MultiScenarioLines(MultiScenarioLinesInput),
    StackedArea(StackedAreaInput),
    VarianceBridge(VarianceBridgeInput),
    HorizontalBars(HorizontalBarsInput),
    GroupedHorizontalBars(GroupedHorizontalBarsInput),
    StackedHorizontalBars(StackedHorizontalBarsInput),
    FootballField(FootballFieldInput),
    Scatter(ScatterInput),
    Bubble(BubbleInput),
    XyLines(XyLinesInput),
    Pie(PieInput),
    Donut(DonutInput),
    Sankey(SankeyInput),
    Treemap(TreemapInput),
    GroupedTreemap(GroupedTreemapInput),
}

impl ChartRenderSpec {
    /// Returns the canonical `camelCase` preset name used in JSON and layout Markdown.
    pub const fn preset_name(&self) -> &'static str {
        match self {
            Self::TimelineBars(_) => "timelineBars",
            Self::StackedTimelineBars(_) => "stackedTimelineBars",
            Self::GroupedBars(_) => "groupedBars",
            Self::MultiScenarioLines(_) => "multiScenarioLines",
            Self::StackedArea(_) => "stackedArea",
            Self::VarianceBridge(_) => "varianceBridge",
            Self::HorizontalBars(_) => "horizontalBars",
            Self::GroupedHorizontalBars(_) => "groupedHorizontalBars",
            Self::StackedHorizontalBars(_) => "stackedHorizontalBars",
            Self::FootballField(_) => "footballField",
            Self::Scatter(_) => "scatter",
            Self::Bubble(_) => "bubble",
            Self::XyLines(_) => "xyLines",
            Self::Pie(_) => "pie",
            Self::Donut(_) => "donut",
            Self::Sankey(_) => "sankey",
            Self::Treemap(_) => "treemap",
            Self::GroupedTreemap(_) => "groupedTreemap",
        }
    }
}

/// Dispatches any `ChartRenderSpec` variant to its pure-Rust renderer.
pub fn render_chart(
    spec: &ChartRenderSpec,
    viewport: ChartViewport,
    theme: &ChartTheme,
    fonts: &dyn FontMeasurer,
) -> Result<ChartOutput, ChartError> {
    match spec {
        ChartRenderSpec::TimelineBars(input) => render_timeline_bars(input, viewport, theme, fonts),
        ChartRenderSpec::StackedTimelineBars(input) => {
            render_stacked_timeline_bars(input, viewport, theme, fonts)
        }
        ChartRenderSpec::GroupedBars(input) => render_grouped_bars(input, viewport, theme, fonts),
        ChartRenderSpec::MultiScenarioLines(input) => {
            render_multi_scenario_lines(input, viewport, theme, fonts)
        }
        ChartRenderSpec::StackedArea(input) => render_stacked_area(input, viewport, theme, fonts),
        ChartRenderSpec::VarianceBridge(input) => {
            render_variance_bridge(input, viewport, theme, fonts)
        }
        ChartRenderSpec::HorizontalBars(input) => {
            render_horizontal_bars(input, viewport, theme, fonts)
        }
        ChartRenderSpec::GroupedHorizontalBars(input) => {
            render_grouped_horizontal_bars(input, viewport, theme, fonts)
        }
        ChartRenderSpec::StackedHorizontalBars(input) => {
            render_stacked_horizontal_bars(input, viewport, theme, fonts)
        }
        ChartRenderSpec::FootballField(input) => {
            render_football_field(input, viewport, theme, fonts)
        }
        ChartRenderSpec::Scatter(input) => render_scatter(input, viewport, theme, fonts),
        ChartRenderSpec::Bubble(input) => render_bubble(input, viewport, theme, fonts),
        ChartRenderSpec::XyLines(input) => render_xy_lines(input, viewport, theme, fonts),
        ChartRenderSpec::Pie(input) => render_pie(input, viewport, theme, fonts),
        ChartRenderSpec::Donut(input) => render_donut(input, viewport, theme, fonts),
        ChartRenderSpec::Sankey(input) => render_sankey(input, viewport, theme, fonts),
        ChartRenderSpec::Treemap(input) => render_treemap(input, viewport, theme, fonts),
        ChartRenderSpec::GroupedTreemap(input) => {
            render_grouped_treemap(input, viewport, theme, fonts)
        }
    }
}
