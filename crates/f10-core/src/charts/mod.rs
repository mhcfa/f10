//! Grid-decoupled, backend-neutral `1pt = 1pt` chart engine (`ChartScene` & Cartesian framing).
//!
//! Strictly decoupled from `crate::compiler::*`, `krilla`, `parley`, and `usvg`.

pub(crate) mod bars;
pub mod cartesian;
pub mod football_field;
pub mod grouped_bars;
pub mod grouped_horizontal_bars;
pub mod horizontal_bars;
pub mod marks;
pub mod multi_scenario_lines;
pub mod scales;
pub mod scene;
pub mod stacked_timeline_bars;
pub mod theme;
pub mod timeline_bars;
pub mod variance_bridge;

#[cfg(test)]
mod tests;

use crate::text::FontMeasurer;

pub use crate::spec::{BridgeStepKind, EndLabelMode, MarkLabelPlacement, SeriesMarker};
pub use bars::{BarSeriesInput, VALUE_LABEL_HEADROOM_FRACTION};
pub use cartesian::{
    CartesianFrameSpec, CartesianPlotContext, ChartLegendLoc, ChartOrientation, LegendEntry,
    LegendSwatch, SecondaryValueAxisSpec, SolvedPlotBox, ValueDomainMode, render_cartesian_frame,
    render_cartesian_frame_with, solve_plot_box, solve_value_domain,
};
pub use football_field::{
    FOOTBALL_FIELD_BAND_PADDING, FootballFieldInput, FootballFieldRangeInput, render_football_field,
};
pub use grouped_bars::{
    GROUPED_BARS_BAND_PADDING, GROUPED_BARS_INNER_FILL_RATIO, GroupedBarsInput, render_grouped_bars,
};
pub use grouped_horizontal_bars::{
    GROUPED_HORIZONTAL_BARS_BAND_PADDING, GROUPED_HORIZONTAL_BARS_INNER_FILL_RATIO,
    GroupedHorizontalBarsInput, render_grouped_horizontal_bars,
};
pub use horizontal_bars::{
    HORIZONTAL_BARS_BAND_PADDING, HorizontalBarsInput, render_horizontal_bars,
};
pub use marks::{
    BandMark, BandSpan, CalloutMark, ChartMark, DEFAULT_BAND_OPACITY, DEFAULT_POINT_MARKER_SHAPE,
    GrowthArrowMark, LineOverlayAxis, LineOverlayMark, PointMarkerMark, ReferenceLineMark,
    collect_mark_domain_values, collect_mark_legend_entries, extract_secondary_axis_spec,
};
pub use multi_scenario_lines::{
    LineSeriesInput, MultiScenarioLinesInput, render_multi_scenario_lines,
};
pub use scales::{
    BandScale, LinearScale, NiceLinearDomain, compute_explicit_linear_ticks,
    compute_nice_linear_domain, format_ticks,
};
pub use scene::{
    ChartClipState, ChartCompactMode, ChartDiagnostic, ChartError, ChartMarkerShape, ChartOutput,
    ChartPrimitive, ChartScene, ChartStroke, ChartText, ChartTextAnchor, ChartTextBaseline,
    ChartViewport, PathCommand, marker_primitive, resolve_baseline_y,
};
pub use stacked_timeline_bars::{
    STACKED_TIMELINE_BARS_BAND_PADDING, StackedTimelineBarsInput, render_stacked_timeline_bars,
};
pub use theme::{
    ChartCompactThresholds, ChartMinPlotSize, ChartTheme, ChartTypography, ChartTypographyScale,
    ResolvedChartViewport,
};
pub use timeline_bars::{TIMELINE_BARS_BAND_PADDING, TimelineBarsInput, render_timeline_bars};
pub use variance_bridge::{
    VARIANCE_BRIDGE_BAND_PADDING, VarianceBridgeInput, VarianceBridgeStepInput,
    render_variance_bridge,
};

/// Bound chart preset union dispatched by `render_chart`.
#[derive(Debug, Clone, PartialEq)]
pub enum ChartRenderSpec {
    TimelineBars(TimelineBarsInput),
    StackedTimelineBars(StackedTimelineBarsInput),
    GroupedBars(GroupedBarsInput),
    MultiScenarioLines(MultiScenarioLinesInput),
    VarianceBridge(VarianceBridgeInput),
    HorizontalBars(HorizontalBarsInput),
    GroupedHorizontalBars(GroupedHorizontalBarsInput),
    FootballField(FootballFieldInput),
}

impl ChartRenderSpec {
    /// Returns the canonical `camelCase` preset name used in JSON and layout Markdown.
    pub const fn preset_name(&self) -> &'static str {
        match self {
            Self::TimelineBars(_) => "timelineBars",
            Self::StackedTimelineBars(_) => "stackedTimelineBars",
            Self::GroupedBars(_) => "groupedBars",
            Self::MultiScenarioLines(_) => "multiScenarioLines",
            Self::VarianceBridge(_) => "varianceBridge",
            Self::HorizontalBars(_) => "horizontalBars",
            Self::GroupedHorizontalBars(_) => "groupedHorizontalBars",
            Self::FootballField(_) => "footballField",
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
        ChartRenderSpec::VarianceBridge(input) => {
            render_variance_bridge(input, viewport, theme, fonts)
        }
        ChartRenderSpec::HorizontalBars(input) => {
            render_horizontal_bars(input, viewport, theme, fonts)
        }
        ChartRenderSpec::GroupedHorizontalBars(input) => {
            render_grouped_horizontal_bars(input, viewport, theme, fonts)
        }
        ChartRenderSpec::FootballField(input) => {
            render_football_field(input, viewport, theme, fonts)
        }
    }
}
