//! Dual-numeric XY Cartesian framing, `plotBox` margin solver, and inline 1:1 bubble size legend.

use std::num::NonZeroUsize;

use crate::charts::legend::{
    ExternalLegendBox, FrameMargins, FrameSpacing, LEGEND_WEIGHT, LegendEntry, LegendGridEmitEnv,
    LegendGridLayout, SWATCH_LABEL_GAP_PT, ViewportDensity, clamp_plot_box, emit_legend_grid_at,
    format_chart_too_small_message, measured_line_height, validate_legend_entries,
};
use crate::charts::multi_scenario_lines::{PavLabelInput, cap_center_offsets, solve_pav_1d};
use crate::charts::scales::{
    LogTickSpacing, NiceAxisDomain, NiceLog10Domain, NumericScale, format_axis_ticks_with_mode,
    validate_chart_text, validate_optional_chart_text,
};
use crate::charts::scene::{
    ChartClipState, ChartDiagnostic, ChartError, ChartOutput, ChartPrimitive, ChartResolvedDomains,
    ChartScene, ChartStroke, ChartText, ChartTextAnchor, ChartTextBaseline, ChartViewport,
    PathCommand, TextBoxMetrics, chart_text_aabb, point_from_f64, pt_from_f64, pt_non_neg_from_f64,
};
use crate::charts::tag::{ChartChromeKind, ChartTag};
use crate::charts::theme::{ChartTheme, ResolvedChartViewport};
use crate::diagnostic::{DiagnosticCode, Severity};
use crate::format::ValueFormatSpec;
use crate::geometry::{GeometryError, GeometryErrorKind, Point, Pt, Rect};
use crate::spec::{
    BubbleSizeLegendLoc, BubbleSizeLegendStyle, ChartVisibility, NumericScaleKind, StrokeStyle,
    TickUnitMode, XAxisPosition, XyGridlinesMode, XyTickMarksMode, XyZeroBaselineMode,
};
use crate::text::{FontMeasurer, MissingGlyph, TextMeasureStyle, format_missing_glyphs_message};

use super::axis::{
    GRIDLINE_WIDTH_PT, GridlineSkips, emit_bottom_spine, emit_horizontal_value_gridlines,
    emit_horizontal_zero_baseline_line, emit_left_spine, emit_top_spine,
    emit_vertical_value_gridlines, emit_vertical_zero_baseline_line, push_frame_text,
};
use super::layout::{MeasuredTicks, measure_legend_grid, measure_value_ticks, validate_frame_pads};
use super::legend::{
    LegendRenderEnv, build_cartesian_legend_stats, compute_corner_legend_card, emit_legend,
    external_legend_origin_x_for_width,
};
use super::{
    AXIS_LABEL_WEIGHT, AXIS_LINE_WIDTH_PT, ChartLegendLoc, TICK_WEIGHT, ValueDomainMode,
    max_ticks_for_compact, solve_axis_domain,
};

const SIZE_LEGEND_TITLE_WEIGHT: u16 = 500;
const MIN_LOG_SUB_DECADE_PT: f64 = 28.0;
const MIN_LOG_MULTI_DECADE_PT: f64 = 4.0;
const NESTED_SIZE_LEADER_REGULAR_PT: f64 = 12.0;
const NESTED_SIZE_LEADER_COMPACT_PT: f64 = 9.0;
const NESTED_SIZE_PAV_GAP_REGULAR_PT: f64 = 2.0;
const NESTED_SIZE_PAV_GAP_COMPACT_PT: f64 = 1.5;
const NESTED_SIZE_LEADER_STROKE_PT: f64 = 0.6;
const NESTED_SIZE_LEADER_INSET_PT: f64 = 1.5;
const NESTED_SIZE_STRAIGHT_TOL_PT: f64 = 0.5;

/// Single 1:1 true-scale sample rendered inside a `BubbleSizeLegendSpec`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BubbleSizeLegendSample {
    pub label: String,
    pub radius: Pt,
}

/// Optional 1:1 true-scale bubble size legend (`Inline` or `Nested`) attached to an XY frame.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BubbleSizeLegendSpec {
    pub loc: BubbleSizeLegendLoc,
    pub style: BubbleSizeLegendStyle,
    pub title: Option<String>,
    pub stroke_width: Pt,
    pub samples: Vec<BubbleSizeLegendSample>,
}

/// Shared frame-subtraction, spine/zero-baseline, tick-mark, X-axis placement, and tick-unit
/// controls across all 3 dual-linear XY chart presets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct XyChrome {
    pub x_axis: ChartVisibility,
    pub y_axis: ChartVisibility,
    pub gridlines: XyGridlinesMode,
    pub x_spine: ChartVisibility,
    pub y_spine: ChartVisibility,
    pub zero_baseline: XyZeroBaselineMode,
    pub tick_marks: XyTickMarksMode,
    pub x_axis_position: XAxisPosition,
    pub tick_units: TickUnitMode,
}

impl Default for XyChrome {
    fn default() -> Self {
        Self {
            x_axis: ChartVisibility::Visible,
            y_axis: ChartVisibility::Visible,
            gridlines: XyGridlinesMode::Both,
            x_spine: ChartVisibility::Visible,
            y_spine: ChartVisibility::Visible,
            zero_baseline: XyZeroBaselineMode::Both,
            tick_marks: XyTickMarksMode::None,
            x_axis_position: XAxisPosition::Bottom,
            tick_units: TickUnitMode::All,
        }
    }
}

/// Declarative dual-numeric XY Cartesian frame geometry, domains, axis labels, and legends.
#[derive(Debug, Clone, PartialEq)]
pub struct XyCartesianFrameSpec {
    pub x_domain_values: Vec<f64>,
    pub x_extra_domain_values: Vec<f64>,
    pub x_scale: NumericScaleKind,
    pub x_domain_mode: ValueDomainMode,
    pub x_explicit_lim: Option<(f64, f64)>,
    pub x_axis_label: Option<String>,
    pub x_value_fmt: Option<ValueFormatSpec>,
    pub y_domain_values: Vec<f64>,
    pub y_extra_domain_values: Vec<f64>,
    pub y_scale: NumericScaleKind,
    pub y_domain_mode: ValueDomainMode,
    pub y_explicit_lim: Option<(f64, f64)>,
    pub y_axis_label: Option<String>,
    pub y_value_fmt: Option<ValueFormatSpec>,
    pub legend_entries: Vec<LegendEntry>,
    pub legend_loc: Option<ChartLegendLoc>,
    pub legend_ncol: Option<NonZeroUsize>,
    pub size_legend: Option<BubbleSizeLegendSpec>,
    pub chrome: XyChrome,
    pub top_pad: Pt,
    pub bottom_pad: Pt,
    pub right_pad: Pt,
    pub left_pad: Pt,
}

/// Solved dual-numeric XY `plotBox`, resolved X/Y domains and ticks, and legend placement.
#[derive(Debug, Clone, PartialEq)]
pub struct SolvedXyPlotBox {
    pub resolved_viewport: ResolvedChartViewport,
    pub plot_box: Rect,
    pub raw_plot_width: f64,
    pub raw_plot_height: f64,
    pub too_small: bool,
    pub x_domain: NiceAxisDomain,
    pub x_formatted_ticks: Vec<String>,
    pub y_domain: NiceAxisDomain,
    pub y_formatted_ticks: Vec<String>,
    pub legend_loc: ChartLegendLoc,
    pub legend_card_box: Option<Rect>,
    pub size_legend_loc: BubbleSizeLegendLoc,
}

/// Mutable plot-rendering context supplied to `render_xy_cartesian_frame_with_premeasured` callbacks.
pub(crate) struct XyPlotContext<'a> {
    pub plot_box: Rect,
    pub resolved_viewport: ResolvedChartViewport,
    pub x_scale: &'a NumericScale,
    pub y_scale: &'a NumericScale,
    pub legend_card_box: Option<Rect>,
    pub external_legend_boxes: &'a [ExternalLegendBox],
    pub frame_label_boxes: &'a [Rect],
    pub corner_legend_overlaps_series: bool,
    pub theme: &'a ChartTheme,
    pub fonts: &'a dyn FontMeasurer,
    pub clipped_primitives: Vec<ChartPrimitive>,
    pub unclipped_primitives: Vec<ChartPrimitive>,
    pub clip_state: ChartClipState,
    pub diagnostics: Vec<ChartDiagnostic>,
    pub missing_glyphs: Vec<MissingGlyph>,
}

enum MeasuredSizeLegendItem {
    Title {
        text: String,
        metrics: TextBoxMetrics,
        width: f64,
        height: f64,
    },
    Sample {
        label: String,
        radius: Pt,
        metrics: TextBoxMetrics,
        width: f64,
        height: f64,
    },
}

impl MeasuredSizeLegendItem {
    const fn width(&self) -> f64 {
        match self {
            Self::Title { width, .. } | Self::Sample { width, .. } => *width,
        }
    }

    const fn height(&self) -> f64 {
        match self {
            Self::Title { height, .. } | Self::Sample { height, .. } => *height,
        }
    }
}

struct SizeLegendRow {
    item_range: std::ops::Range<usize>,
    width: f64,
    height: f64,
}

struct MeasuredNestedSizeTitle {
    text: String,
    metrics: TextBoxMetrics,
    width: f64,
    height: f64,
}

struct MeasuredNestedSizeSample {
    label: String,
    radius: Pt,
    outer_r: f64,
    y_top: f64,
    relaxed_y: f64,
    metrics: TextBoxMetrics,
}

enum MeasuredSizeLegendLayout {
    Inline {
        stroke_width: Pt,
        items: Vec<MeasuredSizeLegendItem>,
        rows: Vec<SizeLegendRow>,
        total_width: f64,
        total_height: f64,
    },
    Nested {
        stroke_width: Pt,
        title: Option<MeasuredNestedSizeTitle>,
        samples: Vec<MeasuredNestedSizeSample>,
        outer_r_max: f64,
        y_base: f64,
        shift_y: f64,
        leader_len: f64,
        total_width: f64,
        total_height: f64,
    },
}

impl MeasuredSizeLegendLayout {
    const fn total_width(&self) -> f64 {
        match self {
            Self::Inline { total_width, .. } | Self::Nested { total_width, .. } => *total_width,
        }
    }

    const fn total_height(&self) -> f64 {
        match self {
            Self::Inline { total_height, .. } | Self::Nested { total_height, .. } => *total_height,
        }
    }

    const fn can_share_row(&self) -> bool {
        match self {
            Self::Inline { rows, .. } => rows.len() == 1,
            Self::Nested { .. } => true,
        }
    }
}

#[derive(Debug, Clone, Copy)]
enum XyTopLabelLayout {
    None,
    YOnly,
    XOnly,
    SharedRow,
    Stacked { y_row_h: f64 },
}

struct MeasuredXyFrameMetrics {
    x_tick_h: f64,
    x_tick_max_descent: f64,
    top_tick_offset: f64,
    top_label_layout: XyTopLabelLayout,
    top_legend_stack_h: f64,
    series_top_h: f64,
    x_tick_metrics: Vec<TextBoxMetrics>,
    y_tick_metrics: Vec<TextBoxMetrics>,
    x_axis_label_metric: Option<TextBoxMetrics>,
    y_axis_label_metric: Option<TextBoxMetrics>,
    legend_label_metrics: Vec<TextBoxMetrics>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SharedLegendEdge {
    Top,
    Bottom,
}

#[derive(Debug, Clone, Copy)]
enum ExternalLegendPairing {
    Stacked,
    SharedRow {
        edge: SharedLegendEdge,
        combined_w: f64,
        row_h: f64,
    },
}

struct InternalXyPlotBox {
    solved: SolvedXyPlotBox,
    missing_glyphs: Vec<MissingGlyph>,
    metrics: MeasuredXyFrameMetrics,
    legend_grid: Option<LegendGridLayout>,
    size_legend_layout: Option<MeasuredSizeLegendLayout>,
    legend_pairing: ExternalLegendPairing,
}

/// Solves exact `FontMeasurer`-driven dual-linear XY margins and `plotBox` bounds.
#[cfg(test)]
pub(crate) fn solve_xy_plot_box(
    spec: &XyCartesianFrameSpec,
    viewport: ChartViewport,
    theme: &ChartTheme,
    fonts: &dyn FontMeasurer,
) -> Result<SolvedXyPlotBox, ChartError> {
    let internal = solve_xy_plot_box_internal(spec, viewport, theme, fonts)?;
    Ok(internal.solved)
}

/// Renders a standalone dual-linear XY Cartesian frame.
#[cfg(test)]
pub(crate) fn render_xy_cartesian_frame(
    spec: &XyCartesianFrameSpec,
    viewport: ChartViewport,
    theme: &ChartTheme,
    fonts: &dyn FontMeasurer,
) -> Result<ChartOutput, ChartError> {
    render_xy_cartesian_frame_with(spec, viewport, theme, fonts, |_| Ok(()))
}

/// Renders a dual-linear XY Cartesian frame with a caller plot callback.
#[cfg(test)]
pub(crate) fn render_xy_cartesian_frame_with<F>(
    spec: &XyCartesianFrameSpec,
    viewport: ChartViewport,
    theme: &ChartTheme,
    fonts: &dyn FontMeasurer,
    render_plot: F,
) -> Result<ChartOutput, ChartError>
where
    F: FnOnce(&mut XyPlotContext<'_>) -> Result<(), ChartError>,
{
    render_xy_cartesian_frame_with_premeasured(spec, viewport, theme, fonts, &[], render_plot)
}

/// Renders a dual-linear XY frame preserving caller pre-measured `MissingGlyph`s across both
/// readable and `CHART_TOO_SMALL` viewports.
pub(crate) fn render_xy_cartesian_frame_with_premeasured<F>(
    spec: &XyCartesianFrameSpec,
    viewport: ChartViewport,
    theme: &ChartTheme,
    fonts: &dyn FontMeasurer,
    premeasured_missing_glyphs: &[MissingGlyph],
    render_plot: F,
) -> Result<ChartOutput, ChartError>
where
    F: FnOnce(&mut XyPlotContext<'_>) -> Result<(), ChartError>,
{
    let internal = solve_xy_plot_box_internal(spec, viewport, theme, fonts)?;
    let solved = internal.solved;
    let mut missing_glyphs = internal.missing_glyphs;
    missing_glyphs.extend_from_slice(premeasured_missing_glyphs);
    let mut diagnostics = Vec::new();
    let domains = ChartResolvedDomains::Xy {
        x: solved.x_domain.bounds()?,
        y: solved.y_domain.bounds()?,
        x_scale: spec.x_scale,
        y_scale: spec.y_scale,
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

    let x_scale = NumericScale::new(
        spec.x_scale,
        (solved.x_domain.min(), solved.x_domain.max()),
        (plot_left, plot_right),
    )?;
    let y_scale = NumericScale::new(
        spec.y_scale,
        (solved.y_domain.min(), solved.y_domain.max()),
        (plot_bottom, plot_top),
    )?;

    let spacing =
        FrameSpacing::for_density(ViewportDensity::from_resolved(solved.resolved_viewport));

    let mut axis_primitives = Vec::new();
    let mut frame_label_boxes = Vec::new();
    emit_xy_axis_labels_and_ticks(
        &mut axis_primitives,
        &mut frame_label_boxes,
        &XyAxisRenderEnv {
            spec,
            solved: &solved,
            x_scale: &x_scale,
            y_scale: &y_scale,
            metrics: &internal.metrics,
            spacing,
            theme,
        },
    )?;

    let mut legend_primitives = Vec::new();
    let mut external_legend_boxes = Vec::new();
    match internal.legend_pairing {
        ExternalLegendPairing::SharedRow {
            edge,
            combined_w,
            row_h,
        } => {
            if let (Some(legend_grid), Some(size_layout)) =
                (&internal.legend_grid, &internal.size_legend_layout)
            {
                let band_origin_x =
                    external_legend_origin_x_for_width(combined_w, plot_box, spacing);
                let band_origin_y = match edge {
                    SharedLegendEdge::Top => spacing.pad_outer,
                    SharedLegendEdge::Bottom => {
                        let vh = f64::from(viewport.height().get());
                        (vh - spacing.pad_outer - row_h).max(0.0)
                    }
                };
                let series_origin_y = band_origin_y + 0.5 * (row_h - legend_grid.total_height);
                emit_legend_grid_at(
                    &mut legend_primitives,
                    Some(&mut external_legend_boxes),
                    &LegendGridEmitEnv {
                        entries: &spec.legend_entries,
                        grid: legend_grid,
                        label_metrics: &internal.metrics.legend_label_metrics,
                        origin_x: band_origin_x,
                        origin_y: series_origin_y,
                        legend_size: solved.resolved_viewport.typography.legend_size,
                        spacing,
                        theme,
                    },
                )?;
                let size_origin_x =
                    band_origin_x + legend_grid.total_width + spacing.legend_col_gap;
                let size_origin_y = band_origin_y + 0.5 * (row_h - size_layout.total_height());
                emit_bubble_size_legend_at(
                    &mut legend_primitives,
                    &mut external_legend_boxes,
                    &SizeLegendGridEmitEnv {
                        layout: size_layout,
                        origin_x: size_origin_x,
                        origin_y: size_origin_y,
                        legend_size: solved.resolved_viewport.typography.legend_size,
                        spacing,
                        theme,
                    },
                )?;
            }
        }
        ExternalLegendPairing::Stacked => {
            let size_bottom_offset = match solved.size_legend_loc {
                BubbleSizeLegendLoc::Bottom => internal
                    .size_legend_layout
                    .as_ref()
                    .map_or(0.0, |layout| layout.total_height() + spacing.legend_gap),
                BubbleSizeLegendLoc::Top | BubbleSizeLegendLoc::None => 0.0,
            };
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
                        bottom_offset_y: size_bottom_offset,
                        legend_size: solved.resolved_viewport.typography.legend_size,
                        spacing,
                        theme,
                    },
                )?;
            }
            if let Some(size_layout) = &internal.size_legend_layout {
                emit_bubble_size_legend(
                    &mut legend_primitives,
                    &mut external_legend_boxes,
                    size_layout,
                    solved.size_legend_loc,
                    &SizeLegendEmitEnv {
                        plot_box,
                        viewport,
                        series_top_h: internal.metrics.series_top_h,
                        legend_size: solved.resolved_viewport.typography.legend_size,
                        spacing,
                        theme,
                    },
                )?;
            }
        }
    }

    let mut ctx = XyPlotContext {
        plot_box,
        resolved_viewport: solved.resolved_viewport,
        x_scale: &x_scale,
        y_scale: &y_scale,
        legend_card_box: solved.legend_card_box,
        external_legend_boxes: &external_legend_boxes,
        frame_label_boxes: &frame_label_boxes,
        corner_legend_overlaps_series: false,
        theme,
        fonts,
        clipped_primitives: Vec::new(),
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

    // 1. Gridlines (0.5pt), X/Y spines & deduplicated zero baselines (0.75pt).
    let grid_stroke = ChartStroke {
        color: theme.grid_color,
        width: pt_non_neg_from_f64("grid.width", GRIDLINE_WIDTH_PT)?,
        style: StrokeStyle::Solid,
    };
    let axis_stroke = ChartStroke {
        color: theme.axis_color,
        width: pt_non_neg_from_f64("axis.width", AXIS_LINE_WIDTH_PT)?,
        style: StrokeStyle::Solid,
    };
    let mut grid_primitives = Vec::new();
    let mut spine_primitives = Vec::new();
    let emit_bottom = match (spec.chrome.x_spine, spec.chrome.x_axis_position) {
        (ChartVisibility::Visible, XAxisPosition::Bottom) => true,
        (ChartVisibility::Visible, XAxisPosition::Top)
        | (ChartVisibility::Hidden, XAxisPosition::Bottom | XAxisPosition::Top) => false,
    };
    let emit_top = match (spec.chrome.x_spine, spec.chrome.x_axis_position) {
        (ChartVisibility::Visible, XAxisPosition::Top) => true,
        (ChartVisibility::Visible, XAxisPosition::Bottom)
        | (ChartVisibility::Hidden, XAxisPosition::Bottom | XAxisPosition::Top) => false,
    };
    let emit_left = match spec.chrome.y_spine {
        ChartVisibility::Visible => true,
        ChartVisibility::Hidden => false,
    };
    let h_zero_scale = match &y_scale {
        NumericScale::Linear(lin)
            if spec.chrome.zero_baseline.show_horizontal()
                && solved.y_domain.min() <= 0.0
                && solved.y_domain.max() >= 0.0
                && !(emit_bottom && solved.y_domain.min() == 0.0)
                && !(emit_top && solved.y_domain.max() == 0.0) =>
        {
            Some(lin)
        }
        NumericScale::Linear(_) | NumericScale::Log10(_) => None,
    };
    let v_zero_scale = match &x_scale {
        NumericScale::Linear(lin)
            if spec.chrome.zero_baseline.show_vertical()
                && solved.x_domain.min() <= 0.0
                && solved.x_domain.max() >= 0.0
                && !(emit_left && solved.x_domain.min() == 0.0) =>
        {
            Some(lin)
        }
        NumericScale::Linear(_) | NumericScale::Log10(_) => None,
    };

    if spec.chrome.gridlines.show_horizontal() {
        emit_horizontal_value_gridlines(
            &mut grid_primitives,
            plot_box,
            solved.y_domain.ticks(),
            y_scale,
            grid_stroke,
            GridlineSkips {
                min: emit_bottom,
                max: emit_top,
                zero: h_zero_scale.is_some(),
            },
        )?;
    }
    if spec.chrome.gridlines.show_vertical() {
        emit_vertical_value_gridlines(
            &mut grid_primitives,
            plot_box,
            solved.x_domain.ticks(),
            x_scale,
            grid_stroke,
            GridlineSkips {
                min: emit_left,
                max: false,
                zero: v_zero_scale.is_some(),
            },
        )?;
    }
    if emit_bottom {
        emit_bottom_spine(&mut spine_primitives, plot_box, axis_stroke)?;
    }
    if emit_top {
        emit_top_spine(&mut spine_primitives, plot_box, axis_stroke)?;
    }
    if emit_left {
        emit_left_spine(&mut spine_primitives, plot_box, axis_stroke)?;
    }
    if let Some(lin) = h_zero_scale {
        emit_horizontal_zero_baseline_line(&mut spine_primitives, plot_box, lin, axis_stroke)?;
    }
    if let Some(lin) = v_zero_scale {
        emit_vertical_zero_baseline_line(&mut spine_primitives, plot_box, lin, axis_stroke)?;
    }
    ChartPrimitive::push_tagged(
        &mut primitives,
        ChartTag::Chrome(ChartChromeKind::Grid),
        grid_primitives,
    );
    ChartPrimitive::push_tagged(
        &mut primitives,
        ChartTag::Chrome(ChartChromeKind::Axis),
        spine_primitives,
    );

    // 2. Axis ticks & xAxisLabel / yAxisLabel.
    ChartPrimitive::push_tagged(
        &mut primitives,
        ChartTag::Chrome(ChartChromeKind::Axis),
        axis_primitives,
    );

    // 3. Clipped plot primitives wrapped in ClipRect { rect: plot_box, children }.
    if !ctx.clipped_primitives.is_empty() {
        primitives.push(ChartPrimitive::ClipRect {
            rect: plot_box,
            children: ctx.clipped_primitives,
        });
    }

    // 4. Unclipped plot primitives.
    primitives.extend(ctx.unclipped_primitives);

    // 5. Series legend (external or corner card) and inline bubble size legend.
    ChartPrimitive::push_tagged(
        &mut primitives,
        ChartTag::Chrome(ChartChromeKind::Legend),
        legend_primitives,
    );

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
            zero_baseline: None,
            compact_mode: solved.resolved_viewport.compact_mode(),
            clip_state: ctx.clip_state,
            domains: Some(domains),
            category_ticks: None,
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

fn solve_xy_plot_box_internal(
    spec: &XyCartesianFrameSpec,
    viewport: ChartViewport,
    theme: &ChartTheme,
    fonts: &dyn FontMeasurer,
) -> Result<InternalXyPlotBox, ChartError> {
    let resolved_viewport = theme.resolve_viewport(viewport)?;
    validate_xy_frame_spec(spec)?;

    let x_max_ticks = max_ticks_for_compact(resolved_viewport.is_narrow);
    let y_max_ticks = max_ticks_for_compact(resolved_viewport.is_short);

    let x_domain = solve_axis_domain(
        spec.x_scale,
        &spec.x_domain_values,
        &spec.x_extra_domain_values,
        spec.x_domain_mode,
        spec.x_explicit_lim,
        x_max_ticks,
    )?;
    let x_formatted_ticks =
        format_axis_ticks_with_mode(&x_domain, spec.x_value_fmt.as_ref(), spec.chrome.tick_units)?;

    let y_domain = solve_axis_domain(
        spec.y_scale,
        &spec.y_domain_values,
        &spec.y_extra_domain_values,
        spec.y_domain_mode,
        spec.y_explicit_lim,
        y_max_ticks,
    )?;
    let y_formatted_ticks =
        format_axis_ticks_with_mode(&y_domain, spec.y_value_fmt.as_ref(), spec.chrome.tick_units)?;

    let legend_loc = if spec.legend_entries.is_empty() {
        ChartLegendLoc::None
    } else {
        spec.legend_loc.unwrap_or(ChartLegendLoc::Top)
    };
    let size_legend_loc = match &spec.size_legend {
        Some(sl) if !sl.samples.is_empty() => sl.loc,
        Some(_) | None => BubbleSizeLegendLoc::None,
    };

    let family_refs: Vec<&str> = theme.font_families.iter().map(String::as_str).collect();
    let typo = resolved_viewport.typography;
    let spacing = FrameSpacing::for_density(ViewportDensity::from_resolved(resolved_viewport));

    let tick_style = TextMeasureStyle {
        families: &family_refs,
        size: typo.tick_size,
        weight: TICK_WEIGHT,
        italic: false,
        letter_spacing: Pt::ZERO,
        tnum: true,
    };
    let axis_label_style = TextMeasureStyle {
        families: &family_refs,
        size: typo.axis_label_size,
        weight: AXIS_LABEL_WEIGHT,
        italic: false,
        letter_spacing: Pt::ZERO,
        tnum: false,
    };
    let legend_style = TextMeasureStyle {
        families: &family_refs,
        size: typo.legend_size,
        weight: LEGEND_WEIGHT,
        italic: false,
        letter_spacing: Pt::ZERO,
        tnum: false,
    };

    let mut missing_glyphs = Vec::new();

    let x_ticks = match spec.chrome.x_axis {
        ChartVisibility::Visible => {
            measure_value_ticks(&x_formatted_ticks, &tick_style, fonts, &mut missing_glyphs)
        }
        ChartVisibility::Hidden => MeasuredTicks::empty(),
    };
    let y_ticks = match spec.chrome.y_axis {
        ChartVisibility::Visible => {
            measure_value_ticks(&y_formatted_ticks, &tick_style, fonts, &mut missing_glyphs)
        }
        ChartVisibility::Hidden => MeasuredTicks::empty(),
    };

    let (x_axis_label_h, x_axis_label_metric) = if let Some(label) = spec.x_axis_label.as_deref() {
        let measured = fonts.measure_text(label, &axis_label_style);
        let metric = TextBoxMetrics::from_measured(&measured);
        let h = measured_line_height(&measured, typo.axis_label_size);
        missing_glyphs.extend(measured.missing_glyphs);
        (h, Some(metric))
    } else {
        (0.0, None)
    };
    let (y_axis_label_h, y_axis_label_metric) = if let Some(label) = spec.y_axis_label.as_deref() {
        let measured = fonts.measure_text(label, &axis_label_style);
        let metric = TextBoxMetrics::from_measured(&measured);
        let h = measured_line_height(&measured, typo.axis_label_size);
        missing_glyphs.extend(measured.missing_glyphs);
        (h, Some(metric))
    } else {
        (0.0, None)
    };

    let vw = f64::from(viewport.width().get());
    let vh = f64::from(viewport.height().get());
    let (legend_grid, legend_label_metrics) = measure_legend_grid(
        &spec.legend_entries,
        legend_loc,
        spec.legend_ncol,
        vw,
        spacing,
        &legend_style,
        (fonts, &mut missing_glyphs),
    );

    let external_avail_w = (vw - 2.0 * spacing.pad_outer).max(0.0);
    let size_legend_layout = match size_legend_loc {
        BubbleSizeLegendLoc::Top | BubbleSizeLegendLoc::Bottom => {
            spec.size_legend.as_ref().map(|sl| {
                measure_bubble_size_legend(
                    sl,
                    &family_refs,
                    typo.legend_size,
                    external_avail_w,
                    spacing,
                    resolved_viewport.is_compact,
                    (fonts, &mut missing_glyphs),
                )
            })
        }
        BubbleSizeLegendLoc::None => None,
    };

    let shared_edge = match legend_loc {
        ChartLegendLoc::Top => match size_legend_loc {
            BubbleSizeLegendLoc::Top => Some(SharedLegendEdge::Top),
            BubbleSizeLegendLoc::Bottom | BubbleSizeLegendLoc::None => None,
        },
        ChartLegendLoc::Bottom => match size_legend_loc {
            BubbleSizeLegendLoc::Bottom => Some(SharedLegendEdge::Bottom),
            BubbleSizeLegendLoc::Top | BubbleSizeLegendLoc::None => None,
        },
        ChartLegendLoc::UpperLeft
        | ChartLegendLoc::UpperRight
        | ChartLegendLoc::LowerLeft
        | ChartLegendLoc::LowerRight
        | ChartLegendLoc::None => None,
    };
    let legend_pairing = if let (Some(edge), Some(grid), Some(size)) =
        (shared_edge, &legend_grid, &size_legend_layout)
        && grid.rows.get() == 1
        && size.can_share_row()
    {
        let combined_w = grid.total_width + spacing.legend_col_gap + size.total_width();
        if combined_w <= external_avail_w {
            ExternalLegendPairing::SharedRow {
                edge,
                combined_w,
                row_h: grid.total_height.max(size.total_height()),
            }
        } else {
            ExternalLegendPairing::Stacked
        }
    } else {
        ExternalLegendPairing::Stacked
    };

    let legend_block_h = legend_grid.as_ref().map_or(0.0, |grid| grid.total_height);
    let size_block_h = size_legend_layout
        .as_ref()
        .map_or(0.0, MeasuredSizeLegendLayout::total_height);

    let (series_top_h, top_legend_stack_h, bottom_legend_stack_h) = match legend_pairing {
        ExternalLegendPairing::SharedRow {
            edge: SharedLegendEdge::Top,
            row_h,
            ..
        } => (0.0, row_h + spacing.legend_gap, 0.0),
        ExternalLegendPairing::SharedRow {
            edge: SharedLegendEdge::Bottom,
            row_h,
            ..
        } => (0.0, 0.0, spacing.legend_gap + row_h),
        ExternalLegendPairing::Stacked => {
            let series_top_h = match legend_loc {
                ChartLegendLoc::Top => legend_block_h + spacing.legend_gap,
                ChartLegendLoc::Bottom
                | ChartLegendLoc::UpperLeft
                | ChartLegendLoc::UpperRight
                | ChartLegendLoc::LowerLeft
                | ChartLegendLoc::LowerRight
                | ChartLegendLoc::None => 0.0,
            };
            let size_top_h = match size_legend_loc {
                BubbleSizeLegendLoc::Top => size_block_h + spacing.legend_gap,
                BubbleSizeLegendLoc::Bottom | BubbleSizeLegendLoc::None => 0.0,
            };
            let series_bottom_h = match legend_loc {
                ChartLegendLoc::Bottom => spacing.legend_gap + legend_block_h,
                ChartLegendLoc::Top
                | ChartLegendLoc::UpperLeft
                | ChartLegendLoc::UpperRight
                | ChartLegendLoc::LowerLeft
                | ChartLegendLoc::LowerRight
                | ChartLegendLoc::None => 0.0,
            };
            let size_bottom_h = match size_legend_loc {
                BubbleSizeLegendLoc::Bottom => spacing.legend_gap + size_block_h,
                BubbleSizeLegendLoc::Top | BubbleSizeLegendLoc::None => 0.0,
            };
            (
                series_top_h,
                series_top_h + size_top_h,
                series_bottom_h + size_bottom_h,
            )
        }
    };

    let top_pad_f64 = f64::from(spec.top_pad.get());
    let bottom_pad_f64 = f64::from(spec.bottom_pad.get());
    let right_pad_f64 = f64::from(spec.right_pad.get());
    let left_pad_f64 = f64::from(spec.left_pad.get());

    let x_tick_mark_len = if spec.chrome.tick_marks.show_x() {
        spacing.tick_mark_len
    } else {
        0.0
    };
    let y_tick_mark_len = if spec.chrome.tick_marks.show_y() {
        spacing.tick_mark_len
    } else {
        0.0
    };

    let y_tick_band_w = match spec.chrome.y_axis {
        ChartVisibility::Visible => y_ticks.max_w + spacing.tick_gap + y_tick_mark_len,
        ChartVisibility::Hidden => 0.0,
    };
    let margin_left = spacing.pad_outer + (y_tick_band_w + left_pad_f64).max(0.5 * x_ticks.first_w);
    let margin_right = spacing.pad_outer + (0.5 * x_ticks.last_w).max(right_pad_f64);

    let (margin_top, margin_bottom, top_tick_offset, top_label_layout) = match spec
        .chrome
        .x_axis_position
    {
        XAxisPosition::Bottom => {
            let y_axis_label_band = if spec.y_axis_label.is_some() {
                y_axis_label_h + spacing.axis_label_gap
            } else {
                0.0
            };
            let x_axis_label_band = if spec.x_axis_label.is_some() {
                spacing.axis_label_gap + x_axis_label_h
            } else {
                0.0
            };
            let top = spacing.pad_outer
                + top_legend_stack_h
                + y_axis_label_band
                + (0.5 * y_ticks.max_h).max(top_pad_f64);
            let bottom = match spec.chrome.x_axis {
                ChartVisibility::Visible => {
                    (bottom_pad_f64
                        + x_tick_mark_len
                        + spacing.tick_gap
                        + x_ticks.max_h
                        + x_axis_label_band)
                        .max(0.5 * y_ticks.max_h)
                        + bottom_legend_stack_h
                        + spacing.pad_outer
                }
                ChartVisibility::Hidden => {
                    let y_bottom_overhang = match spec.chrome.y_axis {
                        ChartVisibility::Visible => {
                            (0.5 * y_ticks.max_h).max(y_ticks.max_cap_center_bottom)
                        }
                        ChartVisibility::Hidden => 0.0,
                    };
                    (bottom_pad_f64 + x_axis_label_band).max(y_bottom_overhang)
                        + bottom_legend_stack_h
                        + spacing.pad_outer
                }
            };
            let label_layout = if spec.y_axis_label.is_some() {
                XyTopLabelLayout::YOnly
            } else {
                XyTopLabelLayout::None
            };
            (top, bottom, 0.0, label_layout)
        }
        XAxisPosition::Top => {
            let solved_pw = (vw - margin_left - margin_right).max(0.0);
            let y_label_w = y_axis_label_metric.map_or(0.0, |m| f64::from(m.width.get()));
            let x_label_w = x_axis_label_metric.map_or(0.0, |m| f64::from(m.width.get()));
            let (top_label_layout, top_label_band) =
                match (spec.y_axis_label.is_some(), spec.x_axis_label.is_some()) {
                    (false, false) => (XyTopLabelLayout::None, 0.0),
                    (true, false) => (
                        XyTopLabelLayout::YOnly,
                        y_axis_label_h + spacing.axis_label_gap,
                    ),
                    (false, true) => (
                        XyTopLabelLayout::XOnly,
                        x_axis_label_h + spacing.axis_label_gap,
                    ),
                    (true, true) => {
                        if solved_pw > 0.0
                            && y_label_w + spacing.legend_col_gap + 0.5 * x_label_w
                                <= 0.5 * solved_pw
                        {
                            (
                                XyTopLabelLayout::SharedRow,
                                y_axis_label_h.max(x_axis_label_h) + spacing.axis_label_gap,
                            )
                        } else {
                            (
                                XyTopLabelLayout::Stacked {
                                    y_row_h: y_axis_label_h,
                                },
                                y_axis_label_h
                                    + spacing.axis_label_gap
                                    + x_axis_label_h
                                    + spacing.axis_label_gap,
                            )
                        }
                    }
                };

            let y_top_overhang = match spec.chrome.y_axis {
                ChartVisibility::Visible => (0.5 * y_ticks.max_h).max(y_ticks.max_cap_center_top),
                ChartVisibility::Hidden => 0.0,
            };
            let y_bottom_overhang = match spec.chrome.y_axis {
                ChartVisibility::Visible => {
                    (0.5 * y_ticks.max_h).max(y_ticks.max_cap_center_bottom)
                }
                ChartVisibility::Hidden => 0.0,
            };

            let (top, top_tick_offset) = match spec.chrome.x_axis {
                ChartVisibility::Visible => {
                    let offset = y_top_overhang.max(top_pad_f64).max(x_tick_mark_len);
                    let top_tick_band_h = x_ticks.top_tick_band_h();
                    let top = spacing.pad_outer
                        + top_legend_stack_h
                        + top_label_band
                        + top_tick_band_h
                        + spacing.tick_gap
                        + offset;
                    (top, offset)
                }
                ChartVisibility::Hidden => {
                    let top = spacing.pad_outer
                        + top_legend_stack_h
                        + top_label_band
                        + y_top_overhang.max(top_pad_f64);
                    (top, 0.0)
                }
            };
            let bottom =
                y_bottom_overhang.max(bottom_pad_f64) + bottom_legend_stack_h + spacing.pad_outer;
            (top, bottom, top_tick_offset, top_label_layout)
        }
    };

    let (plot_box, raw_plot_width, raw_plot_height, too_small) = clamp_plot_box(
        vw,
        vh,
        FrameMargins {
            left: margin_left,
            right: margin_right,
            top: margin_top,
            bottom: margin_bottom,
        },
        theme,
    )?;

    let legend_card_box = if too_small {
        None
    } else if let Some(grid) = &legend_grid {
        compute_corner_legend_card(legend_loc, grid, plot_box, spacing)?
    } else {
        None
    };

    Ok(InternalXyPlotBox {
        solved: SolvedXyPlotBox {
            resolved_viewport,
            plot_box,
            raw_plot_width,
            raw_plot_height,
            too_small,
            x_domain,
            x_formatted_ticks,
            y_domain,
            y_formatted_ticks,
            legend_loc,
            legend_card_box,
            size_legend_loc,
        },
        missing_glyphs,
        metrics: MeasuredXyFrameMetrics {
            x_tick_h: x_ticks.max_h,
            x_tick_max_descent: x_ticks.max_descent,
            top_tick_offset,
            top_label_layout,
            top_legend_stack_h,
            series_top_h,
            x_tick_metrics: x_ticks.metrics,
            y_tick_metrics: y_ticks.metrics,
            x_axis_label_metric,
            y_axis_label_metric,
            legend_label_metrics,
        },
        legend_grid,
        size_legend_layout,
        legend_pairing,
    })
}

fn validate_xy_frame_spec(spec: &XyCartesianFrameSpec) -> Result<(), ChartError> {
    validate_frame_pads(spec.top_pad, spec.bottom_pad, spec.right_pad, spec.left_pad)?;
    validate_optional_chart_text("x_axis_label", spec.x_axis_label.as_deref())?;
    validate_optional_chart_text("y_axis_label", spec.y_axis_label.as_deref())?;
    match (spec.x_scale, spec.x_domain_mode) {
        (NumericScaleKind::Log10, ValueDomainMode::ZeroAnchored) => {
            return Err(ChartError::InvalidInput {
                field: "x_domain_mode",
                message: "zeroAnchored x_domain_mode is incompatible with log10 x_scale".to_owned(),
            });
        }
        (NumericScaleKind::Linear, ValueDomainMode::ZeroAnchored | ValueDomainMode::AutoFit)
        | (NumericScaleKind::Log10, ValueDomainMode::AutoFit) => {}
    }
    match (spec.y_scale, spec.y_domain_mode) {
        (NumericScaleKind::Log10, ValueDomainMode::ZeroAnchored) => {
            return Err(ChartError::InvalidInput {
                field: "y_domain_mode",
                message: "zeroAnchored y_domain_mode is incompatible with log10 y_scale".to_owned(),
            });
        }
        (NumericScaleKind::Linear, ValueDomainMode::ZeroAnchored | ValueDomainMode::AutoFit)
        | (NumericScaleKind::Log10, ValueDomainMode::AutoFit) => {}
    }
    match spec.chrome.x_axis {
        ChartVisibility::Hidden if spec.chrome.tick_marks.show_x() => {
            return Err(ChartError::InvalidInput {
                field: "chrome.tick_marks",
                message: "tick_marks cannot enable X tick marks when x_axis is Hidden".to_owned(),
            });
        }
        ChartVisibility::Visible | ChartVisibility::Hidden => {}
    }
    match spec.chrome.y_axis {
        ChartVisibility::Hidden if spec.chrome.tick_marks.show_y() => {
            return Err(ChartError::InvalidInput {
                field: "chrome.tick_marks",
                message: "tick_marks cannot enable Y tick marks when y_axis is Hidden".to_owned(),
            });
        }
        ChartVisibility::Visible | ChartVisibility::Hidden => {}
    }
    validate_legend_entries(&spec.legend_entries)?;
    if let Some(sl) = &spec.size_legend {
        validate_optional_chart_text("size_legend.title", sl.title.as_deref())?;
        if !sl.stroke_width.is_positive() {
            return Err(ChartError::Geometry(GeometryError {
                field: "size_legend.stroke_width",
                value: sl.stroke_width.get(),
                kind: GeometryErrorKind::NonPositive,
            }));
        }
        for (idx, sample) in sl.samples.iter().enumerate() {
            validate_chart_text(
                "size_legend.samples",
                &format!("size_legend.samples[{idx}].label"),
                &sample.label,
            )?;
            if !sample.radius.is_positive() {
                return Err(ChartError::Geometry(GeometryError {
                    field: "size_legend.samples.radius",
                    value: sample.radius.get(),
                    kind: GeometryErrorKind::NonPositive,
                }));
            }
        }
    }
    Ok(())
}

fn measure_bubble_size_legend(
    spec: &BubbleSizeLegendSpec,
    family_refs: &[&str],
    legend_size: Pt,
    avail_width: f64,
    spacing: FrameSpacing,
    is_compact: bool,
    measure_ctx: (&dyn FontMeasurer, &mut Vec<MissingGlyph>),
) -> MeasuredSizeLegendLayout {
    match spec.style {
        BubbleSizeLegendStyle::Inline => measure_inline_bubble_size_legend(
            spec,
            family_refs,
            legend_size,
            avail_width,
            spacing,
            measure_ctx,
        ),
        BubbleSizeLegendStyle::Nested => measure_nested_bubble_size_legend(
            spec,
            family_refs,
            legend_size,
            spacing,
            is_compact,
            measure_ctx,
        ),
    }
}

fn measure_inline_bubble_size_legend(
    spec: &BubbleSizeLegendSpec,
    family_refs: &[&str],
    legend_size: Pt,
    avail_width: f64,
    spacing: FrameSpacing,
    measure_ctx: (&dyn FontMeasurer, &mut Vec<MissingGlyph>),
) -> MeasuredSizeLegendLayout {
    let (fonts, missing_glyphs) = measure_ctx;
    let title_style = TextMeasureStyle {
        families: family_refs,
        size: legend_size,
        weight: SIZE_LEGEND_TITLE_WEIGHT,
        italic: false,
        letter_spacing: Pt::ZERO,
        tnum: false,
    };
    let sample_style = TextMeasureStyle {
        families: family_refs,
        size: legend_size,
        weight: LEGEND_WEIGHT,
        italic: false,
        letter_spacing: Pt::ZERO,
        tnum: true,
    };

    let stroke_w = f64::from(spec.stroke_width.get());
    let mut items = Vec::with_capacity(usize::from(spec.title.is_some()) + spec.samples.len());
    if let Some(title) = spec.title.as_deref() {
        let measured = fonts.measure_text(title, &title_style);
        let metrics = TextBoxMetrics::from_measured(&measured);
        let width = f64::from(measured.width.get());
        let height = measured_line_height(&measured, legend_size);
        missing_glyphs.extend(measured.missing_glyphs);
        items.push(MeasuredSizeLegendItem::Title {
            text: title.to_owned(),
            metrics,
            width,
            height,
        });
    }
    for sample in &spec.samples {
        let measured = fonts.measure_text(&sample.label, &sample_style);
        let metrics = TextBoxMetrics::from_measured(&measured);
        let outer_diam = 2.0 * f64::from(sample.radius.get()) + stroke_w;
        let label_w = f64::from(measured.width.get());
        let label_h = measured_line_height(&measured, legend_size);
        missing_glyphs.extend(measured.missing_glyphs);
        items.push(MeasuredSizeLegendItem::Sample {
            label: sample.label.clone(),
            radius: sample.radius,
            metrics,
            width: outer_diam + SWATCH_LABEL_GAP_PT + label_w,
            height: outer_diam.max(label_h),
        });
    }

    let mut rows = Vec::new();
    let mut row_start = 0_usize;
    let mut row_w = 0.0_f64;
    let mut row_h = 0.0_f64;
    for (idx, item) in items.iter().enumerate() {
        let iw = item.width();
        let ih = item.height();
        if idx == row_start {
            row_w = iw;
            row_h = ih;
        } else if row_w + spacing.legend_col_gap + iw <= avail_width {
            row_w += spacing.legend_col_gap + iw;
            row_h = row_h.max(ih);
        } else {
            rows.push(SizeLegendRow {
                item_range: row_start..idx,
                width: row_w,
                height: row_h,
            });
            row_start = idx;
            row_w = iw;
            row_h = ih;
        }
    }
    if row_start < items.len() {
        rows.push(SizeLegendRow {
            item_range: row_start..items.len(),
            width: row_w,
            height: row_h,
        });
    }

    let total_width = rows.iter().fold(0.0_f64, |acc, r| acc.max(r.width));
    let rows_h_sum: f64 = rows.iter().map(|r| r.height).sum();
    let total_height = rows_h_sum + (rows.len().saturating_sub(1) as f64) * spacing.legend_row_gap;

    MeasuredSizeLegendLayout::Inline {
        stroke_width: spec.stroke_width,
        items,
        rows,
        total_width,
        total_height,
    }
}

fn measure_nested_bubble_size_legend(
    spec: &BubbleSizeLegendSpec,
    family_refs: &[&str],
    legend_size: Pt,
    spacing: FrameSpacing,
    is_compact: bool,
    measure_ctx: (&dyn FontMeasurer, &mut Vec<MissingGlyph>),
) -> MeasuredSizeLegendLayout {
    let (fonts, missing_glyphs) = measure_ctx;
    let title_style = TextMeasureStyle {
        families: family_refs,
        size: legend_size,
        weight: SIZE_LEGEND_TITLE_WEIGHT,
        italic: false,
        letter_spacing: Pt::ZERO,
        tnum: false,
    };
    let sample_style = TextMeasureStyle {
        families: family_refs,
        size: legend_size,
        weight: LEGEND_WEIGHT,
        italic: false,
        letter_spacing: Pt::ZERO,
        tnum: true,
    };

    let title = spec.title.as_deref().map(|text| {
        let measured = fonts.measure_text(text, &title_style);
        let metrics = TextBoxMetrics::from_measured(&measured);
        let width = f64::from(measured.width.get());
        let height = measured_line_height(&measured, legend_size);
        missing_glyphs.extend(measured.missing_glyphs);
        MeasuredNestedSizeTitle {
            text: text.to_owned(),
            metrics,
            width,
            height,
        }
    });

    // Measure every sample eagerly for `MISSING_GLYPH` parity, then order largest-to-smallest
    // (preferring the larger input sample on equal clamped radii) and deduplicate identical radii.
    let mut measured_samples: Vec<(String, Pt, TextBoxMetrics)> =
        Vec::with_capacity(spec.samples.len());
    for sample in &spec.samples {
        let measured = fonts.measure_text(&sample.label, &sample_style);
        let metrics = TextBoxMetrics::from_measured(&measured);
        missing_glyphs.extend(measured.missing_glyphs);
        measured_samples.push((sample.label.clone(), sample.radius, metrics));
    }
    measured_samples.reverse();
    measured_samples.sort_by(|a, b| b.1.get().total_cmp(&a.1.get()));
    measured_samples.dedup_by(|a, b| a.1 == b.1);

    let stroke_w = f64::from(spec.stroke_width.get());
    let outer_r_max = measured_samples
        .first()
        .map_or(0.0, |(_, r, _)| f64::from(r.get()) + 0.5 * stroke_w);
    let y_base = 2.0 * outer_r_max;
    let leader_len = if is_compact {
        NESTED_SIZE_LEADER_COMPACT_PT
    } else {
        NESTED_SIZE_LEADER_REGULAR_PT
    };
    let pav_gap = if is_compact {
        NESTED_SIZE_PAV_GAP_COMPACT_PT
    } else {
        NESTED_SIZE_PAV_GAP_REGULAR_PT
    };

    let mut pav_inputs = Vec::with_capacity(measured_samples.len());
    let mut outer_rs = Vec::with_capacity(measured_samples.len());
    let mut y_tops = Vec::with_capacity(measured_samples.len());
    for &(_, radius, metrics) in &measured_samples {
        let outer_r = f64::from(radius.get()) + 0.5 * stroke_w;
        let y_top = y_base - 2.0 * outer_r;
        let (top_offset, bottom_offset) = cap_center_offsets(metrics);
        outer_rs.push(outer_r);
        y_tops.push(y_top);
        pav_inputs.push(PavLabelInput {
            target_y: y_top,
            top_offset,
            bottom_offset,
        });
    }

    let relaxed_ys = solve_pav_1d(&pav_inputs, pav_gap, -1.0e6, 1.0e6);
    let mut min_y = 0.0_f64;
    let mut max_y = y_base;
    let mut max_label_w = 0.0_f64;
    let mut samples = Vec::with_capacity(measured_samples.len());
    for (idx, ((label, radius, metrics), relaxed_y)) in
        measured_samples.into_iter().zip(relaxed_ys).enumerate()
    {
        if let Some(inp) = pav_inputs.get(idx) {
            min_y = min_y.min(relaxed_y - inp.top_offset);
            max_y = max_y.max(relaxed_y + inp.bottom_offset);
        }
        max_label_w = max_label_w.max(f64::from(metrics.width.get()));
        let outer_r = outer_rs.get(idx).copied().unwrap_or(0.0);
        let y_top = y_tops.get(idx).copied().unwrap_or(0.0);
        samples.push(MeasuredNestedSizeSample {
            label,
            radius,
            outer_r,
            y_top,
            relaxed_y,
            metrics,
        });
    }

    let shift_y = -min_y;
    let graphic_h = (max_y - min_y).max(0.0);
    let graphic_w = 2.0 * outer_r_max + leader_len + max_label_w;
    let (total_width, total_height) = match &title {
        Some(t) => (
            graphic_w.max(t.width),
            t.height + spacing.legend_row_gap + graphic_h,
        ),
        None => (graphic_w, graphic_h),
    };

    MeasuredSizeLegendLayout::Nested {
        stroke_width: spec.stroke_width,
        title,
        samples,
        outer_r_max,
        y_base,
        shift_y,
        leader_len,
        total_width,
        total_height,
    }
}

struct SizeLegendEmitEnv<'a> {
    plot_box: Rect,
    viewport: ChartViewport,
    series_top_h: f64,
    legend_size: Pt,
    spacing: FrameSpacing,
    theme: &'a ChartTheme,
}

struct SizeLegendGridEmitEnv<'a> {
    layout: &'a MeasuredSizeLegendLayout,
    origin_x: f64,
    origin_y: f64,
    legend_size: Pt,
    spacing: FrameSpacing,
    theme: &'a ChartTheme,
}

fn emit_bubble_size_legend(
    primitives: &mut Vec<ChartPrimitive>,
    external_boxes: &mut Vec<ExternalLegendBox>,
    layout: &MeasuredSizeLegendLayout,
    loc: BubbleSizeLegendLoc,
    env: &SizeLegendEmitEnv<'_>,
) -> Result<(), ChartError> {
    let origin_y = match loc {
        BubbleSizeLegendLoc::Top => env.spacing.pad_outer + env.series_top_h,
        BubbleSizeLegendLoc::Bottom => {
            let vh = f64::from(env.viewport.height().get());
            (vh - env.spacing.pad_outer - layout.total_height()).max(0.0)
        }
        BubbleSizeLegendLoc::None => return Ok(()),
    };
    let origin_x =
        external_legend_origin_x_for_width(layout.total_width(), env.plot_box, env.spacing);
    emit_bubble_size_legend_at(
        primitives,
        external_boxes,
        &SizeLegendGridEmitEnv {
            layout,
            origin_x,
            origin_y,
            legend_size: env.legend_size,
            spacing: env.spacing,
            theme: env.theme,
        },
    )
}

fn emit_bubble_size_legend_at(
    primitives: &mut Vec<ChartPrimitive>,
    external_boxes: &mut Vec<ExternalLegendBox>,
    env: &SizeLegendGridEmitEnv<'_>,
) -> Result<(), ChartError> {
    match env.layout {
        MeasuredSizeLegendLayout::Inline {
            stroke_width,
            items,
            rows,
            ..
        } => emit_inline_bubble_size_legend_at(
            primitives,
            external_boxes,
            *stroke_width,
            items,
            rows,
            env,
        ),
        MeasuredSizeLegendLayout::Nested {
            stroke_width,
            title,
            samples,
            outer_r_max,
            y_base,
            shift_y,
            leader_len,
            ..
        } => emit_nested_bubble_size_legend_at(
            primitives,
            external_boxes,
            NestedSizeLegendEmitParams {
                stroke_width: *stroke_width,
                title: title.as_ref(),
                samples,
                outer_r_max: *outer_r_max,
                y_base: *y_base,
                shift_y: *shift_y,
                leader_len: *leader_len,
            },
            env,
        ),
    }
}

fn emit_inline_bubble_size_legend_at(
    primitives: &mut Vec<ChartPrimitive>,
    external_boxes: &mut Vec<ExternalLegendBox>,
    stroke_width: Pt,
    items: &[MeasuredSizeLegendItem],
    rows: &[SizeLegendRow],
    env: &SizeLegendGridEmitEnv<'_>,
) -> Result<(), ChartError> {
    let stroke_w = f64::from(stroke_width.get());
    let ring_stroke = ChartStroke {
        color: env.theme.muted_label_color,
        width: stroke_width,
        style: StrokeStyle::Solid,
    };

    let mut row_top = env.origin_y;
    for row in rows {
        let center_y = row_top + 0.5 * row.height;
        let mut cursor_x = env.origin_x;
        let Some(slice) = items.get(row.item_range.clone()) else {
            continue;
        };
        for item in slice {
            match item {
                MeasuredSizeLegendItem::Title {
                    text,
                    metrics,
                    width,
                    ..
                } => {
                    let pos = point_from_f64("size_legend.title", cursor_x, center_y)?;
                    let aabb = chart_text_aabb(
                        pos,
                        ChartTextAnchor::Start,
                        ChartTextBaseline::CapCenter,
                        *metrics,
                    )?;
                    external_boxes.push(ExternalLegendBox {
                        rect: aabb,
                        label: text.clone(),
                    });
                    primitives.push(ChartPrimitive::Text(ChartText {
                        content: text.clone(),
                        position: pos,
                        anchor: ChartTextAnchor::Start,
                        baseline: ChartTextBaseline::CapCenter,
                        size: env.legend_size,
                        weight: SIZE_LEGEND_TITLE_WEIGHT,
                        italic: false,
                        tnum: false,
                        color: env.theme.muted_label_color,
                        #[cfg(any(feature = "raster", test))]
                        numeric: None,
                    }));
                    cursor_x += *width + env.spacing.legend_col_gap;
                }
                MeasuredSizeLegendItem::Sample {
                    label,
                    radius,
                    metrics,
                    width,
                    ..
                } => {
                    let r = f64::from(radius.get());
                    let outer_r = r + 0.5 * stroke_w;
                    let cx = cursor_x + outer_r;
                    primitives.push(ChartPrimitive::Circle {
                        center: point_from_f64("size_legend.circle", cx, center_y)?,
                        radius: *radius,
                        fill: None,
                        stroke: Some(ring_stroke),
                    });
                    let label_x = cursor_x + 2.0 * outer_r + SWATCH_LABEL_GAP_PT;
                    let label_pos = point_from_f64("size_legend.label", label_x, center_y)?;
                    let text_box = chart_text_aabb(
                        label_pos,
                        ChartTextAnchor::Start,
                        ChartTextBaseline::CapCenter,
                        *metrics,
                    )?;
                    let tl = f64::from(text_box.x().get());
                    let tt = f64::from(text_box.y().get());
                    let tr = tl + f64::from(text_box.width().get());
                    let tb = tt + f64::from(text_box.height().get());
                    let l = cursor_x.min(tl);
                    let t = (center_y - outer_r).min(tt);
                    let rr = (cursor_x + 2.0 * outer_r).max(tr);
                    let b = (center_y + outer_r).max(tb);
                    external_boxes.push(ExternalLegendBox {
                        rect: Rect::new(
                            pt_from_f64("size_legend.box.x", l)?,
                            pt_from_f64("size_legend.box.y", t)?,
                            pt_non_neg_from_f64("size_legend.box.width", (rr - l).max(0.0))?,
                            pt_non_neg_from_f64("size_legend.box.height", (b - t).max(0.0))?,
                        )?,
                        label: label.clone(),
                    });
                    primitives.push(ChartPrimitive::Text(ChartText {
                        content: label.clone(),
                        position: label_pos,
                        anchor: ChartTextAnchor::Start,
                        baseline: ChartTextBaseline::CapCenter,
                        size: env.legend_size,
                        weight: LEGEND_WEIGHT,
                        italic: false,
                        tnum: true,
                        color: env.theme.muted_label_color,
                        #[cfg(any(feature = "raster", test))]
                        numeric: None,
                    }));
                    cursor_x += *width + env.spacing.legend_col_gap;
                }
            }
        }
        row_top += row.height + env.spacing.legend_row_gap;
    }

    Ok(())
}

struct NestedSizeLegendEmitParams<'a> {
    stroke_width: Pt,
    title: Option<&'a MeasuredNestedSizeTitle>,
    samples: &'a [MeasuredNestedSizeSample],
    outer_r_max: f64,
    y_base: f64,
    shift_y: f64,
    leader_len: f64,
}

fn emit_nested_bubble_size_legend_at(
    primitives: &mut Vec<ChartPrimitive>,
    external_boxes: &mut Vec<ExternalLegendBox>,
    params: NestedSizeLegendEmitParams<'_>,
    env: &SizeLegendGridEmitEnv<'_>,
) -> Result<(), ChartError> {
    let mut graphic_origin_y = env.origin_y;
    if let Some(title) = params.title {
        let pos = point_from_f64("size_legend.title", env.origin_x, env.origin_y)?;
        let title_box = chart_text_aabb(
            pos,
            ChartTextAnchor::Start,
            ChartTextBaseline::Hanging,
            title.metrics,
        )?;
        external_boxes.push(ExternalLegendBox {
            rect: title_box,
            label: title.text.clone(),
        });
        primitives.push(ChartPrimitive::Text(ChartText {
            content: title.text.clone(),
            position: pos,
            anchor: ChartTextAnchor::Start,
            baseline: ChartTextBaseline::Hanging,
            size: env.legend_size,
            weight: SIZE_LEGEND_TITLE_WEIGHT,
            italic: false,
            tnum: false,
            color: env.theme.muted_label_color,
            #[cfg(any(feature = "raster", test))]
            numeric: None,
        }));
        graphic_origin_y += title.height + env.spacing.legend_row_gap;
    }

    if params.samples.is_empty() {
        return Ok(());
    }

    let ring_stroke = ChartStroke {
        color: env.theme.muted_label_color,
        width: params.stroke_width,
        style: StrokeStyle::Solid,
    };
    let leader_stroke = ChartStroke {
        color: env.theme.muted_label_color,
        width: pt_non_neg_from_f64("size_legend.leader_width", NESTED_SIZE_LEADER_STROKE_PT)?,
        style: StrokeStyle::Solid,
    };

    let cx = env.origin_x + params.outer_r_max;
    let y_base_abs = graphic_origin_y + params.shift_y + params.y_base;
    let label_x = cx + params.outer_r_max + params.leader_len;
    let knee_x = cx + params.outer_r_max + 0.5 * params.leader_len;
    let leader_end_x = label_x - NESTED_SIZE_LEADER_INSET_PT;

    // Paint concentric bottom-tangent circles largest-to-smallest.
    for sample in params.samples {
        let cy = y_base_abs - sample.outer_r;
        primitives.push(ChartPrimitive::Circle {
            center: point_from_f64("size_legend.circle", cx, cy)?,
            radius: sample.radius,
            fill: None,
            stroke: Some(ring_stroke),
        });
    }

    let mut box_l = env.origin_x;
    let mut box_t = y_base_abs - 2.0 * params.outer_r_max;
    let mut box_r = env.origin_x + 2.0 * params.outer_r_max;
    let mut box_b = y_base_abs;

    for sample in params.samples {
        let y_top_abs = graphic_origin_y + params.shift_y + sample.y_top;
        let relaxed_y_abs = graphic_origin_y + params.shift_y + sample.relaxed_y;
        let start = point_from_f64("size_legend.leader.start", cx, y_top_abs)?;
        let end = point_from_f64("size_legend.leader.end", leader_end_x, relaxed_y_abs)?;
        if (sample.relaxed_y - sample.y_top).abs() <= NESTED_SIZE_STRAIGHT_TOL_PT {
            primitives.push(ChartPrimitive::Line {
                start,
                end,
                stroke: leader_stroke,
            });
        } else {
            let knee = point_from_f64("size_legend.leader.knee", knee_x, y_top_abs)?;
            primitives.push(ChartPrimitive::Path {
                commands: vec![
                    PathCommand::MoveTo(start),
                    PathCommand::LineTo(knee),
                    PathCommand::LineTo(end),
                ],
                fill: None,
                stroke: Some(leader_stroke),
            });
        }

        let label_pos = point_from_f64("size_legend.label", label_x, relaxed_y_abs)?;
        let text_box = chart_text_aabb(
            label_pos,
            ChartTextAnchor::Start,
            ChartTextBaseline::CapCenter,
            sample.metrics,
        )?;
        let tl = f64::from(text_box.x().get());
        let tt = f64::from(text_box.y().get());
        let tr = tl + f64::from(text_box.width().get());
        let tb = tt + f64::from(text_box.height().get());
        box_l = box_l.min(tl);
        box_t = box_t.min(tt);
        box_r = box_r.max(tr);
        box_b = box_b.max(tb);

        primitives.push(ChartPrimitive::Text(ChartText {
            content: sample.label.clone(),
            position: label_pos,
            anchor: ChartTextAnchor::Start,
            baseline: ChartTextBaseline::CapCenter,
            size: env.legend_size,
            weight: LEGEND_WEIGHT,
            italic: false,
            tnum: true,
            color: env.theme.muted_label_color,
            #[cfg(any(feature = "raster", test))]
            numeric: None,
        }));
    }

    let graphic_label = params
        .title
        .map(|t| t.text.clone())
        .or_else(|| params.samples.first().map(|s| s.label.clone()))
        .unwrap_or_default();
    external_boxes.push(ExternalLegendBox {
        rect: Rect::new(
            pt_from_f64("size_legend.box.x", box_l)?,
            pt_from_f64("size_legend.box.y", box_t)?,
            pt_non_neg_from_f64("size_legend.box.width", (box_r - box_l).max(0.0))?,
            pt_non_neg_from_f64("size_legend.box.height", (box_b - box_t).max(0.0))?,
        )?,
        label: graphic_label,
    });

    Ok(())
}

struct XyAxisRenderEnv<'a> {
    spec: &'a XyCartesianFrameSpec,
    solved: &'a SolvedXyPlotBox,
    x_scale: &'a NumericScale,
    y_scale: &'a NumericScale,
    metrics: &'a MeasuredXyFrameMetrics,
    spacing: FrameSpacing,
    theme: &'a ChartTheme,
}

fn should_emit_log_minor_ticks(
    log: &NiceLog10Domain,
    scale: &NumericScale,
    axis_len_pt: f64,
) -> bool {
    if log.minor_ticks.is_empty() || axis_len_pt <= 0.0 {
        return false;
    }
    let (t_min, t_max) = scale.transformed_domain();
    let t_span = t_max - t_min;
    if !t_span.is_finite() || t_span <= 0.0 {
        return false;
    }
    let decade_pt = axis_len_pt / t_span;
    match log.spacing {
        LogTickSpacing::SubDecade125 => decade_pt >= MIN_LOG_SUB_DECADE_PT,
        LogTickSpacing::Decade { stride } if stride <= 1 => decade_pt >= MIN_LOG_SUB_DECADE_PT,
        LogTickSpacing::Decade { .. } => decade_pt >= MIN_LOG_MULTI_DECADE_PT,
        LogTickSpacing::NarrowLinearFallback => false,
    }
}

fn emit_xy_axis_labels_and_ticks(
    primitives: &mut Vec<ChartPrimitive>,
    label_boxes: &mut Vec<Rect>,
    env: &XyAxisRenderEnv<'_>,
) -> Result<(), ChartError> {
    let plot_box = env.solved.plot_box;
    let typo = env.solved.resolved_viewport.typography;
    let px = f64::from(plot_box.x().get());
    let py = f64::from(plot_box.y().get());
    let pw = f64::from(plot_box.width().get());
    let ph = f64::from(plot_box.height().get());
    let bottom = py + ph;
    let left_pad_f64 = f64::from(env.spec.left_pad.get());
    let bottom_pad_f64 = f64::from(env.spec.bottom_pad.get());
    let x_tick_mark_len = if env.spec.chrome.tick_marks.show_x() {
        env.spacing.tick_mark_len
    } else {
        0.0
    };
    let y_tick_mark_len = if env.spec.chrome.tick_marks.show_y() {
        env.spacing.tick_mark_len
    } else {
        0.0
    };
    let tick_mark_stroke = ChartStroke {
        color: env.theme.axis_color,
        width: pt_non_neg_from_f64("tick_mark.width", AXIS_LINE_WIDTH_PT)?,
        style: StrokeStyle::Solid,
    };
    let minor_tick_mark_stroke = ChartStroke {
        color: env.theme.axis_color,
        width: pt_non_neg_from_f64("minor_tick_mark.width", GRIDLINE_WIDTH_PT)?,
        style: StrokeStyle::Solid,
    };

    // Y ticks (left, right-aligned CapCenter, tnum: true) and optional leftward Y tick marks.
    match env.spec.chrome.y_axis {
        ChartVisibility::Visible => {
            let y_tick_x = pt_from_f64(
                "y_tick.x",
                px - left_pad_f64 - y_tick_mark_len - env.spacing.tick_gap,
            )?;
            let y_mark_x0 = plot_box.x();
            let y_mark_x1 = pt_from_f64("y_tick_mark.x1", px - y_tick_mark_len)?;
            for (idx, (&tick_val, label)) in env
                .solved
                .y_domain
                .ticks()
                .iter()
                .zip(env.solved.y_formatted_ticks.iter())
                .enumerate()
            {
                let y = env.y_scale.map(tick_val)?;
                if env.spec.chrome.tick_marks.show_y() {
                    primitives.push(ChartPrimitive::Line {
                        start: Point { x: y_mark_x0, y },
                        end: Point { x: y_mark_x1, y },
                        stroke: tick_mark_stroke,
                    });
                }
                push_frame_text(
                    primitives,
                    label_boxes,
                    ChartText {
                        content: label.clone(),
                        position: Point { x: y_tick_x, y },
                        anchor: ChartTextAnchor::End,
                        baseline: ChartTextBaseline::CapCenter,
                        size: typo.tick_size,
                        weight: TICK_WEIGHT,
                        italic: false,
                        tnum: true,
                        color: env.theme.muted_label_color,
                        #[cfg(any(feature = "raster", test))]
                        numeric: None,
                    },
                    env.metrics.y_tick_metrics.get(idx).copied(),
                )?;
            }
            match &env.solved.y_domain {
                NiceAxisDomain::Linear(_) => {}
                NiceAxisDomain::Log10(log) => {
                    if env.spec.chrome.tick_marks.show_y()
                        && should_emit_log_minor_ticks(log, env.y_scale, ph)
                    {
                        let y_minor_x1 = pt_from_f64(
                            "y_minor_tick_mark.x1",
                            px - env.spacing.minor_tick_mark_len,
                        )?;
                        for &minor_val in &log.minor_ticks {
                            let y = env.y_scale.map(minor_val)?;
                            primitives.push(ChartPrimitive::Line {
                                start: Point { x: y_mark_x0, y },
                                end: Point { x: y_minor_x1, y },
                                stroke: minor_tick_mark_stroke,
                            });
                        }
                    }
                }
            }
        }
        ChartVisibility::Hidden => {}
    }

    // X ticks (bottom Hanging or top Alphabetic, centered, tnum: true) and optional X tick marks.
    match env.spec.chrome.x_axis {
        ChartVisibility::Visible => {
            let (x_tick_y, baseline, x_mark_y0, x_mark_y1, x_minor_y1) =
                match env.spec.chrome.x_axis_position {
                    XAxisPosition::Bottom => (
                        pt_from_f64(
                            "x_tick.y",
                            bottom + bottom_pad_f64 + x_tick_mark_len + env.spacing.tick_gap,
                        )?,
                        ChartTextBaseline::Hanging,
                        pt_from_f64("x_tick_mark.y0", bottom)?,
                        pt_from_f64("x_tick_mark.y1", bottom + x_tick_mark_len)?,
                        pt_from_f64(
                            "x_minor_tick_mark.y1",
                            bottom + env.spacing.minor_tick_mark_len,
                        )?,
                    ),
                    XAxisPosition::Top => (
                        pt_from_f64(
                            "x_tick.y",
                            py - env.metrics.top_tick_offset
                                - env.spacing.tick_gap
                                - env.metrics.x_tick_max_descent,
                        )?,
                        ChartTextBaseline::Alphabetic,
                        pt_from_f64("x_tick_mark.y0", py)?,
                        pt_from_f64("x_tick_mark.y1", py - x_tick_mark_len)?,
                        pt_from_f64("x_minor_tick_mark.y1", py - env.spacing.minor_tick_mark_len)?,
                    ),
                };
            for (idx, (&tick_val, label)) in env
                .solved
                .x_domain
                .ticks()
                .iter()
                .zip(env.solved.x_formatted_ticks.iter())
                .enumerate()
            {
                let x = env.x_scale.map(tick_val)?;
                if env.spec.chrome.tick_marks.show_x() {
                    primitives.push(ChartPrimitive::Line {
                        start: Point { x, y: x_mark_y0 },
                        end: Point { x, y: x_mark_y1 },
                        stroke: tick_mark_stroke,
                    });
                }
                push_frame_text(
                    primitives,
                    label_boxes,
                    ChartText {
                        content: label.clone(),
                        position: Point { x, y: x_tick_y },
                        anchor: ChartTextAnchor::Middle,
                        baseline,
                        size: typo.tick_size,
                        weight: TICK_WEIGHT,
                        italic: false,
                        tnum: true,
                        color: env.theme.muted_label_color,
                        #[cfg(any(feature = "raster", test))]
                        numeric: None,
                    },
                    env.metrics.x_tick_metrics.get(idx).copied(),
                )?;
            }
            match &env.solved.x_domain {
                NiceAxisDomain::Linear(_) => {}
                NiceAxisDomain::Log10(log) => {
                    if env.spec.chrome.tick_marks.show_x()
                        && should_emit_log_minor_ticks(log, env.x_scale, pw)
                    {
                        for &minor_val in &log.minor_ticks {
                            let x = env.x_scale.map(minor_val)?;
                            primitives.push(ChartPrimitive::Line {
                                start: Point { x, y: x_mark_y0 },
                                end: Point { x, y: x_minor_y1 },
                                stroke: minor_tick_mark_stroke,
                            });
                        }
                    }
                }
            }
        }
        ChartVisibility::Hidden => {}
    }

    // Optional top-left horizontal yAxisLabel aligned to plot_box.x().
    let top_label_y = env.spacing.pad_outer + env.metrics.top_legend_stack_h;
    if let Some(y_label) = env.spec.y_axis_label.as_deref() {
        push_frame_text(
            primitives,
            label_boxes,
            ChartText {
                content: y_label.to_owned(),
                position: Point {
                    x: plot_box.x(),
                    y: pt_from_f64("y_axis_label.y", top_label_y)?,
                },
                anchor: ChartTextAnchor::Start,
                baseline: ChartTextBaseline::Hanging,
                size: typo.axis_label_size,
                weight: AXIS_LABEL_WEIGHT,
                italic: false,
                tnum: false,
                color: env.theme.muted_label_color,
                #[cfg(any(feature = "raster", test))]
                numeric: None,
            },
            env.metrics.y_axis_label_metric,
        )?;
    }

    // Optional centered horizontal xAxisLabel (below X ticks or at top sharing/stacking with yAxisLabel).
    if let Some(x_label) = env.spec.x_axis_label.as_deref() {
        let label_x = px + 0.5 * pw;
        let label_y = match env.spec.chrome.x_axis_position {
            XAxisPosition::Bottom => {
                let tick_band = match env.spec.chrome.x_axis {
                    ChartVisibility::Visible => {
                        x_tick_mark_len + env.spacing.tick_gap + env.metrics.x_tick_h
                    }
                    ChartVisibility::Hidden => 0.0,
                };
                bottom + bottom_pad_f64 + tick_band + env.spacing.axis_label_gap
            }
            XAxisPosition::Top => match env.metrics.top_label_layout {
                XyTopLabelLayout::SharedRow | XyTopLabelLayout::XOnly => top_label_y,
                XyTopLabelLayout::Stacked { y_row_h } => {
                    top_label_y + y_row_h + env.spacing.axis_label_gap
                }
                XyTopLabelLayout::None | XyTopLabelLayout::YOnly => top_label_y,
            },
        };
        push_frame_text(
            primitives,
            label_boxes,
            ChartText {
                content: x_label.to_owned(),
                position: point_from_f64("x_axis_label", label_x, label_y)?,
                anchor: ChartTextAnchor::Middle,
                baseline: ChartTextBaseline::Hanging,
                size: typo.axis_label_size,
                weight: AXIS_LABEL_WEIGHT,
                italic: false,
                tnum: false,
                color: env.theme.muted_label_color,
                #[cfg(any(feature = "raster", test))]
                numeric: None,
            },
            env.metrics.x_axis_label_metric,
        )?;
    }

    Ok(())
}
