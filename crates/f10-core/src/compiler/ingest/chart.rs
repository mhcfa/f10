//! Pass 1 validation and lowering for `ChartThemeSpec` and `ChartNodeSpec`.

use std::num::NonZeroUsize;

use indexmap::IndexMap;

use crate::charts::bars::{ValueLabelHeadroom, compute_bar_label_headroom};
use crate::charts::cartesian::CARTESIAN_MAX_TICK_COUNTS;
use crate::charts::stacked_timeline_bars::accumulate_stacked_columns;
use crate::charts::variance_bridge::accumulate_bridge_steps;
use crate::charts::{
    ChartCompactThresholds, ChartMinPlotSize, ChartTypography, ChartTypographyScale,
    ValueDomainMode, format_ticks, solve_value_domain,
};
use crate::compiler::ingest::validate::{
    ActiveTheme, NewlinePolicy, check_control_chars, validate_color_spec,
    validate_non_empty_identifier, validate_optional_label, validate_positive_pt,
    validate_unit_interval,
};
use crate::error::F10Error;
use crate::format::{FormatError, ValueFormatSpec};
use crate::spec::{
    AxisLimitsSpec, BandSpanSpec, BarSeriesSpec, BridgeStepKind, ChartLegendLoc, ChartMarkSpec,
    ChartMarkerShape, ChartNodeSpec, ChartSpec, ChartThemeSpec, ChartTypographyScaleSpec, ColorId,
    ColorSpec, EndLabelMode, FontRoleId, FootballFieldSpec, GroupedBarsSpec,
    GroupedHorizontalBarsSpec, HorizontalBarsSpec, MarkLabelPlacement, MultiScenarioLinesSpec,
    Rgba, SeriesMarker, StackedTimelineBarsSpec, StrokeStyle, ThemeId, TimelineBarsSpec,
    VarianceBridgeSpec,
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
}

/// Validated Pass 1 Cartesian overlay mark.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum ValidatedChartMark {
    ReferenceLine(ValidatedReferenceLineMark),
    Band(ValidatedBandMark),
    PointMarker(ValidatedPointMarkerMark),
    Callout(ValidatedCalloutMark),
}

/// Validated Pass 1 dense bar series inside `ValidatedStackedTimelineBars`, `ValidatedGroupedBars`,
/// and `ValidatedGroupedHorizontalBars`.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ValidatedBarSeries {
    pub name: String,
    pub values: Vec<f64>,
    pub color: Option<ColorSpec>,
}

/// Validated Pass 1 sparse line series inside `ValidatedMultiScenarioLines`.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ValidatedLineSeries {
    pub name: String,
    pub values: Vec<Option<f64>>,
    pub color: Option<ColorSpec>,
    pub line_style: Option<StrokeStyle>,
    pub marker: SeriesMarker,
}

/// Validated Pass 1 `timelineBars` preset specification.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ValidatedTimelineBars {
    pub categories: Vec<String>,
    pub values: Vec<f64>,
    pub forecast_start: Option<usize>,
    pub actual_color: Option<ColorSpec>,
    pub forecast_color: Option<ColorSpec>,
    pub actual_label: Option<String>,
    pub forecast_label: Option<String>,
    pub axis_label: Option<String>,
    pub value_fmt: Option<ValueFormatSpec>,
    pub y_lim: Option<(f64, f64)>,
    pub show_values: bool,
    pub legend_loc: Option<ChartLegendLoc>,
    pub legend_ncol: Option<NonZeroUsize>,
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
    pub legend_loc: Option<ChartLegendLoc>,
    pub legend_ncol: Option<NonZeroUsize>,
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
    pub show_values: bool,
    pub legend_loc: Option<ChartLegendLoc>,
    pub legend_ncol: Option<NonZeroUsize>,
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
    pub end_labels: EndLabelMode,
    pub legend_loc: Option<ChartLegendLoc>,
    pub legend_ncol: Option<NonZeroUsize>,
    pub marks: Vec<ValidatedChartMark>,
}

/// Validated Pass 1 step inside `ValidatedVarianceBridge`.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ValidatedVarianceBridgeStep {
    pub label: String,
    pub kind: BridgeStepKind,
    pub value: f64,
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
    pub show_values: bool,
    pub legend_loc: Option<ChartLegendLoc>,
    pub legend_ncol: Option<NonZeroUsize>,
    pub marks: Vec<ValidatedChartMark>,
}

/// Validated Pass 1 `horizontalBars` preset specification.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ValidatedHorizontalBars {
    pub categories: Vec<String>,
    pub values: Vec<f64>,
    pub highlight_index: Option<usize>,
    pub bar_color: Option<ColorSpec>,
    pub highlight_color: Option<ColorSpec>,
    pub bar_label: Option<String>,
    pub highlight_label: Option<String>,
    pub axis_label: Option<String>,
    pub value_fmt: Option<ValueFormatSpec>,
    pub x_lim: Option<(f64, f64)>,
    pub show_values: bool,
    pub legend_loc: Option<ChartLegendLoc>,
    pub legend_ncol: Option<NonZeroUsize>,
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
    pub show_values: bool,
    pub legend_loc: Option<ChartLegendLoc>,
    pub legend_ncol: Option<NonZeroUsize>,
    pub marks: Vec<ValidatedChartMark>,
}

/// Validated Pass 1 range row inside `ValidatedFootballField`.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ValidatedFootballFieldRange {
    pub label: String,
    pub low: f64,
    pub high: f64,
    pub midpoint: Option<f64>,
    pub color: Option<ColorSpec>,
}

/// Validated Pass 1 `footballField` preset specification.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ValidatedFootballField {
    pub ranges: Vec<ValidatedFootballFieldRange>,
    pub bar_color: Option<ColorSpec>,
    pub midpoint_color: Option<ColorSpec>,
    pub range_label: Option<String>,
    pub midpoint_label: Option<String>,
    pub axis_label: Option<String>,
    pub value_fmt: Option<ValueFormatSpec>,
    pub x_lim: Option<(f64, f64)>,
    pub domain_mode: Option<ValueDomainMode>,
    pub show_values: bool,
    pub legend_loc: Option<ChartLegendLoc>,
    pub legend_ncol: Option<NonZeroUsize>,
    pub marks: Vec<ValidatedChartMark>,
}

/// Validated Pass 1 chart preset union.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum ValidatedChartSpec {
    TimelineBars(ValidatedTimelineBars),
    StackedTimelineBars(ValidatedStackedTimelineBars),
    GroupedBars(ValidatedGroupedBars),
    MultiScenarioLines(ValidatedMultiScenarioLines),
    VarianceBridge(ValidatedVarianceBridge),
    HorizontalBars(ValidatedHorizontalBars),
    GroupedHorizontalBars(ValidatedGroupedHorizontalBars),
    FootballField(ValidatedFootballField),
}

/// Validated Pass 1 `chart` leaf node payload.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ValidatedChart {
    pub spec: ValidatedChartSpec,
}

/// Validates a canonical `ChartThemeSpec` eagerly against its owning theme's `colors` and `fonts`.
pub(super) fn validate_chart_theme(
    spec: &ChartThemeSpec,
    theme_id: &ThemeId,
    colors: &IndexMap<ColorId, Rgba>,
    fonts: &IndexMap<FontRoleId, Vec<String>>,
    chart_path: &str,
) -> Result<ValidatedChartTheme, F10Error> {
    let font_role_path = format!("{chart_path}.fontRole");
    validate_non_empty_identifier(&spec.font_role, &font_role_path)?;
    if !fonts.contains_key(spec.font_role.as_str()) {
        return Err(F10Error::UnknownFontRole {
            ast_path: font_role_path,
            theme: theme_id.as_str().to_owned(),
            role: spec.font_role.clone(),
        });
    }
    let font_role = FontRoleId::new_unchecked(spec.font_role.clone());

    let series_path = format!("{chart_path}.series");
    if spec.series.is_empty() {
        return Err(F10Error::InvalidValue {
            ast_path: series_path,
            reason: "chart `series` palette must contain at least one color".to_owned(),
        });
    }
    let mut series = Vec::with_capacity(spec.series.len());
    for (idx, raw_color) in spec.series.iter().enumerate() {
        series.push(validate_color_spec(
            raw_color,
            theme_id,
            colors,
            &format!("{series_path}[{idx}]"),
        )?);
    }

    let actual_color = validate_color_spec(
        &spec.actual_color,
        theme_id,
        colors,
        &format!("{chart_path}.actualColor"),
    )?;
    let forecast_color = validate_color_spec(
        &spec.forecast_color,
        theme_id,
        colors,
        &format!("{chart_path}.forecastColor"),
    )?;
    let positive_color = validate_color_spec(
        &spec.positive_color,
        theme_id,
        colors,
        &format!("{chart_path}.positiveColor"),
    )?;
    let negative_color = validate_color_spec(
        &spec.negative_color,
        theme_id,
        colors,
        &format!("{chart_path}.negativeColor"),
    )?;
    let muted_bar_color = validate_color_spec(
        &spec.muted_bar_color,
        theme_id,
        colors,
        &format!("{chart_path}.mutedBarColor"),
    )?;
    let axis_color = validate_color_spec(
        &spec.axis_color,
        theme_id,
        colors,
        &format!("{chart_path}.axisColor"),
    )?;
    let grid_color = validate_color_spec(
        &spec.grid_color,
        theme_id,
        colors,
        &format!("{chart_path}.gridColor"),
    )?;
    let label_color = validate_color_spec(
        &spec.label_color,
        theme_id,
        colors,
        &format!("{chart_path}.labelColor"),
    )?;
    let muted_label_color = validate_color_spec(
        &spec.muted_label_color,
        theme_id,
        colors,
        &format!("{chart_path}.mutedLabelColor"),
    )?;
    let forecast_zone_fill = validate_color_spec(
        &spec.forecast_zone_fill,
        theme_id,
        colors,
        &format!("{chart_path}.forecastZoneFill"),
    )?;
    let legend_card_fill = validate_color_spec(
        &spec.legend_card_fill,
        theme_id,
        colors,
        &format!("{chart_path}.legendCardFill"),
    )?;
    let legend_card_border = validate_color_spec(
        &spec.legend_card_border,
        theme_id,
        colors,
        &format!("{chart_path}.legendCardBorder"),
    )?;
    let callout_fill = validate_color_spec(
        &spec.callout_fill,
        theme_id,
        colors,
        &format!("{chart_path}.calloutFill"),
    )?;
    let reference_line_color = validate_color_spec(
        &spec.reference_line_color,
        theme_id,
        colors,
        &format!("{chart_path}.referenceLineColor"),
    )?;
    let marker_halo_color = validate_color_spec(
        &spec.marker_halo_color,
        theme_id,
        colors,
        &format!("{chart_path}.markerHaloColor"),
    )?;

    let compact_thresholds = ChartCompactThresholds {
        narrow_width: validate_positive_pt(
            spec.compact_thresholds.narrow_width,
            &format!("{chart_path}.compactThresholds.narrowWidth"),
        )?,
        short_height: validate_positive_pt(
            spec.compact_thresholds.short_height,
            &format!("{chart_path}.compactThresholds.shortHeight"),
        )?,
    };

    let min_plot_size = ChartMinPlotSize {
        width: validate_positive_pt(
            spec.min_plot_size.width,
            &format!("{chart_path}.minPlotSize.width"),
        )?,
        height: validate_positive_pt(
            spec.min_plot_size.height,
            &format!("{chart_path}.minPlotSize.height"),
        )?,
    };

    let typography = ChartTypography {
        regular: validate_typography_scale(
            spec.typography.regular,
            &format!("{chart_path}.typography.regular"),
        )?,
        compact: validate_typography_scale(
            spec.typography.compact,
            &format!("{chart_path}.typography.compact"),
        )?,
    };

    Ok(ValidatedChartTheme {
        font_role,
        series,
        actual_color,
        forecast_color,
        positive_color,
        negative_color,
        muted_bar_color,
        axis_color,
        grid_color,
        label_color,
        muted_label_color,
        forecast_zone_fill,
        legend_card_fill,
        legend_card_border,
        callout_fill,
        reference_line_color,
        marker_halo_color,
        compact_thresholds,
        min_plot_size,
        typography,
    })
}

fn validate_typography_scale(
    scale: ChartTypographyScaleSpec,
    scale_path: &str,
) -> Result<ChartTypographyScale, F10Error> {
    Ok(ChartTypographyScale {
        tick_size: validate_positive_pt(scale.tick_size, &format!("{scale_path}.tickSize"))?,
        axis_label_size: validate_positive_pt(
            scale.axis_label_size,
            &format!("{scale_path}.axisLabelSize"),
        )?,
        value_size: validate_positive_pt(scale.value_size, &format!("{scale_path}.valueSize"))?,
        legend_size: validate_positive_pt(scale.legend_size, &format!("{scale_path}.legendSize"))?,
    })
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
        ChartSpec::VarianceBridge(vb) => ValidatedChartSpec::VarianceBridge(
            validate_variance_bridge(vb, &spec_path, active_theme)?,
        ),
        ChartSpec::HorizontalBars(hb) => ValidatedChartSpec::HorizontalBars(
            validate_horizontal_bars(hb, &spec_path, active_theme)?,
        ),
        ChartSpec::GroupedHorizontalBars(ghb) => ValidatedChartSpec::GroupedHorizontalBars(
            validate_grouped_horizontal_bars(ghb, &spec_path, active_theme)?,
        ),
        ChartSpec::FootballField(ff) => ValidatedChartSpec::FootballField(validate_football_field(
            ff,
            &spec_path,
            active_theme,
        )?),
    };

    Ok((label, ValidatedChart { spec }))
}

fn validate_timeline_bars(
    spec: &TimelineBarsSpec,
    spec_path: &str,
    active_theme: ActiveTheme<'_>,
) -> Result<ValidatedTimelineBars, F10Error> {
    validate_categories_list(&spec.categories, "timelineBars", spec_path)?;

    let values_path = format!("{spec_path}.values");
    let values = validate_single_series_values(
        &spec.values,
        spec.categories.len(),
        "timelineBars",
        &values_path,
    )?;

    let forecast_start = validate_category_index(
        spec.forecast_start,
        spec.categories.len(),
        "forecastStart",
        spec_path,
    )?;

    let actual_color = validate_optional_color_spec(
        spec.actual_color.as_deref(),
        active_theme,
        spec_path,
        "actualColor",
    )?;
    let forecast_color = validate_optional_color_spec(
        spec.forecast_color.as_deref(),
        active_theme,
        spec_path,
        "forecastColor",
    )?;

    let actual_label = validate_optional_non_blank_text(
        spec.actual_label.as_deref(),
        "actualLabel",
        &format!("{spec_path}.actualLabel"),
    )?;
    let forecast_label = validate_optional_non_blank_text(
        spec.forecast_label.as_deref(),
        "forecastLabel",
        &format!("{spec_path}.forecastLabel"),
    )?;
    let axis_label = validate_optional_non_blank_text(
        spec.axis_label.as_deref(),
        "axisLabel",
        &format!("{spec_path}.axisLabel"),
    )?;

    let value_fmt = validate_single_series_value_fmt(
        spec.value_fmt.as_deref(),
        &values,
        &values_path,
        spec_path,
    )?;

    let marks = validate_chart_marks(
        &spec.marks,
        spec.categories.len(),
        "categories",
        spec_path,
        active_theme,
    )?;
    let mark_values = collect_validated_mark_values(&marks);

    let headroom = if spec.show_values {
        ValueLabelHeadroom::Enabled
    } else {
        ValueLabelHeadroom::Disabled
    };
    let y_lim = validate_zero_anchored_bar_limits(
        spec.y_lim,
        "yLim",
        AutoDomainInputs {
            domain_values: &values,
            mark_values: &mark_values,
            value_fmt: value_fmt.as_ref(),
            data_path: &values_path,
            spec_path,
        },
        headroom,
        "values",
    )?;

    let legend_ncol = validate_legend_ncol(spec.legend_ncol, spec_path)?;

    Ok(ValidatedTimelineBars {
        categories: spec.categories.clone(),
        values,
        forecast_start,
        actual_color,
        forecast_color,
        actual_label,
        forecast_label,
        axis_label,
        value_fmt,
        y_lim,
        show_values: spec.show_values,
        legend_loc: spec.legend_loc,
        legend_ncol,
        marks,
    })
}

fn validate_bar_series_list(
    series: &[BarSeriesSpec],
    category_count: usize,
    preset_name: &str,
    series_path: &str,
    active_theme: ActiveTheme<'_>,
) -> Result<Vec<ValidatedBarSeries>, F10Error> {
    if series.is_empty() {
        return Err(F10Error::InvalidChart {
            ast_path: series_path.to_owned(),
            reason: format!("{preset_name} `series` must not be empty"),
        });
    }

    let mut validated_series = Vec::with_capacity(series.len());
    for (s_idx, s) in series.iter().enumerate() {
        let s_path = format!("{series_path}[{s_idx}]");
        validate_non_blank_text(&s.name, "series name", &format!("{s_path}.name"))?;

        let s_values_path = format!("{s_path}.values");
        if s.values.len() != category_count {
            return Err(F10Error::InvalidChart {
                ast_path: s_values_path,
                reason: format!(
                    "{preset_name} `series[{s_idx}].values` length ({}) must match `categories` length ({category_count})",
                    s.values.len(),
                ),
            });
        }

        let mut normalized_vals = Vec::with_capacity(s.values.len());
        for (v_idx, &raw) in s.values.iter().enumerate() {
            normalized_vals.push(validate_finite_f64(
                raw,
                &format!("{s_values_path}[{v_idx}]"),
            )?);
        }

        let color =
            validate_optional_color_spec(s.color.as_deref(), active_theme, &s_path, "color")?;

        validated_series.push(ValidatedBarSeries {
            name: s.name.clone(),
            values: normalized_vals,
            color,
        });
    }
    Ok(validated_series)
}

fn validate_stacked_timeline_bars(
    spec: &StackedTimelineBarsSpec,
    spec_path: &str,
    active_theme: ActiveTheme<'_>,
) -> Result<ValidatedStackedTimelineBars, F10Error> {
    validate_categories_list(&spec.categories, "stackedTimelineBars", spec_path)?;

    let series_path = format!("{spec_path}.series");
    let validated_series = validate_bar_series_list(
        &spec.series,
        spec.categories.len(),
        "stackedTimelineBars",
        &series_path,
        active_theme,
    )?;

    let stacked = accumulate_stacked_columns(
        spec.categories.len(),
        validated_series.iter().map(|s| s.values.as_slice()),
    )
    .map_err(|err| F10Error::InvalidChart {
        ast_path: format!(
            "{series_path}[{}].values[{}]",
            err.series_idx, err.category_idx
        ),
        reason: format!(
            "stackedTimelineBars cumulative {} sum at category {} overflows finite f64 range",
            err.sign.as_str(),
            err.category_idx
        ),
    })?;
    let domain_values = stacked.domain_values();

    let forecast_start = validate_category_index(
        spec.forecast_start,
        spec.categories.len(),
        "forecastStart",
        spec_path,
    )?;
    let axis_label = validate_optional_non_blank_text(
        spec.axis_label.as_deref(),
        "axisLabel",
        &format!("{spec_path}.axisLabel"),
    )?;

    let value_fmt = match &spec.value_fmt {
        Some(raw_fmt) => {
            let fmt_path = format!("{spec_path}.valueFmt");
            let parsed = parse_value_format_spec(raw_fmt, &fmt_path)?;
            for (c_idx, &total) in stacked.net_totals.iter().enumerate() {
                if let Err(err) = parsed.format(total) {
                    return Err(F10Error::InvalidChart {
                        ast_path: series_path.clone(),
                        reason: format!(
                            "column {c_idx} net total cannot be formatted with `valueFmt`: {err}"
                        ),
                    });
                }
            }
            Some(parsed)
        }
        None => None,
    };

    let marks = validate_chart_marks(
        &spec.marks,
        spec.categories.len(),
        "categories",
        spec_path,
        active_theme,
    )?;
    let mark_values = collect_validated_mark_values(&marks);

    let headroom = if spec.show_totals {
        ValueLabelHeadroom::Enabled
    } else {
        ValueLabelHeadroom::Disabled
    };
    let y_lim = validate_zero_anchored_bar_limits(
        spec.y_lim,
        "yLim",
        AutoDomainInputs {
            domain_values: &domain_values,
            mark_values: &mark_values,
            value_fmt: value_fmt.as_ref(),
            data_path: &series_path,
            spec_path,
        },
        headroom,
        "series",
    )?;

    let legend_ncol = validate_legend_ncol(spec.legend_ncol, spec_path)?;

    Ok(ValidatedStackedTimelineBars {
        categories: spec.categories.clone(),
        series: validated_series,
        forecast_start,
        axis_label,
        value_fmt,
        y_lim,
        show_totals: spec.show_totals,
        legend_loc: spec.legend_loc,
        legend_ncol,
        marks,
    })
}

fn validate_grouped_bars(
    spec: &GroupedBarsSpec,
    spec_path: &str,
    active_theme: ActiveTheme<'_>,
) -> Result<ValidatedGroupedBars, F10Error> {
    validate_categories_list(&spec.categories, "groupedBars", spec_path)?;

    let series_path = format!("{spec_path}.series");
    let validated_series = validate_bar_series_list(
        &spec.series,
        spec.categories.len(),
        "groupedBars",
        &series_path,
        active_theme,
    )?;

    let total_values = spec
        .categories
        .len()
        .checked_mul(validated_series.len())
        .ok_or_else(|| F10Error::InvalidChart {
            ast_path: series_path.clone(),
            reason: "groupedBars total series value count overflows platform bounds".to_owned(),
        })?;
    let mut domain_values = Vec::with_capacity(total_values);
    for s in &validated_series {
        domain_values.extend_from_slice(&s.values);
    }

    let axis_label = validate_optional_non_blank_text(
        spec.axis_label.as_deref(),
        "axisLabel",
        &format!("{spec_path}.axisLabel"),
    )?;

    let value_fmt = validate_grouped_bar_values_fmt(
        spec.value_fmt.as_deref(),
        &validated_series,
        &series_path,
        spec_path,
    )?;

    let marks = validate_chart_marks(
        &spec.marks,
        spec.categories.len(),
        "categories",
        spec_path,
        active_theme,
    )?;
    let mark_values = collect_validated_mark_values(&marks);

    let headroom = if spec.show_values {
        ValueLabelHeadroom::Enabled
    } else {
        ValueLabelHeadroom::Disabled
    };
    let y_lim = validate_zero_anchored_bar_limits(
        spec.y_lim,
        "yLim",
        AutoDomainInputs {
            domain_values: &domain_values,
            mark_values: &mark_values,
            value_fmt: value_fmt.as_ref(),
            data_path: &series_path,
            spec_path,
        },
        headroom,
        "series",
    )?;

    let legend_ncol = validate_legend_ncol(spec.legend_ncol, spec_path)?;

    Ok(ValidatedGroupedBars {
        categories: spec.categories.clone(),
        series: validated_series,
        axis_label,
        value_fmt,
        y_lim,
        show_values: spec.show_values,
        legend_loc: spec.legend_loc,
        legend_ncol,
        marks,
    })
}

fn validate_multi_scenario_lines(
    spec: &MultiScenarioLinesSpec,
    spec_path: &str,
    active_theme: ActiveTheme<'_>,
) -> Result<ValidatedMultiScenarioLines, F10Error> {
    validate_categories_list(&spec.categories, "multiScenarioLines", spec_path)?;

    let series_path = format!("{spec_path}.series");
    if spec.series.is_empty() {
        return Err(F10Error::InvalidChart {
            ast_path: series_path,
            reason: "multiScenarioLines `series` must not be empty".to_owned(),
        });
    }

    let mut validated_series = Vec::with_capacity(spec.series.len());
    let mut all_series_values = Vec::new();
    for (s_idx, s) in spec.series.iter().enumerate() {
        let s_path = format!("{series_path}[{s_idx}]");
        validate_non_blank_text(&s.name, "series name", &format!("{s_path}.name"))?;

        let s_values_path = format!("{s_path}.values");
        if s.values.len() != spec.categories.len() {
            return Err(F10Error::InvalidChart {
                ast_path: s_values_path,
                reason: format!(
                    "multiScenarioLines `series[{s_idx}].values` length ({}) must match `categories` length ({})",
                    s.values.len(),
                    spec.categories.len()
                ),
            });
        }

        let mut normalized_vals = Vec::with_capacity(s.values.len());
        let mut non_null_count = 0_usize;
        for (v_idx, opt_val) in s.values.iter().enumerate() {
            match opt_val {
                Some(raw) => {
                    let val = validate_finite_f64(*raw, &format!("{s_values_path}[{v_idx}]"))?;
                    normalized_vals.push(Some(val));
                    all_series_values.push(val);
                    non_null_count += 1;
                }
                None => normalized_vals.push(None),
            }
        }
        if non_null_count == 0 {
            return Err(F10Error::InvalidChart {
                ast_path: s_values_path,
                reason: format!(
                    "multiScenarioLines `series[{s_idx}].values` must contain at least one non-null value"
                ),
            });
        }

        let color =
            validate_optional_color_spec(s.color.as_deref(), active_theme, &s_path, "color")?;

        validated_series.push(ValidatedLineSeries {
            name: s.name.clone(),
            values: normalized_vals,
            color,
            line_style: s.line_style,
            marker: s.marker,
        });
    }

    let forecast_start = validate_category_index(
        spec.forecast_start,
        spec.categories.len(),
        "forecastStart",
        spec_path,
    )?;
    let axis_label = validate_optional_non_blank_text(
        spec.axis_label.as_deref(),
        "axisLabel",
        &format!("{spec_path}.axisLabel"),
    )?;

    let value_fmt = match &spec.value_fmt {
        Some(raw_fmt) => {
            let fmt_path = format!("{spec_path}.valueFmt");
            let parsed = parse_value_format_spec(raw_fmt, &fmt_path)?;
            for (s_idx, s) in validated_series.iter().enumerate() {
                for (v_idx, opt_val) in s.values.iter().enumerate() {
                    if let Some(val) = opt_val
                        && let Err(err) = parsed.format(*val)
                    {
                        return Err(F10Error::InvalidChart {
                            ast_path: format!("{series_path}[{s_idx}].values[{v_idx}]"),
                            reason: format!("value cannot be formatted with `valueFmt`: {err}"),
                        });
                    }
                }
            }
            Some(parsed)
        }
        None => None,
    };

    let marks = validate_chart_marks(
        &spec.marks,
        spec.categories.len(),
        "categories",
        spec_path,
        active_theme,
    )?;
    let mark_values = collect_validated_mark_values(&marks);
    let effective_domain_mode = spec.domain_mode.unwrap_or(ValueDomainMode::AutoFit);

    let y_lim = match spec.y_lim {
        Some(lim) => Some(validate_explicit_lim(
            lim,
            "yLim",
            &all_series_values,
            effective_domain_mode,
            value_fmt.as_ref(),
            spec_path,
        )?),
        None => {
            validate_auto_domain_with_mark_attribution(
                AutoDomainInputs {
                    domain_values: &all_series_values,
                    mark_values: &mark_values,
                    value_fmt: value_fmt.as_ref(),
                    data_path: &series_path,
                    spec_path,
                },
                &[],
                effective_domain_mode,
            )?;
            None
        }
    };

    let legend_ncol = validate_legend_ncol(spec.legend_ncol, spec_path)?;

    Ok(ValidatedMultiScenarioLines {
        categories: spec.categories.clone(),
        series: validated_series,
        forecast_start,
        axis_label,
        value_fmt,
        y_lim,
        domain_mode: spec.domain_mode,
        end_labels: spec.end_labels,
        legend_loc: spec.legend_loc,
        legend_ncol,
        marks,
    })
}

fn validate_variance_bridge(
    spec: &VarianceBridgeSpec,
    spec_path: &str,
    active_theme: ActiveTheme<'_>,
) -> Result<ValidatedVarianceBridge, F10Error> {
    let steps_path = format!("{spec_path}.steps");
    if spec.steps.is_empty() {
        return Err(F10Error::InvalidChart {
            ast_path: steps_path,
            reason: "varianceBridge `steps` must not be empty".to_owned(),
        });
    }

    let mut validated_steps = Vec::with_capacity(spec.steps.len());
    for (idx, step) in spec.steps.iter().enumerate() {
        let step_path = format!("{steps_path}[{idx}]");
        validate_non_blank_text(&step.label, "step label", &format!("{step_path}.label"))?;
        let value = validate_finite_f64(step.value, &format!("{step_path}.value"))?;
        validated_steps.push(ValidatedVarianceBridgeStep {
            label: step.label.clone(),
            kind: step.kind,
            value,
        });
    }

    let accumulated = accumulate_bridge_steps(validated_steps.iter().map(|s| (s.kind, s.value)))
        .map_err(|err| F10Error::InvalidChart {
            ast_path: format!("{steps_path}[{}].value", err.step_idx),
            reason: format!(
                "varianceBridge cumulative sum at step {} overflows finite f64 range",
                err.step_idx
            ),
        })?;
    let domain_values = accumulated.domain_values();

    let total_color = validate_optional_color_spec(
        spec.total_color.as_deref(),
        active_theme,
        spec_path,
        "totalColor",
    )?;
    let positive_color = validate_optional_color_spec(
        spec.positive_color.as_deref(),
        active_theme,
        spec_path,
        "positiveColor",
    )?;
    let negative_color = validate_optional_color_spec(
        spec.negative_color.as_deref(),
        active_theme,
        spec_path,
        "negativeColor",
    )?;

    let total_label = validate_optional_non_blank_text(
        spec.total_label.as_deref(),
        "totalLabel",
        &format!("{spec_path}.totalLabel"),
    )?;
    let positive_label = validate_optional_non_blank_text(
        spec.positive_label.as_deref(),
        "positiveLabel",
        &format!("{spec_path}.positiveLabel"),
    )?;
    let negative_label = validate_optional_non_blank_text(
        spec.negative_label.as_deref(),
        "negativeLabel",
        &format!("{spec_path}.negativeLabel"),
    )?;
    let axis_label = validate_optional_non_blank_text(
        spec.axis_label.as_deref(),
        "axisLabel",
        &format!("{spec_path}.axisLabel"),
    )?;

    let value_fmt = match &spec.value_fmt {
        Some(raw_fmt) => {
            let fmt_path = format!("{spec_path}.valueFmt");
            let parsed = parse_value_format_spec(raw_fmt, &fmt_path)?;
            for (idx, step) in validated_steps.iter().enumerate() {
                let res = match step.kind {
                    BridgeStepKind::Total => parsed.format(step.value),
                    BridgeStepKind::Delta => parsed.format_signed_delta(step.value),
                };
                if let Err(err) = res {
                    return Err(F10Error::InvalidChart {
                        ast_path: format!("{steps_path}[{idx}].value"),
                        reason: format!("value cannot be formatted with `valueFmt`: {err}"),
                    });
                }
            }
            Some(parsed)
        }
        None => None,
    };

    let marks = validate_chart_marks(
        &spec.marks,
        validated_steps.len(),
        "steps",
        spec_path,
        active_theme,
    )?;
    let mark_values = collect_validated_mark_values(&marks);

    let headroom = if spec.show_values {
        ValueLabelHeadroom::Enabled
    } else {
        ValueLabelHeadroom::Disabled
    };
    let y_lim = validate_zero_anchored_bar_limits(
        spec.y_lim,
        "yLim",
        AutoDomainInputs {
            domain_values: &domain_values,
            mark_values: &mark_values,
            value_fmt: value_fmt.as_ref(),
            data_path: &steps_path,
            spec_path,
        },
        headroom,
        "steps",
    )?;

    let legend_ncol = validate_legend_ncol(spec.legend_ncol, spec_path)?;

    Ok(ValidatedVarianceBridge {
        steps: validated_steps,
        total_color,
        positive_color,
        negative_color,
        total_label,
        positive_label,
        negative_label,
        axis_label,
        value_fmt,
        y_lim,
        show_values: spec.show_values,
        legend_loc: spec.legend_loc,
        legend_ncol,
        marks,
    })
}

fn validate_horizontal_bars(
    spec: &HorizontalBarsSpec,
    spec_path: &str,
    active_theme: ActiveTheme<'_>,
) -> Result<ValidatedHorizontalBars, F10Error> {
    validate_categories_list(&spec.categories, "horizontalBars", spec_path)?;

    let values_path = format!("{spec_path}.values");
    let values = validate_single_series_values(
        &spec.values,
        spec.categories.len(),
        "horizontalBars",
        &values_path,
    )?;

    let highlight_index = validate_category_index(
        spec.highlight_index,
        spec.categories.len(),
        "highlightIndex",
        spec_path,
    )?;

    let bar_color = validate_optional_color_spec(
        spec.bar_color.as_deref(),
        active_theme,
        spec_path,
        "barColor",
    )?;
    let highlight_color = validate_optional_color_spec(
        spec.highlight_color.as_deref(),
        active_theme,
        spec_path,
        "highlightColor",
    )?;

    let bar_label = validate_optional_non_blank_text(
        spec.bar_label.as_deref(),
        "barLabel",
        &format!("{spec_path}.barLabel"),
    )?;
    let highlight_label = validate_optional_non_blank_text(
        spec.highlight_label.as_deref(),
        "highlightLabel",
        &format!("{spec_path}.highlightLabel"),
    )?;
    let axis_label = validate_optional_non_blank_text(
        spec.axis_label.as_deref(),
        "axisLabel",
        &format!("{spec_path}.axisLabel"),
    )?;

    let value_fmt = validate_single_series_value_fmt(
        spec.value_fmt.as_deref(),
        &values,
        &values_path,
        spec_path,
    )?;

    let marks = validate_chart_marks(
        &spec.marks,
        spec.categories.len(),
        "categories",
        spec_path,
        active_theme,
    )?;
    let mark_values = collect_validated_mark_values(&marks);

    let x_lim = validate_zero_anchored_bar_limits(
        spec.x_lim,
        "xLim",
        AutoDomainInputs {
            domain_values: &values,
            mark_values: &mark_values,
            value_fmt: value_fmt.as_ref(),
            data_path: &values_path,
            spec_path,
        },
        ValueLabelHeadroom::Disabled,
        "values",
    )?;

    let legend_ncol = validate_legend_ncol(spec.legend_ncol, spec_path)?;

    Ok(ValidatedHorizontalBars {
        categories: spec.categories.clone(),
        values,
        highlight_index,
        bar_color,
        highlight_color,
        bar_label,
        highlight_label,
        axis_label,
        value_fmt,
        x_lim,
        show_values: spec.show_values,
        legend_loc: spec.legend_loc,
        legend_ncol,
        marks,
    })
}

fn validate_grouped_horizontal_bars(
    spec: &GroupedHorizontalBarsSpec,
    spec_path: &str,
    active_theme: ActiveTheme<'_>,
) -> Result<ValidatedGroupedHorizontalBars, F10Error> {
    validate_categories_list(&spec.categories, "groupedHorizontalBars", spec_path)?;

    let series_path = format!("{spec_path}.series");
    let validated_series = validate_bar_series_list(
        &spec.series,
        spec.categories.len(),
        "groupedHorizontalBars",
        &series_path,
        active_theme,
    )?;

    let total_values = spec
        .categories
        .len()
        .checked_mul(validated_series.len())
        .ok_or_else(|| F10Error::InvalidChart {
            ast_path: series_path.clone(),
            reason: "groupedHorizontalBars total series value count overflows platform bounds"
                .to_owned(),
        })?;
    let mut domain_values = Vec::with_capacity(total_values);
    for s in &validated_series {
        domain_values.extend_from_slice(&s.values);
    }

    let axis_label = validate_optional_non_blank_text(
        spec.axis_label.as_deref(),
        "axisLabel",
        &format!("{spec_path}.axisLabel"),
    )?;

    let value_fmt = validate_grouped_bar_values_fmt(
        spec.value_fmt.as_deref(),
        &validated_series,
        &series_path,
        spec_path,
    )?;

    let marks = validate_chart_marks(
        &spec.marks,
        spec.categories.len(),
        "categories",
        spec_path,
        active_theme,
    )?;
    let mark_values = collect_validated_mark_values(&marks);

    let x_lim = validate_zero_anchored_bar_limits(
        spec.x_lim,
        "xLim",
        AutoDomainInputs {
            domain_values: &domain_values,
            mark_values: &mark_values,
            value_fmt: value_fmt.as_ref(),
            data_path: &series_path,
            spec_path,
        },
        ValueLabelHeadroom::Disabled,
        "series",
    )?;

    let legend_ncol = validate_legend_ncol(spec.legend_ncol, spec_path)?;

    Ok(ValidatedGroupedHorizontalBars {
        categories: spec.categories.clone(),
        series: validated_series,
        axis_label,
        value_fmt,
        x_lim,
        show_values: spec.show_values,
        legend_loc: spec.legend_loc,
        legend_ncol,
        marks,
    })
}

fn validate_football_field(
    spec: &FootballFieldSpec,
    spec_path: &str,
    active_theme: ActiveTheme<'_>,
) -> Result<ValidatedFootballField, F10Error> {
    let ranges_path = format!("{spec_path}.ranges");
    if spec.ranges.is_empty() {
        return Err(F10Error::InvalidChart {
            ast_path: ranges_path,
            reason: "footballField `ranges` must not be empty".to_owned(),
        });
    }

    let mut validated_ranges = Vec::with_capacity(spec.ranges.len());
    let mut domain_values = Vec::with_capacity(spec.ranges.len().saturating_mul(2));
    for (idx, range) in spec.ranges.iter().enumerate() {
        let range_path = format!("{ranges_path}[{idx}]");
        validate_non_blank_text(&range.label, "range label", &format!("{range_path}.label"))?;
        let low = validate_finite_f64(range.low, &format!("{range_path}.low"))?;
        let high = validate_finite_f64(range.high, &format!("{range_path}.high"))?;
        if low > high {
            return Err(F10Error::InvalidChart {
                ast_path: range_path,
                reason: format!(
                    "footballField `ranges[{idx}].low` ({low}) must be <= `high` ({high})"
                ),
            });
        }
        let midpoint = match range.midpoint {
            Some(raw_mid) => {
                let mid_path = format!("{range_path}.midpoint");
                let mid = validate_finite_f64(raw_mid, &mid_path)?;
                if mid < low || mid > high {
                    return Err(F10Error::InvalidChart {
                        ast_path: mid_path,
                        reason: format!(
                            "footballField `ranges[{idx}].midpoint` ({mid}) must lie within [{low}, {high}]"
                        ),
                    });
                }
                Some(mid)
            }
            None => None,
        };
        let color = validate_optional_color_spec(
            range.color.as_deref(),
            active_theme,
            &range_path,
            "color",
        )?;
        domain_values.push(low);
        domain_values.push(high);
        validated_ranges.push(ValidatedFootballFieldRange {
            label: range.label.clone(),
            low,
            high,
            midpoint,
            color,
        });
    }

    let bar_color = validate_optional_color_spec(
        spec.bar_color.as_deref(),
        active_theme,
        spec_path,
        "barColor",
    )?;
    let midpoint_color = validate_optional_color_spec(
        spec.midpoint_color.as_deref(),
        active_theme,
        spec_path,
        "midpointColor",
    )?;
    let range_label = validate_optional_non_blank_text(
        spec.range_label.as_deref(),
        "rangeLabel",
        &format!("{spec_path}.rangeLabel"),
    )?;
    let midpoint_label = validate_optional_non_blank_text(
        spec.midpoint_label.as_deref(),
        "midpointLabel",
        &format!("{spec_path}.midpointLabel"),
    )?;
    let axis_label = validate_optional_non_blank_text(
        spec.axis_label.as_deref(),
        "axisLabel",
        &format!("{spec_path}.axisLabel"),
    )?;

    let value_fmt = match &spec.value_fmt {
        Some(raw_fmt) => {
            let fmt_path = format!("{spec_path}.valueFmt");
            let parsed = parse_value_format_spec(raw_fmt, &fmt_path)?;
            for (idx, range) in validated_ranges.iter().enumerate() {
                if let Err(err) = parsed.format(range.low) {
                    return Err(F10Error::InvalidChart {
                        ast_path: format!("{ranges_path}[{idx}].low"),
                        reason: format!("value cannot be formatted with `valueFmt`: {err}"),
                    });
                }
                if let Err(err) = parsed.format(range.high) {
                    return Err(F10Error::InvalidChart {
                        ast_path: format!("{ranges_path}[{idx}].high"),
                        reason: format!("value cannot be formatted with `valueFmt`: {err}"),
                    });
                }
            }
            Some(parsed)
        }
        None => None,
    };

    let marks = validate_chart_marks(
        &spec.marks,
        validated_ranges.len(),
        "ranges",
        spec_path,
        active_theme,
    )?;
    let mark_values = collect_validated_mark_values(&marks);
    let effective_domain_mode = spec.domain_mode.unwrap_or(ValueDomainMode::AutoFit);

    let x_lim = match spec.x_lim {
        Some(lim) => Some(validate_explicit_lim(
            lim,
            "xLim",
            &domain_values,
            effective_domain_mode,
            value_fmt.as_ref(),
            spec_path,
        )?),
        None => {
            validate_auto_domain_with_mark_attribution(
                AutoDomainInputs {
                    domain_values: &domain_values,
                    mark_values: &mark_values,
                    value_fmt: value_fmt.as_ref(),
                    data_path: &ranges_path,
                    spec_path,
                },
                &[],
                effective_domain_mode,
            )?;
            None
        }
    };

    let legend_ncol = validate_legend_ncol(spec.legend_ncol, spec_path)?;

    Ok(ValidatedFootballField {
        ranges: validated_ranges,
        bar_color,
        midpoint_color,
        range_label,
        midpoint_label,
        axis_label,
        value_fmt,
        x_lim,
        domain_mode: spec.domain_mode,
        show_values: spec.show_values,
        legend_loc: spec.legend_loc,
        legend_ncol,
        marks,
    })
}

fn validate_single_series_values(
    raw_values: &[f64],
    category_count: usize,
    preset_name: &str,
    values_path: &str,
) -> Result<Vec<f64>, F10Error> {
    if raw_values.len() != category_count {
        return Err(F10Error::InvalidChart {
            ast_path: values_path.to_owned(),
            reason: format!(
                "{preset_name} `values` length ({}) must match `categories` length ({category_count})",
                raw_values.len(),
            ),
        });
    }
    let mut values = Vec::with_capacity(raw_values.len());
    for (idx, &val) in raw_values.iter().enumerate() {
        values.push(validate_finite_f64(val, &format!("{values_path}[{idx}]"))?);
    }
    Ok(values)
}

fn validate_single_series_value_fmt(
    raw_fmt: Option<&str>,
    values: &[f64],
    values_path: &str,
    spec_path: &str,
) -> Result<Option<ValueFormatSpec>, F10Error> {
    let Some(raw_fmt) = raw_fmt else {
        return Ok(None);
    };
    let parsed = parse_value_format_spec(raw_fmt, &format!("{spec_path}.valueFmt"))?;
    for (idx, &val) in values.iter().enumerate() {
        if let Err(err) = parsed.format(val) {
            return Err(F10Error::InvalidChart {
                ast_path: format!("{values_path}[{idx}]"),
                reason: format!("value cannot be formatted with `valueFmt`: {err}"),
            });
        }
    }
    Ok(Some(parsed))
}

fn validate_grouped_bar_values_fmt(
    raw_fmt: Option<&str>,
    series: &[ValidatedBarSeries],
    series_path: &str,
    spec_path: &str,
) -> Result<Option<ValueFormatSpec>, F10Error> {
    let Some(raw_fmt) = raw_fmt else {
        return Ok(None);
    };
    let parsed = parse_value_format_spec(raw_fmt, &format!("{spec_path}.valueFmt"))?;
    for (s_idx, s) in series.iter().enumerate() {
        for (v_idx, &val) in s.values.iter().enumerate() {
            if let Err(err) = parsed.format(val) {
                return Err(F10Error::InvalidChart {
                    ast_path: format!("{series_path}[{s_idx}].values[{v_idx}]"),
                    reason: format!("value cannot be formatted with `valueFmt`: {err}"),
                });
            }
        }
    }
    Ok(Some(parsed))
}

fn validate_categories_list(
    categories: &[String],
    preset_name: &str,
    spec_path: &str,
) -> Result<(), F10Error> {
    let categories_path = format!("{spec_path}.categories");
    if categories.is_empty() {
        return Err(F10Error::InvalidChart {
            ast_path: categories_path,
            reason: format!("{preset_name} `categories` must not be empty"),
        });
    }
    for (idx, cat) in categories.iter().enumerate() {
        validate_non_blank_text(cat, "chart category", &format!("{categories_path}[{idx}]"))?;
    }
    Ok(())
}

fn validate_category_index(
    raw: Option<u32>,
    category_count: usize,
    field: &str,
    spec_path: &str,
) -> Result<Option<usize>, F10Error> {
    match raw {
        Some(val) => {
            let idx = usize::try_from(val).ok();
            if idx.is_none_or(|i| i >= category_count) {
                return Err(F10Error::InvalidChart {
                    ast_path: format!("{spec_path}.{field}"),
                    reason: format!(
                        "`{field}` ({val}) must be less than `categories` length ({category_count})"
                    ),
                });
            }
            Ok(idx)
        }
        None => Ok(None),
    }
}

fn validate_legend_ncol(
    raw: Option<u32>,
    spec_path: &str,
) -> Result<Option<NonZeroUsize>, F10Error> {
    match raw {
        Some(0) => Err(F10Error::InvalidValue {
            ast_path: format!("{spec_path}.legendNcol"),
            reason: "chart `legendNcol` must be >= 1".to_owned(),
        }),
        Some(val) => {
            let ncol = usize::try_from(val)
                .ok()
                .and_then(NonZeroUsize::new)
                .ok_or_else(|| F10Error::InvalidValue {
                    ast_path: format!("{spec_path}.legendNcol"),
                    reason: format!("chart `legendNcol` ({val}) exceeds platform bounds"),
                })?;
            Ok(Some(ncol))
        }
        None => Ok(None),
    }
}

fn validate_mark_slot_index(
    raw: u32,
    category_count: usize,
    slot_field: &str,
    field_name: &str,
    ast_path: String,
) -> Result<usize, F10Error> {
    usize::try_from(raw)
        .ok()
        .filter(|&i| i < category_count)
        .ok_or_else(|| F10Error::InvalidChart {
            ast_path,
            reason: format!(
                "`{field_name}` ({raw}) must be less than `{slot_field}` length ({category_count})"
            ),
        })
}

fn validate_mark_label_and_placement(
    raw_label: Option<&str>,
    raw_placement: Option<MarkLabelPlacement>,
    mark_kind: &str,
    mark_path: &str,
) -> Result<(Option<String>, Option<MarkLabelPlacement>), F10Error> {
    let label = validate_optional_non_blank_text(
        raw_label,
        &format!("{mark_kind} label"),
        &format!("{mark_path}.label"),
    )?;
    if raw_placement.is_some() && label.is_none() {
        return Err(F10Error::InvalidChart {
            ast_path: format!("{mark_path}.labelPlacement"),
            reason: format!("{mark_kind} `labelPlacement` requires `label` to be set"),
        });
    }
    Ok((label, raw_placement))
}

fn validate_chart_marks(
    marks: &[ChartMarkSpec],
    category_count: usize,
    slot_field: &str,
    spec_path: &str,
    active_theme: ActiveTheme<'_>,
) -> Result<Vec<ValidatedChartMark>, F10Error> {
    let marks_path = format!("{spec_path}.marks");
    let mut out = Vec::with_capacity(marks.len());
    for (idx, mark) in marks.iter().enumerate() {
        let mark_path = format!("{marks_path}[{idx}]");
        match mark {
            ChartMarkSpec::ReferenceLine(rl) => {
                let value = validate_finite_f64(rl.value, &format!("{mark_path}.value"))?;
                let (label, label_placement) = validate_mark_label_and_placement(
                    rl.label.as_deref(),
                    rl.label_placement,
                    "referenceLine",
                    &mark_path,
                )?;
                let color = validate_optional_color_spec(
                    rl.color.as_deref(),
                    active_theme,
                    &mark_path,
                    "color",
                )?;
                out.push(ValidatedChartMark::ReferenceLine(
                    ValidatedReferenceLineMark {
                        value,
                        label,
                        label_placement,
                        color,
                        line_style: rl.line_style,
                    },
                ));
            }
            ChartMarkSpec::Band(band) => {
                let span_path = format!("{mark_path}.span");
                let span = match band.span {
                    BandSpanSpec::Value { start, end } => {
                        let start = validate_finite_f64(start, &format!("{span_path}.start"))?;
                        let end = validate_finite_f64(end, &format!("{span_path}.end"))?;
                        if start >= end {
                            return Err(F10Error::InvalidChart {
                                ast_path: span_path,
                                reason: format!(
                                    "band `span.start` ({start}) must be strictly less than `span.end` ({end})"
                                ),
                            });
                        }
                        ValidatedBandSpan::Value { start, end }
                    }
                    BandSpanSpec::Category {
                        start_index,
                        end_index,
                    } => {
                        let start_index = validate_mark_slot_index(
                            start_index,
                            category_count,
                            slot_field,
                            "startIndex",
                            format!("{span_path}.startIndex"),
                        )?;
                        let end_index = validate_mark_slot_index(
                            end_index,
                            category_count,
                            slot_field,
                            "endIndex",
                            format!("{span_path}.endIndex"),
                        )?;
                        if start_index > end_index {
                            return Err(F10Error::InvalidChart {
                                ast_path: span_path,
                                reason: format!(
                                    "band `span.startIndex` ({start_index}) must be <= `span.endIndex` ({end_index})"
                                ),
                            });
                        }
                        ValidatedBandSpan::Category {
                            start_index,
                            end_index,
                        }
                    }
                };
                let (label, label_placement) = validate_mark_label_and_placement(
                    band.label.as_deref(),
                    band.label_placement,
                    "band",
                    &mark_path,
                )?;
                let color = validate_optional_color_spec(
                    band.color.as_deref(),
                    active_theme,
                    &mark_path,
                    "color",
                )?;
                let opacity = match band.opacity {
                    Some(val) => Some(validate_unit_interval(
                        val,
                        &format!("{mark_path}.opacity"),
                    )?),
                    None => None,
                };
                out.push(ValidatedChartMark::Band(ValidatedBandMark {
                    span,
                    label,
                    label_placement,
                    color,
                    opacity,
                    edge_style: band.edge_style,
                }));
            }
            ChartMarkSpec::PointMarker(pm) => {
                let category_index = validate_mark_slot_index(
                    pm.category_index,
                    category_count,
                    slot_field,
                    "categoryIndex",
                    format!("{mark_path}.categoryIndex"),
                )?;
                let value = validate_finite_f64(pm.value, &format!("{mark_path}.value"))?;
                let (label, label_placement) = validate_mark_label_and_placement(
                    pm.label.as_deref(),
                    pm.label_placement,
                    "pointMarker",
                    &mark_path,
                )?;
                let color = validate_optional_color_spec(
                    pm.color.as_deref(),
                    active_theme,
                    &mark_path,
                    "color",
                )?;
                out.push(ValidatedChartMark::PointMarker(ValidatedPointMarkerMark {
                    category_index,
                    value,
                    shape: pm.shape,
                    label,
                    label_placement,
                    color,
                }));
            }
            ChartMarkSpec::Callout(co) => {
                let category_index = validate_mark_slot_index(
                    co.category_index,
                    category_count,
                    slot_field,
                    "categoryIndex",
                    format!("{mark_path}.categoryIndex"),
                )?;
                let value = validate_finite_f64(co.value, &format!("{mark_path}.value"))?;
                validate_non_blank_text(&co.text, "callout text", &format!("{mark_path}.text"))?;
                let color = validate_optional_color_spec(
                    co.color.as_deref(),
                    active_theme,
                    &mark_path,
                    "color",
                )?;
                out.push(ValidatedChartMark::Callout(ValidatedCalloutMark {
                    category_index,
                    value,
                    text: co.text.clone(),
                    color,
                }));
            }
        }
    }
    Ok(out)
}

fn collect_validated_mark_values(marks: &[ValidatedChartMark]) -> Vec<f64> {
    let mut out = Vec::with_capacity(marks.len());
    for mark in marks {
        match mark {
            ValidatedChartMark::ReferenceLine(rl) => out.push(rl.value),
            ValidatedChartMark::Band(band) => match band.span {
                ValidatedBandSpan::Value { start, end } => {
                    out.push(start);
                    out.push(end);
                }
                ValidatedBandSpan::Category { .. } => {}
            },
            ValidatedChartMark::PointMarker(pm) => out.push(pm.value),
            ValidatedChartMark::Callout(co) => out.push(co.value),
        }
    }
    out
}

fn validate_explicit_lim(
    lim: AxisLimitsSpec,
    lim_field: &str,
    domain_values: &[f64],
    domain_mode: ValueDomainMode,
    value_fmt: Option<&ValueFormatSpec>,
    spec_path: &str,
) -> Result<(f64, f64), F10Error> {
    let lim_path = format!("{spec_path}.{lim_field}");
    let min = validate_finite_f64(lim.min, &format!("{lim_path}.min"))?;
    let max = validate_finite_f64(lim.max, &format!("{lim_path}.max"))?;
    if min >= max {
        return Err(F10Error::InvalidChart {
            ast_path: lim_path,
            reason: format!(
                "`{lim_field}.min` ({min}) must be strictly less than `{lim_field}.max` ({max})"
            ),
        });
    }
    if !(max - min).is_finite() {
        return Err(F10Error::InvalidChart {
            ast_path: lim_path,
            reason: format!("`{lim_field}` span overflows finite f64 range"),
        });
    }
    for max_ticks in CARTESIAN_MAX_TICK_COUNTS {
        let domain =
            solve_value_domain(domain_values, &[], domain_mode, Some((min, max)), max_ticks)
                .map_err(|err| F10Error::InvalidChart {
                    ast_path: lim_path.clone(),
                    reason: err.to_string(),
                })?;
        format_ticks(&domain, value_fmt).map_err(|err| F10Error::InvalidChart {
            ast_path: lim_path.clone(),
            reason: err.to_string(),
        })?;
    }
    Ok((min, max))
}

struct AutoDomainInputs<'a> {
    domain_values: &'a [f64],
    mark_values: &'a [f64],
    value_fmt: Option<&'a ValueFormatSpec>,
    data_path: &'a str,
    spec_path: &'a str,
}

fn validate_zero_anchored_bar_limits(
    explicit_lim: Option<AxisLimitsSpec>,
    lim_field: &str,
    inputs: AutoDomainInputs<'_>,
    headroom: ValueLabelHeadroom,
    data_field: &'static str,
) -> Result<Option<(f64, f64)>, F10Error> {
    match explicit_lim {
        Some(lim) => Ok(Some(validate_explicit_lim(
            lim,
            lim_field,
            inputs.domain_values,
            ValueDomainMode::ZeroAnchored,
            inputs.value_fmt,
            inputs.spec_path,
        )?)),
        None => {
            let headroom_extra =
                compute_bar_label_headroom(inputs.domain_values, headroom, data_field).map_err(
                    |err| F10Error::InvalidChart {
                        ast_path: inputs.data_path.to_owned(),
                        reason: err.to_string(),
                    },
                )?;
            validate_auto_domain_with_mark_attribution(
                inputs,
                &headroom_extra,
                ValueDomainMode::ZeroAnchored,
            )?;
            Ok(None)
        }
    }
}

fn validate_auto_domain_with_mark_attribution(
    inputs: AutoDomainInputs<'_>,
    base_extra: &[f64],
    domain_mode: ValueDomainMode,
) -> Result<(), F10Error> {
    let mut combined_extra = Vec::with_capacity(base_extra.len() + inputs.mark_values.len());
    combined_extra.extend_from_slice(base_extra);
    combined_extra.extend_from_slice(inputs.mark_values);

    let Err(combined_reason) = check_auto_domain_and_ticks(
        inputs.domain_values,
        &combined_extra,
        domain_mode,
        inputs.value_fmt,
    ) else {
        return Ok(());
    };
    if inputs.mark_values.is_empty() {
        return Err(F10Error::InvalidChart {
            ast_path: inputs.data_path.to_owned(),
            reason: combined_reason,
        });
    }
    // Check data + base_extra alone on the error path to attribute ast_path accurately.
    if let Err(data_reason) = check_auto_domain_and_ticks(
        inputs.domain_values,
        base_extra,
        domain_mode,
        inputs.value_fmt,
    ) {
        return Err(F10Error::InvalidChart {
            ast_path: inputs.data_path.to_owned(),
            reason: data_reason,
        });
    }
    Err(F10Error::InvalidChart {
        ast_path: format!("{}.marks", inputs.spec_path),
        reason: combined_reason,
    })
}

fn validate_optional_color_spec(
    raw: Option<&str>,
    active_theme: ActiveTheme<'_>,
    parent_path: &str,
    field: &str,
) -> Result<Option<ColorSpec>, F10Error> {
    match raw {
        Some(color) => Ok(Some(validate_color_spec(
            color,
            active_theme.id,
            &active_theme.theme.colors,
            &format!("{parent_path}.{field}"),
        )?)),
        None => Ok(None),
    }
}

fn check_auto_domain_and_ticks(
    domain_values: &[f64],
    extra_values: &[f64],
    domain_mode: ValueDomainMode,
    value_fmt: Option<&ValueFormatSpec>,
) -> Result<(), String> {
    for max_ticks in CARTESIAN_MAX_TICK_COUNTS {
        let domain = solve_value_domain(domain_values, extra_values, domain_mode, None, max_ticks)
            .map_err(|err| err.to_string())?;
        format_ticks(&domain, value_fmt).map_err(|err| err.to_string())?;
    }
    Ok(())
}

fn parse_value_format_spec(raw: &str, ast_path: &str) -> Result<ValueFormatSpec, F10Error> {
    ValueFormatSpec::parse(raw).map_err(|err| match err {
        FormatError::ControlCharacter { code_point } => F10Error::ControlCharacter {
            ast_path: ast_path.to_owned(),
            code_point,
        },
        FormatError::InvalidSyntax { .. }
        | FormatError::PrecisionOnInteger { .. }
        | FormatError::PrecisionOutOfRange { .. }
        | FormatError::NonFiniteValue
        | FormatError::PercentageOverflow => F10Error::InvalidChart {
            ast_path: ast_path.to_owned(),
            reason: err.to_string(),
        },
    })
}

fn validate_non_blank_text(raw: &str, label: &str, ast_path: &str) -> Result<(), F10Error> {
    check_control_chars(raw, NewlinePolicy::Forbid, ast_path)?;
    if raw.trim().is_empty() {
        return Err(F10Error::InvalidValue {
            ast_path: ast_path.to_owned(),
            reason: format!("{label} must not be empty or whitespace-only"),
        });
    }
    Ok(())
}

fn validate_optional_non_blank_text(
    raw: Option<&str>,
    label: &str,
    ast_path: &str,
) -> Result<Option<String>, F10Error> {
    match raw {
        Some(text) => {
            validate_non_blank_text(text, label, ast_path)?;
            Ok(Some(text.to_owned()))
        }
        None => Ok(None),
    }
}

fn validate_finite_f64(value: f64, ast_path: &str) -> Result<f64, F10Error> {
    if !value.is_finite() {
        return Err(F10Error::InvalidValue {
            ast_path: ast_path.to_owned(),
            reason: format!("value ({value}) must be finite"),
        });
    }
    Ok(if value == 0.0 { 0.0 } else { value })
}
