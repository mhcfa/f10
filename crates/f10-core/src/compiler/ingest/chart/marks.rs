//! Pass 1 validation for chart overlay marks (`ChartMarkSpec`).

use super::common::{
    validate_finite_f64, validate_non_blank_text, validate_optional_color_spec,
    validate_optional_non_blank_text, validate_slot_index,
};
use super::{
    ValidatedBandMark, ValidatedBandSpan, ValidatedCalloutMark, ValidatedChartMark,
    ValidatedGrowthArrowMark, ValidatedPointMarkerMark, ValidatedReferenceLineMark,
};
use crate::compiler::ingest::validate::{ActiveTheme, validate_unit_interval};
use crate::error::F10Error;
use crate::spec::{BandSpanSpec, ChartMarkSpec, MarkLabelPlacement};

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

pub(super) fn validate_chart_marks(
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
                if start_index == end_index {
                    return Err(F10Error::InvalidChart {
                        ast_path: mark_path,
                        reason: format!(
                            "growthArrow `startIndex` ({start_index}) must differ from `endIndex` ({end_index})"
                        ),
                    });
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
                    start_value,
                    end_value,
                    label: ga.label.clone(),
                    color,
                }));
            }
        }
    }
    Ok(out)
}

pub(super) fn collect_validated_mark_values(marks: &[ValidatedChartMark]) -> Vec<f64> {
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
            ValidatedChartMark::GrowthArrow(ga) => {
                out.push(ga.start_value);
                out.push(ga.end_value);
            }
        }
    }
    out
}
