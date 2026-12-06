//! Cartesian chart framing, `FontMeasurer`-driven `plotBox` solver, legends, and diagnostics.

use std::num::NonZeroUsize;

use crate::charts::scales::{
    BandScale, LinearScale, NiceLinearDomain, compute_explicit_linear_ticks,
    compute_nice_linear_domain, format_ticks, normalize_f64_zero, validate_categories,
    validate_chart_text, validate_optional_chart_text,
};
use crate::charts::scene::{
    ChartClipState, ChartDiagnostic, ChartError, ChartMarkerShape, ChartOutput, ChartPrimitive,
    ChartScene, ChartStroke, ChartText, ChartTextAnchor, ChartTextBaseline, ChartViewport,
    TextBoxMetrics, chart_text_aabb, marker_optical_half_extent, marker_primitive, point_from_f64,
    pt_from_f64, pt_non_neg_from_f64,
};
use crate::charts::theme::{ChartTheme, ResolvedChartViewport, resolve_legible_label_color};
use crate::diagnostic::{DiagnosticCode, Severity};
use crate::format::ValueFormatSpec;
use crate::geometry::{
    GeometryError, GeometryErrorKind, Point, Pt, Rect, format_pt, format_pt_f64,
};
pub use crate::spec::{ChartLegendLoc, ValueDomainMode};
use crate::spec::{Rgba, StrokeStyle};
use crate::text::{
    FontMeasurer, MeasuredText, MissingGlyph, TextMeasureStyle, format_missing_glyphs_message,
};

const REGULAR_MAX_TICKS: usize = 6;
const COMPACT_MAX_TICKS: usize = 5;

/// Cartesian max tick counts used at runtime for compact and regular chart viewports.
pub(crate) const CARTESIAN_MAX_TICK_COUNTS: [usize; 2] = [COMPACT_MAX_TICKS, REGULAR_MAX_TICKS];

const AXIS_LABEL_WEIGHT: u16 = 500;
const TICK_WEIGHT: u16 = 400;
const FORECAST_TICK_WEIGHT: u16 = 500;
const LEGEND_WEIGHT: u16 = 400;

const GRIDLINE_WIDTH_PT: f64 = 0.5;
const AXIS_LINE_WIDTH_PT: f64 = 0.75;
const LEGEND_CARD_BORDER_WIDTH_PT: f64 = 0.5;
const LEGEND_CARD_RADIUS_PT: f64 = 2.0;

const SWATCH_BOX_SIZE_PT: f64 = 8.0;
const SWATCH_BOX_RADIUS_PT: f64 = 1.0;
const SWATCH_BAND_WIDTH_PT: f64 = 12.0;
const SWATCH_BAND_HEIGHT_PT: f64 = 6.0;
const SWATCH_BAND_BORDER_WIDTH_PT: f64 = 0.7;
const SWATCH_LINE_WIDTH_PT: f64 = 16.0;
const SWATCH_LINE_STROKE_PT: f64 = 1.5;
const SWATCH_LINE_MARKER_RADIUS_PT: f64 = 2.5;
const SWATCH_LINE_HALO_STROKE_PT: f64 = 0.75;
const SWATCH_MARKER_RADIUS_PT: f64 = 3.0;
const SWATCH_MARKER_STROKE_PT: f64 = 0.75;
const SWATCH_LABEL_GAP_PT: f64 = 5.0;

/// Orientation of a Cartesian chart frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ChartOrientation {
    Vertical,
    Horizontal,
}

/// Swatch symbol rendered alongside a `LegendEntry`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LegendSwatch {
    Box,
    Band {
        stroke: Option<Rgba>,
    },
    Line {
        style: StrokeStyle,
        marker: Option<ChartMarkerShape>,
    },
    Marker {
        shape: ChartMarkerShape,
        stroke: Option<Rgba>,
    },
}

/// Single legend item rendered in external or corner-card legends.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LegendEntry {
    pub label: String,
    pub color: Rgba,
    pub swatch: LegendSwatch,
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
    pub forecast_start: Option<usize>,
    pub forecast_tick_color: Option<Rgba>,
    pub legend_entries: Vec<LegendEntry>,
    pub legend_loc: Option<ChartLegendLoc>,
    pub legend_ncol: Option<NonZeroUsize>,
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
    pub legend_loc: ChartLegendLoc,
    pub legend_card_box: Option<Rect>,
}

/// Mutable plot-rendering context supplied to `render_cartesian_frame_with` callbacks.
pub struct CartesianPlotContext<'a> {
    pub plot_box: Rect,
    pub resolved_viewport: ResolvedChartViewport,
    pub orientation: ChartOrientation,
    pub categories: &'a [String],
    pub category_scale: &'a BandScale,
    pub value_scale: &'a LinearScale,
    pub forecast_start: Option<usize>,
    pub legend_card_box: Option<Rect>,
    pub external_legend_boxes: &'a [Rect],
    pub frame_label_boxes: &'a [Rect],
    pub theme: &'a ChartTheme,
    pub fonts: &'a dyn FontMeasurer,
    pub clipped_primitives: Vec<ChartPrimitive>,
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

/// Solves exact `FontMeasurer`-driven Cartesian margins and `plotBox` bounds with zero silent clamp.
pub fn solve_plot_box(
    spec: &CartesianFrameSpec,
    viewport: ChartViewport,
    theme: &ChartTheme,
    fonts: &dyn FontMeasurer,
) -> Result<SolvedPlotBox, ChartError> {
    let internal = solve_plot_box_internal(spec, viewport, theme, fonts)?;
    Ok(internal.solved)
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

/// Renders a standalone Cartesian frame (axes, gridlines, forecast zone, ticks, axis label, legend).
pub fn render_cartesian_frame(
    spec: &CartesianFrameSpec,
    viewport: ChartViewport,
    theme: &ChartTheme,
    fonts: &dyn FontMeasurer,
) -> Result<ChartOutput, ChartError> {
    render_cartesian_frame_with(spec, viewport, theme, fonts, |_| Ok(()))
}

/// Renders a Cartesian frame with a caller plot callback emitting clipped/unclipped primitives
/// and plot-level diagnostics/missing glyphs in deterministic z-order.
pub fn render_cartesian_frame_with<F>(
    spec: &CartesianFrameSpec,
    viewport: ChartViewport,
    theme: &ChartTheme,
    fonts: &dyn FontMeasurer,
    render_plot: F,
) -> Result<ChartOutput, ChartError>
where
    F: FnOnce(&mut CartesianPlotContext<'_>) -> Result<(), ChartError>,
{
    render_cartesian_frame_with_premeasured(spec, viewport, theme, fonts, &[], render_plot)
}

/// Renders a Cartesian frame while preserving caller pre-measured `MissingGlyph`s (such as
/// pre-measured endpoint labels) across both readable and `CHART_TOO_SMALL` viewports.
pub(crate) fn render_cartesian_frame_with_premeasured<F>(
    spec: &CartesianFrameSpec,
    viewport: ChartViewport,
    theme: &ChartTheme,
    fonts: &dyn FontMeasurer,
    premeasured_missing_glyphs: &[MissingGlyph],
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
                compact_mode: solved.resolved_viewport.compact_mode(),
                clip_state: ChartClipState::Unclipped,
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

    let spacing =
        FrameSpacing::for_density(ViewportDensity::from_resolved(solved.resolved_viewport));

    let mut axis_primitives = Vec::new();
    let mut frame_label_boxes = Vec::new();
    emit_axis_labels_and_ticks(
        &mut axis_primitives,
        &mut frame_label_boxes,
        &AxisRenderEnv {
            spec,
            solved: &solved,
            category_scale: &category_scale,
            value_scale: &value_scale,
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
                legend_size: solved.resolved_viewport.typography.legend_size,
                spacing,
                theme,
            },
        )?;
    }

    let mut ctx = CartesianPlotContext {
        plot_box,
        resolved_viewport: solved.resolved_viewport,
        orientation: spec.orientation,
        categories: &spec.categories,
        category_scale: &category_scale,
        value_scale: &value_scale,
        forecast_start: spec.forecast_start,
        legend_card_box: solved.legend_card_box,
        external_legend_boxes: &external_legend_boxes,
        frame_label_boxes: &frame_label_boxes,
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

    // 1. Background forecast zone shading and optional dashed boundary divider.
    if let Some(f_start) = spec.forecast_start
        && let Some(zone_rect) =
            forecast_zone_rect(spec.orientation, plot_box, &category_scale, f_start)?
    {
        primitives.push(ChartPrimitive::Rect {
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
            primitives.push(ChartPrimitive::Line {
                start,
                end,
                stroke: divider_stroke,
            });
        }
    }

    // 2. Gridlines and 3. Axis spines.
    emit_gridlines_and_axes(
        &mut primitives,
        spec.orientation,
        plot_box,
        &solved.domain,
        &value_scale,
        theme,
    )?;

    // 4. Value ticks, 5. Category labels, 6. Axis label.
    primitives.extend(axis_primitives);

    // 7. Clipped plot primitives wrapped in ClipRect { rect: plot_box, children }.
    if !ctx.clipped_primitives.is_empty() {
        primitives.push(ChartPrimitive::ClipRect {
            rect: plot_box,
            children: ctx.clipped_primitives,
        });
    }

    // 8. Unclipped plot primitives.
    primitives.extend(ctx.unclipped_primitives);

    // 9. Legend primitives (external or corner card).
    primitives.extend(legend_primitives);

    Ok(ChartOutput {
        scene: ChartScene {
            viewport,
            plot_box,
            font_families: theme.font_families.clone(),
            primitives,
            compact_mode: solved.resolved_viewport.compact_mode(),
            clip_state: ctx.clip_state,
        },
        diagnostics,
    })
}

#[derive(Debug, Clone, Copy)]
struct FrameSpacing {
    pad_outer: f64,
    tick_gap: f64,
    axis_label_gap: f64,
    legend_gap: f64,
    legend_col_gap: f64,
    legend_row_gap: f64,
    legend_card_pad_x: f64,
    legend_card_pad_y: f64,
    legend_card_inset: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ViewportDensity {
    Regular,
    Compact,
}

impl ViewportDensity {
    const fn from_resolved(resolved: ResolvedChartViewport) -> Self {
        if resolved.is_compact {
            Self::Compact
        } else {
            Self::Regular
        }
    }
}

/// Returns the outer viewport margin (`pad_outer`) used by the Cartesian frame solver.
pub(crate) const fn frame_outer_pad_pt(resolved: ResolvedChartViewport) -> f64 {
    FrameSpacing::for_density(ViewportDensity::from_resolved(resolved)).pad_outer
}

impl FrameSpacing {
    const fn for_density(density: ViewportDensity) -> Self {
        match density {
            ViewportDensity::Compact => Self {
                pad_outer: 4.0,
                tick_gap: 4.0,
                axis_label_gap: 4.0,
                legend_gap: 6.0,
                legend_col_gap: 9.0,
                legend_row_gap: 3.0,
                legend_card_pad_x: 6.0,
                legend_card_pad_y: 4.0,
                legend_card_inset: 4.0,
            },
            ViewportDensity::Regular => Self {
                pad_outer: 6.0,
                tick_gap: 6.0,
                axis_label_gap: 6.0,
                legend_gap: 8.0,
                legend_col_gap: 12.0,
                legend_row_gap: 4.0,
                legend_card_pad_x: 7.0,
                legend_card_pad_y: 5.0,
                legend_card_inset: 6.0,
            },
        }
    }
}

#[derive(Debug, Clone)]
struct MeasuredFrameMetrics {
    value_tick_h: f64,
    max_cat_above_cap: f64,
    top_legend_h: f64,
    value_tick_metrics: Vec<TextBoxMetrics>,
    category_metrics: Vec<TextBoxMetrics>,
    axis_label_metric: Option<TextBoxMetrics>,
    legend_label_metrics: Vec<TextBoxMetrics>,
}

#[derive(Debug, Clone, Copy)]
enum LegendPlacement {
    External,
    Corner,
}

#[derive(Debug, Clone)]
struct LegendGridLayout {
    cols: usize,
    col_widths: Vec<f64>,
    row_height: f64,
    total_width: f64,
    total_height: f64,
}

struct InternalPlotBox {
    solved: SolvedPlotBox,
    missing_glyphs: Vec<MissingGlyph>,
    metrics: MeasuredFrameMetrics,
    legend_grid: Option<LegendGridLayout>,
}

fn solve_plot_box_internal(
    spec: &CartesianFrameSpec,
    viewport: ChartViewport,
    theme: &ChartTheme,
    fonts: &dyn FontMeasurer,
) -> Result<InternalPlotBox, ChartError> {
    let resolved_viewport = theme.resolve_viewport(viewport)?;
    validate_frame_spec(spec)?;

    let max_ticks = match spec.orientation {
        ChartOrientation::Vertical => {
            if resolved_viewport.is_short {
                COMPACT_MAX_TICKS
            } else {
                REGULAR_MAX_TICKS
            }
        }
        ChartOrientation::Horizontal => {
            if resolved_viewport.is_narrow {
                COMPACT_MAX_TICKS
            } else {
                REGULAR_MAX_TICKS
            }
        }
    };

    let domain = solve_value_domain(
        &spec.domain_values,
        &spec.extra_domain_values,
        spec.domain_mode,
        spec.explicit_lim,
        max_ticks,
    )?;
    let formatted_ticks = format_ticks(&domain, spec.value_fmt.as_ref())?;

    let legend_loc = if spec.legend_entries.is_empty() {
        ChartLegendLoc::None
    } else {
        spec.legend_loc.unwrap_or(ChartLegendLoc::Top)
    };
    let active_axis_label = spec.axis_label.as_deref();

    let family_refs: Vec<&str> = theme.font_families.iter().map(String::as_str).collect();
    let typo = resolved_viewport.typography;
    let spacing = FrameSpacing::for_density(ViewportDensity::from_resolved(resolved_viewport));

    let value_tick_style = TextMeasureStyle {
        families: &family_refs,
        size: typo.tick_size,
        weight: TICK_WEIGHT,
        italic: false,
        letter_spacing: Pt::ZERO,
        tnum: true,
    };
    let category_tick_style = TextMeasureStyle {
        families: &family_refs,
        size: typo.tick_size,
        weight: TICK_WEIGHT,
        italic: false,
        letter_spacing: Pt::ZERO,
        tnum: false,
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

    // 1. Measure formatted value ticks (`tnum: true`).
    let mut max_value_tick_w = 0.0_f64;
    let mut first_value_tick_w: Option<f64> = None;
    let mut last_value_tick_w = 0.0_f64;
    let mut value_tick_h = f64::from(typo.tick_size.get());
    let mut value_tick_metrics = Vec::with_capacity(formatted_ticks.len());
    for label in &formatted_ticks {
        let measured = fonts.measure_text(label, &value_tick_style);
        value_tick_metrics.push(TextBoxMetrics::from_measured(&measured));
        let w = f64::from(measured.width.get());
        let h = measured_line_height(&measured, typo.tick_size);
        max_value_tick_w = max_value_tick_w.max(w);
        if first_value_tick_w.is_none() {
            first_value_tick_w = Some(w);
        }
        last_value_tick_w = w;
        value_tick_h = value_tick_h.max(h);
        missing_glyphs.extend(measured.missing_glyphs);
    }
    let first_value_tick_w = first_value_tick_w.unwrap_or(0.0);

    // 2. Measure category labels (measuring forecast ticks at `FORECAST_TICK_WEIGHT`).
    let forecast_category_tick_style = TextMeasureStyle {
        weight: FORECAST_TICK_WEIGHT,
        ..category_tick_style
    };
    let mut max_cat_w = 0.0_f64;
    let mut cat_h = f64::from(typo.tick_size.get());
    let mut max_cat_above_cap = 0.0_f64;
    let mut category_metrics = Vec::with_capacity(spec.categories.len());
    for (idx, cat) in spec.categories.iter().enumerate() {
        let style = if spec.forecast_start.is_some_and(|fs| idx >= fs) {
            &forecast_category_tick_style
        } else {
            &category_tick_style
        };
        let measured = fonts.measure_text(cat, style);
        category_metrics.push(TextBoxMetrics::from_measured(&measured));
        let w = f64::from(measured.width.get());
        let h = measured_line_height(&measured, typo.tick_size);
        let above_cap =
            (f64::from(measured.ascent.get()) - f64::from(measured.cap_height.get())).max(0.0);
        max_cat_w = max_cat_w.max(w);
        cat_h = cat_h.max(h);
        max_cat_above_cap = max_cat_above_cap.max(above_cap);
        missing_glyphs.extend(measured.missing_glyphs);
    }

    // 3. Measure optional axis label.
    let (axis_label_h, axis_label_metric) = if let Some(label) = active_axis_label {
        let measured = fonts.measure_text(label, &axis_label_style);
        let box_metric = TextBoxMetrics::from_measured(&measured);
        let h = measured_line_height(&measured, typo.axis_label_size);
        missing_glyphs.extend(measured.missing_glyphs);
        (h, Some(box_metric))
    } else {
        (0.0, None)
    };

    // 4. Measure rendered legend entries.
    let vw = f64::from(viewport.width().get());
    let vh = f64::from(viewport.height().get());
    let legend_placement = match legend_loc {
        ChartLegendLoc::None => None,
        ChartLegendLoc::Top | ChartLegendLoc::Bottom => Some(LegendPlacement::External),
        ChartLegendLoc::UpperLeft
        | ChartLegendLoc::UpperRight
        | ChartLegendLoc::LowerLeft
        | ChartLegendLoc::LowerRight => Some(LegendPlacement::Corner),
    };
    let mut legend_label_metrics = Vec::new();
    let legend_grid = legend_placement.map(|placement| {
        let mut entry_widths = Vec::with_capacity(spec.legend_entries.len());
        legend_label_metrics.reserve(spec.legend_entries.len());
        let mut row_h = SWATCH_BOX_SIZE_PT.max(f64::from(typo.legend_size.get()) * 1.2);
        for entry in &spec.legend_entries {
            let measured = fonts.measure_text(&entry.label, &legend_style);
            legend_label_metrics.push(TextBoxMetrics::from_measured(&measured));
            let w =
                swatch_width(entry.swatch) + SWATCH_LABEL_GAP_PT + f64::from(measured.width.get());
            let h = measured_line_height(&measured, typo.legend_size);
            entry_widths.push(w);
            row_h = row_h.max(h);
            missing_glyphs.extend(measured.missing_glyphs);
        }

        let avail_external_w = (vw - 2.0 * spacing.pad_outer).max(0.0);
        match placement {
            LegendPlacement::External => layout_external_legend_grid(
                &entry_widths,
                spec.legend_ncol,
                avail_external_w,
                row_h,
                spacing,
            ),
            LegendPlacement::Corner => {
                let cols = spec
                    .legend_ncol
                    .map_or(1, |n| n.get().min(entry_widths.len()));
                build_legend_grid(&entry_widths, cols, row_h, spacing)
            }
        }
    });

    let legend_block_h = legend_grid.as_ref().map_or(0.0, |grid| grid.total_height);
    let top_legend_h = match legend_loc {
        ChartLegendLoc::Top => legend_block_h + spacing.legend_gap,
        ChartLegendLoc::Bottom
        | ChartLegendLoc::UpperLeft
        | ChartLegendLoc::UpperRight
        | ChartLegendLoc::LowerLeft
        | ChartLegendLoc::LowerRight
        | ChartLegendLoc::None => 0.0,
    };
    let bottom_legend_h = match legend_loc {
        ChartLegendLoc::Bottom => spacing.legend_gap + legend_block_h,
        ChartLegendLoc::Top
        | ChartLegendLoc::UpperLeft
        | ChartLegendLoc::UpperRight
        | ChartLegendLoc::LowerLeft
        | ChartLegendLoc::LowerRight
        | ChartLegendLoc::None => 0.0,
    };

    let top_pad_f64 = f64::from(spec.top_pad.get());
    let bottom_pad_f64 = f64::from(spec.bottom_pad.get());
    let right_pad_f64 = f64::from(spec.right_pad.get());
    let left_pad_f64 = f64::from(spec.left_pad.get());
    let (margin_left, margin_right, margin_top, margin_bottom) = match spec.orientation {
        ChartOrientation::Vertical => {
            let axis_label_band = if active_axis_label.is_some() {
                axis_label_h + spacing.axis_label_gap
            } else {
                0.0
            };
            let top_overhang = (0.5 * value_tick_h).max(top_pad_f64);
            let top = spacing.pad_outer + top_legend_h + axis_label_band + top_overhang;
            let cat_bottom_offset = if bottom_pad_f64 > 0.0 {
                bottom_pad_f64 + max_cat_above_cap
            } else {
                0.0
            };
            let bottom = (cat_bottom_offset + spacing.tick_gap + cat_h).max(0.5 * value_tick_h)
                + bottom_legend_h
                + spacing.pad_outer;
            let left = spacing.pad_outer + max_value_tick_w + spacing.tick_gap + left_pad_f64;
            let right = spacing.pad_outer + right_pad_f64;
            (left, right, top, bottom)
        }
        ChartOrientation::Horizontal => {
            let axis_label_band = if active_axis_label.is_some() {
                spacing.axis_label_gap + axis_label_h
            } else {
                0.0
            };
            let top = spacing.pad_outer + top_legend_h + top_pad_f64;
            let bottom = bottom_pad_f64
                + spacing.tick_gap
                + value_tick_h
                + axis_label_band
                + bottom_legend_h
                + spacing.pad_outer;
            let left = spacing.pad_outer
                + (max_cat_w + spacing.tick_gap + left_pad_f64).max(0.5 * first_value_tick_w);
            let right = spacing.pad_outer + (0.5 * last_value_tick_w).max(right_pad_f64);
            (left, right, top, bottom)
        }
    };

    let raw_plot_width = normalize_f64_zero(vw - margin_left - margin_right);
    let raw_plot_height = normalize_f64_zero(vh - margin_top - margin_bottom);
    let min_w = f64::from(theme.min_plot_size.width.get());
    let min_h = f64::from(theme.min_plot_size.height.get());
    let too_small = raw_plot_width < min_w || raw_plot_height < min_h;

    let clamped_w = raw_plot_width.clamp(0.0, vw);
    let clamped_h = raw_plot_height.clamp(0.0, vh);
    let clamped_x = margin_left.clamp(0.0, (vw - clamped_w).max(0.0));
    let clamped_y = margin_top.clamp(0.0, (vh - clamped_h).max(0.0));
    let plot_box = Rect::new(
        pt_non_neg_from_f64("plot_box.x", clamped_x)?,
        pt_non_neg_from_f64("plot_box.y", clamped_y)?,
        pt_non_neg_from_f64("plot_box.width", clamped_w)?,
        pt_non_neg_from_f64("plot_box.height", clamped_h)?,
    )?;

    let legend_card_box = if too_small {
        None
    } else if let Some(grid) = &legend_grid {
        compute_corner_legend_card(legend_loc, grid, plot_box, spacing)?
    } else {
        None
    };

    Ok(InternalPlotBox {
        solved: SolvedPlotBox {
            resolved_viewport,
            plot_box,
            raw_plot_width,
            raw_plot_height,
            too_small,
            domain,
            formatted_ticks,
            legend_loc,
            legend_card_box,
        },
        missing_glyphs,
        metrics: MeasuredFrameMetrics {
            value_tick_h,
            max_cat_above_cap,
            top_legend_h,
            value_tick_metrics,
            category_metrics,
            axis_label_metric,
            legend_label_metrics,
        },
        legend_grid,
    })
}

fn validate_frame_spec(spec: &CartesianFrameSpec) -> Result<(), ChartError> {
    validate_categories(&spec.categories)?;
    if !spec.band_padding.is_finite() || !(0.0..1.0).contains(&spec.band_padding) {
        return Err(ChartError::InvalidInput {
            field: "band_padding",
            message: format!(
                "must be finite and in [0.0, 1.0), got {}",
                spec.band_padding
            ),
        });
    }
    if !spec.top_pad.is_non_negative() {
        return Err(ChartError::Geometry(GeometryError {
            field: "top_pad",
            value: spec.top_pad.get(),
            kind: GeometryErrorKind::Negative,
        }));
    }
    if !spec.bottom_pad.is_non_negative() {
        return Err(ChartError::Geometry(GeometryError {
            field: "bottom_pad",
            value: spec.bottom_pad.get(),
            kind: GeometryErrorKind::Negative,
        }));
    }
    if !spec.right_pad.is_non_negative() {
        return Err(ChartError::Geometry(GeometryError {
            field: "right_pad",
            value: spec.right_pad.get(),
            kind: GeometryErrorKind::Negative,
        }));
    }
    if !spec.left_pad.is_non_negative() {
        return Err(ChartError::Geometry(GeometryError {
            field: "left_pad",
            value: spec.left_pad.get(),
            kind: GeometryErrorKind::Negative,
        }));
    }
    validate_forecast_start(spec.forecast_start, spec.categories.len())?;
    validate_optional_chart_text("axis_label", spec.axis_label.as_deref())?;
    for (idx, entry) in spec.legend_entries.iter().enumerate() {
        validate_chart_text(
            "legend_entries",
            &format!("legend_entries[{idx}].label"),
            &entry.label,
        )?;
    }
    Ok(())
}

fn measured_line_height(measured: &MeasuredText, font_size: Pt) -> f64 {
    let ascent_descent = f64::from(measured.ascent.get()) + f64::from(measured.descent.get());
    let cap = f64::from(measured.cap_height.get());
    ascent_descent.max(cap).max(f64::from(font_size.get()))
}

fn swatch_width(swatch: LegendSwatch) -> f64 {
    match swatch {
        LegendSwatch::Box | LegendSwatch::Marker { .. } => SWATCH_BOX_SIZE_PT,
        LegendSwatch::Band { .. } => SWATCH_BAND_WIDTH_PT,
        LegendSwatch::Line { .. } => SWATCH_LINE_WIDTH_PT,
    }
}

fn layout_external_legend_grid(
    entry_widths: &[f64],
    explicit_ncol: Option<NonZeroUsize>,
    avail_width: f64,
    row_height: f64,
    spacing: FrameSpacing,
) -> LegendGridLayout {
    let count = entry_widths.len();
    if let Some(ncol) = explicit_ncol {
        return build_legend_grid(entry_widths, ncol.get().min(count), row_height, spacing);
    }

    let single_row = build_legend_grid(entry_widths, count, row_height, spacing);
    if single_row.total_width <= avail_width || count <= 1 {
        return single_row;
    }

    for cols in (1..count).rev() {
        let candidate = build_legend_grid(entry_widths, cols, row_height, spacing);
        if candidate.total_width <= avail_width {
            return candidate;
        }
    }

    build_legend_grid(entry_widths, 1, row_height, spacing)
}

fn build_legend_grid(
    entry_widths: &[f64],
    cols: usize,
    row_height: f64,
    spacing: FrameSpacing,
) -> LegendGridLayout {
    let cols = cols.max(1).min(entry_widths.len().max(1));
    let rows = entry_widths.len().div_ceil(cols);
    let mut col_widths = vec![0.0_f64; cols];
    for (idx, &w) in entry_widths.iter().enumerate() {
        let col = idx % cols;
        if let Some(slot) = col_widths.get_mut(col) {
            *slot = slot.max(w);
        }
    }
    let cols_sum: f64 = col_widths.iter().sum();
    let total_width = cols_sum + ((cols.saturating_sub(1)) as f64) * spacing.legend_col_gap;
    let total_height =
        (rows as f64) * row_height + ((rows.saturating_sub(1)) as f64) * spacing.legend_row_gap;

    LegendGridLayout {
        cols,
        col_widths,
        row_height,
        total_width,
        total_height,
    }
}

fn compute_corner_legend_card(
    legend_loc: ChartLegendLoc,
    grid: &LegendGridLayout,
    plot_box: Rect,
    spacing: FrameSpacing,
) -> Result<Option<Rect>, ChartError> {
    let px = f64::from(plot_box.x().get());
    let py = f64::from(plot_box.y().get());
    let pw = f64::from(plot_box.width().get());
    let ph = f64::from(plot_box.height().get());
    let card_w = 2.0 * spacing.legend_card_pad_x + grid.total_width;
    let card_h = 2.0 * spacing.legend_card_pad_y + grid.total_height;
    let inset = spacing.legend_card_inset;

    let (raw_x, raw_y) = match legend_loc {
        ChartLegendLoc::UpperLeft => (px + inset, py + inset),
        ChartLegendLoc::UpperRight => (px + pw - inset - card_w, py + inset),
        ChartLegendLoc::LowerLeft => (px + inset, py + ph - inset - card_h),
        ChartLegendLoc::LowerRight => (px + pw - inset - card_w, py + ph - inset - card_h),
        ChartLegendLoc::Top | ChartLegendLoc::Bottom | ChartLegendLoc::None => return Ok(None),
    };

    let cx = raw_x.max(px);
    let cy = raw_y.max(py);
    let rect = Rect::new(
        pt_from_f64("legend_card.x", cx)?,
        pt_from_f64("legend_card.y", cy)?,
        pt_non_neg_from_f64("legend_card.width", card_w)?,
        pt_non_neg_from_f64("legend_card.height", card_h)?,
    )?;
    Ok(Some(rect))
}

fn forecast_zone_rect(
    orientation: ChartOrientation,
    plot_box: Rect,
    category_scale: &BandScale,
    forecast_start: usize,
) -> Result<Option<Rect>, ChartError> {
    let Some(start_pos) = category_scale.slot_start(forecast_start) else {
        return Ok(None);
    };
    let px = f64::from(plot_box.x().get());
    let py = f64::from(plot_box.y().get());
    let pw = f64::from(plot_box.width().get());
    let ph = f64::from(plot_box.height().get());

    match orientation {
        ChartOrientation::Vertical => {
            let x0 = f64::from(start_pos.get());
            let w = (px + pw - x0).max(0.0);
            if w <= 0.0 || ph <= 0.0 {
                return Ok(None);
            }
            Ok(Some(Rect::new(
                start_pos,
                plot_box.y(),
                pt_non_neg_from_f64("forecast_zone.width", w)?,
                plot_box.height(),
            )?))
        }
        ChartOrientation::Horizontal => {
            let y0 = f64::from(start_pos.get());
            let h = (py + ph - y0).max(0.0);
            if pw <= 0.0 || h <= 0.0 {
                return Ok(None);
            }
            Ok(Some(Rect::new(
                plot_box.x(),
                start_pos,
                plot_box.width(),
                pt_non_neg_from_f64("forecast_zone.height", h)?,
            )?))
        }
    }
}

fn emit_gridlines_and_axes(
    primitives: &mut Vec<ChartPrimitive>,
    orientation: ChartOrientation,
    plot_box: Rect,
    domain: &NiceLinearDomain,
    value_scale: &LinearScale,
    theme: &ChartTheme,
) -> Result<(), ChartError> {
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

    let px = f64::from(plot_box.x().get());
    let py = f64::from(plot_box.y().get());
    let right = px + f64::from(plot_box.width().get());
    let bottom = py + f64::from(plot_box.height().get());
    let has_elevated_zero = domain.min < 0.0 && domain.max >= 0.0;

    match orientation {
        ChartOrientation::Vertical => {
            for &tick in &domain.ticks {
                let y = value_scale.map(tick)?;
                let is_bottom_edge = tick == domain.min;
                let is_zero = has_elevated_zero && tick == 0.0;
                if is_bottom_edge || is_zero {
                    continue;
                }
                primitives.push(ChartPrimitive::Line {
                    start: Point { x: plot_box.x(), y },
                    end: Point {
                        x: pt_from_f64("grid.right", right)?,
                        y,
                    },
                    stroke: grid_stroke,
                });
            }

            // Bottom category axis spine.
            primitives.push(ChartPrimitive::Line {
                start: point_from_f64("axis.start", px, bottom)?,
                end: point_from_f64("axis.end", right, bottom)?,
                stroke: axis_stroke,
            });

            // Zero baseline when domain contains negative values and reaches or crosses `0.0`.
            if has_elevated_zero {
                let y_zero = value_scale.map(0.0)?;
                primitives.push(ChartPrimitive::Line {
                    start: Point {
                        x: plot_box.x(),
                        y: y_zero,
                    },
                    end: Point {
                        x: pt_from_f64("zero.right", right)?,
                        y: y_zero,
                    },
                    stroke: axis_stroke,
                });
            }
        }
        ChartOrientation::Horizontal => {
            for &tick in &domain.ticks {
                let x = value_scale.map(tick)?;
                let is_left_edge = tick == domain.min;
                let is_zero = has_elevated_zero && tick == 0.0;
                if is_left_edge || is_zero {
                    continue;
                }
                primitives.push(ChartPrimitive::Line {
                    start: Point { x, y: plot_box.y() },
                    end: Point {
                        x,
                        y: pt_from_f64("grid.bottom", bottom)?,
                    },
                    stroke: grid_stroke,
                });
            }

            // Left category axis spine.
            primitives.push(ChartPrimitive::Line {
                start: point_from_f64("axis.start", px, py)?,
                end: point_from_f64("axis.end", px, bottom)?,
                stroke: axis_stroke,
            });

            // Zero baseline when domain contains negative values and reaches or crosses `0.0`.
            if has_elevated_zero {
                let x_zero = value_scale.map(0.0)?;
                primitives.push(ChartPrimitive::Line {
                    start: Point {
                        x: x_zero,
                        y: plot_box.y(),
                    },
                    end: Point {
                        x: x_zero,
                        y: pt_from_f64("zero.bottom", bottom)?,
                    },
                    stroke: axis_stroke,
                });
            }
        }
    }

    Ok(())
}

struct AxisRenderEnv<'a> {
    spec: &'a CartesianFrameSpec,
    solved: &'a SolvedPlotBox,
    category_scale: &'a BandScale,
    value_scale: &'a LinearScale,
    metrics: &'a MeasuredFrameMetrics,
    spacing: FrameSpacing,
    theme: &'a ChartTheme,
}

fn push_frame_text(
    primitives: &mut Vec<ChartPrimitive>,
    label_boxes: &mut Vec<Rect>,
    text: ChartText,
    metrics: Option<TextBoxMetrics>,
) -> Result<(), ChartError> {
    if let Some(m) = metrics {
        label_boxes.push(chart_text_aabb(
            text.position,
            text.anchor,
            text.baseline,
            m,
        )?);
    }
    primitives.push(ChartPrimitive::Text(text));
    Ok(())
}

fn emit_axis_labels_and_ticks(
    primitives: &mut Vec<ChartPrimitive>,
    label_boxes: &mut Vec<Rect>,
    env: &AxisRenderEnv<'_>,
) -> Result<(), ChartError> {
    let plot_box = env.solved.plot_box;
    let typo = env.solved.resolved_viewport.typography;
    let px = f64::from(plot_box.x().get());
    let py = f64::from(plot_box.y().get());
    let pw = f64::from(plot_box.width().get());
    let bottom = py + f64::from(plot_box.height().get());
    let bottom_pad_f64 = f64::from(env.spec.bottom_pad.get());
    let left_pad_f64 = f64::from(env.spec.left_pad.get());
    let active_axis_label = env.spec.axis_label.as_deref();
    let forecast_tick_color = resolve_legible_label_color(
        env.spec
            .forecast_tick_color
            .unwrap_or(env.theme.forecast_color),
        env.theme.marker_halo_color,
        env.theme.label_color,
    );

    match env.spec.orientation {
        ChartOrientation::Vertical => {
            let tick_x = pt_from_f64("tick.x", px - left_pad_f64 - env.spacing.tick_gap)?;
            for (idx, (&tick_val, label)) in env
                .solved
                .domain
                .ticks
                .iter()
                .zip(env.solved.formatted_ticks.iter())
                .enumerate()
            {
                let y = env.value_scale.map(tick_val)?;
                push_frame_text(
                    primitives,
                    label_boxes,
                    ChartText {
                        content: label.clone(),
                        position: Point { x: tick_x, y },
                        anchor: ChartTextAnchor::End,
                        baseline: ChartTextBaseline::CapCenter,
                        size: typo.tick_size,
                        weight: TICK_WEIGHT,
                        italic: false,
                        tnum: true,
                        color: env.theme.muted_label_color,
                    },
                    env.metrics.value_tick_metrics.get(idx).copied(),
                )?;
            }

            let cat_bottom_offset = if bottom_pad_f64 > 0.0 {
                bottom_pad_f64 + env.metrics.max_cat_above_cap
            } else {
                0.0
            };
            let cat_y = pt_from_f64(
                "category.y",
                bottom + cat_bottom_offset + env.spacing.tick_gap,
            )?;
            for (idx, cat) in env.spec.categories.iter().enumerate() {
                if let Some(cx) = env.category_scale.center(idx) {
                    let is_forecast = env.spec.forecast_start.is_some_and(|fs| idx >= fs);
                    let (weight, color) = if is_forecast {
                        (FORECAST_TICK_WEIGHT, forecast_tick_color)
                    } else {
                        (TICK_WEIGHT, env.theme.label_color)
                    };
                    push_frame_text(
                        primitives,
                        label_boxes,
                        ChartText {
                            content: cat.clone(),
                            position: Point { x: cx, y: cat_y },
                            anchor: ChartTextAnchor::Middle,
                            baseline: ChartTextBaseline::Hanging,
                            size: typo.tick_size,
                            weight,
                            italic: false,
                            tnum: false,
                            color,
                        },
                        env.metrics.category_metrics.get(idx).copied(),
                    )?;
                }
            }

            if let Some(axis_label) = active_axis_label {
                let label_y = env.spacing.pad_outer + env.metrics.top_legend_h;
                push_frame_text(
                    primitives,
                    label_boxes,
                    ChartText {
                        content: axis_label.to_owned(),
                        position: Point {
                            x: plot_box.x(),
                            y: pt_from_f64("axis_label.y", label_y)?,
                        },
                        anchor: ChartTextAnchor::Start,
                        baseline: ChartTextBaseline::Hanging,
                        size: typo.axis_label_size,
                        weight: AXIS_LABEL_WEIGHT,
                        italic: false,
                        tnum: false,
                        color: env.theme.muted_label_color,
                    },
                    env.metrics.axis_label_metric,
                )?;
            }
        }
        ChartOrientation::Horizontal => {
            let tick_y = pt_from_f64("tick.y", bottom + bottom_pad_f64 + env.spacing.tick_gap)?;
            for (idx, (&tick_val, label)) in env
                .solved
                .domain
                .ticks
                .iter()
                .zip(env.solved.formatted_ticks.iter())
                .enumerate()
            {
                let x = env.value_scale.map(tick_val)?;
                push_frame_text(
                    primitives,
                    label_boxes,
                    ChartText {
                        content: label.clone(),
                        position: Point { x, y: tick_y },
                        anchor: ChartTextAnchor::Middle,
                        baseline: ChartTextBaseline::Hanging,
                        size: typo.tick_size,
                        weight: TICK_WEIGHT,
                        italic: false,
                        tnum: true,
                        color: env.theme.muted_label_color,
                    },
                    env.metrics.value_tick_metrics.get(idx).copied(),
                )?;
            }

            let cat_x = pt_from_f64("category.x", px - left_pad_f64 - env.spacing.tick_gap)?;
            for (idx, cat) in env.spec.categories.iter().enumerate() {
                if let Some(cy) = env.category_scale.center(idx) {
                    let is_forecast = env.spec.forecast_start.is_some_and(|fs| idx >= fs);
                    let (weight, color) = if is_forecast {
                        (FORECAST_TICK_WEIGHT, forecast_tick_color)
                    } else {
                        (TICK_WEIGHT, env.theme.label_color)
                    };
                    push_frame_text(
                        primitives,
                        label_boxes,
                        ChartText {
                            content: cat.clone(),
                            position: Point { x: cat_x, y: cy },
                            anchor: ChartTextAnchor::End,
                            baseline: ChartTextBaseline::CapCenter,
                            size: typo.tick_size,
                            weight,
                            italic: false,
                            tnum: false,
                            color,
                        },
                        env.metrics.category_metrics.get(idx).copied(),
                    )?;
                }
            }

            if let Some(axis_label) = active_axis_label {
                let label_x = px + 0.5 * pw;
                let label_y = bottom
                    + bottom_pad_f64
                    + env.spacing.tick_gap
                    + env.metrics.value_tick_h
                    + env.spacing.axis_label_gap;
                push_frame_text(
                    primitives,
                    label_boxes,
                    ChartText {
                        content: axis_label.to_owned(),
                        position: point_from_f64("axis_label", label_x, label_y)?,
                        anchor: ChartTextAnchor::Middle,
                        baseline: ChartTextBaseline::Hanging,
                        size: typo.axis_label_size,
                        weight: AXIS_LABEL_WEIGHT,
                        italic: false,
                        tnum: false,
                        color: env.theme.muted_label_color,
                    },
                    env.metrics.axis_label_metric,
                )?;
            }
        }
    }

    Ok(())
}

struct LegendRenderEnv<'a> {
    entries: &'a [LegendEntry],
    loc: ChartLegendLoc,
    grid: &'a LegendGridLayout,
    label_metrics: &'a [TextBoxMetrics],
    plot_box: Rect,
    viewport: ChartViewport,
    card_box: Option<Rect>,
    legend_size: Pt,
    spacing: FrameSpacing,
    theme: &'a ChartTheme,
}

fn emit_legend(
    primitives: &mut Vec<ChartPrimitive>,
    external_boxes: &mut Vec<Rect>,
    env: &LegendRenderEnv<'_>,
) -> Result<(), ChartError> {
    if env.entries.is_empty() || env.loc == ChartLegendLoc::None {
        return Ok(());
    }

    let (origin_x, origin_y, collect_external) = match env.loc {
        ChartLegendLoc::Top => {
            let x = external_legend_origin_x(env.grid, env.plot_box, env.spacing);
            (x, env.spacing.pad_outer, true)
        }
        ChartLegendLoc::Bottom => {
            let x = external_legend_origin_x(env.grid, env.plot_box, env.spacing);
            let vh = f64::from(env.viewport.height().get());
            let y = (vh - env.spacing.pad_outer - env.grid.total_height).max(0.0);
            (x, y, true)
        }
        ChartLegendLoc::UpperLeft
        | ChartLegendLoc::UpperRight
        | ChartLegendLoc::LowerLeft
        | ChartLegendLoc::LowerRight => {
            let Some(card) = env.card_box else {
                return Ok(());
            };
            primitives.push(ChartPrimitive::Rect {
                rect: card,
                radius: pt_non_neg_from_f64("legend_card.radius", LEGEND_CARD_RADIUS_PT)?,
                fill: Some(env.theme.legend_card_fill),
                stroke: Some(ChartStroke {
                    color: env.theme.legend_card_border,
                    width: pt_non_neg_from_f64(
                        "legend_card.border_width",
                        LEGEND_CARD_BORDER_WIDTH_PT,
                    )?,
                    style: StrokeStyle::Solid,
                }),
            });
            (
                f64::from(card.x().get()) + env.spacing.legend_card_pad_x,
                f64::from(card.y().get()) + env.spacing.legend_card_pad_y,
                false,
            )
        }
        ChartLegendLoc::None => return Ok(()),
    };

    let mut col_offsets = Vec::with_capacity(env.grid.cols);
    let mut cursor_x = 0.0_f64;
    for (col_idx, &col_w) in env.grid.col_widths.iter().enumerate() {
        col_offsets.push(cursor_x);
        cursor_x += col_w;
        if col_idx + 1 < env.grid.cols {
            cursor_x += env.spacing.legend_col_gap;
        }
    }

    for (idx, entry) in env.entries.iter().enumerate() {
        let row = idx / env.grid.cols;
        let col = idx % env.grid.cols;
        let col_offset = col_offsets.get(col).copied().unwrap_or(0.0);
        let entry_x = origin_x + col_offset;
        let row_top = origin_y + (row as f64) * (env.grid.row_height + env.spacing.legend_row_gap);
        let center_y = row_top + 0.5 * env.grid.row_height;

        let [sw_l, sw_t, sw_r, sw_b] =
            emit_legend_swatch(primitives, entry, entry_x, center_y, env.theme)?;

        let label_x = entry_x + swatch_width(entry.swatch) + SWATCH_LABEL_GAP_PT;
        let label_pos = point_from_f64("legend.label", label_x, center_y)?;
        if collect_external {
            let (mut l, mut t, mut r, mut b) = (sw_l, sw_t, sw_r, sw_b);
            if let Some(&metric) = env.label_metrics.get(idx) {
                let text_box = chart_text_aabb(
                    label_pos,
                    ChartTextAnchor::Start,
                    ChartTextBaseline::CapCenter,
                    metric,
                )?;
                let tl = f64::from(text_box.x().get());
                let tt = f64::from(text_box.y().get());
                let tr = tl + f64::from(text_box.width().get());
                let tb = tt + f64::from(text_box.height().get());
                l = l.min(tl);
                t = t.min(tt);
                r = r.max(tr);
                b = b.max(tb);
            }
            external_boxes.push(Rect::new(
                pt_from_f64("external_legend.x", l)?,
                pt_from_f64("external_legend.y", t)?,
                pt_non_neg_from_f64("external_legend.width", (r - l).max(0.0))?,
                pt_non_neg_from_f64("external_legend.height", (b - t).max(0.0))?,
            )?);
        }

        primitives.push(ChartPrimitive::Text(ChartText {
            content: entry.label.clone(),
            position: label_pos,
            anchor: ChartTextAnchor::Start,
            baseline: ChartTextBaseline::CapCenter,
            size: env.legend_size,
            weight: LEGEND_WEIGHT,
            italic: false,
            tnum: false,
            color: env.theme.label_color,
        }));
    }

    Ok(())
}

fn external_legend_origin_x(grid: &LegendGridLayout, plot_box: Rect, spacing: FrameSpacing) -> f64 {
    let px = f64::from(plot_box.x().get());
    let pw = f64::from(plot_box.width().get());
    if grid.total_width <= pw {
        px
    } else {
        spacing.pad_outer
    }
}

fn emit_legend_swatch(
    primitives: &mut Vec<ChartPrimitive>,
    entry: &LegendEntry,
    x: f64,
    center_y: f64,
    theme: &ChartTheme,
) -> Result<[f64; 4], ChartError> {
    match entry.swatch {
        LegendSwatch::Box => {
            let half = 0.5 * SWATCH_BOX_SIZE_PT;
            let rect = Rect::new(
                pt_from_f64("swatch.x", x)?,
                pt_from_f64("swatch.y", center_y - half)?,
                pt_non_neg_from_f64("swatch.width", SWATCH_BOX_SIZE_PT)?,
                pt_non_neg_from_f64("swatch.height", SWATCH_BOX_SIZE_PT)?,
            )?;
            primitives.push(ChartPrimitive::Rect {
                rect,
                radius: pt_non_neg_from_f64("swatch.radius", SWATCH_BOX_RADIUS_PT)?,
                fill: Some(entry.color),
                stroke: None,
            });
            Ok([x, center_y - half, x + SWATCH_BOX_SIZE_PT, center_y + half])
        }
        LegendSwatch::Band { stroke } => {
            let half = 0.5 * SWATCH_BAND_HEIGHT_PT;
            let rect = Rect::new(
                pt_from_f64("swatch.x", x)?,
                pt_from_f64("swatch.y", center_y - half)?,
                pt_non_neg_from_f64("swatch.width", SWATCH_BAND_WIDTH_PT)?,
                pt_non_neg_from_f64("swatch.height", SWATCH_BAND_HEIGHT_PT)?,
            )?;
            let chart_stroke = match stroke {
                Some(color) => Some(ChartStroke {
                    color,
                    width: pt_non_neg_from_f64(
                        "swatch.band_border_width",
                        SWATCH_BAND_BORDER_WIDTH_PT,
                    )?,
                    style: StrokeStyle::Solid,
                }),
                None => None,
            };
            let fill = (entry.color.a > 0).then_some(entry.color);
            primitives.push(ChartPrimitive::Rect {
                rect,
                radius: pt_non_neg_from_f64("swatch.radius", SWATCH_BOX_RADIUS_PT)?,
                fill,
                stroke: chart_stroke,
            });
            let half_stroke = if stroke.is_some() {
                0.5 * SWATCH_BAND_BORDER_WIDTH_PT
            } else {
                0.0
            };
            let half_h = half + half_stroke;
            Ok([
                x - half_stroke,
                center_y - half_h,
                x + SWATCH_BAND_WIDTH_PT + half_stroke,
                center_y + half_h,
            ])
        }
        LegendSwatch::Line { style, marker } => {
            primitives.push(ChartPrimitive::Line {
                start: point_from_f64("swatch.start", x, center_y)?,
                end: point_from_f64("swatch.end", x + SWATCH_LINE_WIDTH_PT, center_y)?,
                stroke: ChartStroke {
                    color: entry.color,
                    width: pt_non_neg_from_f64("swatch.stroke_width", SWATCH_LINE_STROKE_PT)?,
                    style,
                },
            });
            let half_h = if let Some(shape) = marker {
                let halo = ChartStroke {
                    color: theme.marker_halo_color,
                    width: pt_non_neg_from_f64("swatch.halo_width", SWATCH_LINE_HALO_STROKE_PT)?,
                    style: StrokeStyle::Solid,
                };
                primitives.push(marker_primitive(
                    shape,
                    point_from_f64("swatch.marker", x + 0.5 * SWATCH_LINE_WIDTH_PT, center_y)?,
                    pt_non_neg_from_f64("swatch.marker_radius", SWATCH_LINE_MARKER_RADIUS_PT)?,
                    entry.color,
                    Some(halo),
                )?);
                (marker_optical_half_extent(shape, SWATCH_LINE_MARKER_RADIUS_PT)
                    + 0.5 * SWATCH_LINE_HALO_STROKE_PT)
                    .max(0.5 * SWATCH_LINE_STROKE_PT)
            } else {
                0.5 * SWATCH_LINE_STROKE_PT
            };
            Ok([
                x,
                center_y - half_h,
                x + SWATCH_LINE_WIDTH_PT,
                center_y + half_h,
            ])
        }
        LegendSwatch::Marker { shape, stroke } => {
            let chart_stroke = match stroke {
                Some(color) => Some(ChartStroke {
                    color,
                    width: pt_non_neg_from_f64(
                        "swatch.marker_stroke_width",
                        SWATCH_MARKER_STROKE_PT,
                    )?,
                    style: StrokeStyle::Solid,
                }),
                None => None,
            };
            primitives.push(marker_primitive(
                shape,
                point_from_f64("swatch.marker", x + 0.5 * SWATCH_BOX_SIZE_PT, center_y)?,
                pt_non_neg_from_f64("swatch.marker_radius", SWATCH_MARKER_RADIUS_PT)?,
                entry.color,
                chart_stroke,
            )?);
            let half_h = marker_optical_half_extent(shape, SWATCH_MARKER_RADIUS_PT)
                + if stroke.is_some() {
                    0.5 * SWATCH_MARKER_STROKE_PT
                } else {
                    0.0
                };
            Ok([
                x,
                center_y - half_h,
                x + SWATCH_BOX_SIZE_PT,
                center_y + half_h,
            ])
        }
    }
}

fn format_chart_too_small_message(
    plot_box: Rect,
    raw_plot_width: f64,
    raw_plot_height: f64,
    theme: &ChartTheme,
) -> String {
    let actual_w =
        format_too_small_axis(plot_box.width(), raw_plot_width, theme.min_plot_size.width);
    let actual_h = format_too_small_axis(
        plot_box.height(),
        raw_plot_height,
        theme.min_plot_size.height,
    );
    format!(
        "plot area {actual_w}x{actual_h}pt below minimum {}x{}pt",
        format_pt(theme.min_plot_size.width),
        format_pt(theme.min_plot_size.height),
    )
}

fn format_too_small_axis(clamped: Pt, raw: f64, min_pt: Pt) -> String {
    let min_f64 = f64::from(min_pt.get());
    if raw >= min_f64 {
        return format_pt(clamped);
    }
    let actual = raw.max(0.0);
    let floored_tenths = (actual * 10.0).floor();
    let min_tenths = (min_f64 * 10.0).round();
    if !floored_tenths.is_finite() || !min_tenths.is_finite() {
        return format_pt_f64(actual.floor());
    }
    let adjusted_tenths = if floored_tenths >= min_tenths {
        (min_tenths - 1.0).max(0.0)
    } else {
        floored_tenths
    };
    format_pt_f64(adjusted_tenths / 10.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::charts::tests::{rgb, sample_theme};

    #[test]
    fn polish_band_swatch_bounds_include_horizontal_half_stroke() {
        let theme = sample_theme();
        let base = rgb(16, 120, 180);
        let fill = Rgba {
            r: 16,
            g: 120,
            b: 180,
            a: 77,
        };
        let mut prims = Vec::new();
        let stroked = emit_legend_swatch(
            &mut prims,
            &LegendEntry {
                label: "Stroked".to_owned(),
                color: fill,
                swatch: LegendSwatch::Band { stroke: Some(base) },
            },
            10.0,
            20.0,
            &theme,
        )
        .unwrap();
        let unstroked = emit_legend_swatch(
            &mut prims,
            &LegendEntry {
                label: "Unstroked".to_owned(),
                color: fill,
                swatch: LegendSwatch::Band { stroke: None },
            },
            10.0,
            20.0,
            &theme,
        )
        .unwrap();
        let half_s = 0.5 * SWATCH_BAND_BORDER_WIDTH_PT;
        let half_h = 0.5 * SWATCH_BAND_HEIGHT_PT;
        assert!((stroked[0] - (10.0 - half_s)).abs() < 1e-6);
        assert!((stroked[1] - (20.0 - half_h - half_s)).abs() < 1e-6);
        assert!((stroked[2] - (10.0 + SWATCH_BAND_WIDTH_PT + half_s)).abs() < 1e-6);
        assert!((stroked[3] - (20.0 + half_h + half_s)).abs() < 1e-6);
        assert!((unstroked[0] - 10.0).abs() < 1e-6);
        assert!((unstroked[1] - (20.0 - half_h)).abs() < 1e-6);
        assert!((unstroked[2] - (10.0 + SWATCH_BAND_WIDTH_PT)).abs() < 1e-6);
        assert!((unstroked[3] - (20.0 + half_h)).abs() < 1e-6);
    }
}
