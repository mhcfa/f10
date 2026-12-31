//! Pass 1 validation for vertical chart presets (`timelineBars`, `stackedTimelineBars`,
//! `groupedBars`, `varianceBridge`, `multiScenarioLines`, and `stackedArea`).

use super::common::{
    AutoDomainInputs, ExplicitLimInputs, GroupedBarPrefixInput, StackedBarPrefixInput,
    check_formatted_value, lower_value_label_mode, parse_value_format_spec,
    validate_area_series_list, validate_auto_domain_with_mark_attribution,
    validate_bar_style_value_label_mode, validate_cartesian_chrome, validate_categories_list,
    validate_category_index, validate_category_tick_step, validate_explicit_lim,
    validate_finite_f64, validate_grouped_bar_prefix, validate_legend_ncol,
    validate_marker_placement, validate_multiline_non_blank_text, validate_non_blank_text,
    validate_optional_non_blank_text, validate_optional_override_labels,
    validate_optional_value_fmt, validate_single_series_value_fmt, validate_single_series_values,
    validate_stacked_bar_prefix, validate_zero_anchored_bar_limits,
};
use super::marks::{
    ChartMarksContext, collect_validated_mark_values, has_validated_secondary_line_overlay,
    validate_chart_marks,
};
use super::{
    ValidatedBarHighlight, ValidatedGroupedBars, ValidatedLineSeries, ValidatedMultiScenarioLines,
    ValidatedStackedArea, ValidatedStackedTimelineBars, ValidatedTimelineBars,
    ValidatedVarianceBridge, ValidatedVarianceBridgeStep,
};
use crate::charts::bars::ValueLabelHeadroom;
use crate::charts::stacked_area::{
    StackedAreaAccumError, accumulate_stacked_area, resolve_stacked_area_value_fmt,
};
use crate::charts::variance_bridge::accumulate_bridge_steps;
use crate::charts::{CartesianChrome, ChartOrientation, ValueDomainMode};
use crate::compiler::ingest::validate::{
    ActiveTheme, validate_color_spec, validate_optional_color_spec, validate_unit_interval,
};
use crate::error::F10Error;
use crate::spec::{
    BarStyle, BridgeStepKind, EndLabelMode, GroupedBarsSpec, MultiScenarioLinesSpec,
    StackedAreaSpec, StackedTimelineBarsSpec, TimelineBarsSpec, VarianceBridgeSpec, XAxisPosition,
};

pub(super) fn validate_timeline_bars(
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

    let highlights_path = format!("{spec_path}.highlights");
    let mut highlights = Vec::with_capacity(spec.highlights.len());
    let mut seen_highlight_indices = vec![false; spec.categories.len()];
    for (g_idx, group) in spec.highlights.iter().enumerate() {
        let group_path = format!("{highlights_path}[{g_idx}]");
        let indices_path = format!("{group_path}.indices");
        if group.indices.is_empty() {
            return Err(F10Error::InvalidChart {
                ast_path: indices_path,
                reason: format!("timelineBars `highlights[{g_idx}].indices` must not be empty"),
            });
        }
        let mut indices = Vec::with_capacity(group.indices.len());
        for (i_idx, &raw_idx) in group.indices.iter().enumerate() {
            let idx_path = format!("{indices_path}[{i_idx}]");
            let idx = usize::try_from(raw_idx)
                .ok()
                .filter(|&i| i < spec.categories.len())
                .ok_or_else(|| F10Error::InvalidChart {
                    ast_path: idx_path.clone(),
                    reason: format!(
                        "timelineBars `highlights[{g_idx}].indices[{i_idx}]` ({raw_idx}) must be less than `categories` length ({})",
                        spec.categories.len()
                    ),
                })?;
            let Some(seen) = seen_highlight_indices.get_mut(idx) else {
                return Err(F10Error::InvalidChart {
                    ast_path: idx_path,
                    reason: format!(
                        "timelineBars `highlights[{g_idx}].indices[{i_idx}]` ({raw_idx}) out of bounds"
                    ),
                });
            };
            if *seen {
                return Err(F10Error::InvalidChart {
                    ast_path: idx_path,
                    reason: format!(
                        "timelineBars `highlights[{g_idx}].indices[{i_idx}]` duplicates highlighted category index {idx}"
                    ),
                });
            }
            *seen = true;
            indices.push(idx);
        }
        let color = validate_color_spec(
            &group.color,
            active_theme.id,
            &active_theme.theme.colors,
            &format!("{group_path}.color"),
        )?;
        let label = validate_optional_non_blank_text(
            group.label.as_deref(),
            "highlight label",
            &format!("{group_path}.label"),
        )?;
        highlights.push(ValidatedBarHighlight {
            indices,
            color,
            label,
        });
    }

    let chrome = validate_cartesian_chrome(
        ChartOrientation::Vertical,
        CartesianChrome {
            value_axis: spec.value_axis,
            gridlines: spec.gridlines,
            axis_spine: spec.axis_spine,
            zero_baseline: spec.zero_baseline,
            tick_marks: spec.tick_marks,
            x_axis_position: XAxisPosition::Bottom,
            tick_units: spec.tick_units,
        },
        spec_path,
    )?;

    let marks = validate_chart_marks(
        &spec.marks,
        ChartMarksContext {
            category_count: spec.categories.len(),
            slot_field: "categories",
            orientation: ChartOrientation::Vertical,
            clustered_series_count: None,
            primary_value_fmt: value_fmt.as_ref(),
            tick_units: chrome.tick_units,
            spec_path,
            active_theme,
        },
    )?;
    let mark_values = collect_validated_mark_values(&marks);

    let value_label_mode =
        lower_value_label_mode(spec.show_values, spec.value_label_placement, spec_path)?;
    validate_bar_style_value_label_mode(spec.style, value_label_mode, spec_path)?;
    let value_labels = validate_optional_override_labels(
        spec.value_labels.as_deref(),
        spec.categories.len(),
        value_label_mode.is_enabled(),
        "`valueLabels` cannot be set when `showValues` is false",
        "valueLabels",
        &format!("{spec_path}.valueLabels"),
    )?;

    let headroom = match spec.style {
        BarStyle::Bar => value_label_mode.headroom(),
        BarStyle::Lollipop => ValueLabelHeadroom::Enabled,
    };
    let y_lim = validate_zero_anchored_bar_limits(
        spec.y_lim,
        "yLim",
        AutoDomainInputs {
            domain_values: &values,
            mark_values: &mark_values,
            scale: crate::spec::NumericScaleKind::Linear,
            value_fmt: value_fmt.as_ref(),
            tick_units: chrome.tick_units,
            data_path: &values_path,
            spec_path,
        },
        headroom,
        "values",
    )?;

    let category_tick_step = validate_category_tick_step(spec.category_tick_step, spec_path)?;
    let legend_ncol = validate_legend_ncol(spec.legend_ncol, spec_path)?;

    Ok(ValidatedTimelineBars {
        categories: spec.categories.clone(),
        values,
        style: spec.style,
        forecast_start,
        actual_color,
        forecast_color,
        actual_label,
        forecast_label,
        highlights,
        axis_label,
        value_fmt,
        y_lim,
        value_label_mode,
        value_labels,
        category_tick_step,
        legend_loc: spec.legend_loc,
        legend_ncol,
        chrome,
        marks,
    })
}

pub(super) fn validate_stacked_timeline_bars(
    spec: &StackedTimelineBarsSpec,
    spec_path: &str,
    active_theme: ActiveTheme<'_>,
) -> Result<ValidatedStackedTimelineBars, F10Error> {
    let prefix = validate_stacked_bar_prefix(
        StackedBarPrefixInput {
            preset_name: "stackedTimelineBars",
            categories: &spec.categories,
            series: &spec.series,
            axis_label: spec.axis_label.as_deref(),
            value_fmt: spec.value_fmt.as_deref(),
            segment_labels: spec.segment_labels,
            end_labels: spec.end_labels,
        },
        spec_path,
        active_theme,
    )?;

    let forecast_start = validate_category_index(
        spec.forecast_start,
        spec.categories.len(),
        "forecastStart",
        spec_path,
    )?;

    let chrome = validate_cartesian_chrome(
        ChartOrientation::Vertical,
        CartesianChrome {
            value_axis: spec.value_axis,
            gridlines: spec.gridlines,
            axis_spine: spec.axis_spine,
            zero_baseline: spec.zero_baseline,
            tick_marks: spec.tick_marks,
            x_axis_position: XAxisPosition::Bottom,
            tick_units: spec.tick_units,
        },
        spec_path,
    )?;

    let marks = validate_chart_marks(
        &spec.marks,
        ChartMarksContext {
            category_count: spec.categories.len(),
            slot_field: "categories",
            orientation: ChartOrientation::Vertical,
            clustered_series_count: None,
            primary_value_fmt: prefix.value_fmt.as_ref(),
            tick_units: chrome.tick_units,
            spec_path,
            active_theme,
        },
    )?;
    if spec.end_labels != EndLabelMode::None && has_validated_secondary_line_overlay(&marks) {
        return Err(F10Error::InvalidChart {
            ast_path: format!("{spec_path}.endLabels"),
            reason: "stackedTimelineBars cannot combine a secondary `lineOverlay` with `endLabels` other than `\"none\"`".to_owned(),
        });
    }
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
            domain_values: &prefix.domain_values,
            mark_values: &mark_values,
            scale: crate::spec::NumericScaleKind::Linear,
            value_fmt: prefix.value_fmt.as_ref(),
            tick_units: chrome.tick_units,
            data_path: &prefix.series_path,
            spec_path,
        },
        headroom,
        "series",
    )?;

    let total_labels = validate_optional_override_labels(
        spec.total_labels.as_deref(),
        spec.categories.len(),
        spec.show_totals,
        "`totalLabels` cannot be set when `showTotals` is false",
        "totalLabels",
        &format!("{spec_path}.totalLabels"),
    )?;

    let category_tick_step = validate_category_tick_step(spec.category_tick_step, spec_path)?;
    let legend_ncol = validate_legend_ncol(spec.legend_ncol, spec_path)?;

    Ok(ValidatedStackedTimelineBars {
        categories: spec.categories.clone(),
        series: prefix.series,
        forecast_start,
        axis_label: prefix.axis_label,
        value_fmt: prefix.value_fmt,
        y_lim,
        show_totals: spec.show_totals,
        total_labels,
        segment_labels: spec.segment_labels,
        end_labels: spec.end_labels,
        category_tick_step,
        legend_loc: spec.legend_loc,
        legend_ncol,
        chrome,
        marks,
    })
}

pub(super) fn validate_grouped_bars(
    spec: &GroupedBarsSpec,
    spec_path: &str,
    active_theme: ActiveTheme<'_>,
) -> Result<ValidatedGroupedBars, F10Error> {
    let value_label_mode =
        lower_value_label_mode(spec.show_values, spec.value_label_placement, spec_path)?;
    let prefix = validate_grouped_bar_prefix(
        GroupedBarPrefixInput {
            preset_name: "groupedBars",
            categories: &spec.categories,
            series: &spec.series,
            axis_label: spec.axis_label.as_deref(),
            value_fmt: spec.value_fmt.as_deref(),
            allow_series_value_labels: value_label_mode.is_enabled(),
        },
        spec_path,
        active_theme,
    )?;
    let chrome = validate_cartesian_chrome(
        ChartOrientation::Vertical,
        CartesianChrome {
            value_axis: spec.value_axis,
            gridlines: spec.gridlines,
            axis_spine: spec.axis_spine,
            zero_baseline: spec.zero_baseline,
            tick_marks: spec.tick_marks,
            x_axis_position: XAxisPosition::Bottom,
            tick_units: spec.tick_units,
        },
        spec_path,
    )?;
    let marks = validate_chart_marks(
        &spec.marks,
        ChartMarksContext {
            category_count: spec.categories.len(),
            slot_field: "categories",
            orientation: ChartOrientation::Vertical,
            clustered_series_count: Some(prefix.series.len()),
            primary_value_fmt: prefix.value_fmt.as_ref(),
            tick_units: chrome.tick_units,
            spec_path,
            active_theme,
        },
    )?;
    let mark_values = collect_validated_mark_values(&marks);
    let headroom = value_label_mode.headroom();
    let y_lim = validate_zero_anchored_bar_limits(
        spec.y_lim,
        "yLim",
        AutoDomainInputs {
            domain_values: &prefix.domain_values,
            mark_values: &mark_values,
            scale: crate::spec::NumericScaleKind::Linear,
            value_fmt: prefix.value_fmt.as_ref(),
            tick_units: chrome.tick_units,
            data_path: &prefix.series_path,
            spec_path,
        },
        headroom,
        "series",
    )?;
    let category_tick_step = validate_category_tick_step(spec.category_tick_step, spec_path)?;
    let legend_ncol = validate_legend_ncol(spec.legend_ncol, spec_path)?;

    Ok(ValidatedGroupedBars {
        categories: spec.categories.clone(),
        series: prefix.series,
        axis_label: prefix.axis_label,
        value_fmt: prefix.value_fmt,
        y_lim,
        value_label_mode,
        category_tick_step,
        legend_loc: spec.legend_loc,
        legend_ncol,
        chrome,
        marks,
    })
}

pub(super) fn validate_multi_scenario_lines(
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

        validate_marker_placement(s.marker, s.marker_placement, &s_path)?;
        let color =
            validate_optional_color_spec(s.color.as_deref(), active_theme, &s_path, "color")?;

        validated_series.push(ValidatedLineSeries {
            name: s.name.clone(),
            values: normalized_vals,
            color,
            line_style: s.line_style,
            marker: s.marker,
            emphasis: s.emphasis,
            marker_placement: s.marker_placement,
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

    let value_fmt =
        validate_optional_value_fmt(spec.value_fmt.as_deref(), "valueFmt", spec_path, |parsed| {
            for (s_idx, s) in validated_series.iter().enumerate() {
                for (v_idx, opt_val) in s.values.iter().enumerate() {
                    if let Some(val) = opt_val {
                        check_formatted_value(parsed.format(*val), "valueFmt", || {
                            format!("{series_path}[{s_idx}].values[{v_idx}]")
                        })?;
                    }
                }
            }
            Ok(())
        })?;

    let chrome = validate_cartesian_chrome(
        ChartOrientation::Vertical,
        CartesianChrome {
            value_axis: spec.value_axis,
            gridlines: spec.gridlines,
            axis_spine: spec.axis_spine,
            zero_baseline: spec.zero_baseline,
            tick_marks: spec.tick_marks,
            x_axis_position: XAxisPosition::Bottom,
            tick_units: spec.tick_units,
        },
        spec_path,
    )?;

    let marks = validate_chart_marks(
        &spec.marks,
        ChartMarksContext {
            category_count: spec.categories.len(),
            slot_field: "categories",
            orientation: ChartOrientation::Vertical,
            clustered_series_count: None,
            primary_value_fmt: value_fmt.as_ref(),
            tick_units: chrome.tick_units,
            spec_path,
            active_theme,
        },
    )?;
    if spec.end_labels != EndLabelMode::None && has_validated_secondary_line_overlay(&marks) {
        return Err(F10Error::InvalidChart {
            ast_path: format!("{spec_path}.endLabels"),
            reason: "multiScenarioLines cannot combine a secondary `lineOverlay` with `endLabels` other than `\"none\"`".to_owned(),
        });
    }
    let mark_values = collect_validated_mark_values(&marks);
    let effective_domain_mode = spec.domain_mode.unwrap_or(ValueDomainMode::AutoFit);

    let y_lim = match spec.y_lim {
        Some(lim) => Some(validate_explicit_lim(ExplicitLimInputs {
            lim,
            lim_field: "yLim",
            domain_values: &all_series_values,
            scale: crate::spec::NumericScaleKind::Linear,
            domain_mode: effective_domain_mode,
            value_fmt: value_fmt.as_ref(),
            tick_units: chrome.tick_units,
            spec_path,
        })?),
        None => {
            validate_auto_domain_with_mark_attribution(
                AutoDomainInputs {
                    domain_values: &all_series_values,
                    mark_values: &mark_values,
                    scale: crate::spec::NumericScaleKind::Linear,
                    value_fmt: value_fmt.as_ref(),
                    tick_units: chrome.tick_units,
                    data_path: &series_path,
                    spec_path,
                },
                &[],
                effective_domain_mode,
            )?;
            None
        }
    };

    let category_tick_step = validate_category_tick_step(spec.category_tick_step, spec_path)?;
    let legend_ncol = validate_legend_ncol(spec.legend_ncol, spec_path)?;

    Ok(ValidatedMultiScenarioLines {
        categories: spec.categories.clone(),
        series: validated_series,
        forecast_start,
        axis_label,
        value_fmt,
        y_lim,
        domain_mode: spec.domain_mode,
        gap_mode: spec.gap_mode,
        interpolation: spec.interpolation,
        end_labels: spec.end_labels,
        category_tick_step,
        legend_loc: spec.legend_loc,
        legend_ncol,
        chrome,
        marks,
    })
}

pub(super) fn validate_stacked_area(
    spec: &StackedAreaSpec,
    spec_path: &str,
    active_theme: ActiveTheme<'_>,
) -> Result<ValidatedStackedArea, F10Error> {
    validate_categories_list(&spec.categories, "stackedArea", spec_path)?;
    if spec.categories.len() < 2 {
        return Err(F10Error::InvalidChart {
            ast_path: format!("{spec_path}.categories"),
            reason: format!(
                "stackedArea `categories` must contain at least 2 categories (got {})",
                spec.categories.len()
            ),
        });
    }

    let series_path = format!("{spec_path}.series");
    let validated_series = validate_area_series_list(
        &spec.series,
        spec.categories.len(),
        "stackedArea",
        &series_path,
        active_theme,
    )?;

    let series_slices: Vec<&[f64]> = validated_series
        .iter()
        .map(|s| s.values.as_slice())
        .collect();
    let layers = accumulate_stacked_area(spec.categories.len(), &series_slices, spec.stack_mode)
        .map_err(|err| match err {
            StackedAreaAccumError::NegativeValue {
                series_idx,
                category_idx,
                value,
            } => F10Error::InvalidChart {
                ast_path: format!("{series_path}[{series_idx}].values[{category_idx}]"),
                reason: format!("stackedArea values must be >= 0 (got {value})"),
            },
            StackedAreaAccumError::Overflow {
                series_idx,
                category_idx,
            } => F10Error::InvalidChart {
                ast_path: format!("{series_path}[{series_idx}].values[{category_idx}]"),
                reason: format!(
                    "stackedArea cumulative sum at category {category_idx} overflows finite f64 range"
                ),
            },
            StackedAreaAccumError::ZeroColumnTotal { category_idx } => F10Error::InvalidChart {
                ast_path: series_path.clone(),
                reason: format!(
                    "stackedArea `stackMode: \"percent\"` cumulative total at category {category_idx} must be strictly greater than 0"
                ),
            },
            StackedAreaAccumError::ShareUnderflow {
                series_idx,
                category_idx,
            } => F10Error::InvalidChart {
                ast_path: format!("{series_path}[{series_idx}].values[{category_idx}]"),
                reason: format!(
                    "stackedArea `stackMode: \"percent\"` series[{series_idx}].values[{category_idx}] share underflows to 0 relative to category {category_idx} total"
                ),
            },
        })?;
    let totals = layers.totals();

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
    let fill_opacity = match spec.fill_opacity {
        Some(raw) => Some(validate_unit_interval(
            raw,
            &format!("{spec_path}.fillOpacity"),
        )?),
        None => None,
    };

    let value_fmt = spec
        .value_fmt
        .as_deref()
        .map(|raw| parse_value_format_spec(raw, &format!("{spec_path}.valueFmt")))
        .transpose()?;
    let effective_value_fmt = resolve_stacked_area_value_fmt(spec.stack_mode, value_fmt.as_ref())
        .map_err(|err| F10Error::InvalidChart {
        ast_path: format!("{spec_path}.valueFmt"),
        reason: err.to_string(),
    })?;
    if let Some(parsed) = effective_value_fmt.as_deref() {
        for (s_idx, s) in validated_series.iter().enumerate() {
            for (c_idx, &val) in layers.series_values(s_idx, &s.values).iter().enumerate() {
                check_formatted_value(parsed.format(val), "valueFmt", || {
                    format!("{series_path}[{s_idx}].values[{c_idx}]")
                })?;
            }
        }
        for (c_idx, &total) in totals.iter().enumerate() {
            if let Err(err) = parsed.format(total) {
                return Err(F10Error::InvalidChart {
                    ast_path: series_path.clone(),
                    reason: format!(
                        "category {c_idx} cumulative total cannot be formatted with `valueFmt`: {err}"
                    ),
                });
            }
        }
    }

    let chrome = validate_cartesian_chrome(
        ChartOrientation::Vertical,
        CartesianChrome {
            value_axis: spec.value_axis,
            gridlines: spec.gridlines,
            axis_spine: spec.axis_spine,
            zero_baseline: spec.zero_baseline,
            tick_marks: spec.tick_marks,
            x_axis_position: XAxisPosition::Bottom,
            tick_units: spec.tick_units,
        },
        spec_path,
    )?;

    let marks = validate_chart_marks(
        &spec.marks,
        ChartMarksContext {
            category_count: spec.categories.len(),
            slot_field: "categories",
            orientation: ChartOrientation::Vertical,
            clustered_series_count: None,
            primary_value_fmt: effective_value_fmt.as_deref(),
            tick_units: chrome.tick_units,
            spec_path,
            active_theme,
        },
    )?;
    if spec.end_labels != EndLabelMode::None && has_validated_secondary_line_overlay(&marks) {
        return Err(F10Error::InvalidChart {
            ast_path: format!("{spec_path}.endLabels"),
            reason: "stackedArea cannot combine a secondary `lineOverlay` with `endLabels` other than `\"none\"`".to_owned(),
        });
    }
    let mark_values = collect_validated_mark_values(&marks);

    let y_lim = validate_zero_anchored_bar_limits(
        spec.y_lim,
        "yLim",
        AutoDomainInputs {
            domain_values: totals,
            mark_values: &mark_values,
            scale: crate::spec::NumericScaleKind::Linear,
            value_fmt: effective_value_fmt.as_deref(),
            tick_units: chrome.tick_units,
            data_path: &series_path,
            spec_path,
        },
        ValueLabelHeadroom::Disabled,
        "series",
    )?;

    let category_tick_step = validate_category_tick_step(spec.category_tick_step, spec_path)?;
    let legend_ncol = validate_legend_ncol(spec.legend_ncol, spec_path)?;

    Ok(ValidatedStackedArea {
        categories: spec.categories.clone(),
        series: validated_series,
        forecast_start,
        axis_label,
        value_fmt,
        y_lim,
        fill_opacity,
        stack_mode: spec.stack_mode,
        end_labels: spec.end_labels,
        category_tick_step,
        legend_loc: spec.legend_loc,
        legend_ncol,
        chrome,
        marks,
    })
}

pub(super) fn validate_variance_bridge(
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

    let value_label_mode =
        lower_value_label_mode(spec.show_values, spec.value_label_placement, spec_path)?;

    let mut validated_steps = Vec::with_capacity(spec.steps.len());
    for (idx, step) in spec.steps.iter().enumerate() {
        let step_path = format!("{steps_path}[{idx}]");
        validate_multiline_non_blank_text(
            &step.label,
            "step label",
            &format!("{step_path}.label"),
        )?;
        let value = validate_finite_f64(step.value, &format!("{step_path}.value"))?;
        let color =
            validate_optional_color_spec(step.color.as_deref(), active_theme, &step_path, "color")?;
        let value_label = match step.value_label.as_deref() {
            Some(raw_label) => {
                let vl_path = format!("{step_path}.valueLabel");
                if !value_label_mode.is_enabled() {
                    return Err(F10Error::InvalidChart {
                        ast_path: vl_path,
                        reason: "`valueLabel` cannot be set when `showValues` is false".to_owned(),
                    });
                }
                validate_multiline_non_blank_text(raw_label, "step valueLabel", &vl_path)?;
                Some(raw_label.to_owned())
            }
            None => None,
        };
        validated_steps.push(ValidatedVarianceBridgeStep {
            label: step.label.clone(),
            kind: step.kind,
            value,
            color,
            value_label,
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

    let value_fmt =
        validate_optional_value_fmt(spec.value_fmt.as_deref(), "valueFmt", spec_path, |parsed| {
            for (idx, step) in validated_steps.iter().enumerate() {
                let res = match step.kind {
                    BridgeStepKind::Total => parsed.format(step.value),
                    BridgeStepKind::Delta => parsed.format_signed_delta(step.value),
                };
                check_formatted_value(res, "valueFmt", || format!("{steps_path}[{idx}].value"))?;
            }
            Ok(())
        })?;

    let chrome = validate_cartesian_chrome(
        ChartOrientation::Vertical,
        CartesianChrome {
            value_axis: spec.value_axis,
            gridlines: spec.gridlines,
            axis_spine: spec.axis_spine,
            zero_baseline: spec.zero_baseline,
            tick_marks: spec.tick_marks,
            x_axis_position: XAxisPosition::Bottom,
            tick_units: spec.tick_units,
        },
        spec_path,
    )?;

    let marks = validate_chart_marks(
        &spec.marks,
        ChartMarksContext {
            category_count: validated_steps.len(),
            slot_field: "steps",
            orientation: ChartOrientation::Vertical,
            clustered_series_count: None,
            primary_value_fmt: value_fmt.as_ref(),
            tick_units: chrome.tick_units,
            spec_path,
            active_theme,
        },
    )?;
    let mark_values = collect_validated_mark_values(&marks);

    let headroom = value_label_mode.headroom();
    let y_lim = validate_zero_anchored_bar_limits(
        spec.y_lim,
        "yLim",
        AutoDomainInputs {
            domain_values: &domain_values,
            mark_values: &mark_values,
            scale: crate::spec::NumericScaleKind::Linear,
            value_fmt: value_fmt.as_ref(),
            tick_units: chrome.tick_units,
            data_path: &steps_path,
            spec_path,
        },
        headroom,
        "steps",
    )?;

    let category_tick_step = validate_category_tick_step(spec.category_tick_step, spec_path)?;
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
        value_label_mode,
        category_tick_step,
        legend_loc: spec.legend_loc,
        legend_ncol,
        chrome,
        marks,
    })
}
