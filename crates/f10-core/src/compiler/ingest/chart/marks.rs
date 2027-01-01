//! Pass 1 validation for chart overlay marks (`ChartMarkSpec`).

use super::common::{
    ExplicitLimInputs, check_auto_domain_and_ticks, check_formatted_value, validate_explicit_lim,
    validate_finite_f64, validate_marker_placement, validate_multiline_non_blank_text,
    validate_non_blank_text, validate_optional_non_blank_text, validate_optional_value_fmt,
    validate_slot_index,
};
use super::{
    ValidatedBandMark, ValidatedBandSpan, ValidatedCalloutMark, ValidatedCategoryLineMark,
    ValidatedChartMark, ValidatedGrowthArrowMark, ValidatedLineOverlayAxis,
    ValidatedLineOverlayMark, ValidatedPointMarkerMark, ValidatedReferenceLineMark,
};
use crate::charts::{ChartOrientation, ValueDomainMode};
use crate::compiler::ingest::validate::{
    ActiveTheme, validate_optional_color_spec, validate_unit_interval,
};
use crate::error::F10Error;
use crate::format::ValueFormatSpec;
use crate::spec::{
    BandSpanSpec, ChartMarkSpec, LineOverlayAxisSpec, MarkLabelPlacement, TickUnitMode,
};

pub(super) fn validate_mark_label_and_placement(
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

fn validate_growth_arrow_series_index(
    raw: Option<u32>,
    clustered_series_count: Option<usize>,
    field_name: &str,
    mark_path: &str,
) -> Result<Option<usize>, F10Error> {
    let Some(raw_idx) = raw else {
        return Ok(None);
    };
    let Some(series_count) = clustered_series_count else {
        return Err(F10Error::InvalidChart {
            ast_path: format!("{mark_path}.{field_name}"),
            reason: format!(
                "growthArrow `{field_name}` is only supported on `groupedBars` and `groupedHorizontalBars`"
            ),
        });
    };
    validate_slot_index(raw_idx, series_count, "series", field_name, mark_path).map(Some)
}

pub(super) struct ChartMarksContext<'a> {
    pub(super) category_count: usize,
    pub(super) slot_field: &'a str,
    pub(super) orientation: ChartOrientation,
    pub(super) clustered_series_count: Option<usize>,
    pub(super) primary_value_fmt: Option<&'a ValueFormatSpec>,
    pub(super) tick_units: TickUnitMode,
    pub(super) spec_path: &'a str,
    pub(super) active_theme: ActiveTheme<'a>,
}

pub(super) fn validate_chart_marks(
    marks: &[ChartMarkSpec],
    ctx: ChartMarksContext<'_>,
) -> Result<Vec<ValidatedChartMark>, F10Error> {
    let ChartMarksContext {
        category_count,
        slot_field,
        orientation,
        clustered_series_count,
        primary_value_fmt,
        tick_units,
        spec_path,
        active_theme,
    } = ctx;
    let marks_path = format!("{spec_path}.marks");
    let mut out = Vec::with_capacity(marks.len());
    let mut has_secondary_line_overlay = false;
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
            ChartMarkSpec::CategoryLine(cl) => {
                let category_index = validate_slot_index(
                    cl.category_index,
                    category_count,
                    slot_field,
                    "categoryIndex",
                    &mark_path,
                )?;
                let (label, label_placement) = validate_mark_label_and_placement(
                    cl.label.as_deref(),
                    cl.label_placement,
                    "categoryLine",
                    &mark_path,
                )?;
                let color = validate_optional_color_spec(
                    cl.color.as_deref(),
                    active_theme,
                    &mark_path,
                    "color",
                )?;
                out.push(ValidatedChartMark::CategoryLine(
                    ValidatedCategoryLineMark {
                        category_index,
                        position: cl.position,
                        label,
                        label_placement,
                        color,
                        line_style: cl.line_style,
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
                        let start_index = validate_slot_index(
                            start_index,
                            category_count,
                            slot_field,
                            "startIndex",
                            &span_path,
                        )?;
                        let end_index = validate_slot_index(
                            end_index,
                            category_count,
                            slot_field,
                            "endIndex",
                            &span_path,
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
                let category_index = validate_slot_index(
                    pm.category_index,
                    category_count,
                    slot_field,
                    "categoryIndex",
                    &mark_path,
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
                let category_index = validate_slot_index(
                    co.category_index,
                    category_count,
                    slot_field,
                    "categoryIndex",
                    &mark_path,
                )?;
                let value = validate_finite_f64(co.value, &format!("{mark_path}.value"))?;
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
                out.push(ValidatedChartMark::Callout(ValidatedCalloutMark {
                    category_index,
                    value,
                    text: co.text.clone(),
                    color,
                    style: co.style,
                    leader_style: co.leader_style,
                    pointer: co.pointer,
                }));
            }
            ChartMarkSpec::GrowthArrow(ga) => {
                let start_index = validate_slot_index(
                    ga.start_index,
                    category_count,
                    slot_field,
                    "startIndex",
                    &mark_path,
                )?;
                let end_index = validate_slot_index(
                    ga.end_index,
                    category_count,
                    slot_field,
                    "endIndex",
                    &mark_path,
                )?;
                let start_series_index = validate_growth_arrow_series_index(
                    ga.start_series_index,
                    clustered_series_count,
                    "startSeriesIndex",
                    &mark_path,
                )?;
                let end_series_index = validate_growth_arrow_series_index(
                    ga.end_series_index,
                    clustered_series_count,
                    "endSeriesIndex",
                    &mark_path,
                )?;
                if start_index == end_index {
                    match (start_series_index, end_series_index) {
                        (Some(a), Some(b)) if a != b => {}
                        (None, None) => {
                            return Err(F10Error::InvalidChart {
                                ast_path: mark_path,
                                reason: format!(
                                    "growthArrow `startIndex` ({start_index}) must differ from `endIndex` ({end_index})"
                                ),
                            });
                        }
                        (Some(a), Some(b)) => {
                            return Err(F10Error::InvalidChart {
                                ast_path: mark_path,
                                reason: format!(
                                    "growthArrow `startSeriesIndex` ({a}) must differ from `endSeriesIndex` ({b}) when `startIndex` equals `endIndex` ({start_index})"
                                ),
                            });
                        }
                        (Some(_), None) | (None, Some(_)) => {
                            return Err(F10Error::InvalidChart {
                                ast_path: mark_path,
                                reason: format!(
                                    "growthArrow with equal `startIndex` and `endIndex` ({start_index}) requires both `startSeriesIndex` and `endSeriesIndex` with distinct values"
                                ),
                            });
                        }
                    }
                }
                let start_value =
                    validate_finite_f64(ga.start_value, &format!("{mark_path}.startValue"))?;
                let end_value =
                    validate_finite_f64(ga.end_value, &format!("{mark_path}.endValue"))?;
                validate_non_blank_text(
                    &ga.label,
                    "growthArrow label",
                    &format!("{mark_path}.label"),
                )?;
                let color = validate_optional_color_spec(
                    ga.color.as_deref(),
                    active_theme,
                    &mark_path,
                    "color",
                )?;
                out.push(ValidatedChartMark::GrowthArrow(ValidatedGrowthArrowMark {
                    start_index,
                    end_index,
                    start_series_index,
                    end_series_index,
                    start_value,
                    end_value,
                    label: ga.label.clone(),
                    color,
                    style: ga.style,
                }));
            }
            ChartMarkSpec::LineOverlay(lo) => {
                match orientation {
                    ChartOrientation::Vertical => {}
                    ChartOrientation::Horizontal => {
                        return Err(F10Error::InvalidChart {
                            ast_path: mark_path,
                            reason:
                                "lineOverlay marks are only supported on vertical chart presets"
                                    .to_owned(),
                        });
                    }
                }
                let values_path = format!("{mark_path}.values");
                if lo.values.len() != category_count {
                    return Err(F10Error::InvalidChart {
                        ast_path: values_path,
                        reason: format!(
                            "lineOverlay `values` length ({}) must match `{slot_field}` length ({category_count})",
                            lo.values.len(),
                        ),
                    });
                }
                let mut normalized_values = Vec::with_capacity(lo.values.len());
                let mut non_null_values = Vec::new();
                for (v_idx, opt_val) in lo.values.iter().enumerate() {
                    match opt_val {
                        Some(raw) => {
                            let val =
                                validate_finite_f64(*raw, &format!("{values_path}[{v_idx}]"))?;
                            normalized_values.push(Some(val));
                            non_null_values.push(val);
                        }
                        None => normalized_values.push(None),
                    }
                }
                if non_null_values.is_empty() {
                    return Err(F10Error::InvalidChart {
                        ast_path: values_path,
                        reason: "lineOverlay `values` must contain at least one non-null value"
                            .to_owned(),
                    });
                }

                let axis_path = format!("{mark_path}.axis");
                let axis = match &lo.axis {
                    LineOverlayAxisSpec::Primary {} => {
                        if let Some(parsed) = primary_value_fmt {
                            for (v_idx, opt_val) in normalized_values.iter().enumerate() {
                                if let Some(val) = opt_val {
                                    check_formatted_value(parsed.format(*val), "valueFmt", || {
                                        format!("{values_path}[{v_idx}]")
                                    })?;
                                }
                            }
                        }
                        ValidatedLineOverlayAxis::Primary
                    }
                    LineOverlayAxisSpec::Secondary {
                        axis_label,
                        value_fmt,
                        y_lim,
                        domain_mode,
                    } => {
                        if has_secondary_line_overlay {
                            return Err(F10Error::InvalidChart {
                                ast_path: axis_path,
                                reason:
                                    "at most one secondary `lineOverlay` mark is allowed per chart"
                                        .to_owned(),
                            });
                        }
                        has_secondary_line_overlay = true;
                        let validated_axis_label = validate_optional_non_blank_text(
                            axis_label.as_deref(),
                            "lineOverlay axisLabel",
                            &format!("{axis_path}.axisLabel"),
                        )?;
                        let validated_value_fmt = validate_optional_value_fmt(
                            value_fmt.as_deref(),
                            "valueFmt",
                            &axis_path,
                            |parsed| {
                                for (v_idx, opt_val) in normalized_values.iter().enumerate() {
                                    if let Some(val) = opt_val {
                                        check_formatted_value(
                                            parsed.format(*val),
                                            "valueFmt",
                                            || format!("{values_path}[{v_idx}]"),
                                        )?;
                                    }
                                }
                                Ok(())
                            },
                        )?;
                        let effective_domain_mode = domain_mode.unwrap_or(ValueDomainMode::AutoFit);
                        let validated_y_lim = match *y_lim {
                            Some(lim) => Some(validate_explicit_lim(ExplicitLimInputs {
                                lim,
                                lim_field: "yLim",
                                domain_values: &non_null_values,
                                scale: crate::spec::NumericScaleKind::Linear,
                                domain_mode: effective_domain_mode,
                                value_fmt: validated_value_fmt.as_ref(),
                                tick_units,
                                spec_path: &axis_path,
                            })?),
                            None => {
                                check_auto_domain_and_ticks(
                                    crate::spec::NumericScaleKind::Linear,
                                    &non_null_values,
                                    &[],
                                    effective_domain_mode,
                                    validated_value_fmt.as_ref(),
                                    tick_units,
                                )
                                .map_err(|reason| {
                                    F10Error::InvalidChart {
                                        ast_path: values_path.clone(),
                                        reason,
                                    }
                                })?;
                                None
                            }
                        };
                        ValidatedLineOverlayAxis::Secondary {
                            axis_label: validated_axis_label,
                            value_fmt: validated_value_fmt,
                            y_lim: validated_y_lim,
                            domain_mode: *domain_mode,
                        }
                    }
                };

                validate_marker_placement(lo.marker, lo.marker_placement, &mark_path)?;
                let label = validate_optional_non_blank_text(
                    lo.label.as_deref(),
                    "lineOverlay label",
                    &format!("{mark_path}.label"),
                )?;
                let color = validate_optional_color_spec(
                    lo.color.as_deref(),
                    active_theme,
                    &mark_path,
                    "color",
                )?;
                out.push(ValidatedChartMark::LineOverlay(ValidatedLineOverlayMark {
                    values: normalized_values,
                    axis,
                    label,
                    color,
                    line_style: lo.line_style,
                    marker: lo.marker,
                    emphasis: lo.emphasis,
                    marker_placement: lo.marker_placement,
                    interpolation: lo.interpolation,
                    show_values: lo.show_values,
                }));
            }
        }
    }
    Ok(out)
}

pub(super) fn has_validated_secondary_line_overlay(marks: &[ValidatedChartMark]) -> bool {
    marks.iter().any(|mark| match mark {
        ValidatedChartMark::LineOverlay(lo) => match lo.axis {
            ValidatedLineOverlayAxis::Primary => false,
            ValidatedLineOverlayAxis::Secondary { .. } => true,
        },
        ValidatedChartMark::ReferenceLine(_)
        | ValidatedChartMark::CategoryLine(_)
        | ValidatedChartMark::Band(_)
        | ValidatedChartMark::PointMarker(_)
        | ValidatedChartMark::Callout(_)
        | ValidatedChartMark::GrowthArrow(_) => false,
    })
}

pub(super) fn collect_validated_mark_values(marks: &[ValidatedChartMark]) -> Vec<f64> {
    let mut out = Vec::with_capacity(marks.len());
    for mark in marks {
        match mark {
            ValidatedChartMark::ReferenceLine(rl) => out.push(rl.value),
            ValidatedChartMark::CategoryLine(_) => {}
            ValidatedChartMark::Band(band) => match band.span {
                ValidatedBandSpan::Value { start, end } => {
                    out.push(start);
                    out.push(end);
                }
                ValidatedBandSpan::Category { .. } => {}
            },
            ValidatedChartMark::PointMarker(pm) => out.push(pm.value),
            ValidatedChartMark::Callout(co) => out.push(co.value),
            ValidatedChartMark::GrowthArrow(ga) => {
                out.push(ga.start_value);
                out.push(ga.end_value);
            }
            ValidatedChartMark::LineOverlay(lo) => match lo.axis {
                ValidatedLineOverlayAxis::Primary => {
                    out.extend(lo.values.iter().flatten().copied());
                }
                ValidatedLineOverlayAxis::Secondary { .. } => {}
            },
        }
    }
    out
}
