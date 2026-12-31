//! Pass 1 validation for polar (`pie` and `donut`) chart presets.

use std::num::NonZeroUsize;

use super::common::{
    check_formatted_value, validate_finite_f64, validate_legend_ncol,
    validate_multiline_non_blank_text, validate_optional_multiline_non_blank_text,
    validate_optional_non_blank_text, validate_optional_value_fmt,
};
use super::{ValidatedDonut, ValidatedPie, ValidatedPieSlice};
use crate::charts::polar::{
    MAX_DONUT_INNER_RADIUS_RATIO, MIN_DONUT_INNER_RADIUS_RATIO, PolarSliceAccumErrorKind,
    accumulate_polar_slices,
};
use crate::compiler::ingest::validate::{ActiveTheme, validate_optional_color_spec};
use crate::error::F10Error;
use crate::format::ValueFormatSpec;
use crate::spec::{DonutSpec, PieSliceSpec, PieSpec};

struct ValidatedPolarCommon {
    slices: Vec<ValidatedPieSlice>,
    value_fmt: Option<ValueFormatSpec>,
    percent_fmt: Option<ValueFormatSpec>,
    legend_ncol: Option<NonZeroUsize>,
}

fn validate_polar_common(
    preset_name: &'static str,
    raw_slices: &[PieSliceSpec],
    raw_value_fmt: Option<&str>,
    raw_percent_fmt: Option<&str>,
    raw_legend_ncol: Option<u32>,
    spec_path: &str,
    active_theme: ActiveTheme<'_>,
) -> Result<ValidatedPolarCommon, F10Error> {
    let slices_path = format!("{spec_path}.slices");
    if raw_slices.is_empty() {
        return Err(F10Error::InvalidChart {
            ast_path: slices_path,
            reason: format!("{preset_name} `slices` must not be empty"),
        });
    }

    let mut slices = Vec::with_capacity(raw_slices.len());
    let mut values = Vec::with_capacity(raw_slices.len());
    for (idx, slice) in raw_slices.iter().enumerate() {
        let slice_path = format!("{slices_path}[{idx}]");
        validate_multiline_non_blank_text(
            &slice.label,
            "slice label",
            &format!("{slice_path}.label"),
        )?;
        let val_path = format!("{slice_path}.value");
        let value = validate_finite_f64(slice.value, &val_path)?;
        if value <= 0.0 {
            return Err(F10Error::InvalidChart {
                ast_path: val_path,
                reason: format!(
                    "{preset_name} slice `value` ({value}) must be strictly greater than 0"
                ),
            });
        }
        let color = validate_optional_color_spec(
            slice.color.as_deref(),
            active_theme,
            &slice_path,
            "color",
        )?;
        values.push(value);
        slices.push(ValidatedPieSlice {
            label: slice.label.clone(),
            value,
            color,
        });
    }

    let accum = accumulate_polar_slices(&values).map_err(|err| {
        let val_path = format!("{slices_path}[{}].value", err.slice_idx);
        let reason = match err.kind {
            PolarSliceAccumErrorKind::SumOverflow => format!(
                "{preset_name} cumulative slice sum at slice {} overflows finite f64 range",
                err.slice_idx
            ),
            PolarSliceAccumErrorKind::ShareUnderflow => format!(
                "{preset_name} slice {} share underflows to 0 relative to total",
                err.slice_idx
            ),
            PolarSliceAccumErrorKind::SweepUnderflow => format!(
                "{preset_name} slice {} angular sweep underflows minimum representable arc",
                err.slice_idx
            ),
        };
        F10Error::InvalidChart {
            ast_path: val_path,
            reason,
        }
    })?;

    let value_fmt = validate_optional_value_fmt(raw_value_fmt, "valueFmt", spec_path, |parsed| {
        for (idx, slice) in slices.iter().enumerate() {
            check_formatted_value(parsed.format(slice.value), "valueFmt", || {
                format!("{slices_path}[{idx}].value")
            })?;
        }
        Ok(())
    })?;

    let percent_fmt =
        validate_optional_value_fmt(raw_percent_fmt, "percentFmt", spec_path, |parsed| {
            for (idx, &share) in accum.shares.iter().enumerate() {
                check_formatted_value(parsed.format(share), "percentFmt", || {
                    format!("{slices_path}[{idx}].value")
                })?;
            }
            Ok(())
        })?;

    let legend_ncol = validate_legend_ncol(raw_legend_ncol, spec_path)?;

    Ok(ValidatedPolarCommon {
        slices,
        value_fmt,
        percent_fmt,
        legend_ncol,
    })
}

pub(super) fn validate_pie(
    spec: &PieSpec,
    spec_path: &str,
    active_theme: ActiveTheme<'_>,
) -> Result<ValidatedPie, F10Error> {
    let common = validate_polar_common(
        "pie",
        &spec.slices,
        spec.value_fmt.as_deref(),
        spec.percent_fmt.as_deref(),
        spec.legend_ncol,
        spec_path,
        active_theme,
    )?;

    Ok(ValidatedPie {
        slices: common.slices,
        value_fmt: common.value_fmt,
        percent_fmt: common.percent_fmt,
        slice_labels: spec.slice_labels,
        label_placement: spec.label_placement,
        legend_loc: spec.legend_loc,
        legend_ncol: common.legend_ncol,
    })
}

pub(super) fn validate_donut(
    spec: &DonutSpec,
    spec_path: &str,
    active_theme: ActiveTheme<'_>,
) -> Result<ValidatedDonut, F10Error> {
    let common = validate_polar_common(
        "donut",
        &spec.slices,
        spec.value_fmt.as_deref(),
        spec.percent_fmt.as_deref(),
        spec.legend_ncol,
        spec_path,
        active_theme,
    )?;

    let inner_radius_ratio = match spec.inner_radius_ratio {
        Some(raw) => {
            let ratio_path = format!("{spec_path}.innerRadiusRatio");
            if !raw.is_finite() {
                return Err(F10Error::InvalidValue {
                    ast_path: ratio_path,
                    reason: format!("value ({raw}) must be finite"),
                });
            }
            if !(MIN_DONUT_INNER_RADIUS_RATIO..=MAX_DONUT_INNER_RADIUS_RATIO).contains(&raw) {
                return Err(F10Error::InvalidValue {
                    ast_path: ratio_path,
                    reason: format!(
                        "donut `innerRadiusRatio` ({raw}) must be within {MIN_DONUT_INNER_RADIUS_RATIO}..={MAX_DONUT_INNER_RADIUS_RATIO}"
                    ),
                });
            }
            Some(raw)
        }
        None => None,
    };

    let center_value = validate_optional_non_blank_text(
        spec.center_value.as_deref(),
        "centerValue",
        &format!("{spec_path}.centerValue"),
    )?;
    let center_label = validate_optional_multiline_non_blank_text(
        spec.center_label.as_deref(),
        "centerLabel",
        &format!("{spec_path}.centerLabel"),
    )?;

    Ok(ValidatedDonut {
        slices: common.slices,
        inner_radius_ratio,
        center_value,
        center_label,
        value_fmt: common.value_fmt,
        percent_fmt: common.percent_fmt,
        slice_labels: spec.slice_labels,
        label_placement: spec.label_placement,
        legend_loc: spec.legend_loc,
        legend_ncol: common.legend_ncol,
    })
}
