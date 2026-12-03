//! Pass 1 validation and lowering for `ChartThemeSpec` and `ChartNodeSpec`.

use std::num::NonZeroUsize;

use indexmap::IndexMap;

use crate::charts::cartesian::CARTESIAN_MAX_TICK_COUNTS;
use crate::charts::timeline_bars::{ValueLabelHeadroom, compute_timeline_bars_headroom};
use crate::charts::{
    ChartCompactThresholds, ChartMinPlotSize, ChartTypography, ChartTypographyScale,
    ValueDomainMode, format_ticks, solve_value_domain,
};
use crate::compiler::ingest::validate::{
    ActiveTheme, NewlinePolicy, check_control_chars, validate_color_spec,
    validate_non_empty_identifier, validate_optional_label, validate_positive_pt,
};
use crate::error::F10Error;
use crate::format::{FormatError, ValueFormatSpec};
use crate::spec::{
    ChartLegendLoc, ChartNodeSpec, ChartSpec, ChartThemeSpec, ChartTypographyScaleSpec, ColorId,
    ColorSpec, FontRoleId, Rgba, ThemeId, TimelineBarsSpec,
};

/// Validated Pass 1 chart theme (`ThemeSpec.chart`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ValidatedChartTheme {
    pub font_role: FontRoleId,
    pub series: Vec<ColorSpec>,
    pub actual_color: ColorSpec,
    pub forecast_color: ColorSpec,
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
}

/// Validated Pass 1 chart preset union.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum ValidatedChartSpec {
    TimelineBars(ValidatedTimelineBars),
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
    };

    Ok((label, ValidatedChart { spec }))
}

fn validate_timeline_bars(
    spec: &TimelineBarsSpec,
    spec_path: &str,
    active_theme: ActiveTheme<'_>,
) -> Result<ValidatedTimelineBars, F10Error> {
    let categories_path = format!("{spec_path}.categories");
    if spec.categories.is_empty() {
        return Err(F10Error::InvalidChart {
            ast_path: categories_path,
            reason: "timelineBars `categories` must not be empty".to_owned(),
        });
    }
    for (idx, cat) in spec.categories.iter().enumerate() {
        validate_non_blank_text(cat, "chart category", &format!("{categories_path}[{idx}]"))?;
    }

    let values_path = format!("{spec_path}.values");
    if spec.values.len() != spec.categories.len() {
        return Err(F10Error::InvalidChart {
            ast_path: values_path,
            reason: format!(
                "timelineBars `values` length ({}) must match `categories` length ({})",
                spec.values.len(),
                spec.categories.len()
            ),
        });
    }
    let mut values = Vec::with_capacity(spec.values.len());
    for (idx, &val) in spec.values.iter().enumerate() {
        values.push(validate_finite_f64(val, &format!("{values_path}[{idx}]"))?);
    }

    let forecast_start = match spec.forecast_start {
        Some(raw) => {
            let idx = usize::try_from(raw).ok();
            if idx.is_none_or(|i| i >= spec.categories.len()) {
                return Err(F10Error::InvalidChart {
                    ast_path: format!("{spec_path}.forecastStart"),
                    reason: format!(
                        "`forecastStart` ({raw}) must be less than `categories` length ({})",
                        spec.categories.len()
                    ),
                });
            }
            idx
        }
        None => None,
    };

    let actual_color = match &spec.actual_color {
        Some(raw) => Some(validate_color_spec(
            raw,
            active_theme.id,
            &active_theme.theme.colors,
            &format!("{spec_path}.actualColor"),
        )?),
        None => None,
    };
    let forecast_color = match &spec.forecast_color {
        Some(raw) => Some(validate_color_spec(
            raw,
            active_theme.id,
            &active_theme.theme.colors,
            &format!("{spec_path}.forecastColor"),
        )?),
        None => None,
    };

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

    let value_fmt = match &spec.value_fmt {
        Some(raw_fmt) => {
            let fmt_path = format!("{spec_path}.valueFmt");
            let parsed = parse_value_format_spec(raw_fmt, &fmt_path)?;
            for (idx, &val) in values.iter().enumerate() {
                if let Err(err) = parsed.format(val) {
                    return Err(F10Error::InvalidChart {
                        ast_path: format!("{values_path}[{idx}]"),
                        reason: format!("value cannot be formatted with `valueFmt`: {err}"),
                    });
                }
            }
            Some(parsed)
        }
        None => None,
    };

    let y_lim = match spec.y_lim {
        Some(lim) => {
            let lim_path = format!("{spec_path}.yLim");
            let min = validate_finite_f64(lim.min, &format!("{lim_path}.min"))?;
            let max = validate_finite_f64(lim.max, &format!("{lim_path}.max"))?;
            if min >= max {
                return Err(F10Error::InvalidChart {
                    ast_path: lim_path,
                    reason: format!(
                        "`yLim.min` ({min}) must be strictly less than `yLim.max` ({max})"
                    ),
                });
            }
            if !(max - min).is_finite() {
                return Err(F10Error::InvalidChart {
                    ast_path: lim_path,
                    reason: "`yLim` span overflows finite f64 range".to_owned(),
                });
            }
            for max_ticks in CARTESIAN_MAX_TICK_COUNTS {
                let domain = solve_value_domain(
                    &values,
                    &[],
                    ValueDomainMode::ZeroAnchored,
                    Some((min, max)),
                    max_ticks,
                )
                .map_err(|err| F10Error::InvalidChart {
                    ast_path: lim_path.clone(),
                    reason: err.to_string(),
                })?;
                format_ticks(&domain, value_fmt.as_ref()).map_err(|err| {
                    F10Error::InvalidChart {
                        ast_path: lim_path.clone(),
                        reason: err.to_string(),
                    }
                })?;
            }
            Some((min, max))
        }
        None => {
            let headroom = if spec.show_values {
                ValueLabelHeadroom::Enabled
            } else {
                ValueLabelHeadroom::Disabled
            };
            let extra = compute_timeline_bars_headroom(&values, headroom).map_err(|err| {
                F10Error::InvalidChart {
                    ast_path: values_path.clone(),
                    reason: err.to_string(),
                }
            })?;
            for max_ticks in CARTESIAN_MAX_TICK_COUNTS {
                let domain = solve_value_domain(
                    &values,
                    &extra,
                    ValueDomainMode::ZeroAnchored,
                    None,
                    max_ticks,
                )
                .map_err(|err| F10Error::InvalidChart {
                    ast_path: values_path.clone(),
                    reason: err.to_string(),
                })?;
                format_ticks(&domain, value_fmt.as_ref()).map_err(|err| {
                    F10Error::InvalidChart {
                        ast_path: values_path.clone(),
                        reason: err.to_string(),
                    }
                })?;
            }
            None
        }
    };

    let legend_ncol = match spec.legend_ncol {
        Some(0) => {
            return Err(F10Error::InvalidValue {
                ast_path: format!("{spec_path}.legendNcol"),
                reason: "chart `legendNcol` must be >= 1".to_owned(),
            });
        }
        Some(raw) => {
            let ncol = usize::try_from(raw)
                .ok()
                .and_then(NonZeroUsize::new)
                .ok_or_else(|| F10Error::InvalidValue {
                    ast_path: format!("{spec_path}.legendNcol"),
                    reason: format!("chart `legendNcol` ({raw}) exceeds platform bounds"),
                })?;
            Some(ncol)
        }
        None => None,
    };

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
    })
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
