//! Shared Pass 1 validation helpers for chart series, indices, limits, and `valueFmt`.

use std::num::NonZeroUsize;

use super::{ValidatedAreaSeries, ValidatedBarSeries};
use crate::charts::bars::{
    ValueLabelHeadroom, ValueLabelMode, accumulate_stacked_bars, compute_bar_label_headroom,
};
use crate::charts::cartesian::CARTESIAN_MAX_TICK_COUNTS;
use crate::charts::{
    CartesianChrome, ChartOrientation, ValueDomainMode, XyChrome, format_axis_ticks_with_mode,
    solve_axis_domain,
};
use crate::compiler::ingest::validate::{
    ActiveTheme, NewlinePolicy, check_control_chars, validate_color_spec,
};
use crate::error::F10Error;
use crate::format::{FormatError, ValueFormatSpec};
use crate::spec::{
    AreaSeriesSpec, AxisLimitsSpec, BarSeriesSpec, BarStyle, ChartVisibility, ColorSpec,
    EndLabelMode, MarkerPlacement, NumericScaleKind, SegmentLabelMode, SeriesMarker, TickUnitMode,
    ValueLabelPlacement, XAxisPosition, XyTickMarksMode,
};

pub(super) struct AutoDomainInputs<'a> {
    pub(super) domain_values: &'a [f64],
    pub(super) mark_values: &'a [f64],
    pub(super) scale: NumericScaleKind,
    pub(super) value_fmt: Option<&'a ValueFormatSpec>,
    pub(super) tick_units: TickUnitMode,
    pub(super) data_path: &'a str,
    pub(super) spec_path: &'a str,
}

pub(super) struct ExplicitLimInputs<'a> {
    pub(super) lim: AxisLimitsSpec,
    pub(super) lim_field: &'a str,
    pub(super) domain_values: &'a [f64],
    pub(super) scale: NumericScaleKind,
    pub(super) domain_mode: ValueDomainMode,
    pub(super) value_fmt: Option<&'a ValueFormatSpec>,
    pub(super) tick_units: TickUnitMode,
    pub(super) spec_path: &'a str,
}

pub(super) fn validate_cartesian_chrome(
    orientation: ChartOrientation,
    chrome: CartesianChrome,
    spec_path: &str,
) -> Result<CartesianChrome, F10Error> {
    match orientation {
        ChartOrientation::Vertical => match chrome.x_axis_position {
            XAxisPosition::Bottom => {}
            XAxisPosition::Top => {
                return Err(F10Error::InvalidChart {
                    ast_path: format!("{spec_path}.xAxisPosition"),
                    reason: "`xAxisPosition: \"top\"` is only supported on horizontal and XY chart presets".to_owned(),
                });
            }
        },
        ChartOrientation::Horizontal => match (chrome.value_axis, chrome.tick_marks) {
            (ChartVisibility::Hidden, ChartVisibility::Visible) => {
                return Err(F10Error::InvalidChart {
                    ast_path: format!("{spec_path}.tickMarks"),
                    reason: "horizontal chart `tickMarks: \"visible\"` cannot be combined with `valueAxis: \"hidden\"`".to_owned(),
                });
            }
            (ChartVisibility::Visible, ChartVisibility::Visible)
            | (ChartVisibility::Visible, ChartVisibility::Hidden)
            | (ChartVisibility::Hidden, ChartVisibility::Hidden) => {}
        },
    }
    Ok(chrome)
}

pub(super) fn validate_xy_chrome(chrome: XyChrome, spec_path: &str) -> Result<XyChrome, F10Error> {
    let x_marks_enabled = match chrome.tick_marks {
        XyTickMarksMode::Both | XyTickMarksMode::X => true,
        XyTickMarksMode::Y | XyTickMarksMode::None => false,
    };
    let y_marks_enabled = match chrome.tick_marks {
        XyTickMarksMode::Both | XyTickMarksMode::Y => true,
        XyTickMarksMode::X | XyTickMarksMode::None => false,
    };
    match chrome.x_axis {
        ChartVisibility::Hidden if x_marks_enabled => {
            return Err(F10Error::InvalidChart {
                ast_path: format!("{spec_path}.tickMarks"),
                reason: "XY chart `tickMarks` cannot enable X tick marks when `xAxis: \"hidden\"`"
                    .to_owned(),
            });
        }
        ChartVisibility::Visible | ChartVisibility::Hidden => {}
    }
    match chrome.y_axis {
        ChartVisibility::Hidden if y_marks_enabled => {
            return Err(F10Error::InvalidChart {
                ast_path: format!("{spec_path}.tickMarks"),
                reason: "XY chart `tickMarks` cannot enable Y tick marks when `yAxis: \"hidden\"`"
                    .to_owned(),
            });
        }
        ChartVisibility::Visible | ChartVisibility::Hidden => {}
    }
    Ok(chrome)
}

pub(super) fn validate_marker_placement(
    marker: SeriesMarker,
    marker_placement: Option<MarkerPlacement>,
    parent_path: &str,
) -> Result<(), F10Error> {
    match (marker, marker_placement) {
        (SeriesMarker::None, Some(_)) => Err(F10Error::InvalidChart {
            ast_path: format!("{parent_path}.markerPlacement"),
            reason: "`markerPlacement` cannot be set when `marker: \"none\"`".to_owned(),
        }),
        (SeriesMarker::None, None)
        | (
            SeriesMarker::Auto
            | SeriesMarker::Circle
            | SeriesMarker::Square
            | SeriesMarker::Diamond
            | SeriesMarker::TriangleUp
            | SeriesMarker::TriangleDown
            | SeriesMarker::Plus,
            Some(_) | None,
        ) => Ok(()),
    }
}

pub(super) struct ValidatedGroupedBarPrefix {
    pub(super) series: Vec<ValidatedBarSeries>,
    pub(super) series_path: String,
    pub(super) domain_values: Vec<f64>,
    pub(super) axis_label: Option<String>,
    pub(super) value_fmt: Option<ValueFormatSpec>,
}

pub(super) fn lower_value_label_mode(
    show_values: bool,
    placement: Option<ValueLabelPlacement>,
    spec_path: &str,
) -> Result<ValueLabelMode, F10Error> {
    match (show_values, placement) {
        (false, None) => Ok(ValueLabelMode::None),
        (false, Some(_)) => Err(F10Error::InvalidChart {
            ast_path: format!("{spec_path}.valueLabelPlacement"),
            reason: "`valueLabelPlacement` cannot be set when `showValues` is false".to_owned(),
        }),
        (true, None | Some(ValueLabelPlacement::Outside)) => Ok(ValueLabelMode::Outside),
        (true, Some(ValueLabelPlacement::InsideCenter)) => Ok(ValueLabelMode::InsideCenter),
        (true, Some(ValueLabelPlacement::InsideEnd)) => Ok(ValueLabelMode::InsideEnd),
    }
}

pub(super) fn validate_bar_style_value_label_mode(
    style: BarStyle,
    value_label_mode: ValueLabelMode,
    spec_path: &str,
) -> Result<(), F10Error> {
    match (style, value_label_mode) {
        (BarStyle::Lollipop, ValueLabelMode::InsideCenter | ValueLabelMode::InsideEnd) => {
            Err(F10Error::InvalidChart {
                ast_path: format!("{spec_path}.valueLabelPlacement"),
                reason: "`valueLabelPlacement` cannot be `\"insideCenter\"` or `\"insideEnd\"` when `style: \"lollipop\"`"
                    .to_owned(),
            })
        }
        (
            BarStyle::Bar,
            ValueLabelMode::None
            | ValueLabelMode::Outside
            | ValueLabelMode::InsideCenter
            | ValueLabelMode::InsideEnd,
        )
        | (BarStyle::Lollipop, ValueLabelMode::None | ValueLabelMode::Outside) => Ok(()),
    }
}

pub(super) fn validate_optional_override_labels(
    raw: Option<&[Option<String>]>,
    category_count: usize,
    enabled: bool,
    disabled_reason: &str,
    field_name: &str,
    field_path: &str,
) -> Result<Option<Vec<Option<String>>>, F10Error> {
    let Some(labels) = raw else {
        return Ok(None);
    };
    if !enabled {
        return Err(F10Error::InvalidChart {
            ast_path: field_path.to_owned(),
            reason: disabled_reason.to_owned(),
        });
    }
    if labels.len() != category_count {
        return Err(F10Error::InvalidChart {
            ast_path: field_path.to_owned(),
            reason: format!(
                "`{field_name}` length ({}) must match `categories` length ({category_count})",
                labels.len(),
            ),
        });
    }
    for (idx, opt) in labels.iter().enumerate() {
        if let Some(text) = opt.as_deref() {
            validate_multiline_non_blank_text(text, field_name, &format!("{field_path}[{idx}]"))?;
        }
    }
    Ok(Some(labels.to_vec()))
}

pub(super) struct GroupedBarPrefixInput<'a> {
    pub(super) preset_name: &'static str,
    pub(super) categories: &'a [String],
    pub(super) series: &'a [BarSeriesSpec],
    pub(super) axis_label: Option<&'a str>,
    pub(super) value_fmt: Option<&'a str>,
    pub(super) allow_series_value_labels: bool,
}

pub(super) fn validate_grouped_bar_prefix(
    input: GroupedBarPrefixInput<'_>,
    spec_path: &str,
    active_theme: ActiveTheme<'_>,
) -> Result<ValidatedGroupedBarPrefix, F10Error> {
    validate_categories_list(input.categories, input.preset_name, spec_path)?;

    let series_path = format!("{spec_path}.series");
    let validated_series = validate_bar_series_list(
        input.series,
        input.categories.len(),
        input.preset_name,
        &series_path,
        input.allow_series_value_labels,
        "`valueLabels` cannot be set when `showValues` is false",
        active_theme,
    )?;

    let total_values = input
        .categories
        .len()
        .checked_mul(validated_series.len())
        .ok_or_else(|| F10Error::InvalidChart {
            ast_path: series_path.clone(),
            reason: format!(
                "{} total series value count overflows platform bounds",
                input.preset_name
            ),
        })?;
    let mut domain_values = Vec::with_capacity(total_values);
    for s in &validated_series {
        domain_values.extend_from_slice(&s.values);
    }

    let axis_label = validate_optional_non_blank_text(
        input.axis_label,
        "axisLabel",
        &format!("{spec_path}.axisLabel"),
    )?;

    let value_fmt =
        validate_optional_value_fmt(input.value_fmt, "valueFmt", spec_path, |parsed| {
            for (s_idx, s) in validated_series.iter().enumerate() {
                for (v_idx, &val) in s.values.iter().enumerate() {
                    check_formatted_value(parsed.format(val), "valueFmt", || {
                        format!("{series_path}[{s_idx}].values[{v_idx}]")
                    })?;
                }
            }
            Ok(())
        })?;

    Ok(ValidatedGroupedBarPrefix {
        series: validated_series,
        series_path,
        domain_values,
        axis_label,
        value_fmt,
    })
}

pub(super) struct StackedBarPrefixInput<'a> {
    pub(super) preset_name: &'static str,
    pub(super) categories: &'a [String],
    pub(super) series: &'a [BarSeriesSpec],
    pub(super) axis_label: Option<&'a str>,
    pub(super) value_fmt: Option<&'a str>,
    pub(super) segment_labels: SegmentLabelMode,
    pub(super) end_labels: EndLabelMode,
}

pub(super) struct ValidatedStackedBarPrefix {
    pub(super) series: Vec<ValidatedBarSeries>,
    pub(super) series_path: String,
    pub(super) domain_values: Vec<f64>,
    pub(super) axis_label: Option<String>,
    pub(super) value_fmt: Option<ValueFormatSpec>,
}

pub(super) fn validate_stacked_bar_prefix(
    input: StackedBarPrefixInput<'_>,
    spec_path: &str,
    active_theme: ActiveTheme<'_>,
) -> Result<ValidatedStackedBarPrefix, F10Error> {
    validate_categories_list(input.categories, input.preset_name, spec_path)?;

    let series_path = format!("{spec_path}.series");
    let validated_series = validate_bar_series_list(
        input.series,
        input.categories.len(),
        input.preset_name,
        &series_path,
        match input.segment_labels {
            SegmentLabelMode::Fit => true,
            SegmentLabelMode::None => false,
        },
        "`valueLabels` cannot be set when `segmentLabels: \"none\"`",
        active_theme,
    )?;

    let stacked = accumulate_stacked_bars(
        input.categories.len(),
        validated_series.iter().map(|s| s.values.as_slice()),
    )
    .map_err(|err| F10Error::InvalidChart {
        ast_path: format!(
            "{series_path}[{}].values[{}]",
            err.series_idx, err.category_idx
        ),
        reason: format!(
            "{} cumulative {} sum at category {} overflows finite f64 range",
            input.preset_name,
            err.sign.as_str(),
            err.category_idx
        ),
    })?;
    let domain_values = stacked.domain_values();

    let axis_label = validate_optional_non_blank_text(
        input.axis_label,
        "axisLabel",
        &format!("{spec_path}.axisLabel"),
    )?;

    let value_fmt =
        validate_optional_value_fmt(input.value_fmt, "valueFmt", spec_path, |parsed| {
            for (c_idx, &total) in stacked.net_totals.iter().enumerate() {
                if let Err(err) = parsed.format(total) {
                    return Err(F10Error::InvalidChart {
                        ast_path: series_path.clone(),
                        reason: format!(
                            "category {c_idx} net total cannot be formatted with `valueFmt`: {err}"
                        ),
                    });
                }
            }
            match input.segment_labels {
                SegmentLabelMode::None => match input.end_labels {
                    EndLabelMode::NameAndValue => {
                        if let Some(last_cat_idx) = input.categories.len().checked_sub(1) {
                            for (s_idx, s) in validated_series.iter().enumerate() {
                                if let Some(&val) = s.values.get(last_cat_idx)
                                    && val != 0.0
                                {
                                    check_formatted_value(parsed.format(val), "valueFmt", || {
                                        format!("{series_path}[{s_idx}].values[{last_cat_idx}]")
                                    })?;
                                }
                            }
                        }
                    }
                    EndLabelMode::Name | EndLabelMode::None => {}
                },
                SegmentLabelMode::Fit => {
                    for (s_idx, s) in validated_series.iter().enumerate() {
                        for (c_idx, &val) in s.values.iter().enumerate() {
                            check_formatted_value(parsed.format(val), "valueFmt", || {
                                format!("{series_path}[{s_idx}].values[{c_idx}]")
                            })?;
                        }
                    }
                }
            }
            Ok(())
        })?;

    Ok(ValidatedStackedBarPrefix {
        series: validated_series,
        series_path,
        domain_values,
        axis_label,
        value_fmt,
    })
}

pub(super) fn validate_area_series_list(
    series: &[AreaSeriesSpec],
    category_count: usize,
    preset_name: &str,
    series_path: &str,
    active_theme: ActiveTheme<'_>,
) -> Result<Vec<ValidatedAreaSeries>, F10Error> {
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

        validated_series.push(ValidatedAreaSeries {
            name: s.name.clone(),
            values: normalized_vals,
            color,
        });
    }
    Ok(validated_series)
}

pub(super) fn validate_bar_series_list(
    series: &[BarSeriesSpec],
    category_count: usize,
    preset_name: &str,
    series_path: &str,
    allow_value_labels: bool,
    disabled_value_labels_reason: &str,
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
        let value_labels = validate_optional_override_labels(
            s.value_labels.as_deref(),
            category_count,
            allow_value_labels,
            disabled_value_labels_reason,
            "valueLabels",
            &format!("{s_path}.valueLabels"),
        )?;

        validated_series.push(ValidatedBarSeries {
            name: s.name.clone(),
            values: normalized_vals,
            color,
            value_labels,
        });
    }
    Ok(validated_series)
}

pub(super) fn validate_single_series_values(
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

pub(super) fn validate_optional_value_fmt(
    raw_fmt: Option<&str>,
    field_name: &str,
    spec_path: &str,
    check_values: impl FnOnce(&ValueFormatSpec) -> Result<(), F10Error>,
) -> Result<Option<ValueFormatSpec>, F10Error> {
    let Some(raw_fmt) = raw_fmt else {
        return Ok(None);
    };
    let parsed = parse_value_format_spec(raw_fmt, &format!("{spec_path}.{field_name}"))?;
    check_values(&parsed)?;
    Ok(Some(parsed))
}

pub(super) fn check_formatted_value(
    res: Result<String, FormatError>,
    field_name: &str,
    make_ast_path: impl FnOnce() -> String,
) -> Result<(), F10Error> {
    res.map(|_| ()).map_err(|err| F10Error::InvalidChart {
        ast_path: make_ast_path(),
        reason: format!("value cannot be formatted with `{field_name}`: {err}"),
    })
}

pub(super) fn validate_single_series_value_fmt(
    raw_fmt: Option<&str>,
    values: &[f64],
    values_path: &str,
    spec_path: &str,
) -> Result<Option<ValueFormatSpec>, F10Error> {
    validate_optional_value_fmt(raw_fmt, "valueFmt", spec_path, |parsed| {
        for (idx, &val) in values.iter().enumerate() {
            check_formatted_value(parsed.format(val), "valueFmt", || {
                format!("{values_path}[{idx}]")
            })?;
        }
        Ok(())
    })
}

pub(super) fn validate_categories_list(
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
        validate_multiline_non_blank_text(
            cat,
            "chart category",
            &format!("{categories_path}[{idx}]"),
        )?;
    }
    Ok(())
}

pub(super) fn validate_slot_index(
    raw: u32,
    slot_count: usize,
    slot_field: &str,
    field_name: &str,
    parent_path: &str,
) -> Result<usize, F10Error> {
    usize::try_from(raw)
        .ok()
        .filter(|&i| i < slot_count)
        .ok_or_else(|| F10Error::InvalidChart {
            ast_path: format!("{parent_path}.{field_name}"),
            reason: format!(
                "`{field_name}` ({raw}) must be less than `{slot_field}` length ({slot_count})"
            ),
        })
}

pub(super) fn validate_category_index(
    raw: Option<u32>,
    category_count: usize,
    field: &str,
    spec_path: &str,
) -> Result<Option<usize>, F10Error> {
    raw.map(|val| validate_slot_index(val, category_count, "categories", field, spec_path))
        .transpose()
}

fn validate_positive_u32_field(
    raw: Option<u32>,
    field_name: &str,
    spec_path: &str,
) -> Result<Option<NonZeroUsize>, F10Error> {
    match raw {
        Some(0) => Err(F10Error::InvalidValue {
            ast_path: format!("{spec_path}.{field_name}"),
            reason: format!("chart `{field_name}` must be >= 1"),
        }),
        Some(val) => {
            let parsed = usize::try_from(val)
                .ok()
                .and_then(NonZeroUsize::new)
                .ok_or_else(|| F10Error::InvalidValue {
                    ast_path: format!("{spec_path}.{field_name}"),
                    reason: format!("chart `{field_name}` ({val}) exceeds platform bounds"),
                })?;
            Ok(Some(parsed))
        }
        None => Ok(None),
    }
}

pub(super) fn validate_legend_ncol(
    raw: Option<u32>,
    spec_path: &str,
) -> Result<Option<NonZeroUsize>, F10Error> {
    validate_positive_u32_field(raw, "legendNcol", spec_path)
}

pub(super) fn validate_category_tick_step(
    raw: Option<u32>,
    spec_path: &str,
) -> Result<Option<NonZeroUsize>, F10Error> {
    validate_positive_u32_field(raw, "categoryTickStep", spec_path)
}

pub(super) fn validate_explicit_lim(inputs: ExplicitLimInputs<'_>) -> Result<(f64, f64), F10Error> {
    let lim_path = format!("{}.{}", inputs.spec_path, inputs.lim_field);
    let min_path = format!("{lim_path}.min");
    let max_path = format!("{lim_path}.max");
    let min = validate_finite_f64(inputs.lim.min, &min_path)?;
    let max = validate_finite_f64(inputs.lim.max, &max_path)?;
    match inputs.scale {
        NumericScaleKind::Linear => {}
        NumericScaleKind::Log10 => {
            if min <= 0.0 {
                return Err(F10Error::InvalidChart {
                    ast_path: min_path,
                    reason: format!(
                        "`{}.min` ({min}) must be strictly greater than 0 when axis scale is `\"log10\"`",
                        inputs.lim_field
                    ),
                });
            }
            if max <= 0.0 {
                return Err(F10Error::InvalidChart {
                    ast_path: max_path,
                    reason: format!(
                        "`{}.max` ({max}) must be strictly greater than 0 when axis scale is `\"log10\"`",
                        inputs.lim_field
                    ),
                });
            }
        }
    }
    if min >= max {
        return Err(F10Error::InvalidChart {
            ast_path: lim_path,
            reason: format!(
                "`{}.min` ({min}) must be strictly less than `{}.max` ({max})",
                inputs.lim_field, inputs.lim_field
            ),
        });
    }
    if !(max - min).is_finite() {
        return Err(F10Error::InvalidChart {
            ast_path: lim_path,
            reason: format!("`{}` span overflows finite f64 range", inputs.lim_field),
        });
    }
    match inputs.scale {
        NumericScaleKind::Linear => {}
        NumericScaleKind::Log10 => {
            if min.log10() >= max.log10() {
                return Err(F10Error::InvalidChart {
                    ast_path: lim_path,
                    reason: format!(
                        "`{}` bounds ({min}, {max}) collapse to the same log10 coordinate",
                        inputs.lim_field
                    ),
                });
            }
        }
    }
    for max_ticks in CARTESIAN_MAX_TICK_COUNTS {
        let domain = solve_axis_domain(
            inputs.scale,
            inputs.domain_values,
            &[],
            inputs.domain_mode,
            Some((min, max)),
            max_ticks,
        )
        .map_err(|err| F10Error::InvalidChart {
            ast_path: lim_path.clone(),
            reason: err.to_string(),
        })?;
        format_axis_ticks_with_mode(&domain, inputs.value_fmt, inputs.tick_units).map_err(
            |err| F10Error::InvalidChart {
                ast_path: lim_path.clone(),
                reason: err.to_string(),
            },
        )?;
    }
    Ok((min, max))
}

pub(super) fn validate_zero_anchored_bar_limits(
    explicit_lim: Option<AxisLimitsSpec>,
    lim_field: &str,
    inputs: AutoDomainInputs<'_>,
    headroom: ValueLabelHeadroom,
    data_field: &'static str,
) -> Result<Option<(f64, f64)>, F10Error> {
    match explicit_lim {
        Some(lim) => Ok(Some(validate_explicit_lim(ExplicitLimInputs {
            lim,
            lim_field,
            domain_values: inputs.domain_values,
            scale: inputs.scale,
            domain_mode: ValueDomainMode::ZeroAnchored,
            value_fmt: inputs.value_fmt,
            tick_units: inputs.tick_units,
            spec_path: inputs.spec_path,
        })?)),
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

pub(super) fn validate_auto_domain_with_mark_attribution(
    inputs: AutoDomainInputs<'_>,
    base_extra: &[f64],
    domain_mode: ValueDomainMode,
) -> Result<(), F10Error> {
    let mut combined_extra = Vec::with_capacity(base_extra.len() + inputs.mark_values.len());
    combined_extra.extend_from_slice(base_extra);
    combined_extra.extend_from_slice(inputs.mark_values);

    let Err(combined_reason) = check_auto_domain_and_ticks(
        inputs.scale,
        inputs.domain_values,
        &combined_extra,
        domain_mode,
        inputs.value_fmt,
        inputs.tick_units,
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
        inputs.scale,
        inputs.domain_values,
        base_extra,
        domain_mode,
        inputs.value_fmt,
        inputs.tick_units,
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

pub(super) fn validate_optional_color_spec(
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

pub(super) fn check_auto_domain_and_ticks(
    scale: NumericScaleKind,
    domain_values: &[f64],
    extra_values: &[f64],
    domain_mode: ValueDomainMode,
    value_fmt: Option<&ValueFormatSpec>,
    tick_units: TickUnitMode,
) -> Result<(), String> {
    for max_ticks in CARTESIAN_MAX_TICK_COUNTS {
        let domain = solve_axis_domain(
            scale,
            domain_values,
            extra_values,
            domain_mode,
            None,
            max_ticks,
        )
        .map_err(|err| err.to_string())?;
        format_axis_ticks_with_mode(&domain, value_fmt, tick_units)
            .map_err(|err| err.to_string())?;
    }
    Ok(())
}

pub(super) fn parse_value_format_spec(
    raw: &str,
    ast_path: &str,
) -> Result<ValueFormatSpec, F10Error> {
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

pub(super) fn validate_non_blank_text(
    raw: &str,
    label: &str,
    ast_path: &str,
) -> Result<(), F10Error> {
    check_control_chars(raw, NewlinePolicy::Forbid, ast_path)?;
    if raw.trim().is_empty() {
        return Err(F10Error::InvalidValue {
            ast_path: ast_path.to_owned(),
            reason: format!("{label} must not be empty or whitespace-only"),
        });
    }
    Ok(())
}

pub(super) fn validate_optional_non_blank_text(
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

pub(super) fn validate_multiline_non_blank_text(
    raw: &str,
    label: &str,
    ast_path: &str,
) -> Result<(), F10Error> {
    check_control_chars(raw, NewlinePolicy::AllowLineFeed, ast_path)?;
    if raw.split('\n').any(|line| line.trim().is_empty()) {
        return Err(F10Error::InvalidValue {
            ast_path: ast_path.to_owned(),
            reason: format!("{label} must not be empty or contain blank lines"),
        });
    }
    Ok(())
}

pub(super) fn validate_optional_multiline_non_blank_text(
    raw: Option<&str>,
    label: &str,
    ast_path: &str,
) -> Result<Option<String>, F10Error> {
    match raw {
        Some(text) => {
            validate_multiline_non_blank_text(text, label, ast_path)?;
            Ok(Some(text.to_owned()))
        }
        None => Ok(None),
    }
}

pub(super) fn validate_finite_f64(value: f64, ast_path: &str) -> Result<f64, F10Error> {
    if !value.is_finite() {
        return Err(F10Error::InvalidValue {
            ast_path: ast_path.to_owned(),
            reason: format!("value ({value}) must be finite"),
        });
    }
    Ok(if value == 0.0 { 0.0 } else { value })
}
