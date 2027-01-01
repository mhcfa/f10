//! Pass 1 validation for dual-linear XY chart presets (`scatter`, `bubble`, and `xyLines`) and
//! `XyChartMarkSpec`.

use super::common::{
    AutoDomainInputs, ExplicitLimInputs, check_formatted_value,
    validate_auto_domain_with_mark_attribution, validate_explicit_lim, validate_finite_f64,
    validate_legend_ncol, validate_marker_placement, validate_multiline_non_blank_text,
    validate_non_blank_text, validate_optional_multiline_non_blank_text,
    validate_optional_non_blank_text, validate_optional_value_fmt, validate_xy_chrome,
};
use super::marks::validate_mark_label_and_placement;
use super::{
    ValidatedBubble, ValidatedBubblePoint, ValidatedBubbleSeries, ValidatedScatter,
    ValidatedScatterPoint, ValidatedScatterSeries, ValidatedXyBandMark, ValidatedXyBandSpan,
    ValidatedXyCalloutMark, ValidatedXyChartMark, ValidatedXyLinePoint, ValidatedXyLineSeries,
    ValidatedXyLines, ValidatedXyPointMarkerMark, ValidatedXyReferenceLineMark,
};
use crate::charts::xy::bubble::{compute_bubble_size_legend_samples, format_bubble_size_samples};
use crate::charts::xy::{
    BUBBLE_AUTO_PAD_FRACTION, SCATTER_AUTO_PAD_FRACTION, compute_xy_auto_headroom,
};
use crate::charts::{ValueDomainMode, XyChrome};
use crate::compiler::ingest::validate::{
    ActiveTheme, validate_optional_color_spec, validate_unit_interval,
};
use crate::error::F10Error;
use crate::format::ValueFormatSpec;
use crate::spec::{
    AxisLimitsSpec, BubbleSizeLegendLoc, BubbleSpec, LineInterpolation, NumericScaleKind,
    ScatterSpec, TickUnitMode, XyAxis, XyBandSpanSpec, XyChartMarkSpec, XyLinesSpec,
};

struct XyAxisLimitValidation<'a> {
    explicit_lim: Option<AxisLimitsSpec>,
    lim_field: &'a str,
    domain_values: &'a [f64],
    mark_values: &'a [f64],
    scale: NumericScaleKind,
    domain_mode: ValueDomainMode,
    pad_fraction: Option<f64>,
    value_fmt: Option<&'a ValueFormatSpec>,
    tick_units: TickUnitMode,
    series_path: &'a str,
    spec_path: &'a str,
}

fn validate_xy_scaled_f64(
    raw: f64,
    scale: NumericScaleKind,
    ast_path: &str,
) -> Result<f64, F10Error> {
    let val = validate_finite_f64(raw, ast_path)?;
    match scale {
        NumericScaleKind::Linear => Ok(val),
        NumericScaleKind::Log10 => {
            if val <= 0.0 {
                return Err(F10Error::InvalidChart {
                    ast_path: ast_path.to_owned(),
                    reason: format!(
                        "value ({val}) must be strictly greater than 0 when axis scale is `\"log10\"`"
                    ),
                });
            }
            Ok(val)
        }
    }
}

fn validate_xy_scale_domain_modes(
    x_scale: NumericScaleKind,
    x_domain_mode: Option<ValueDomainMode>,
    y_scale: NumericScaleKind,
    y_domain_mode: Option<ValueDomainMode>,
    spec_path: &str,
) -> Result<(), F10Error> {
    match (x_scale, x_domain_mode) {
        (NumericScaleKind::Log10, Some(ValueDomainMode::ZeroAnchored)) => {
            return Err(F10Error::InvalidChart {
                ast_path: format!("{spec_path}.xDomainMode"),
                reason:
                    "`xDomainMode: \"zeroAnchored\"` cannot be combined with `xScale: \"log10\"`"
                        .to_owned(),
            });
        }
        (
            NumericScaleKind::Linear,
            None | Some(ValueDomainMode::ZeroAnchored | ValueDomainMode::AutoFit),
        )
        | (NumericScaleKind::Log10, None | Some(ValueDomainMode::AutoFit)) => {}
    }
    match (y_scale, y_domain_mode) {
        (NumericScaleKind::Log10, Some(ValueDomainMode::ZeroAnchored)) => {
            return Err(F10Error::InvalidChart {
                ast_path: format!("{spec_path}.yDomainMode"),
                reason:
                    "`yDomainMode: \"zeroAnchored\"` cannot be combined with `yScale: \"log10\"`"
                        .to_owned(),
            });
        }
        (
            NumericScaleKind::Linear,
            None | Some(ValueDomainMode::ZeroAnchored | ValueDomainMode::AutoFit),
        )
        | (NumericScaleKind::Log10, None | Some(ValueDomainMode::AutoFit)) => {}
    }
    Ok(())
}

fn validate_xy_axis_limit(args: XyAxisLimitValidation<'_>) -> Result<Option<(f64, f64)>, F10Error> {
    match args.explicit_lim {
        Some(lim) => Ok(Some(validate_explicit_lim(ExplicitLimInputs {
            lim,
            lim_field: args.lim_field,
            domain_values: args.domain_values,
            scale: args.scale,
            domain_mode: args.domain_mode,
            value_fmt: args.value_fmt,
            tick_units: args.tick_units,
            spec_path: args.spec_path,
        })?)),
        None => {
            let headroom = match args.pad_fraction {
                Some(pad_fraction) => compute_xy_auto_headroom(
                    args.domain_values,
                    args.scale,
                    args.domain_mode,
                    pad_fraction,
                    "series",
                )
                .map_err(|err| F10Error::InvalidChart {
                    ast_path: args.series_path.to_owned(),
                    reason: err.to_string(),
                })?,
                None => Vec::new(),
            };
            validate_auto_domain_with_mark_attribution(
                AutoDomainInputs {
                    domain_values: args.domain_values,
                    mark_values: args.mark_values,
                    scale: args.scale,
                    value_fmt: args.value_fmt,
                    tick_units: args.tick_units,
                    data_path: args.series_path,
                    spec_path: args.spec_path,
                },
                &headroom,
                args.domain_mode,
            )?;
            Ok(None)
        }
    }
}

fn validate_xy_marks(
    marks: &[XyChartMarkSpec],
    x_scale: NumericScaleKind,
    y_scale: NumericScaleKind,
    spec_path: &str,
    active_theme: ActiveTheme<'_>,
) -> Result<Vec<ValidatedXyChartMark>, F10Error> {
    let marks_path = format!("{spec_path}.marks");
    let mut out = Vec::with_capacity(marks.len());
    for (idx, mark) in marks.iter().enumerate() {
        let mark_path = format!("{marks_path}[{idx}]");
        match mark {
            XyChartMarkSpec::ReferenceLine(rl) => {
                let axis_scale = match rl.axis {
                    XyAxis::X => x_scale,
                    XyAxis::Y => y_scale,
                };
                let value =
                    validate_xy_scaled_f64(rl.value, axis_scale, &format!("{mark_path}.value"))?;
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
                out.push(ValidatedXyChartMark::ReferenceLine(
                    ValidatedXyReferenceLineMark {
                        axis: rl.axis,
                        value,
                        label,
                        label_placement,
                        color,
                        line_style: rl.line_style,
                    },
                ));
            }
            XyChartMarkSpec::Band(band) => {
                let span_path = format!("{mark_path}.span");
                let span = match band.span {
                    XyBandSpanSpec::X { start, end } => {
                        let (start, end) =
                            validate_xy_band_endpoints(start, end, x_scale, &span_path)?;
                        ValidatedXyBandSpan::X { start, end }
                    }
                    XyBandSpanSpec::Y { start, end } => {
                        let (start, end) =
                            validate_xy_band_endpoints(start, end, y_scale, &span_path)?;
                        ValidatedXyBandSpan::Y { start, end }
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
                out.push(ValidatedXyChartMark::Band(ValidatedXyBandMark {
                    span,
                    label,
                    label_placement,
                    color,
                    opacity,
                    edge_style: band.edge_style,
                }));
            }
            XyChartMarkSpec::PointMarker(pm) => {
                let x = validate_xy_scaled_f64(pm.x, x_scale, &format!("{mark_path}.x"))?;
                let y = validate_xy_scaled_f64(pm.y, y_scale, &format!("{mark_path}.y"))?;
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
                out.push(ValidatedXyChartMark::PointMarker(
                    ValidatedXyPointMarkerMark {
                        x,
                        y,
                        shape: pm.shape,
                        label,
                        label_placement,
                        color,
                    },
                ));
            }
            XyChartMarkSpec::Callout(co) => {
                let x = validate_xy_scaled_f64(co.x, x_scale, &format!("{mark_path}.x"))?;
                let y = validate_xy_scaled_f64(co.y, y_scale, &format!("{mark_path}.y"))?;
                validate_multiline_non_blank_text(
                    &co.text,
                    "callout text",
                    &format!("{mark_path}.text"),
                )?;
                let color = validate_optional_color_spec(
                    co.color.as_deref(),
                    active_theme,
                    &mark_path,
                    "color",
                )?;
                out.push(ValidatedXyChartMark::Callout(ValidatedXyCalloutMark {
                    x,
                    y,
                    text: co.text.clone(),
                    color,
                    style: co.style,
                    leader_style: co.leader_style,
                    pointer: co.pointer,
                }));
            }
        }
    }
    Ok(out)
}

fn validate_xy_band_endpoints(
    raw_start: f64,
    raw_end: f64,
    scale: NumericScaleKind,
    span_path: &str,
) -> Result<(f64, f64), F10Error> {
    let start = validate_xy_scaled_f64(raw_start, scale, &format!("{span_path}.start"))?;
    let end = validate_xy_scaled_f64(raw_end, scale, &format!("{span_path}.end"))?;
    if start >= end {
        return Err(F10Error::InvalidChart {
            ast_path: span_path.to_owned(),
            reason: format!(
                "band `span.start` ({start}) must be strictly less than `span.end` ({end})"
            ),
        });
    }
    Ok((start, end))
}

fn collect_validated_xy_mark_values(marks: &[ValidatedXyChartMark]) -> (Vec<f64>, Vec<f64>) {
    let mut x_vals = Vec::new();
    let mut y_vals = Vec::new();
    for mark in marks {
        match mark {
            ValidatedXyChartMark::ReferenceLine(rl) => match rl.axis {
                XyAxis::X => x_vals.push(rl.value),
                XyAxis::Y => y_vals.push(rl.value),
            },
            ValidatedXyChartMark::Band(band) => match band.span {
                ValidatedXyBandSpan::X { start, end } => {
                    x_vals.push(start);
                    x_vals.push(end);
                }
                ValidatedXyBandSpan::Y { start, end } => {
                    y_vals.push(start);
                    y_vals.push(end);
                }
            },
            ValidatedXyChartMark::PointMarker(pm) => {
                x_vals.push(pm.x);
                y_vals.push(pm.y);
            }
            ValidatedXyChartMark::Callout(co) => {
                x_vals.push(co.x);
                y_vals.push(co.y);
            }
        }
    }
    (x_vals, y_vals)
}

fn check_bubble_size_legend_formatting(
    min_data_size: f64,
    size_scale_max: f64,
    size_fmt: Option<&ValueFormatSpec>,
) -> Result<(), String> {
    let samples = compute_bubble_size_legend_samples(min_data_size, size_scale_max)
        .map_err(|err| err.to_string())?;
    let _ = format_bubble_size_samples(&samples, size_fmt).map_err(|err| err.to_string())?;
    Ok(())
}

pub(super) fn validate_scatter(
    spec: &ScatterSpec,
    spec_path: &str,
    active_theme: ActiveTheme<'_>,
) -> Result<ValidatedScatter, F10Error> {
    let series_path = format!("{spec_path}.series");
    if spec.series.is_empty() {
        return Err(F10Error::InvalidChart {
            ast_path: series_path,
            reason: "scatter `series` must not be empty".to_owned(),
        });
    }

    let mut validated_series = Vec::with_capacity(spec.series.len());
    let mut x_values = Vec::new();
    let mut y_values = Vec::new();
    for (s_idx, s) in spec.series.iter().enumerate() {
        let s_path = format!("{series_path}[{s_idx}]");
        validate_non_blank_text(&s.name, "series name", &format!("{s_path}.name"))?;
        let points_path = format!("{s_path}.points");
        if s.points.is_empty() {
            return Err(F10Error::InvalidChart {
                ast_path: points_path,
                reason: format!("scatter `series[{s_idx}].points` must not be empty"),
            });
        }
        let mut points = Vec::with_capacity(s.points.len());
        for (p_idx, pt) in s.points.iter().enumerate() {
            let p_path = format!("{points_path}[{p_idx}]");
            let x = validate_xy_scaled_f64(pt.x, spec.x_scale, &format!("{p_path}.x"))?;
            let y = validate_xy_scaled_f64(pt.y, spec.y_scale, &format!("{p_path}.y"))?;
            let label = validate_optional_multiline_non_blank_text(
                pt.label.as_deref(),
                "point label",
                &format!("{p_path}.label"),
            )?;
            x_values.push(x);
            y_values.push(y);
            points.push(ValidatedScatterPoint { x, y, label });
        }
        let color =
            validate_optional_color_spec(s.color.as_deref(), active_theme, &s_path, "color")?;
        validated_series.push(ValidatedScatterSeries {
            name: s.name.clone(),
            points,
            color,
            shape: s.shape,
        });
    }

    let x_axis_label = validate_optional_non_blank_text(
        spec.x_axis_label.as_deref(),
        "xAxisLabel",
        &format!("{spec_path}.xAxisLabel"),
    )?;
    let y_axis_label = validate_optional_non_blank_text(
        spec.y_axis_label.as_deref(),
        "yAxisLabel",
        &format!("{spec_path}.yAxisLabel"),
    )?;

    let x_value_fmt = validate_optional_value_fmt(
        spec.x_value_fmt.as_deref(),
        "xValueFmt",
        spec_path,
        |parsed| {
            for (s_idx, s) in validated_series.iter().enumerate() {
                for (p_idx, pt) in s.points.iter().enumerate() {
                    check_formatted_value(parsed.format(pt.x), "xValueFmt", || {
                        format!("{series_path}[{s_idx}].points[{p_idx}].x")
                    })?;
                }
            }
            Ok(())
        },
    )?;
    let y_value_fmt = validate_optional_value_fmt(
        spec.y_value_fmt.as_deref(),
        "yValueFmt",
        spec_path,
        |parsed| {
            for (s_idx, s) in validated_series.iter().enumerate() {
                for (p_idx, pt) in s.points.iter().enumerate() {
                    check_formatted_value(parsed.format(pt.y), "yValueFmt", || {
                        format!("{series_path}[{s_idx}].points[{p_idx}].y")
                    })?;
                }
            }
            Ok(())
        },
    )?;

    let chrome = validate_xy_chrome(
        XyChrome {
            x_axis: spec.x_axis,
            y_axis: spec.y_axis,
            gridlines: spec.gridlines,
            x_spine: spec.x_spine,
            y_spine: spec.y_spine,
            zero_baseline: spec.zero_baseline,
            tick_marks: spec.tick_marks,
            x_axis_position: spec.x_axis_position,
            tick_units: spec.tick_units,
        },
        spec_path,
    )?;

    let marks = validate_xy_marks(
        &spec.marks,
        spec.x_scale,
        spec.y_scale,
        spec_path,
        active_theme,
    )?;
    let (mark_x, mark_y) = collect_validated_xy_mark_values(&marks);

    validate_xy_scale_domain_modes(
        spec.x_scale,
        spec.x_domain_mode,
        spec.y_scale,
        spec.y_domain_mode,
        spec_path,
    )?;

    let effective_x_mode = spec.x_domain_mode.unwrap_or(ValueDomainMode::AutoFit);
    let effective_y_mode = spec.y_domain_mode.unwrap_or(ValueDomainMode::AutoFit);
    let x_lim = validate_xy_axis_limit(XyAxisLimitValidation {
        explicit_lim: spec.x_lim,
        lim_field: "xLim",
        domain_values: &x_values,
        mark_values: &mark_x,
        scale: spec.x_scale,
        domain_mode: effective_x_mode,
        pad_fraction: Some(SCATTER_AUTO_PAD_FRACTION),
        value_fmt: x_value_fmt.as_ref(),
        tick_units: chrome.tick_units,
        series_path: &series_path,
        spec_path,
    })?;
    let y_lim = validate_xy_axis_limit(XyAxisLimitValidation {
        explicit_lim: spec.y_lim,
        lim_field: "yLim",
        domain_values: &y_values,
        mark_values: &mark_y,
        scale: spec.y_scale,
        domain_mode: effective_y_mode,
        pad_fraction: Some(SCATTER_AUTO_PAD_FRACTION),
        value_fmt: y_value_fmt.as_ref(),
        tick_units: chrome.tick_units,
        series_path: &series_path,
        spec_path,
    })?;

    let legend_ncol = validate_legend_ncol(spec.legend_ncol, spec_path)?;

    Ok(ValidatedScatter {
        series: validated_series,
        x_axis_label,
        y_axis_label,
        x_value_fmt,
        y_value_fmt,
        x_lim,
        y_lim,
        x_domain_mode: spec.x_domain_mode,
        y_domain_mode: spec.y_domain_mode,
        x_scale: spec.x_scale,
        y_scale: spec.y_scale,
        legend_loc: spec.legend_loc,
        legend_ncol,
        chrome,
        marks,
    })
}

pub(super) fn validate_bubble(
    spec: &BubbleSpec,
    spec_path: &str,
    active_theme: ActiveTheme<'_>,
) -> Result<ValidatedBubble, F10Error> {
    let series_path = format!("{spec_path}.series");
    if spec.series.is_empty() {
        return Err(F10Error::InvalidChart {
            ast_path: series_path,
            reason: "bubble `series` must not be empty".to_owned(),
        });
    }

    let mut validated_series = Vec::with_capacity(spec.series.len());
    let mut x_values = Vec::new();
    let mut y_values = Vec::new();
    let mut min_data_size = f64::INFINITY;
    let mut max_data_size = f64::NEG_INFINITY;

    for (s_idx, s) in spec.series.iter().enumerate() {
        let s_path = format!("{series_path}[{s_idx}]");
        validate_non_blank_text(&s.name, "series name", &format!("{s_path}.name"))?;
        let points_path = format!("{s_path}.points");
        if s.points.is_empty() {
            return Err(F10Error::InvalidChart {
                ast_path: points_path,
                reason: format!("bubble `series[{s_idx}].points` must not be empty"),
            });
        }
        let mut points = Vec::with_capacity(s.points.len());
        for (p_idx, pt) in s.points.iter().enumerate() {
            let p_path = format!("{points_path}[{p_idx}]");
            let x = validate_xy_scaled_f64(pt.x, spec.x_scale, &format!("{p_path}.x"))?;
            let y = validate_xy_scaled_f64(pt.y, spec.y_scale, &format!("{p_path}.y"))?;
            let size_path = format!("{p_path}.size");
            let size = validate_finite_f64(pt.size, &size_path)?;
            if size <= 0.0 {
                return Err(F10Error::InvalidChart {
                    ast_path: size_path,
                    reason: format!("bubble point `size` ({size}) must be strictly greater than 0"),
                });
            }
            if size < min_data_size {
                min_data_size = size;
            }
            if size > max_data_size {
                max_data_size = size;
            }
            let label = validate_optional_multiline_non_blank_text(
                pt.label.as_deref(),
                "point label",
                &format!("{p_path}.label"),
            )?;
            x_values.push(x);
            y_values.push(y);
            points.push(ValidatedBubblePoint { x, y, size, label });
        }
        let color =
            validate_optional_color_spec(s.color.as_deref(), active_theme, &s_path, "color")?;
        validated_series.push(ValidatedBubbleSeries {
            name: s.name.clone(),
            points,
            color,
        });
    }

    let x_axis_label = validate_optional_non_blank_text(
        spec.x_axis_label.as_deref(),
        "xAxisLabel",
        &format!("{spec_path}.xAxisLabel"),
    )?;
    let y_axis_label = validate_optional_non_blank_text(
        spec.y_axis_label.as_deref(),
        "yAxisLabel",
        &format!("{spec_path}.yAxisLabel"),
    )?;
    let size_label = validate_optional_non_blank_text(
        spec.size_label.as_deref(),
        "sizeLabel",
        &format!("{spec_path}.sizeLabel"),
    )?;

    let size_max_path = format!("{spec_path}.sizeMax");
    let size_max = match spec.size_max {
        Some(raw) => {
            let val = validate_finite_f64(raw, &size_max_path)?;
            if val <= 0.0 {
                return Err(F10Error::InvalidChart {
                    ast_path: size_max_path,
                    reason: format!("bubble `sizeMax` ({val}) must be strictly greater than 0"),
                });
            }
            if val < max_data_size {
                return Err(F10Error::InvalidChart {
                    ast_path: size_max_path,
                    reason: format!(
                        "bubble `sizeMax` ({val}) must be >= maximum point `size` ({max_data_size})"
                    ),
                });
            }
            Some(val)
        }
        None => None,
    };

    if spec.size_legend_style.is_some() && spec.size_legend_loc == Some(BubbleSizeLegendLoc::None) {
        return Err(F10Error::InvalidChart {
            ast_path: format!("{spec_path}.sizeLegendStyle"),
            reason: "bubble `sizeLegendStyle` cannot be set when `sizeLegendLoc: \"none\"`"
                .to_owned(),
        });
    }

    let fill_opacity = match spec.fill_opacity {
        Some(raw) => Some(validate_unit_interval(
            raw,
            &format!("{spec_path}.fillOpacity"),
        )?),
        None => None,
    };

    let x_value_fmt = validate_optional_value_fmt(
        spec.x_value_fmt.as_deref(),
        "xValueFmt",
        spec_path,
        |parsed| {
            for (s_idx, s) in validated_series.iter().enumerate() {
                for (p_idx, pt) in s.points.iter().enumerate() {
                    check_formatted_value(parsed.format(pt.x), "xValueFmt", || {
                        format!("{series_path}[{s_idx}].points[{p_idx}].x")
                    })?;
                }
            }
            Ok(())
        },
    )?;
    let y_value_fmt = validate_optional_value_fmt(
        spec.y_value_fmt.as_deref(),
        "yValueFmt",
        spec_path,
        |parsed| {
            for (s_idx, s) in validated_series.iter().enumerate() {
                for (p_idx, pt) in s.points.iter().enumerate() {
                    check_formatted_value(parsed.format(pt.y), "yValueFmt", || {
                        format!("{series_path}[{s_idx}].points[{p_idx}].y")
                    })?;
                }
            }
            Ok(())
        },
    )?;
    let size_fmt =
        validate_optional_value_fmt(spec.size_fmt.as_deref(), "sizeFmt", spec_path, |parsed| {
            for (s_idx, s) in validated_series.iter().enumerate() {
                for (p_idx, pt) in s.points.iter().enumerate() {
                    check_formatted_value(parsed.format(pt.size), "sizeFmt", || {
                        format!("{series_path}[{s_idx}].points[{p_idx}].size")
                    })?;
                }
            }
            if let Some(s_max) = size_max {
                check_formatted_value(parsed.format(s_max), "sizeFmt", || size_max_path.clone())?;
            }
            Ok(())
        })?;

    // Eagerly validate bubble size legend tick computation & formatting even when `sizeFmt` is
    // `None` (and even when `sizeLegendLoc` is `None`) so subnormal/overflowing sizes never fail
    // lazily in Pass 3. Attribute errors to `...spec.sizeMax` when `sizeMax` caused the failure.
    match size_max {
        Some(s_max) => {
            if let Err(combined_reason) =
                check_bubble_size_legend_formatting(min_data_size, s_max, size_fmt.as_ref())
            {
                if let Err(data_reason) = check_bubble_size_legend_formatting(
                    min_data_size,
                    max_data_size,
                    size_fmt.as_ref(),
                ) {
                    return Err(F10Error::InvalidChart {
                        ast_path: series_path,
                        reason: data_reason,
                    });
                }
                return Err(F10Error::InvalidChart {
                    ast_path: size_max_path,
                    reason: combined_reason,
                });
            }
        }
        None => {
            if let Err(reason) =
                check_bubble_size_legend_formatting(min_data_size, max_data_size, size_fmt.as_ref())
            {
                return Err(F10Error::InvalidChart {
                    ast_path: series_path,
                    reason,
                });
            }
        }
    }

    let chrome = validate_xy_chrome(
        XyChrome {
            x_axis: spec.x_axis,
            y_axis: spec.y_axis,
            gridlines: spec.gridlines,
            x_spine: spec.x_spine,
            y_spine: spec.y_spine,
            zero_baseline: spec.zero_baseline,
            tick_marks: spec.tick_marks,
            x_axis_position: spec.x_axis_position,
            tick_units: spec.tick_units,
        },
        spec_path,
    )?;

    let marks = validate_xy_marks(
        &spec.marks,
        spec.x_scale,
        spec.y_scale,
        spec_path,
        active_theme,
    )?;
    let (mark_x, mark_y) = collect_validated_xy_mark_values(&marks);

    validate_xy_scale_domain_modes(
        spec.x_scale,
        spec.x_domain_mode,
        spec.y_scale,
        spec.y_domain_mode,
        spec_path,
    )?;

    let effective_x_mode = spec.x_domain_mode.unwrap_or(ValueDomainMode::AutoFit);
    let effective_y_mode = spec.y_domain_mode.unwrap_or(ValueDomainMode::AutoFit);
    let x_lim = validate_xy_axis_limit(XyAxisLimitValidation {
        explicit_lim: spec.x_lim,
        lim_field: "xLim",
        domain_values: &x_values,
        mark_values: &mark_x,
        scale: spec.x_scale,
        domain_mode: effective_x_mode,
        pad_fraction: Some(BUBBLE_AUTO_PAD_FRACTION),
        value_fmt: x_value_fmt.as_ref(),
        tick_units: chrome.tick_units,
        series_path: &series_path,
        spec_path,
    })?;
    let y_lim = validate_xy_axis_limit(XyAxisLimitValidation {
        explicit_lim: spec.y_lim,
        lim_field: "yLim",
        domain_values: &y_values,
        mark_values: &mark_y,
        scale: spec.y_scale,
        domain_mode: effective_y_mode,
        pad_fraction: Some(BUBBLE_AUTO_PAD_FRACTION),
        value_fmt: y_value_fmt.as_ref(),
        tick_units: chrome.tick_units,
        series_path: &series_path,
        spec_path,
    })?;

    let legend_ncol = validate_legend_ncol(spec.legend_ncol, spec_path)?;

    Ok(ValidatedBubble {
        series: validated_series,
        x_axis_label,
        y_axis_label,
        x_value_fmt,
        y_value_fmt,
        x_lim,
        y_lim,
        x_domain_mode: spec.x_domain_mode,
        y_domain_mode: spec.y_domain_mode,
        x_scale: spec.x_scale,
        y_scale: spec.y_scale,
        size_label,
        size_fmt,
        size_max,
        size_legend_loc: spec.size_legend_loc,
        size_legend_style: spec.size_legend_style,
        fill_opacity,
        legend_loc: spec.legend_loc,
        legend_ncol,
        chrome,
        marks,
    })
}

pub(super) fn validate_xy_lines(
    spec: &XyLinesSpec,
    spec_path: &str,
    active_theme: ActiveTheme<'_>,
) -> Result<ValidatedXyLines, F10Error> {
    let series_path = format!("{spec_path}.series");
    if spec.series.is_empty() {
        return Err(F10Error::InvalidChart {
            ast_path: series_path,
            reason: "xyLines `series` must not be empty".to_owned(),
        });
    }

    let mut validated_series = Vec::with_capacity(spec.series.len());
    let mut x_values = Vec::new();
    let mut y_values = Vec::new();
    for (s_idx, s) in spec.series.iter().enumerate() {
        let s_path = format!("{series_path}[{s_idx}]");
        validate_non_blank_text(&s.name, "series name", &format!("{s_path}.name"))?;
        let points_path = format!("{s_path}.points");
        if s.points.is_empty() {
            return Err(F10Error::InvalidChart {
                ast_path: points_path,
                reason: format!("xyLines `series[{s_idx}].points` must not be empty"),
            });
        }
        let mut points = Vec::with_capacity(s.points.len());
        for (p_idx, pt) in s.points.iter().enumerate() {
            let p_path = format!("{points_path}[{p_idx}]");
            let x = validate_xy_scaled_f64(pt.x, spec.x_scale, &format!("{p_path}.x"))?;
            let y = validate_xy_scaled_f64(pt.y, spec.y_scale, &format!("{p_path}.y"))?;
            x_values.push(x);
            y_values.push(y);
            points.push(ValidatedXyLinePoint { x, y });
        }
        match spec.interpolation {
            LineInterpolation::Linear => {}
            LineInterpolation::Smooth => {
                for (p_idx, pair) in points.windows(2).enumerate() {
                    if let [prev, next] = *pair {
                        if prev.x >= next.x {
                            return Err(F10Error::InvalidChart {
                                ast_path: format!("{points_path}[{}].x", p_idx + 1),
                                reason: format!(
                                    "xyLines `interpolation: \"smooth\"` requires strictly increasing `x` values per series (series[{s_idx}].points[{p_idx}].x = {} >= points[{}].x = {})",
                                    prev.x,
                                    p_idx + 1,
                                    next.x
                                ),
                            });
                        }
                        match spec.x_scale {
                            NumericScaleKind::Linear => {}
                            NumericScaleKind::Log10 => {
                                if prev.x.log10() >= next.x.log10() {
                                    return Err(F10Error::InvalidChart {
                                        ast_path: format!("{points_path}[{}].x", p_idx + 1),
                                        reason: format!(
                                            "xyLines `interpolation: \"smooth\"` with `xScale: \"log10\"` requires strictly increasing `log10(x)` per series (series[{s_idx}].points[{p_idx}].x = {} collapses with points[{}].x = {})",
                                            prev.x,
                                            p_idx + 1,
                                            next.x
                                        ),
                                    });
                                }
                            }
                        }
                    }
                }
            }
        }
        validate_marker_placement(s.marker, s.marker_placement, &s_path)?;
        let color =
            validate_optional_color_spec(s.color.as_deref(), active_theme, &s_path, "color")?;
        validated_series.push(ValidatedXyLineSeries {
            name: s.name.clone(),
            points,
            color,
            line_style: s.line_style,
            marker: s.marker,
            emphasis: s.emphasis,
            marker_placement: s.marker_placement,
        });
    }

    let x_axis_label = validate_optional_non_blank_text(
        spec.x_axis_label.as_deref(),
        "xAxisLabel",
        &format!("{spec_path}.xAxisLabel"),
    )?;
    let y_axis_label = validate_optional_non_blank_text(
        spec.y_axis_label.as_deref(),
        "yAxisLabel",
        &format!("{spec_path}.yAxisLabel"),
    )?;

    let x_value_fmt = validate_optional_value_fmt(
        spec.x_value_fmt.as_deref(),
        "xValueFmt",
        spec_path,
        |parsed| {
            for (s_idx, s) in validated_series.iter().enumerate() {
                for (p_idx, pt) in s.points.iter().enumerate() {
                    check_formatted_value(parsed.format(pt.x), "xValueFmt", || {
                        format!("{series_path}[{s_idx}].points[{p_idx}].x")
                    })?;
                }
            }
            Ok(())
        },
    )?;
    let y_value_fmt = validate_optional_value_fmt(
        spec.y_value_fmt.as_deref(),
        "yValueFmt",
        spec_path,
        |parsed| {
            for (s_idx, s) in validated_series.iter().enumerate() {
                for (p_idx, pt) in s.points.iter().enumerate() {
                    check_formatted_value(parsed.format(pt.y), "yValueFmt", || {
                        format!("{series_path}[{s_idx}].points[{p_idx}].y")
                    })?;
                }
            }
            Ok(())
        },
    )?;

    let chrome = validate_xy_chrome(
        XyChrome {
            x_axis: spec.x_axis,
            y_axis: spec.y_axis,
            gridlines: spec.gridlines,
            x_spine: spec.x_spine,
            y_spine: spec.y_spine,
            zero_baseline: spec.zero_baseline,
            tick_marks: spec.tick_marks,
            x_axis_position: spec.x_axis_position,
            tick_units: spec.tick_units,
        },
        spec_path,
    )?;

    let marks = validate_xy_marks(
        &spec.marks,
        spec.x_scale,
        spec.y_scale,
        spec_path,
        active_theme,
    )?;
    let (mark_x, mark_y) = collect_validated_xy_mark_values(&marks);

    validate_xy_scale_domain_modes(
        spec.x_scale,
        spec.x_domain_mode,
        spec.y_scale,
        spec.y_domain_mode,
        spec_path,
    )?;

    let effective_x_mode = spec.x_domain_mode.unwrap_or(ValueDomainMode::AutoFit);
    let effective_y_mode = spec.y_domain_mode.unwrap_or(ValueDomainMode::AutoFit);
    let x_lim = validate_xy_axis_limit(XyAxisLimitValidation {
        explicit_lim: spec.x_lim,
        lim_field: "xLim",
        domain_values: &x_values,
        mark_values: &mark_x,
        scale: spec.x_scale,
        domain_mode: effective_x_mode,
        pad_fraction: None,
        value_fmt: x_value_fmt.as_ref(),
        tick_units: chrome.tick_units,
        series_path: &series_path,
        spec_path,
    })?;
    let y_lim = validate_xy_axis_limit(XyAxisLimitValidation {
        explicit_lim: spec.y_lim,
        lim_field: "yLim",
        domain_values: &y_values,
        mark_values: &mark_y,
        scale: spec.y_scale,
        domain_mode: effective_y_mode,
        pad_fraction: None,
        value_fmt: y_value_fmt.as_ref(),
        tick_units: chrome.tick_units,
        series_path: &series_path,
        spec_path,
    })?;

    let legend_ncol = validate_legend_ncol(spec.legend_ncol, spec_path)?;

    Ok(ValidatedXyLines {
        series: validated_series,
        x_axis_label,
        y_axis_label,
        x_value_fmt,
        y_value_fmt,
        x_lim,
        y_lim,
        x_domain_mode: spec.x_domain_mode,
        y_domain_mode: spec.y_domain_mode,
        x_scale: spec.x_scale,
        y_scale: spec.y_scale,
        interpolation: spec.interpolation,
        end_labels: spec.end_labels,
        legend_loc: spec.legend_loc,
        legend_ncol,
        chrome,
        marks,
    })
}
