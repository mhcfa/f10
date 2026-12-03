//! Grid-decoupled, backend-neutral `1pt = 1pt` chart engine (`ChartScene` & Cartesian framing).
//!
//! Strictly decoupled from `crate::compiler::*`, `krilla`, `parley`, and `usvg`.

pub mod cartesian;
pub mod scales;
pub mod scene;
pub mod theme;

#[cfg(test)]
mod tests;

pub use cartesian::{
    CartesianFrameSpec, CartesianPlotContext, ChartLegendLoc, ChartOrientation, LegendEntry,
    LegendSwatch, SolvedPlotBox, ValueDomainMode, render_cartesian_frame,
    render_cartesian_frame_with, solve_plot_box, solve_value_domain,
};
pub use scales::{
    BandScale, LinearScale, NiceLinearDomain, compute_explicit_linear_ticks,
    compute_nice_linear_domain, format_ticks,
};
pub use scene::{
    ChartDiagnostic, ChartError, ChartMarkerShape, ChartOutput, ChartPrimitive, ChartScene,
    ChartStroke, ChartText, ChartTextAnchor, ChartTextBaseline, ChartViewport, PathCommand,
    marker_primitive, resolve_baseline_y,
};
pub use theme::{
    ChartCompactThresholds, ChartMinPlotSize, ChartTheme, ChartTypography, ChartTypographyScale,
    ResolvedChartViewport,
};
