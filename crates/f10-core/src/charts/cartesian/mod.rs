//! Cartesian chart framing, `FontMeasurer`-driven `plotBox` solver, legends, and diagnostics.

mod axis;
mod layout;
mod legend;
mod xy;

use std::num::NonZeroUsize;

pub(crate) use self::xy::{
    BubbleSizeLegendSample, BubbleSizeLegendSpec, XyCartesianFrameSpec, XyChrome, XyPlotContext,
    render_xy_cartesian_frame_with_premeasured,
};
#[cfg(test)]
pub(crate) use self::xy::{
    render_xy_cartesian_frame, render_xy_cartesian_frame_with, solve_xy_plot_box,
};

use crate::charts::legend::{
    ExternalLegendBox, FrameSpacing, ViewportDensity, format_chart_too_small_message,
};
pub use crate::charts::legend::{LegendEntry, LegendLineStroke, LegendSwatch};
use crate::charts::scales::{
    BandScale, LinearScale, NiceAxisDomain, NiceLinearDomain, compute_explicit_linear_ticks,
    compute_explicit_log10_ticks, compute_nice_linear_domain, compute_nice_log10_domain,
};
use crate::charts::scene::{
    ChartCategoryTickStats, ChartClipState, ChartDiagnostic, ChartError, ChartOutput,
    ChartPrimitive, ChartResolvedDomains, ChartScene, ChartStroke, ChartViewport, LabeledRect,
    pt_non_neg_from_f64,
};
use crate::charts::tag::{ChartChromeKind, ChartGeometryAnchor, ChartTag};
use crate::charts::theme::{ChartTheme, ResolvedChartViewport};
use crate::diagnostic::{DiagnosticCode, Severity};
use crate::format::ValueFormatSpec;
use crate::geometry::{Point, Pt, Rect};
pub(crate) use crate::spec::{ChartLegendLoc, NumericScaleKind, ValueDomainMode};
use crate::spec::{ChartVisibility, Rgba, StrokeStyle, TickUnitMode, XAxisPosition};
use crate::text::{FontMeasurer, MissingGlyph, format_missing_glyphs_message};

use self::axis::{
    AxisRenderEnv, emit_axis_labels_and_ticks, emit_gridlines_and_axes, forecast_zone_rect,
};
use self::layout::solve_plot_box_internal;
use self::legend::{LegendRenderEnv, build_cartesian_legend_stats, emit_legend};

pub(super) const REGULAR_MAX_TICKS: usize = 6;
pub(super) const COMPACT_MAX_TICKS: usize = 5;

/// Cartesian max tick counts used at runtime for compact and regular chart viewports.
pub(crate) const CARTESIAN_MAX_TICK_COUNTS: [usize; 2] = [COMPACT_MAX_TICKS, REGULAR_MAX_TICKS];

/// Returns the tick-budget cap for a single Cartesian axis given whether that axis is compact.
pub(crate) const fn max_ticks_for_compact(is_compact_axis: bool) -> usize {
    if is_compact_axis {
        COMPACT_MAX_TICKS
    } else {
        REGULAR_MAX_TICKS
    }
}

pub(super) const AXIS_LABEL_WEIGHT: u16 = 500;
pub(super) const TICK_WEIGHT: u16 = 400;
pub(super) const FORECAST_TICK_WEIGHT: u16 = 500;

pub(crate) const AXIS_LINE_WIDTH_PT: f64 = 0.75;

/// Orientation of a Cartesian chart frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ChartOrientation {
    Vertical,
    Horizontal,
}

impl ChartOrientation {
    pub(crate) const fn is_horizontal(self) -> bool {
        match self {
            Self::Horizontal => true,
            Self::Vertical => false,
        }
    }
}

/// Shared frame-subtraction, spine/zero-baseline, tick-mark, X-axis placement, and tick-unit
/// controls across all 10 categorical Cartesian chart presets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CartesianChrome {
    pub value_axis: ChartVisibility,
    pub gridlines: ChartVisibility,
    pub axis_spine: ChartVisibility,
    pub zero_baseline: ChartVisibility,
    pub tick_marks: ChartVisibility,
    pub x_axis_position: XAxisPosition,
    pub tick_units: TickUnitMode,
}

impl Default for CartesianChrome {
    fn default() -> Self {
        Self {
            value_axis: ChartVisibility::Visible,
            gridlines: ChartVisibility::Visible,
            axis_spine: ChartVisibility::Visible,
            zero_baseline: ChartVisibility::Visible,
            tick_marks: ChartVisibility::Hidden,
            x_axis_position: XAxisPosition::Bottom,
            tick_units: TickUnitMode::All,
        }
    }
}

/// Returns the density-scaled tick mark length (`3.5pt` regular / `2.5pt` compact) when
/// `tick_marks == Visible`, else `0.0`.
pub(crate) const fn tick_mark_len_for_viewport(
    resolved_vp: ResolvedChartViewport,
    tick_marks: ChartVisibility,
) -> f64 {
    match tick_marks {
        ChartVisibility::Visible => {
            FrameSpacing::for_density(ViewportDensity::from_resolved(resolved_vp)).tick_mark_len
        }
        ChartVisibility::Hidden => 0.0,
    }
}

/// Secondary right-hand linear value-axis specification (vertical Cartesian frames only).
#[derive(Debug, Clone, PartialEq)]
pub struct SecondaryValueAxisSpec {
    pub domain_values: Vec<f64>,
    pub domain_mode: ValueDomainMode,
    pub explicit_lim: Option<(f64, f64)>,
    pub axis_label: Option<String>,
    pub value_fmt: Option<ValueFormatSpec>,
    pub color: Rgba,
}

/// Declarative Cartesian frame geometry, domain, axis, forecast zone, and legend inputs.
#[derive(Debug, Clone, PartialEq)]
pub struct CartesianFrameSpec {
    pub orientation: ChartOrientation,
    pub categories: Vec<String>,
    pub domain_values: Vec<f64>,
    pub extra_domain_values: Vec<f64>,
    pub domain_mode: ValueDomainMode,
    pub explicit_lim: Option<(f64, f64)>,
    pub band_padding: f64,
    pub axis_label: Option<String>,
    pub value_fmt: Option<ValueFormatSpec>,
    pub secondary_axis: Option<SecondaryValueAxisSpec>,
    pub forecast_start: Option<usize>,
    pub forecast_tick_color: Option<Rgba>,
    pub category_tick_step: Option<NonZeroUsize>,
    pub legend_entries: Vec<LegendEntry>,
    pub legend_loc: Option<ChartLegendLoc>,
    pub legend_ncol: Option<NonZeroUsize>,
    pub chrome: CartesianChrome,
    pub top_pad: Pt,
    pub bottom_pad: Pt,
    pub right_pad: Pt,
    pub left_pad: Pt,
}

/// Solved Cartesian `plotBox`, resolved domain/ticks, compactness, and corner legend card bounds.
#[derive(Debug, Clone, PartialEq)]
pub struct SolvedPlotBox {
    pub resolved_viewport: ResolvedChartViewport,
    pub plot_box: Rect,
    pub raw_plot_width: f64,
    pub raw_plot_height: f64,
    pub too_small: bool,
    pub domain: NiceLinearDomain,
    pub formatted_ticks: Vec<String>,
    pub secondary_domain: Option<NiceLinearDomain>,
    pub secondary_formatted_ticks: Option<Vec<String>>,
    pub legend_loc: ChartLegendLoc,
    pub legend_card_box: Option<Rect>,
}

/// Mutable plot-rendering context supplied to `render_cartesian_frame_with_premeasured` callbacks.
pub(crate) struct CartesianPlotContext<'a> {
    pub plot_box: Rect,
    pub resolved_viewport: ResolvedChartViewport,
    pub orientation: ChartOrientation,
    pub category_scale: &'a BandScale,
    pub value_scale: &'a LinearScale,
    pub value_fmt: Option<&'a ValueFormatSpec>,
    pub secondary_value_scale: Option<&'a LinearScale>,
    pub primary_axis_label_box: Option<Rect>,
    pub secondary_axis_label_box: Option<Rect>,
    pub legend_card_box: Option<Rect>,
    pub external_legend_boxes: &'a [ExternalLegendBox],
    pub frame_label_boxes: &'a [Rect],
    pub category_tick_boxes: &'a [LabeledRect],
    pub bottom_tick_mark_len: f64,
    pub corner_legend_overlaps_series: bool,
    pub theme: &'a ChartTheme,
    pub fonts: &'a dyn FontMeasurer,
    pub clipped_primitives: Vec<ChartPrimitive>,
    pub series_unclipped_primitives: Vec<ChartPrimitive>,
    pub series_clipped_end: Option<usize>,
    pub unclipped_primitives: Vec<ChartPrimitive>,
    pub clip_state: ChartClipState,
    pub diagnostics: Vec<ChartDiagnostic>,
    pub missing_glyphs: Vec<MissingGlyph>,
}

/// Solves a Cartesian value-axis domain from primary and overlay/mark values.
pub fn solve_value_domain(
    values: &[f64],
    extra_values: &[f64],
    mode: ValueDomainMode,
    explicit_lim: Option<(f64, f64)>,
    max_ticks: usize,
) -> Result<NiceLinearDomain, ChartError> {
    if max_ticks < 2 {
        return Err(ChartError::InvalidInput {
            field: "max_ticks",
            message: format!("must be >= 2 (got {max_ticks})"),
        });
    }
    for (idx, &v) in values.iter().enumerate() {
        if !v.is_finite() {
            return Err(ChartError::InvalidInput {
                field: "domain_values",
                message: format!("domain_values[{idx}] must be finite (got {v})"),
            });
        }
    }
    for (idx, &v) in extra_values.iter().enumerate() {
        if !v.is_finite() {
            return Err(ChartError::InvalidInput {
                field: "extra_domain_values",
                message: format!("extra_domain_values[{idx}] must be finite (got {v})"),
            });
        }
    }

    if let Some((lo, hi)) = explicit_lim {
        return compute_explicit_linear_ticks(lo, hi, max_ticks);
    }

    let mut min_v = f64::INFINITY;
    let mut max_v = f64::NEG_INFINITY;
    let mut saw_any = false;
    for &v in values.iter().chain(extra_values.iter()) {
        saw_any = true;
        if v < min_v {
            min_v = v;
        }
        if v > max_v {
            max_v = v;
        }
    }

    if !saw_any {
        return Err(ChartError::InvalidInput {
            field: "domain_values",
            message: "at least one finite domain value is required when explicit_lim is omitted"
                .to_owned(),
        });
    }

    let (lo, hi) = match mode {
        ValueDomainMode::ZeroAnchored => (min_v.min(0.0), max_v.max(0.0)),
        ValueDomainMode::AutoFit => (min_v, max_v),
    };

    compute_nice_linear_domain(lo, hi, max_ticks)
}

/// Solves a numeric axis domain (`Linear` or `Log10`) from primary and overlay/mark values.
pub fn solve_axis_domain(
    scale: NumericScaleKind,
    values: &[f64],
    extra_values: &[f64],
    mode: ValueDomainMode,
    explicit_lim: Option<(f64, f64)>,
    max_ticks: usize,
) -> Result<NiceAxisDomain, ChartError> {
    match scale {
        NumericScaleKind::Linear => Ok(NiceAxisDomain::Linear(solve_value_domain(
            values,
            extra_values,
            mode,
            explicit_lim,
            max_ticks,
        )?)),
        NumericScaleKind::Log10 => {
            if max_ticks < 2 {
                return Err(ChartError::InvalidInput {
                    field: "max_ticks",
                    message: format!("must be >= 2 (got {max_ticks})"),
                });
            }
            match mode {
                ValueDomainMode::ZeroAnchored => {
                    return Err(ChartError::InvalidInput {
                        field: "domain_mode",
                        message: "zeroAnchored domain mode is incompatible with log10 scale"
                            .to_owned(),
                    });
                }
                ValueDomainMode::AutoFit => {}
            }
            for (idx, &v) in values.iter().enumerate() {
                if !v.is_finite() || v <= 0.0 {
                    return Err(ChartError::InvalidInput {
                        field: "domain_values",
                        message: format!(
                            "domain_values[{idx}] must be finite and > 0 for log10 scale (got {v})"
                        ),
                    });
                }
            }
            for (idx, &v) in extra_values.iter().enumerate() {
                if !v.is_finite() || v <= 0.0 {
                    return Err(ChartError::InvalidInput {
                        field: "extra_domain_values",
                        message: format!(
                            "extra_domain_values[{idx}] must be finite and > 0 for log10 scale (got {v})"
                        ),
                    });
                }
            }

            if let Some((lo, hi)) = explicit_lim {
                return Ok(NiceAxisDomain::Log10(compute_explicit_log10_ticks(
                    lo, hi, max_ticks,
                )?));
            }

            let mut min_v = f64::INFINITY;
            let mut max_v = f64::NEG_INFINITY;
            let mut saw_any = false;
            for &v in values.iter().chain(extra_values.iter()) {
                saw_any = true;
                if v < min_v {
                    min_v = v;
                }
                if v > max_v {
                    max_v = v;
                }
            }

            if !saw_any {
                return Err(ChartError::InvalidInput {
                    field: "domain_values",
                    message: "at least one finite positive domain value is required when explicit_lim is omitted"
                        .to_owned(),
                });
            }

            Ok(NiceAxisDomain::Log10(compute_nice_log10_domain(
                min_v, max_v, max_ticks,
            )?))
        }
    }
}

/// Solves exact `FontMeasurer`-driven Cartesian margins and `plotBox` bounds with zero silent clamp.
#[cfg(test)]
pub(crate) fn solve_plot_box(
    spec: &CartesianFrameSpec,
    viewport: ChartViewport,
    theme: &ChartTheme,
    fonts: &dyn FontMeasurer,
) -> Result<SolvedPlotBox, ChartError> {
    let internal = solve_plot_box_internal(spec, viewport, theme, fonts)?;
    Ok(internal.solved)
}

/// Solves Cartesian `plotBox` alongside `max_cat_above_cap` for closed-form `growthArrow` deficit
/// pad reservation without altering the public `SolvedPlotBox` contract.
pub(crate) fn solve_plot_box_for_growth_arrows(
    spec: &CartesianFrameSpec,
    viewport: ChartViewport,
    theme: &ChartTheme,
    fonts: &dyn FontMeasurer,
) -> Result<(SolvedPlotBox, f64), ChartError> {
    let internal = solve_plot_box_internal(spec, viewport, theme, fonts)?;
    Ok((internal.solved, internal.metrics.max_cat_above_cap))
}

pub(super) fn effective_category_tick_step(spec: &CartesianFrameSpec) -> usize {
    match spec.orientation {
        ChartOrientation::Vertical => spec.category_tick_step.map_or(1, NonZeroUsize::get),
        ChartOrientation::Horizontal => 1,
    }
}

pub(super) fn should_render_category_tick(idx: usize, step: usize) -> bool {
    idx.is_multiple_of(step)
}

/// Validates that an optional 0-based category index lies strictly below `category_count`.
pub(crate) fn validate_optional_category_index(
    field: &'static str,
    index: Option<usize>,
    category_count: usize,
) -> Result<(), ChartError> {
    if let Some(idx) = index
        && idx >= category_count
    {
        return Err(ChartError::InvalidInput {
            field,
            message: format!("index {idx} out of range for {category_count} categories"),
        });
    }
    Ok(())
}

/// Validates that an optional `forecast_start` index lies strictly below `category_count`.
pub(crate) fn validate_forecast_start(
    forecast_start: Option<usize>,
    category_count: usize,
) -> Result<(), ChartError> {
    validate_optional_category_index("forecast_start", forecast_start, category_count)
}

/// Explicit policy controlling how `ChartScene.zero_baseline` is derived from a Cartesian value
/// scale rather than inferring it solely from `CartesianFrameSpec.domain_mode`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ZeroBaselinePolicy {
    /// Zero-anchored presets (`timelineBars`, `horizontalBars`, `groupedBars`,
    /// `groupedHorizontalBars`, `stackedTimelineBars`, `stackedHorizontalBars`, `varianceBridge`,
    /// `stackedArea`): always emit `BaselineY`/`BaselineX` at `value_scale.map(0.0.clamp(d_min, d_max))`.
    ClampedToDomain,
    /// Non-zero-anchored presets (`multiScenarioLines`, `footballField`): emit `BaselineY`/`BaselineX`
    /// iff `0.0` lies within the solved `[d_min, d_max]`, else `None`.
    InDomainOnly,
}

impl ZeroBaselinePolicy {
    fn resolve(
        self,
        orientation: ChartOrientation,
        value_scale: &LinearScale,
    ) -> Result<Option<ChartGeometryAnchor>, ChartError> {
        let (d_min, d_max) = value_scale.domain();
        let pos = match self {
            Self::ClampedToDomain => Some(value_scale.map(0.0_f64.clamp(d_min, d_max))?),
            Self::InDomainOnly => {
                if d_min <= 0.0 && 0.0 <= d_max {
                    Some(value_scale.map(0.0)?)
                } else {
                    None
                }
            }
        };
        Ok(pos.map(|coord| match orientation {
            ChartOrientation::Vertical => ChartGeometryAnchor::BaselineY(coord),
            ChartOrientation::Horizontal => ChartGeometryAnchor::BaselineX(coord),
        }))
    }
}

/// Renders a standalone Cartesian frame (axes, gridlines, forecast zone, ticks, axis label, legend).
#[cfg(test)]
pub(crate) fn render_cartesian_frame(
    spec: &CartesianFrameSpec,
    viewport: ChartViewport,
    theme: &ChartTheme,
    fonts: &dyn FontMeasurer,
) -> Result<ChartOutput, ChartError> {
    render_cartesian_frame_with(spec, viewport, theme, fonts, |_| Ok(()))
}

/// Renders a Cartesian frame with a caller plot callback emitting clipped/unclipped primitives
/// and plot-level diagnostics/missing glyphs in deterministic z-order.
#[cfg(test)]
pub(crate) fn render_cartesian_frame_with<F>(
    spec: &CartesianFrameSpec,
    viewport: ChartViewport,
    theme: &ChartTheme,
    fonts: &dyn FontMeasurer,
    render_plot: F,
) -> Result<ChartOutput, ChartError>
where
    F: FnOnce(&mut CartesianPlotContext<'_>) -> Result<(), ChartError>,
{
    render_cartesian_frame_with_premeasured(
        spec,
        viewport,
        theme,
        fonts,
        &[],
        ZeroBaselinePolicy::InDomainOnly,
        render_plot,
    )
}

/// Renders a Cartesian frame while preserving caller pre-measured `MissingGlyph`s (such as
/// pre-measured endpoint labels) across both readable and `CHART_TOO_SMALL` viewports.
pub(crate) fn render_cartesian_frame_with_premeasured<F>(
    spec: &CartesianFrameSpec,
    viewport: ChartViewport,
    theme: &ChartTheme,
    fonts: &dyn FontMeasurer,
    premeasured_missing_glyphs: &[MissingGlyph],
    zero_baseline_policy: ZeroBaselinePolicy,
    render_plot: F,
) -> Result<ChartOutput, ChartError>
where
    F: FnOnce(&mut CartesianPlotContext<'_>) -> Result<(), ChartError>,
{
    let internal = solve_plot_box_internal(spec, viewport, theme, fonts)?;
    let solved = internal.solved;
    let mut missing_glyphs = internal.missing_glyphs;
    missing_glyphs.extend_from_slice(premeasured_missing_glyphs);
    let mut diagnostics = Vec::new();
    let primary_bounds = solved.domain.bounds()?;
    let domains = match (spec.orientation, solved.secondary_domain.as_ref()) {
        (ChartOrientation::Vertical, Some(sec_domain)) => ChartResolvedDomains::Vertical {
            y: primary_bounds,
            y2: Some(sec_domain.bounds()?),
        },
        (ChartOrientation::Vertical, None) => ChartResolvedDomains::Vertical {
            y: primary_bounds,
            y2: None,
        },
        (ChartOrientation::Horizontal, None) => {
            ChartResolvedDomains::Horizontal { x: primary_bounds }
        }
        (ChartOrientation::Horizontal, Some(_)) => {
            return Err(ChartError::InvalidInput {
                field: "secondary_axis",
                message: "secondary_axis is only supported for vertical Cartesian orientation"
                    .to_owned(),
            });
        }
    };

    if solved.too_small {
        diagnostics.push(ChartDiagnostic {
            code: DiagnosticCode::ChartTooSmall,
            severity: Severity::Error,
            message: format_chart_too_small_message(
                solved.plot_box,
                solved.raw_plot_width,
                solved.raw_plot_height,
                theme,
            ),
        });
        if let Some(missing_msg) = format_missing_glyphs_message(&missing_glyphs) {
            diagnostics.push(ChartDiagnostic {
                code: DiagnosticCode::MissingGlyph,
                severity: Severity::Error,
                message: missing_msg,
            });
        }
        return Ok(ChartOutput {
            scene: ChartScene {
                viewport,
                plot_box: solved.plot_box,
                font_families: theme.font_families.clone(),
                primitives: Vec::new(),
                zero_baseline: None,
                compact_mode: solved.resolved_viewport.compact_mode(),
                clip_state: ChartClipState::Unclipped,
                domains: Some(domains),
                category_ticks: None,
                legend: None,
                value_labels: None,
                segment_labels: None,
                end_labels: None,
                stacked_area: None,
                polar: None,
                sankey: None,
                treemap: None,
            },
            diagnostics,
        });
    }

    let plot_box = solved.plot_box;
    let plot_left = plot_box.x();
    let plot_top = plot_box.y();
    let plot_right = plot_box.right().ok_or_else(|| ChartError::InvalidInput {
        field: "plot_box",
        message: "plot_box right edge overflowed f32".to_owned(),
    })?;
    let plot_bottom = plot_box.bottom().ok_or_else(|| ChartError::InvalidInput {
        field: "plot_box",
        message: "plot_box bottom edge overflowed f32".to_owned(),
    })?;

    let (category_scale, value_scale) = match spec.orientation {
        ChartOrientation::Vertical => (
            BandScale::new(&spec.categories, (plot_left, plot_right), spec.band_padding)?,
            LinearScale::new(
                (solved.domain.min, solved.domain.max),
                (plot_bottom, plot_top),
            )?,
        ),
        ChartOrientation::Horizontal => (
            BandScale::new(&spec.categories, (plot_top, plot_bottom), spec.band_padding)?,
            LinearScale::new(
                (solved.domain.min, solved.domain.max),
                (plot_left, plot_right),
            )?,
        ),
    };

    let secondary_value_scale = match (spec.orientation, solved.secondary_domain.as_ref()) {
        (ChartOrientation::Vertical, Some(sec_domain)) => Some(LinearScale::new(
            (sec_domain.min, sec_domain.max),
            (plot_bottom, plot_top),
        )?),
        (ChartOrientation::Vertical, None) | (ChartOrientation::Horizontal, None) => None,
        (ChartOrientation::Horizontal, Some(_)) => {
            return Err(ChartError::InvalidInput {
                field: "secondary_axis",
                message: "secondary_axis is only supported for vertical Cartesian orientation"
                    .to_owned(),
            });
        }
    };

    let spacing =
        FrameSpacing::for_density(ViewportDensity::from_resolved(solved.resolved_viewport));

    let mut axis_primitives = Vec::new();
    let mut frame_label_boxes = Vec::new();
    let mut category_tick_boxes = Vec::new();
    let axis_label_boxes = emit_axis_labels_and_ticks(
        &mut axis_primitives,
        &mut frame_label_boxes,
        &mut category_tick_boxes,
        &AxisRenderEnv {
            spec,
            solved: &solved,
            category_scale: &category_scale,
            value_scale: &value_scale,
            secondary_value_scale: secondary_value_scale.as_ref(),
            metrics: &internal.metrics,
            spacing,
            theme,
        },
    )?;

    let mut legend_primitives = Vec::new();
    let mut external_legend_boxes = Vec::new();
    if let Some(legend_grid) = &internal.legend_grid {
        emit_legend(
            &mut legend_primitives,
            &mut external_legend_boxes,
            &LegendRenderEnv {
                entries: &spec.legend_entries,
                loc: solved.legend_loc,
                grid: legend_grid,
                label_metrics: &internal.metrics.legend_label_metrics,
                plot_box,
                viewport,
                card_box: solved.legend_card_box,
                bottom_offset_y: 0.0,
                legend_size: solved.resolved_viewport.typography.legend_size,
                spacing,
                theme,
            },
        )?;
    }

    let bottom_tick_mark_len = match spec.orientation {
        ChartOrientation::Vertical => {
            tick_mark_len_for_viewport(solved.resolved_viewport, spec.chrome.tick_marks)
        }
        ChartOrientation::Horizontal => 0.0,
    };

    let mut ctx = CartesianPlotContext {
        plot_box,
        resolved_viewport: solved.resolved_viewport,
        orientation: spec.orientation,
        category_scale: &category_scale,
        value_scale: &value_scale,
        value_fmt: spec.value_fmt.as_ref(),
        secondary_value_scale: secondary_value_scale.as_ref(),
        primary_axis_label_box: axis_label_boxes.primary,
        secondary_axis_label_box: axis_label_boxes.secondary,
        legend_card_box: solved.legend_card_box,
        external_legend_boxes: &external_legend_boxes,
        frame_label_boxes: &frame_label_boxes,
        category_tick_boxes: &category_tick_boxes,
        bottom_tick_mark_len,
        corner_legend_overlaps_series: false,
        theme,
        fonts,
        clipped_primitives: Vec::new(),
        series_unclipped_primitives: Vec::new(),
        series_clipped_end: None,
        unclipped_primitives: Vec::new(),
        clip_state: ChartClipState::Unclipped,
        diagnostics: Vec::new(),
        missing_glyphs: Vec::new(),
    };
    render_plot(&mut ctx)?;

    diagnostics.extend(ctx.diagnostics);
    missing_glyphs.extend(ctx.missing_glyphs);
    if let Some(missing_msg) = format_missing_glyphs_message(&missing_glyphs) {
        diagnostics.push(ChartDiagnostic {
            code: DiagnosticCode::MissingGlyph,
            severity: Severity::Error,
            message: missing_msg,
        });
    }

    let mut primitives = Vec::new();

    // 1. Background forecast zone shading and optional dashed boundary divider.
    if let Some(f_start) = spec.forecast_start
        && let Some(zone_rect) =
            forecast_zone_rect(spec.orientation, plot_box, &category_scale, f_start)?
    {
        let mut forecast_zone_primitives = Vec::with_capacity(2);
        forecast_zone_primitives.push(ChartPrimitive::Rect {
            rect: zone_rect,
            radius: Pt::ZERO,
            fill: Some(theme.forecast_zone_fill),
            stroke: None,
        });
        if f_start > 0
            && let Some(start_pos) = category_scale.slot_start(f_start)
        {
            let divider_stroke = ChartStroke {
                color: theme.axis_color,
                width: pt_non_neg_from_f64("forecast_divider.width", AXIS_LINE_WIDTH_PT)?,
                style: StrokeStyle::Dashed,
            };
            let (start, end) = match spec.orientation {
                ChartOrientation::Vertical => (
                    Point {
                        x: start_pos,
                        y: plot_top,
                    },
                    Point {
                        x: start_pos,
                        y: plot_bottom,
                    },
                ),
                ChartOrientation::Horizontal => (
                    Point {
                        x: plot_left,
                        y: start_pos,
                    },
                    Point {
                        x: plot_right,
                        y: start_pos,
                    },
                ),
            };
            forecast_zone_primitives.push(ChartPrimitive::Line {
                start,
                end,
                stroke: divider_stroke,
            });
        }
        ChartPrimitive::push_tagged(
            &mut primitives,
            ChartTag::Chrome(ChartChromeKind::ForecastZone),
            forecast_zone_primitives,
        );
    }

    // 2. Gridlines and 3. Axis spines.
    emit_gridlines_and_axes(
        &mut primitives,
        spec.orientation,
        spec.chrome,
        plot_box,
        &solved.domain,
        &value_scale,
        theme,
    )?;

    // 4. Value ticks, 5. Category labels, 6. Axis label.
    ChartPrimitive::push_tagged(
        &mut primitives,
        ChartTag::Chrome(ChartChromeKind::Axis),
        axis_primitives,
    );

    // 7. Clipped plot primitives wrapped in ClipRect { rect: plot_box, children }.
    //    When `series_unclipped_primitives` is non-empty (e.g. unclipped lollipop dots),
    //    layer strictly as `[ClipRect(bands + stems), series_unclipped_primitives,
    //    optional ClipRect(overlay marks)]` (omitting empty ClipRect wrappers); otherwise
    //    emit the single existing ClipRect so all existing charts stay bit-for-bit identical.
    if ctx.series_unclipped_primitives.is_empty() {
        if !ctx.clipped_primitives.is_empty() {
            primitives.push(ChartPrimitive::ClipRect {
                rect: plot_box,
                children: ctx.clipped_primitives,
            });
        }
    } else {
        let split = ctx
            .series_clipped_end
            .unwrap_or(ctx.clipped_primitives.len())
            .min(ctx.clipped_primitives.len());
        let overlay_clipped = ctx.clipped_primitives.split_off(split);
        if !ctx.clipped_primitives.is_empty() {
            primitives.push(ChartPrimitive::ClipRect {
                rect: plot_box,
                children: ctx.clipped_primitives,
            });
        }
        primitives.extend(ctx.series_unclipped_primitives);
        if !overlay_clipped.is_empty() {
            primitives.push(ChartPrimitive::ClipRect {
                rect: plot_box,
                children: overlay_clipped,
            });
        }
    }

    // 8. Unclipped plot primitives.
    primitives.extend(ctx.unclipped_primitives);

    // 9. Legend primitives (external or corner card).
    ChartPrimitive::push_tagged(
        &mut primitives,
        ChartTag::Chrome(ChartChromeKind::Legend),
        legend_primitives,
    );

    let zero_baseline = zero_baseline_policy.resolve(spec.orientation, &value_scale)?;

    let category_ticks = match spec.orientation {
        ChartOrientation::Vertical if category_tick_boxes.len() < spec.categories.len() => Some(
            ChartCategoryTickStats::new(category_tick_boxes.len(), spec.categories.len())?,
        ),
        ChartOrientation::Vertical | ChartOrientation::Horizontal => None,
    };

    let legend = build_cartesian_legend_stats(
        solved.legend_loc,
        internal.legend_grid.as_ref(),
        ctx.corner_legend_overlaps_series,
    );

    Ok(ChartOutput {
        scene: ChartScene {
            viewport,
            plot_box,
            font_families: theme.font_families.clone(),
            primitives,
            zero_baseline,
            compact_mode: solved.resolved_viewport.compact_mode(),
            clip_state: ctx.clip_state,
            domains: Some(domains),
            category_ticks,
            legend,
            value_labels: None,
            segment_labels: None,
            end_labels: None,
            stacked_area: None,
            polar: None,
            sankey: None,
            treemap: None,
        },
        diagnostics,
    })
}
