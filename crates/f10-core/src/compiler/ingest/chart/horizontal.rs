//! Pass 1 validation for horizontal chart presets (`horizontalBars`, `groupedHorizontalBars`,
//! `stackedHorizontalBars`, and `footballField`).

use super::common::{
    AutoDomainInputs, ExplicitLimInputs, GroupedBarPrefixInput, StackedBarPrefixInput,
    check_formatted_value, lower_value_label_mode, validate_auto_domain_with_mark_attribution,
    validate_bar_style_value_label_mode, validate_cartesian_chrome, validate_categories_list,
    validate_category_index, validate_explicit_lim, validate_finite_f64,
    validate_grouped_bar_prefix, validate_legend_ncol, validate_multiline_non_blank_text,
    validate_optional_color_spec, validate_optional_non_blank_text,
    validate_optional_override_labels, validate_optional_value_fmt,
    validate_single_series_value_fmt, validate_single_series_values, validate_stacked_bar_prefix,
    validate_zero_anchored_bar_limits,
};
use super::marks::{ChartMarksContext, collect_validated_mark_values, validate_chart_marks};
use super::{
    ValidatedDivergingFootballFieldRange, ValidatedFootballField, ValidatedFootballFieldMode,
    ValidatedFootballFieldRange, ValidatedGroupedHorizontalBars, ValidatedHorizontalBars,
    ValidatedStackedHorizontalBars,
};
use crate::charts::bars::ValueLabelHeadroom;
use crate::charts::{CartesianChrome, ChartOrientation, ValueDomainMode};
use crate::compiler::ingest::validate::ActiveTheme;
use crate::error::F10Error;
use crate::spec::{
    BarColorMode, BarStyle, EndLabelMode, FootballFieldColorMode, FootballFieldSpec,
    GroupedHorizontalBarsSpec, HorizontalBarsSpec, StackedHorizontalBarsSpec,
};

pub(super) fn validate_horizontal_bars(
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

    let (bar_color, positive_color, negative_color) = match spec.color_mode {
        BarColorMode::Uniform => {
            if spec.positive_color.is_some() {
                return Err(F10Error::InvalidChart {
                    ast_path: format!("{spec_path}.positiveColor"),
                    reason: "horizontalBars `positiveColor` requires `colorMode: \"bySign\"`"
                        .to_owned(),
                });
            }
            if spec.negative_color.is_some() {
                return Err(F10Error::InvalidChart {
                    ast_path: format!("{spec_path}.negativeColor"),
                    reason: "horizontalBars `negativeColor` requires `colorMode: \"bySign\"`"
                        .to_owned(),
                });
            }
            let bar_color = validate_optional_color_spec(
                spec.bar_color.as_deref(),
                active_theme,
                spec_path,
                "barColor",
            )?;
            (bar_color, None, None)
        }
        BarColorMode::BySign => {
            if spec.bar_color.is_some() {
                return Err(F10Error::InvalidChart {
                    ast_path: format!("{spec_path}.barColor"),
                    reason: "horizontalBars `barColor` cannot be used with `colorMode: \"bySign\"`"
                        .to_owned(),
                });
            }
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
            (None, positive_color, negative_color)
        }
    };
    let highlight_color = validate_optional_color_spec(
        spec.highlight_color.as_deref(),
        active_theme,
        spec_path,
        "highlightColor",
    )?;

    let (bar_label, positive_label, negative_label) = match spec.color_mode {
        BarColorMode::Uniform => {
            if spec.positive_label.is_some() {
                return Err(F10Error::InvalidChart {
                    ast_path: format!("{spec_path}.positiveLabel"),
                    reason: "horizontalBars `positiveLabel` requires `colorMode: \"bySign\"`"
                        .to_owned(),
                });
            }
            if spec.negative_label.is_some() {
                return Err(F10Error::InvalidChart {
                    ast_path: format!("{spec_path}.negativeLabel"),
                    reason: "horizontalBars `negativeLabel` requires `colorMode: \"bySign\"`"
                        .to_owned(),
                });
            }
            let bar_label = validate_optional_non_blank_text(
                spec.bar_label.as_deref(),
                "barLabel",
                &format!("{spec_path}.barLabel"),
            )?;
            (bar_label, None, None)
        }
        BarColorMode::BySign => {
            if spec.bar_label.is_some() {
                return Err(F10Error::InvalidChart {
                    ast_path: format!("{spec_path}.barLabel"),
                    reason: "horizontalBars `barLabel` cannot be used with `colorMode: \"bySign\"`"
                        .to_owned(),
                });
            }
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
            (None, positive_label, negative_label)
        }
    };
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

    let chrome = validate_cartesian_chrome(
        ChartOrientation::Horizontal,
        CartesianChrome {
            value_axis: spec.value_axis,
            gridlines: spec.gridlines,
            axis_spine: spec.axis_spine,
            zero_baseline: spec.zero_baseline,
            tick_marks: spec.tick_marks,
            x_axis_position: spec.x_axis_position,
            tick_units: spec.tick_units,
        },
        spec_path,
    )?;

    let marks = validate_chart_marks(
        &spec.marks,
        ChartMarksContext {
            category_count: spec.categories.len(),
            slot_field: "categories",
            orientation: ChartOrientation::Horizontal,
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
        BarStyle::Bar => ValueLabelHeadroom::Disabled,
        BarStyle::Lollipop => ValueLabelHeadroom::Enabled,
    };
    let x_lim = validate_zero_anchored_bar_limits(
        spec.x_lim,
        "xLim",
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

    let legend_ncol = validate_legend_ncol(spec.legend_ncol, spec_path)?;

    Ok(ValidatedHorizontalBars {
        categories: spec.categories.clone(),
        values,
        style: spec.style,
        color_mode: spec.color_mode,
        highlight_index,
        bar_color,
        positive_color,
        negative_color,
        highlight_color,
        bar_label,
        positive_label,
        negative_label,
        highlight_label,
        axis_label,
        value_fmt,
        x_lim,
        value_label_mode,
        value_labels,
        legend_loc: spec.legend_loc,
        legend_ncol,
        chrome,
        marks,
    })
}

pub(super) fn validate_grouped_horizontal_bars(
    spec: &GroupedHorizontalBarsSpec,
    spec_path: &str,
    active_theme: ActiveTheme<'_>,
) -> Result<ValidatedGroupedHorizontalBars, F10Error> {
    let value_label_mode =
        lower_value_label_mode(spec.show_values, spec.value_label_placement, spec_path)?;
    let prefix = validate_grouped_bar_prefix(
        GroupedBarPrefixInput {
            preset_name: "groupedHorizontalBars",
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
        ChartOrientation::Horizontal,
        CartesianChrome {
            value_axis: spec.value_axis,
            gridlines: spec.gridlines,
            axis_spine: spec.axis_spine,
            zero_baseline: spec.zero_baseline,
            tick_marks: spec.tick_marks,
            x_axis_position: spec.x_axis_position,
            tick_units: spec.tick_units,
        },
        spec_path,
    )?;
    let marks = validate_chart_marks(
        &spec.marks,
        ChartMarksContext {
            category_count: spec.categories.len(),
            slot_field: "categories",
            orientation: ChartOrientation::Horizontal,
            clustered_series_count: Some(prefix.series.len()),
            primary_value_fmt: prefix.value_fmt.as_ref(),
            tick_units: chrome.tick_units,
            spec_path,
            active_theme,
        },
    )?;
    let mark_values = collect_validated_mark_values(&marks);
    let x_lim = validate_zero_anchored_bar_limits(
        spec.x_lim,
        "xLim",
        AutoDomainInputs {
            domain_values: &prefix.domain_values,
            mark_values: &mark_values,
            scale: crate::spec::NumericScaleKind::Linear,
            value_fmt: prefix.value_fmt.as_ref(),
            tick_units: chrome.tick_units,
            data_path: &prefix.series_path,
            spec_path,
        },
        ValueLabelHeadroom::Disabled,
        "series",
    )?;
    let legend_ncol = validate_legend_ncol(spec.legend_ncol, spec_path)?;

    Ok(ValidatedGroupedHorizontalBars {
        categories: spec.categories.clone(),
        series: prefix.series,
        axis_label: prefix.axis_label,
        value_fmt: prefix.value_fmt,
        x_lim,
        value_label_mode,
        legend_loc: spec.legend_loc,
        legend_ncol,
        chrome,
        marks,
    })
}

pub(super) fn validate_stacked_horizontal_bars(
    spec: &StackedHorizontalBarsSpec,
    spec_path: &str,
    active_theme: ActiveTheme<'_>,
) -> Result<ValidatedStackedHorizontalBars, F10Error> {
    let prefix = validate_stacked_bar_prefix(
        StackedBarPrefixInput {
            preset_name: "stackedHorizontalBars",
            categories: &spec.categories,
            series: &spec.series,
            axis_label: spec.axis_label.as_deref(),
            value_fmt: spec.value_fmt.as_deref(),
            segment_labels: spec.segment_labels,
            end_labels: EndLabelMode::None,
        },
        spec_path,
        active_theme,
    )?;
    let chrome = validate_cartesian_chrome(
        ChartOrientation::Horizontal,
        CartesianChrome {
            value_axis: spec.value_axis,
            gridlines: spec.gridlines,
            axis_spine: spec.axis_spine,
            zero_baseline: spec.zero_baseline,
            tick_marks: spec.tick_marks,
            x_axis_position: spec.x_axis_position,
            tick_units: spec.tick_units,
        },
        spec_path,
    )?;
    let marks = validate_chart_marks(
        &spec.marks,
        ChartMarksContext {
            category_count: spec.categories.len(),
            slot_field: "categories",
            orientation: ChartOrientation::Horizontal,
            clustered_series_count: None,
            primary_value_fmt: prefix.value_fmt.as_ref(),
            tick_units: chrome.tick_units,
            spec_path,
            active_theme,
        },
    )?;
    let mark_values = collect_validated_mark_values(&marks);
    let x_lim = validate_zero_anchored_bar_limits(
        spec.x_lim,
        "xLim",
        AutoDomainInputs {
            domain_values: &prefix.domain_values,
            mark_values: &mark_values,
            scale: crate::spec::NumericScaleKind::Linear,
            value_fmt: prefix.value_fmt.as_ref(),
            tick_units: chrome.tick_units,
            data_path: &prefix.series_path,
            spec_path,
        },
        ValueLabelHeadroom::Disabled,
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
    let legend_ncol = validate_legend_ncol(spec.legend_ncol, spec_path)?;

    Ok(ValidatedStackedHorizontalBars {
        categories: spec.categories.clone(),
        series: prefix.series,
        axis_label: prefix.axis_label,
        value_fmt: prefix.value_fmt,
        x_lim,
        show_totals: spec.show_totals,
        total_labels,
        segment_labels: spec.segment_labels,
        legend_loc: spec.legend_loc,
        legend_ncol,
        chrome,
        marks,
    })
}

pub(super) fn validate_football_field(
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

    let range_count = spec.ranges.len();
    let mut domain_values = Vec::with_capacity(range_count.saturating_mul(2));
    let mut normalized_bounds = Vec::with_capacity(range_count);

    let mode = match spec.color_mode {
        FootballFieldColorMode::Uniform => {
            let mut validated_ranges = Vec::with_capacity(range_count);
            for (idx, range) in spec.ranges.iter().enumerate() {
                let range_path = format!("{ranges_path}[{idx}]");
                validate_multiline_non_blank_text(
                    &range.label,
                    "range label",
                    &format!("{range_path}.label"),
                )?;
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
                if range.low_color.is_some() {
                    return Err(F10Error::InvalidChart {
                        ast_path: format!("{range_path}.lowColor"),
                        reason: format!(
                            "footballField `ranges[{idx}].lowColor` requires `colorMode: \"diverging\"`"
                        ),
                    });
                }
                if range.high_color.is_some() {
                    return Err(F10Error::InvalidChart {
                        ast_path: format!("{range_path}.highColor"),
                        reason: format!(
                            "footballField `ranges[{idx}].highColor` requires `colorMode: \"diverging\"`"
                        ),
                    });
                }
                let color = validate_optional_color_spec(
                    range.color.as_deref(),
                    active_theme,
                    &range_path,
                    "color",
                )?;
                domain_values.push(low);
                domain_values.push(high);
                normalized_bounds.push((low, high));
                validated_ranges.push(ValidatedFootballFieldRange {
                    label: range.label.clone(),
                    low,
                    high,
                    midpoint,
                    color,
                });
            }

            if spec.low_color.is_some() {
                return Err(F10Error::InvalidChart {
                    ast_path: format!("{spec_path}.lowColor"),
                    reason: "footballField `lowColor` requires `colorMode: \"diverging\"`"
                        .to_owned(),
                });
            }
            if spec.high_color.is_some() {
                return Err(F10Error::InvalidChart {
                    ast_path: format!("{spec_path}.highColor"),
                    reason: "footballField `highColor` requires `colorMode: \"diverging\"`"
                        .to_owned(),
                });
            }
            let bar_color = validate_optional_color_spec(
                spec.bar_color.as_deref(),
                active_theme,
                spec_path,
                "barColor",
            )?;
            if spec.low_label.is_some() {
                return Err(F10Error::InvalidChart {
                    ast_path: format!("{spec_path}.lowLabel"),
                    reason: "footballField `lowLabel` requires `colorMode: \"diverging\"`"
                        .to_owned(),
                });
            }
            if spec.high_label.is_some() {
                return Err(F10Error::InvalidChart {
                    ast_path: format!("{spec_path}.highLabel"),
                    reason: "footballField `highLabel` requires `colorMode: \"diverging\"`"
                        .to_owned(),
                });
            }
            let range_label = validate_optional_non_blank_text(
                spec.range_label.as_deref(),
                "rangeLabel",
                &format!("{spec_path}.rangeLabel"),
            )?;
            ValidatedFootballFieldMode::Uniform {
                ranges: validated_ranges,
                bar_color,
                range_label,
            }
        }
        FootballFieldColorMode::Diverging => {
            let mut validated_ranges = Vec::with_capacity(range_count);
            for (idx, range) in spec.ranges.iter().enumerate() {
                let range_path = format!("{ranges_path}[{idx}]");
                validate_multiline_non_blank_text(
                    &range.label,
                    "range label",
                    &format!("{range_path}.label"),
                )?;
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
                let mid_path = format!("{range_path}.midpoint");
                let Some(raw_mid) = range.midpoint else {
                    return Err(F10Error::InvalidChart {
                        ast_path: mid_path,
                        reason: format!(
                            "footballField `ranges[{idx}].midpoint` is required when `colorMode: \"diverging\"`"
                        ),
                    });
                };
                let midpoint = validate_finite_f64(raw_mid, &mid_path)?;
                if midpoint < low || midpoint > high {
                    return Err(F10Error::InvalidChart {
                        ast_path: mid_path,
                        reason: format!(
                            "footballField `ranges[{idx}].midpoint` ({midpoint}) must lie within [{low}, {high}]"
                        ),
                    });
                }
                if range.color.is_some() {
                    return Err(F10Error::InvalidChart {
                        ast_path: format!("{range_path}.color"),
                        reason: format!(
                            "footballField `ranges[{idx}].color` cannot be used with `colorMode: \"diverging\"`"
                        ),
                    });
                }
                let low_color = validate_optional_color_spec(
                    range.low_color.as_deref(),
                    active_theme,
                    &range_path,
                    "lowColor",
                )?;
                let high_color = validate_optional_color_spec(
                    range.high_color.as_deref(),
                    active_theme,
                    &range_path,
                    "highColor",
                )?;
                domain_values.push(low);
                domain_values.push(high);
                normalized_bounds.push((low, high));
                validated_ranges.push(ValidatedDivergingFootballFieldRange {
                    label: range.label.clone(),
                    low,
                    high,
                    midpoint,
                    low_color,
                    high_color,
                });
            }

            if spec.bar_color.is_some() {
                return Err(F10Error::InvalidChart {
                    ast_path: format!("{spec_path}.barColor"),
                    reason:
                        "footballField `barColor` cannot be used with `colorMode: \"diverging\"`"
                            .to_owned(),
                });
            }
            let low_color = validate_optional_color_spec(
                spec.low_color.as_deref(),
                active_theme,
                spec_path,
                "lowColor",
            )?;
            let high_color = validate_optional_color_spec(
                spec.high_color.as_deref(),
                active_theme,
                spec_path,
                "highColor",
            )?;
            if spec.range_label.is_some() {
                return Err(F10Error::InvalidChart {
                    ast_path: format!("{spec_path}.rangeLabel"),
                    reason:
                        "footballField `rangeLabel` cannot be used with `colorMode: \"diverging\"`"
                            .to_owned(),
                });
            }
            let low_label = validate_optional_non_blank_text(
                spec.low_label.as_deref(),
                "lowLabel",
                &format!("{spec_path}.lowLabel"),
            )?;
            let high_label = validate_optional_non_blank_text(
                spec.high_label.as_deref(),
                "highLabel",
                &format!("{spec_path}.highLabel"),
            )?;
            ValidatedFootballFieldMode::Diverging {
                ranges: validated_ranges,
                low_color,
                high_color,
                low_label,
                high_label,
            }
        }
    };

    let midpoint_color = validate_optional_color_spec(
        spec.midpoint_color.as_deref(),
        active_theme,
        spec_path,
        "midpointColor",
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

    let value_fmt =
        validate_optional_value_fmt(spec.value_fmt.as_deref(), "valueFmt", spec_path, |parsed| {
            for (idx, &(low, high)) in normalized_bounds.iter().enumerate() {
                check_formatted_value(parsed.format(low), "valueFmt", || {
                    format!("{ranges_path}[{idx}].low")
                })?;
                check_formatted_value(parsed.format(high), "valueFmt", || {
                    format!("{ranges_path}[{idx}].high")
                })?;
            }
            Ok(())
        })?;

    let chrome = validate_cartesian_chrome(
        ChartOrientation::Horizontal,
        CartesianChrome {
            value_axis: spec.value_axis,
            gridlines: spec.gridlines,
            axis_spine: spec.axis_spine,
            zero_baseline: spec.zero_baseline,
            tick_marks: spec.tick_marks,
            x_axis_position: spec.x_axis_position,
            tick_units: spec.tick_units,
        },
        spec_path,
    )?;

    let marks = validate_chart_marks(
        &spec.marks,
        ChartMarksContext {
            category_count: range_count,
            slot_field: "ranges",
            orientation: ChartOrientation::Horizontal,
            clustered_series_count: None,
            primary_value_fmt: value_fmt.as_ref(),
            tick_units: chrome.tick_units,
            spec_path,
            active_theme,
        },
    )?;
    let mark_values = collect_validated_mark_values(&marks);
    let effective_domain_mode = spec.domain_mode.unwrap_or(ValueDomainMode::AutoFit);

    let x_lim = match spec.x_lim {
        Some(lim) => Some(validate_explicit_lim(ExplicitLimInputs {
            lim,
            lim_field: "xLim",
            domain_values: &domain_values,
            scale: crate::spec::NumericScaleKind::Linear,
            domain_mode: effective_domain_mode,
            value_fmt: value_fmt.as_ref(),
            tick_units: chrome.tick_units,
            spec_path,
        })?),
        None => {
            validate_auto_domain_with_mark_attribution(
                AutoDomainInputs {
                    domain_values: &domain_values,
                    mark_values: &mark_values,
                    scale: crate::spec::NumericScaleKind::Linear,
                    value_fmt: value_fmt.as_ref(),
                    tick_units: chrome.tick_units,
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
        style: spec.style,
        mode,
        midpoint_color,
        midpoint_label,
        axis_label,
        value_fmt,
        x_lim,
        domain_mode: spec.domain_mode,
        show_values: spec.show_values,
        legend_loc: spec.legend_loc,
        legend_ncol,
        chrome,
        marks,
    })
}
