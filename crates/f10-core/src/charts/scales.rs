//! `f64` Cartesian linear/log10/band scales, nice-domain snapping, and step-aware tick formatting.

use crate::charts::scene::{ChartAxisBounds, ChartError, pt_from_f64, pt_non_neg_from_f64};
use crate::format::{
    FormatError, ValueFormatSpec, format_fixed_grouped, format_number,
    format_scientific_at_decimals,
};
use crate::geometry::{Pt, normalize_f64_zero};
use crate::spec::{NumericScaleKind, TickUnitMode};

/// Maximum fixed decimal places emitted by linear auto tick formatting before switching to
/// compact scientific notation.
pub(crate) const MAX_AUTO_FIXED_DECIMALS: u16 = 16;

/// Canonical automatic tick/sample formatting policy for a `NiceLinearDomain`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinearAutoFormat {
    Fixed { decimals: u8 },
    Scientific { decimals: u16 },
}

impl LinearAutoFormat {
    pub(crate) fn from_raw_decimals(raw: i32) -> Self {
        if raw <= 0 {
            Self::Fixed { decimals: 0 }
        } else if raw <= i32::from(MAX_AUTO_FIXED_DECIMALS) {
            Self::Fixed {
                decimals: raw as u8,
            }
        } else {
            Self::Scientific {
                decimals: raw.min(i32::from(u16::MAX)) as u16,
            }
        }
    }

    pub(crate) fn format_value(self, value: f64) -> Result<String, FormatError> {
        match self {
            Self::Fixed { decimals } => format_fixed_grouped(value, usize::from(decimals)),
            Self::Scientific { decimals } => {
                format_scientific_at_decimals(value, usize::from(decimals))
            }
        }
    }
}

/// Largest power-of-ten exponent representable finitely in IEEE-754 `f64`.
const MAX_DECIMAL_EXP: i32 = 308;

/// Smallest normal decade exponent emitted on `log10` axes (`1e-307 > f64::MIN_POSITIVE`).
const MIN_LOG10_EXP: i32 = -307;

/// Largest normal decade exponent emitted on `log10` axes (`1e308 < f64::MAX`).
const MAX_LOG10_EXP: i32 = 308;

/// Smallest `{1, 2, 5} * 10^k` ladder index (`3 * MIN_LOG10_EXP` -> `1e-307`).
const MIN_125_IDX: i32 = 3 * MIN_LOG10_EXP;

/// Largest `{1, 2, 5} * 10^k` ladder index (`3 * MAX_LOG10_EXP` -> `1e308`).
const MAX_125_IDX: i32 = 3 * MAX_LOG10_EXP;

/// Maximum decade span for generating log10 minor tick candidates.
const MAX_LOG_MINOR_DECADES: i64 = 40;

const LADDER_125_DIGITS: [u8; 3] = [1, 2, 5];

/// Relative tolerance guarding `log10` / ratio boundary drift at exact nice multiples.
const NICE_BOUNDARY_REL_TOL: f64 = 1e-12;

/// Resolved nice linear axis domain, step size, uniform auto format, and tick positions.
#[derive(Debug, Clone, PartialEq)]
pub struct NiceLinearDomain {
    pub min: f64,
    pub max: f64,
    pub step: f64,
    pub auto_format: LinearAutoFormat,
    pub ticks: Vec<f64>,
}

impl NiceLinearDomain {
    /// Converts this resolved domain's `[min, max]` interval into validated `ChartAxisBounds`.
    pub(crate) fn bounds(&self) -> Result<ChartAxisBounds, ChartError> {
        ChartAxisBounds::new(self.min, self.max)
    }
}

/// Major tick spacing regime selected for a `NiceLog10Domain`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogTickSpacing {
    SubDecade125,
    Decade { stride: u32 },
    NarrowLinearFallback,
}

/// Resolved `log10` axis domain with strictly positive normal major ticks and open-interval
/// minor tick candidates.
#[derive(Debug, Clone, PartialEq)]
pub struct NiceLog10Domain {
    pub min: f64,
    pub max: f64,
    pub ticks: Vec<f64>,
    pub minor_ticks: Vec<f64>,
    pub spacing: LogTickSpacing,
}

impl NiceLog10Domain {
    /// Converts this resolved domain's `[min, max]` interval into validated `ChartAxisBounds`.
    pub(crate) fn bounds(&self) -> Result<ChartAxisBounds, ChartError> {
        ChartAxisBounds::new(self.min, self.max)
    }
}

/// Closed resolved numeric axis domain across linear and `log10` scales.
#[derive(Debug, Clone, PartialEq)]
pub enum NiceAxisDomain {
    Linear(NiceLinearDomain),
    Log10(NiceLog10Domain),
}

impl NiceAxisDomain {
    pub const fn min(&self) -> f64 {
        match self {
            Self::Linear(d) => d.min,
            Self::Log10(d) => d.min,
        }
    }

    pub const fn max(&self) -> f64 {
        match self {
            Self::Linear(d) => d.max,
            Self::Log10(d) => d.max,
        }
    }

    pub fn ticks(&self) -> &[f64] {
        match self {
            Self::Linear(d) => &d.ticks,
            Self::Log10(d) => &d.ticks,
        }
    }

    /// Converts this resolved domain's `[min, max]` interval into validated `ChartAxisBounds`.
    pub(crate) fn bounds(&self) -> Result<ChartAxisBounds, ChartError> {
        match self {
            Self::Linear(d) => d.bounds(),
            Self::Log10(d) => d.bounds(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum NiceMantissa {
    One,
    Two,
    TwoPointFive,
    Five,
}

impl NiceMantissa {
    const ALL: [Self; 4] = [Self::One, Self::Two, Self::TwoPointFive, Self::Five];

    const fn value(self) -> f64 {
        match self {
            Self::One => 1.0,
            Self::Two => 2.0,
            Self::TwoPointFive => 2.5,
            Self::Five => 5.0,
        }
    }

    const fn next(self, exp: i32) -> (Self, i32) {
        match self {
            Self::One => (Self::Two, exp),
            Self::Two => (Self::TwoPointFive, exp),
            Self::TwoPointFive => (Self::Five, exp),
            Self::Five => (Self::One, exp.saturating_add(1)),
        }
    }

    const fn prev(self, exp: i32) -> (Self, i32) {
        match self {
            Self::One => (Self::Five, exp.saturating_sub(1)),
            Self::Two => (Self::One, exp),
            Self::TwoPointFive => (Self::Two, exp),
            Self::Five => (Self::TwoPointFive, exp),
        }
    }

    fn auto_format(self, exp: i32) -> LinearAutoFormat {
        let raw = match self {
            Self::TwoPointFive => 1_i32.saturating_sub(exp),
            Self::One | Self::Two | Self::Five => 0_i32.saturating_sub(exp),
        };
        LinearAutoFormat::from_raw_decimals(raw)
    }

    /// Largest integer index magnitude keeping `|idx| * mantissa_int_factor <= 2^53`
    /// and `|idx| <= 2^52`, so `idx ± 1` and `idx * mantissa.value()` stay exact in `f64`.
    const fn max_exact_index(self) -> f64 {
        match self {
            Self::One | Self::Two => 4_503_599_627_370_496.0,
            Self::TwoPointFive | Self::Five => 1_801_439_850_948_198.0,
        }
    }
}

/// Computes an enclosing, idempotent nice linear domain with `step in {1, 2, 2.5, 5} * 10^k`
/// and `2 <= ticks.len() <= max_ticks`.
pub fn compute_nice_linear_domain(
    min_val: f64,
    max_val: f64,
    max_ticks: usize,
) -> Result<NiceLinearDomain, ChartError> {
    let (domain, _, _) = compute_nice_linear_domain_with_step(min_val, max_val, max_ticks)?;
    Ok(domain)
}

/// Computes interior axis ticks strictly within explicit limits `[min_val, max_val]`.
///
/// Filters nice ticks inside `[min_val, max_val]`, stepping down one nice step if fewer than 2
/// ticks fall inside, or falling back to `[min_val, max_val]` if still under 2 (or exceeding
/// `max_ticks`).
pub fn compute_explicit_linear_ticks(
    min_val: f64,
    max_val: f64,
    max_ticks: usize,
) -> Result<NiceLinearDomain, ChartError> {
    validate_max_ticks(max_ticks)?;
    validate_finite_f64("min_val", min_val)?;
    validate_finite_f64("max_val", max_val)?;
    let lo = normalize_f64_zero(min_val);
    let hi = normalize_f64_zero(max_val);
    if lo >= hi {
        return Err(ChartError::InvalidInput {
            field: "explicit_lim",
            message: format!("min ({lo}) must be strictly less than max ({hi})"),
        });
    }
    let span = hi - lo;
    if !span.is_finite() {
        return Err(ChartError::InvalidInput {
            field: "explicit_lim",
            message: "domain span overflows finite f64 range".to_owned(),
        });
    }

    let (nice, mantissa, exp) = compute_nice_linear_domain_with_step(lo, hi, max_ticks)?;
    let interior: Vec<f64> = nice
        .ticks
        .iter()
        .copied()
        .filter(|&t| t >= lo && t <= hi)
        .collect();
    if interior.len() >= 2 && interior.len() <= max_ticks {
        return Ok(NiceLinearDomain {
            min: lo,
            max: hi,
            step: nice.step,
            auto_format: nice.auto_format,
            ticks: interior,
        });
    }

    // Fewer than 2 ticks fell inside [lo, hi]: try stepping down one nice step.
    let (down_m, down_exp) = mantissa.prev(exp);
    if let Ok(down_ticks) = interior_ticks_for_step(lo, hi, down_m, down_exp, max_ticks)
        && down_ticks.len() >= 2
        && down_ticks.len() <= max_ticks
    {
        let step = scale_tick(1.0, down_m, down_exp)?;
        return Ok(NiceLinearDomain {
            min: lo,
            max: hi,
            step,
            auto_format: down_m.auto_format(down_exp),
            ticks: down_ticks,
        });
    }

    Ok(NiceLinearDomain {
        min: lo,
        max: hi,
        step: span,
        auto_format: fallback_endpoint_auto_format(lo, hi),
        ticks: vec![lo, hi],
    })
}

/// Formats every tick in `domain` with either an explicit `ValueFormatSpec` or uniform
/// `domain.auto_format` precision, repeating unit affixes on every tick.
#[cfg(test)]
pub fn format_ticks(
    domain: &NiceLinearDomain,
    value_fmt: Option<&ValueFormatSpec>,
) -> Result<Vec<String>, ChartError> {
    format_ticks_with_mode(domain, value_fmt, TickUnitMode::All)
}

/// Formats every tick in `domain` according to `tick_units`: `All` repeats full affixes on every
/// tick, whereas `TopOnly` applies full affixes strictly to `domain.ticks.last()` and bare values
/// to all earlier ticks (identical to `All` when `value_fmt` is `None`).
pub fn format_ticks_with_mode(
    domain: &NiceLinearDomain,
    value_fmt: Option<&ValueFormatSpec>,
    tick_units: TickUnitMode,
) -> Result<Vec<String>, ChartError> {
    let mut formatted = Vec::with_capacity(domain.ticks.len());
    match value_fmt {
        Some(spec) => {
            let last_idx = domain.ticks.len().saturating_sub(1);
            for (idx, &tick) in domain.ticks.iter().enumerate() {
                let text = match tick_units {
                    TickUnitMode::All => spec.format(tick)?,
                    TickUnitMode::TopOnly => {
                        if idx == last_idx {
                            spec.format(tick)?
                        } else {
                            spec.format_bare(tick)?
                        }
                    }
                };
                formatted.push(text);
            }
        }
        None => {
            for &tick in &domain.ticks {
                formatted.push(domain.auto_format.format_value(tick)?);
            }
        }
    }
    Ok(formatted)
}

/// Formats every tick in `domain` according to `tick_units`.
///
/// `NiceAxisDomain::Linear` delegates directly to `format_ticks_with_mode`.
/// `NiceAxisDomain::Log10` applies explicit `value_fmt` across ticks (honoring `TopOnly` on
/// `ticks.last()`) and formats `value_fmt == None` ticks individually via `format_number(tick, None)`.
pub fn format_axis_ticks_with_mode(
    domain: &NiceAxisDomain,
    value_fmt: Option<&ValueFormatSpec>,
    tick_units: TickUnitMode,
) -> Result<Vec<String>, ChartError> {
    match domain {
        NiceAxisDomain::Linear(linear) => format_ticks_with_mode(linear, value_fmt, tick_units),
        NiceAxisDomain::Log10(log) => {
            let mut formatted = Vec::with_capacity(log.ticks.len());
            match value_fmt {
                Some(spec) => {
                    let last_idx = log.ticks.len().saturating_sub(1);
                    for (idx, &tick) in log.ticks.iter().enumerate() {
                        let text = match tick_units {
                            TickUnitMode::All => spec.format(tick)?,
                            TickUnitMode::TopOnly => {
                                if idx == last_idx {
                                    spec.format(tick)?
                                } else {
                                    spec.format_bare(tick)?
                                }
                            }
                        };
                        formatted.push(text);
                    }
                }
                None => {
                    for &tick in &log.ticks {
                        formatted.push(format_number(tick, None)?);
                    }
                }
            }
            Ok(formatted)
        }
    }
}

/// Transforms a finite data value into linear screen-proportional axis coordinates.
///
/// For `Linear`, normalizes `-0.0` to `0.0`. For `Log10`, rejects non-positive (`<= 0.0`) values
/// and returns `-0.0`-normalized `value.log10()`.
pub(crate) fn transform_axis_value(
    kind: NumericScaleKind,
    field: &'static str,
    value: f64,
) -> Result<f64, ChartError> {
    validate_finite_f64(field, value)?;
    let v = normalize_f64_zero(value);
    match kind {
        NumericScaleKind::Linear => Ok(v),
        NumericScaleKind::Log10 => {
            if v <= 0.0 {
                return Err(ChartError::InvalidInput {
                    field,
                    message: format!(
                        "log10 scale requires strictly positive finite values (got {v})"
                    ),
                });
            }
            let logged = v.log10();
            if !logged.is_finite() {
                return Err(ChartError::InvalidInput {
                    field,
                    message: format!("log10({v}) is not finite"),
                });
            }
            Ok(normalize_f64_zero(logged))
        }
    }
}

/// Computes an enclosing, idempotent nice base-10 logarithmic domain with `2 <= ticks.len() <= max_ticks`
/// over `{1, 2, 5} * 10^k` or zero-aligned `10^(stride * m)` normal ticks in `[1e-307, 1e308]`.
pub fn compute_nice_log10_domain(
    min_val: f64,
    max_val: f64,
    max_ticks: usize,
) -> Result<NiceLog10Domain, ChartError> {
    validate_max_ticks(max_ticks)?;
    validate_finite_f64("min_val", min_val)?;
    validate_finite_f64("max_val", max_val)?;
    let raw_lo = normalize_f64_zero(min_val);
    let raw_hi = normalize_f64_zero(max_val);
    if raw_lo <= 0.0 || raw_hi <= 0.0 {
        return Err(ChartError::InvalidInput {
            field: "domain",
            message: format!(
                "log10 domain values must be strictly positive (got [{raw_lo}, {raw_hi}])"
            ),
        });
    }
    if raw_lo > raw_hi {
        return Err(ChartError::InvalidInput {
            field: "domain",
            message: format!("min ({raw_lo}) must be <= max ({raw_hi})"),
        });
    }

    let mut lo = raw_lo;
    let mut hi = raw_hi;
    if lo == hi || lo.log10() >= hi.log10() {
        let factor = 10.0_f64.powf(0.1);
        lo /= factor;
        hi *= factor;
        if !lo.is_finite() || !hi.is_finite() || lo <= 0.0 || lo >= hi || lo.log10() >= hi.log10() {
            return Err(ChartError::InvalidInput {
                field: "domain",
                message: "degenerate log10 domain cannot expand finitely".to_owned(),
            });
        }
    }

    // 1. Try the `{1, 2, 5} * 10^k` sub-decade ladder.
    if let (Some(i_lo), Some(i_hi)) = (floor_125_idx_in_range(lo), ceil_125_idx_in_range(hi))
        && i_hi > i_lo
    {
        let count_i64 = i64::from(i_hi) - i64::from(i_lo) + 1;
        if let Ok(count) = usize::try_from(count_i64)
            && (2..=max_ticks).contains(&count)
        {
            let mut ticks = Vec::with_capacity(count);
            for idx in i_lo..=i_hi {
                let Some(val) = ladder_125_value(idx) else {
                    return Err(ChartError::InvalidInput {
                        field: "domain",
                        message: "log10 1-2-5 tick exceeded normal f64 range".to_owned(),
                    });
                };
                ticks.push(val);
            }
            if let (Some(&d_min), Some(&d_max)) = (ticks.first(), ticks.last())
                && d_min <= raw_lo
                && d_max >= raw_hi
                && d_min.log10() < d_max.log10()
            {
                let minor_ticks =
                    compute_log10_minor_ticks(d_min, d_max, &ticks, LogTickSpacing::SubDecade125);
                return Ok(NiceLog10Domain {
                    min: d_min,
                    max: d_max,
                    ticks,
                    minor_ticks,
                    spacing: LogTickSpacing::SubDecade125,
                });
            }
        }
    }

    // 2. Fall back to enclosing powers of ten (`10^(stride * m)`).
    let Some(k_lo) = floor_decade_exp_in_range(lo) else {
        return Err(ChartError::InvalidInput {
            field: "domain",
            message: "log10 lower bound falls below minimum normal decade 1e-307".to_owned(),
        });
    };
    let Some(k_hi) = ceil_decade_exp_in_range(hi) else {
        return Err(ChartError::InvalidInput {
            field: "domain",
            message: "log10 upper bound exceeds maximum normal decade 1e308".to_owned(),
        });
    };

    if max_ticks == 2 && k_lo < 0 && k_hi > 0 {
        let half_k = (-i64::from(k_lo)).max(i64::from(k_hi));
        if -half_k < i64::from(MIN_LOG10_EXP) || half_k > i64::from(MAX_LOG10_EXP) {
            return Err(ChartError::InvalidInput {
                field: "domain",
                message: "symmetric two-tick log10 domain exceeds normal decade bounds".to_owned(),
            });
        }
        let half_k_i32 = half_k as i32;
        let (Some(d_min), Some(d_max)) = (pow10_decade(-half_k_i32), pow10_decade(half_k_i32))
        else {
            return Err(ChartError::InvalidInput {
                field: "domain",
                message: "symmetric two-tick log10 endpoints exceeded normal f64 range".to_owned(),
            });
        };
        if d_min <= raw_lo && d_max >= raw_hi && d_min.log10() < d_max.log10() {
            let spacing = LogTickSpacing::Decade {
                stride: (2 * half_k) as u32,
            };
            let ticks = vec![d_min, d_max];
            let minor_ticks = compute_log10_minor_ticks(d_min, d_max, &ticks, spacing);
            return Ok(NiceLog10Domain {
                min: d_min,
                max: d_max,
                ticks,
                minor_ticks,
                spacing,
            });
        }
        return Err(ChartError::InvalidInput {
            field: "domain",
            message: "symmetric two-tick log10 domain failed enclosure check".to_owned(),
        });
    }

    let max_intervals = (max_ticks - 1) as i64;
    let max_stride = i64::from(MAX_LOG10_EXP) - i64::from(MIN_LOG10_EXP) + 1;
    let min_exp_i64 = i64::from(MIN_LOG10_EXP);
    let max_exp_i64 = i64::from(MAX_LOG10_EXP);

    for stride in 1..=max_stride {
        let m_lo = floor_div_euclid_i64(i64::from(k_lo), stride);
        let m_hi = ceil_div_euclid_i64(i64::from(k_hi), stride);
        let intervals = m_hi - m_lo;
        if intervals < 1 || intervals > max_intervals {
            continue;
        }
        let exp_lo = m_lo * stride;
        let exp_hi = m_hi * stride;
        if exp_lo < min_exp_i64 || exp_hi > max_exp_i64 {
            continue;
        }
        let count = (intervals + 1) as usize;
        let mut ticks = Vec::with_capacity(count);
        let mut all_valid = true;
        for step in 0..=intervals {
            let exp = (exp_lo + step * stride) as i32;
            let Some(val) = pow10_decade(exp) else {
                all_valid = false;
                break;
            };
            ticks.push(val);
        }
        if !all_valid {
            continue;
        }
        if let (Some(&d_min), Some(&d_max)) = (ticks.first(), ticks.last())
            && d_min <= raw_lo
            && d_max >= raw_hi
            && d_min.log10() < d_max.log10()
        {
            let spacing = LogTickSpacing::Decade {
                stride: stride as u32,
            };
            let minor_ticks = compute_log10_minor_ticks(d_min, d_max, &ticks, spacing);
            return Ok(NiceLog10Domain {
                min: d_min,
                max: d_max,
                ticks,
                minor_ticks,
                spacing,
            });
        }
    }

    Err(ChartError::InvalidInput {
        field: "domain",
        message: "no valid normal log10 decade stride encloses domain within max_ticks".to_owned(),
    })
}

/// Computes interior axis ticks strictly within explicit positive limits `[min_val, max_val]`
/// on a `log10` axis (`2 <= ticks.len() <= max_ticks`), falling back to nice linear ticks on
/// narrow sub-decade intervals containing fewer than 2 `{1, 2, 5} * 10^k` ticks.
pub fn compute_explicit_log10_ticks(
    min_val: f64,
    max_val: f64,
    max_ticks: usize,
) -> Result<NiceLog10Domain, ChartError> {
    validate_max_ticks(max_ticks)?;
    validate_finite_f64("min_val", min_val)?;
    validate_finite_f64("max_val", max_val)?;
    let lo = normalize_f64_zero(min_val);
    let hi = normalize_f64_zero(max_val);
    if lo <= 0.0 || hi <= 0.0 {
        return Err(ChartError::InvalidInput {
            field: "explicit_lim",
            message: format!("log10 explicit limits must be strictly positive (got [{lo}, {hi}])"),
        });
    }
    if lo >= hi || lo.log10() >= hi.log10() {
        return Err(ChartError::InvalidInput {
            field: "explicit_lim",
            message: format!("min ({lo}) must have strictly smaller log10 than max ({hi})"),
        });
    }
    if !(hi - lo).is_finite() {
        return Err(ChartError::InvalidInput {
            field: "explicit_lim",
            message: "domain span overflows finite f64 range".to_owned(),
        });
    }

    // 1. Interior `{1, 2, 5} * 10^k` ticks.
    if let (Some(i_first), Some(i_last)) = (ceil_125_idx_in_range(lo), floor_125_idx_in_range(hi))
        && i_last >= i_first
    {
        let count_i64 = i64::from(i_last) - i64::from(i_first) + 1;
        if let Ok(count) = usize::try_from(count_i64)
            && (2..=max_ticks).contains(&count)
        {
            let mut ticks = Vec::with_capacity(count);
            for idx in i_first..=i_last {
                let Some(val) = ladder_125_value(idx) else {
                    return Err(ChartError::InvalidInput {
                        field: "explicit_lim",
                        message: "log10 1-2-5 tick exceeded normal f64 range".to_owned(),
                    });
                };
                ticks.push(val);
            }
            let minor_ticks =
                compute_log10_minor_ticks(lo, hi, &ticks, LogTickSpacing::SubDecade125);
            return Ok(NiceLog10Domain {
                min: lo,
                max: hi,
                ticks,
                minor_ticks,
                spacing: LogTickSpacing::SubDecade125,
            });
        }
    }

    // 2. Interior decade ticks (`10^(stride * m)` zero-aligned, with `k_first`-anchored fallback).
    if let (Some(k_first), Some(k_last)) =
        (ceil_decade_exp_in_range(lo), floor_decade_exp_in_range(hi))
        && k_last > k_first
    {
        let span_k = i64::from(k_last) - i64::from(k_first);
        for stride in 1..=span_k {
            let m_first = ceil_div_euclid_i64(i64::from(k_first), stride);
            let m_last = floor_div_euclid_i64(i64::from(k_last), stride);
            if m_last < m_first {
                continue;
            }
            let count_i64 = m_last - m_first + 1;
            if let Ok(count) = usize::try_from(count_i64)
                && (2..=max_ticks).contains(&count)
            {
                let mut ticks = Vec::with_capacity(count);
                for m in m_first..=m_last {
                    let exp = (m * stride) as i32;
                    let Some(val) = pow10_decade(exp) else {
                        return Err(ChartError::InvalidInput {
                            field: "explicit_lim",
                            message: "log10 decade tick exceeded normal f64 range".to_owned(),
                        });
                    };
                    ticks.push(val);
                }
                let spacing = LogTickSpacing::Decade {
                    stride: stride as u32,
                };
                let minor_ticks = compute_log10_minor_ticks(lo, hi, &ticks, spacing);
                return Ok(NiceLog10Domain {
                    min: lo,
                    max: hi,
                    ticks,
                    minor_ticks,
                    spacing,
                });
            }
        }

        // Zero-aligned strides skipped past `2..=max_ticks` (e.g. `max_ticks == 2` and
        // `k_last - k_first == 2` with odd `k_first`): emit `k_first`-anchored decade ticks.
        let stride = ceil_div_euclid_i64(span_k, (max_ticks - 1) as i64).max(1);
        let mut ticks = Vec::with_capacity(max_ticks);
        let mut exp = i64::from(k_first);
        let k_last_i64 = i64::from(k_last);
        while exp <= k_last_i64 {
            let Some(val) = pow10_decade(exp as i32) else {
                return Err(ChartError::InvalidInput {
                    field: "explicit_lim",
                    message: "anchored log10 decade tick exceeded normal f64 range".to_owned(),
                });
            };
            ticks.push(val);
            exp += stride;
        }
        let spacing = LogTickSpacing::Decade {
            stride: stride as u32,
        };
        let minor_ticks = compute_log10_minor_ticks(lo, hi, &ticks, spacing);
        return Ok(NiceLog10Domain {
            min: lo,
            max: hi,
            ticks,
            minor_ticks,
            spacing,
        });
    }

    // 3. Narrow sub-decade fallback (`< 2` `{1, 2, 5} * 10^k` ticks inside `[lo, hi]`).
    let linear = compute_explicit_linear_ticks(lo, hi, max_ticks)?;
    Ok(NiceLog10Domain {
        min: lo,
        max: hi,
        ticks: linear.ticks,
        minor_ticks: Vec::new(),
        spacing: LogTickSpacing::NarrowLinearFallback,
    })
}

/// Linear mapping from an `f64` data domain `(min, max)` to a `Pt` visual range `(r0, r1)`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LinearScale {
    bounds: ChartAxisBounds,
    range: (Pt, Pt),
}

impl LinearScale {
    /// Constructs a `LinearScale`, rejecting non-finite or non-increasing domains.
    pub fn new(domain: (f64, f64), range: (Pt, Pt)) -> Result<Self, ChartError> {
        let bounds = ChartAxisBounds::new(domain.0, domain.1)?;
        Ok(Self { bounds, range })
    }

    pub const fn domain(&self) -> (f64, f64) {
        (self.bounds.min(), self.bounds.max())
    }

    #[cfg(test)]
    pub(crate) const fn range(&self) -> (Pt, Pt) {
        self.range
    }

    /// Maps a finite data value into range coordinates in `f64` precision, normalizing `-0.0`.
    pub fn map(&self, value: f64) -> Result<Pt, ChartError> {
        validate_finite_f64("value", value)?;
        let d_min = self.bounds.min();
        let d_max = self.bounds.max();
        let span = d_max - d_min;
        let t = (value - d_min) / span;
        let r0 = f64::from(self.range.0.get());
        let r1 = f64::from(self.range.1.get());
        let mapped = r0 + t * (r1 - r0);
        pt_from_f64("mapped", mapped)
    }
}

/// Base-10 logarithmic mapping from a strictly positive `f64` domain `(min, max)` to a `Pt`
/// visual range `(r0, r1)`, delegating linear interpolation to an inner `LinearScale` in
/// `(log10(min), log10(max))` space.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Log10Scale {
    bounds: ChartAxisBounds,
    transformed: LinearScale,
}

impl Log10Scale {
    /// Constructs a `Log10Scale`, rejecting non-finite, non-positive, non-increasing, or
    /// collapsed-`log10` domains (`min.log10() >= max.log10()`).
    pub fn new(domain: (f64, f64), range: (Pt, Pt)) -> Result<Self, ChartError> {
        let bounds = ChartAxisBounds::new(domain.0, domain.1)?;
        let t_min = transform_axis_value(NumericScaleKind::Log10, "domain.min", bounds.min())?;
        let t_max = transform_axis_value(NumericScaleKind::Log10, "domain.max", bounds.max())?;
        let transformed = LinearScale::new((t_min, t_max), range)?;
        Ok(Self {
            bounds,
            transformed,
        })
    }

    pub const fn domain(&self) -> (f64, f64) {
        (self.bounds.min(), self.bounds.max())
    }

    pub const fn transformed_domain(&self) -> (f64, f64) {
        self.transformed.domain()
    }

    #[cfg(test)]
    pub(crate) const fn range(&self) -> (Pt, Pt) {
        self.transformed.range()
    }

    pub const fn as_transformed_linear_scale(&self) -> LinearScale {
        self.transformed
    }

    pub fn transform(&self, value: f64) -> Result<f64, ChartError> {
        transform_axis_value(NumericScaleKind::Log10, "value", value)
    }

    pub fn map(&self, value: f64) -> Result<Pt, ChartError> {
        let t = self.transform(value)?;
        self.transformed.map(t)
    }
}

/// Closed numeric axis scale union across linear and `log10` mappings.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum NumericScale {
    Linear(LinearScale),
    Log10(Log10Scale),
}

impl NumericScale {
    pub fn new(
        kind: NumericScaleKind,
        domain: (f64, f64),
        range: (Pt, Pt),
    ) -> Result<Self, ChartError> {
        match kind {
            NumericScaleKind::Linear => Ok(Self::Linear(LinearScale::new(domain, range)?)),
            NumericScaleKind::Log10 => Ok(Self::Log10(Log10Scale::new(domain, range)?)),
        }
    }

    pub const fn domain(&self) -> (f64, f64) {
        match self {
            Self::Linear(scale) => scale.domain(),
            Self::Log10(scale) => scale.domain(),
        }
    }

    pub const fn transformed_domain(&self) -> (f64, f64) {
        match self {
            Self::Linear(scale) => scale.domain(),
            Self::Log10(scale) => scale.transformed_domain(),
        }
    }

    pub const fn as_transformed_linear_scale(&self) -> LinearScale {
        match self {
            Self::Linear(scale) => *scale,
            Self::Log10(scale) => scale.as_transformed_linear_scale(),
        }
    }

    pub fn transform(&self, value: f64) -> Result<f64, ChartError> {
        match self {
            Self::Linear(_) => transform_axis_value(NumericScaleKind::Linear, "value", value),
            Self::Log10(scale) => scale.transform(value),
        }
    }

    pub fn map(&self, value: f64) -> Result<Pt, ChartError> {
        match self {
            Self::Linear(scale) => scale.map(value),
            Self::Log10(scale) => scale.map(value),
        }
    }
}

/// Uniform categorical band scale over `[range.0, range.1]` with inner/outer half padding.
#[derive(Debug, Clone, PartialEq)]
pub struct BandScale {
    categories: Vec<String>,
    range: (Pt, Pt),
    padding_fraction: f64,
    step_f64: f64,
    band_width: Pt,
}

impl BandScale {
    /// Constructs a `BandScale`, rejecting empty/blank/control-char categories, invalid
    /// `padding_fraction` outside `[0.0, 1.0)`, or decreasing ranges.
    pub fn new(
        categories: &[String],
        range: (Pt, Pt),
        padding_fraction: f64,
    ) -> Result<Self, ChartError> {
        validate_categories(categories)?;
        if !padding_fraction.is_finite() || !(0.0..1.0).contains(&padding_fraction) {
            return Err(ChartError::InvalidInput {
                field: "padding_fraction",
                message: format!("must be finite and in [0.0, 1.0), got {padding_fraction}"),
            });
        }
        let r0 = f64::from(range.0.get());
        let r1 = f64::from(range.1.get());
        if r1 < r0 {
            return Err(ChartError::InvalidInput {
                field: "range",
                message: format!("range end ({r1}) must be >= range start ({r0})"),
            });
        }
        let span = r1 - r0;
        let step_f64 = normalize_f64_zero(span / (categories.len() as f64));
        let band_width_f64 = normalize_f64_zero(step_f64 * (1.0 - padding_fraction));
        let band_width = pt_non_neg_from_f64("band_width", band_width_f64)?;

        Ok(Self {
            categories: categories.to_vec(),
            range,
            padding_fraction: normalize_f64_zero(padding_fraction),
            step_f64,
            band_width,
        })
    }

    #[cfg(test)]
    pub(crate) fn categories(&self) -> &[String] {
        &self.categories
    }

    #[cfg(test)]
    pub(crate) fn len(&self) -> usize {
        self.categories.len()
    }

    #[cfg(test)]
    pub(crate) fn is_empty(&self) -> bool {
        self.categories.is_empty()
    }

    #[cfg(test)]
    pub(crate) const fn range(&self) -> (Pt, Pt) {
        self.range
    }

    #[cfg(test)]
    pub(crate) const fn step(&self) -> f64 {
        self.step_f64
    }

    pub const fn band_width(&self) -> Pt {
        self.band_width
    }

    /// Returns the midpoint of category `index`, or `None` if out of bounds.
    pub fn center(&self, index: usize) -> Option<Pt> {
        if index >= self.categories.len() {
            return None;
        }
        let r0 = f64::from(self.range.0.get());
        let pos = r0 + ((index as f64) + 0.5) * self.step_f64;
        Some(Pt::clamp_f64(pos, self.range.0, self.range.1))
    }

    /// Returns the leading edge of category `index`'s padded band, or `None` if out of bounds.
    pub fn start(&self, index: usize) -> Option<Pt> {
        if index >= self.categories.len() {
            return None;
        }
        let r0 = f64::from(self.range.0.get());
        let inset = 0.5 * self.step_f64 * self.padding_fraction;
        let pos = r0 + (index as f64) * self.step_f64 + inset;
        Some(Pt::clamp_f64(pos, self.range.0, self.range.1))
    }

    /// Returns the unpadded slot boundary where category `index` begins, or `None` if out of bounds.
    pub fn slot_start(&self, index: usize) -> Option<Pt> {
        if index >= self.categories.len() {
            return None;
        }
        let r0 = f64::from(self.range.0.get());
        let pos = r0 + (index as f64) * self.step_f64;
        Some(Pt::clamp_f64(pos, self.range.0, self.range.1))
    }

    /// Returns the unpadded slot boundary where category `index` ends, or `None` if out of bounds.
    ///
    /// Matches `slot_start(index + 1)` bit-for-bit on interior boundaries and returns `range.1`
    /// exactly on the final slot.
    pub fn slot_end(&self, index: usize) -> Option<Pt> {
        if index >= self.categories.len() {
            return None;
        }
        if index + 1 == self.categories.len() {
            return Some(self.range.1);
        }
        let r0 = f64::from(self.range.0.get());
        let pos = r0 + ((index + 1) as f64) * self.step_f64;
        Some(Pt::clamp_f64(pos, self.range.0, self.range.1))
    }
}

/// Validates a required single-line chart text field against control characters (checked first)
/// and blank text.
pub(crate) fn validate_chart_text(
    field: &'static str,
    subject: &str,
    text: &str,
) -> Result<(), ChartError> {
    if let Some(ctrl) = text.chars().find(|ch| ch.is_control()) {
        return Err(ChartError::InvalidInput {
            field,
            message: format!(
                "{subject} contains forbidden control character U+{:04X}",
                u32::from(ctrl)
            ),
        });
    }
    if text.trim().is_empty() {
        return Err(ChartError::InvalidInput {
            field,
            message: format!("{subject} must not be blank"),
        });
    }
    Ok(())
}

/// Validates a required multi-line chart text field allowing `'\n'` line feeds while forbidding
/// all other control characters (checked first) and any blank or whitespace-only line.
pub(crate) fn validate_multiline_chart_text(
    field: &'static str,
    subject: &str,
    text: &str,
) -> Result<(), ChartError> {
    if let Some(ctrl) = text.chars().find(|&ch| ch.is_control() && ch != '\n') {
        return Err(ChartError::InvalidInput {
            field,
            message: format!(
                "{subject} contains forbidden control character U+{:04X}",
                u32::from(ctrl)
            ),
        });
    }
    if text.split('\n').any(|line| line.trim().is_empty()) {
        return Err(ChartError::InvalidInput {
            field,
            message: format!("{subject} must not be blank or contain blank lines"),
        });
    }
    Ok(())
}

/// Validates an optional top-level single-line chart text label against control characters
/// (checked first) and blank text.
pub(crate) fn validate_optional_chart_text(
    field: &'static str,
    label: Option<&str>,
) -> Result<(), ChartError> {
    let Some(text) = label else {
        return Ok(());
    };
    validate_chart_text(field, field, text)
}

/// Validates an optional multi-line chart text label against forbidden control characters
/// (other than `'\n'`) and blank/whitespace-only lines.
pub(crate) fn validate_optional_multiline_chart_text(
    field: &'static str,
    label: Option<&str>,
) -> Result<(), ChartError> {
    let Some(text) = label else {
        return Ok(());
    };
    validate_multiline_chart_text(field, field, text)
}

/// Flattens explicit `'\n'` line breaks to ASCII spaces `' '` for single-line legend entries.
pub(crate) fn flatten_multiline_for_legend(text: &str) -> String {
    text.replace('\n', " ")
}

pub(crate) fn validate_categories(categories: &[String]) -> Result<(), ChartError> {
    if categories.is_empty() {
        return Err(ChartError::InvalidInput {
            field: "categories",
            message: "categories must not be empty".to_owned(),
        });
    }
    for (idx, cat) in categories.iter().enumerate() {
        validate_multiline_chart_text("categories", &format!("categories[{idx}]"), cat)?;
    }
    Ok(())
}

pub(crate) fn validate_series_name(name: &str, idx: usize) -> Result<(), ChartError> {
    validate_chart_text("series", &format!("series[{idx}].name"), name)
}

/// Neumaier compensated `f64` running sum eliminating sequential ULP drift.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct CompensatedSum {
    sum: f64,
    comp: f64,
}

impl CompensatedSum {
    /// Adds `val` using Neumaier's improved Kahan–Babuška algorithm, returning the current
    /// `-0.0`-normalized finite total or `None` when the sum overflows finite `f64` range.
    pub(crate) fn add(&mut self, val: f64) -> Option<f64> {
        let t = self.sum + val;
        if !t.is_finite() {
            return None;
        }
        let delta = if self.sum.abs() >= val.abs() {
            (self.sum - t) + val
        } else {
            (val - t) + self.sum
        };
        let next_comp = self.comp + delta;
        let total = t + next_comp;
        if !next_comp.is_finite() || !total.is_finite() {
            return None;
        }
        self.sum = t;
        self.comp = next_comp;
        Some(normalize_f64_zero(total))
    }

    /// Returns the current `-0.0`-normalized compensated total.
    pub(crate) fn total(self) -> f64 {
        normalize_f64_zero(self.sum + self.comp)
    }
}

fn validate_max_ticks(max_ticks: usize) -> Result<(), ChartError> {
    if max_ticks < 2 {
        return Err(ChartError::InvalidInput {
            field: "max_ticks",
            message: format!("must be >= 2 (got {max_ticks})"),
        });
    }
    Ok(())
}

fn validate_finite_f64(field: &'static str, value: f64) -> Result<(), ChartError> {
    if !value.is_finite() {
        return Err(ChartError::InvalidInput {
            field,
            message: format!("must be finite (got {value})"),
        });
    }
    Ok(())
}

fn compute_nice_linear_domain_with_step(
    min_val: f64,
    max_val: f64,
    max_ticks: usize,
) -> Result<(NiceLinearDomain, NiceMantissa, i32), ChartError> {
    validate_max_ticks(max_ticks)?;
    validate_finite_f64("min_val", min_val)?;
    validate_finite_f64("max_val", max_val)?;
    let mut lo = normalize_f64_zero(min_val);
    let mut hi = normalize_f64_zero(max_val);
    if lo > hi {
        return Err(ChartError::InvalidInput {
            field: "domain",
            message: format!("min ({lo}) must be <= max ({hi})"),
        });
    }

    if lo == hi {
        if lo == 0.0 {
            lo = 0.0;
            hi = 1.0;
        } else {
            let pad = lo.abs() * 0.1;
            lo = normalize_f64_zero(lo - pad);
            hi = normalize_f64_zero(hi + pad);
            if !lo.is_finite() || !hi.is_finite() || lo >= hi {
                return Err(ChartError::InvalidInput {
                    field: "domain",
                    message: "degenerate domain cannot expand finitely".to_owned(),
                });
            }
        }
    }

    let span = hi - lo;
    if !span.is_finite() || span <= 0.0 {
        return Err(ChartError::InvalidInput {
            field: "domain",
            message: "domain span must be finite and positive".to_owned(),
        });
    }

    // Two-tick zero-crossing special case: any 0-anchored multiple grid needs >= 3 ticks,
    // so snap symmetric half-extent in {1, 2.5, 5} * 10^k yielding step = 2*half in {2, 5, 10} * 10^k.
    if max_ticks == 2 && lo < 0.0 && hi > 0.0 {
        return compute_two_tick_symmetric_domain(lo, hi);
    }

    let max_intervals = (max_ticks - 1) as f64;
    let max_abs = lo.abs().max(hi.abs());
    let ulp = ulp_f64(max_abs);
    let rough_step = ((span - 2.0 * ulp) / max_intervals).max(ulp);
    let (mut mantissa, mut exp) = initial_nice_step(rough_step)?;

    loop {
        let max_exact = mantissa.max_exact_index();
        let start = snap_start_index(lo, mantissa, exp)?;
        let end = snap_end_index(hi, mantissa, exp)?;
        let intervals = end - start;
        let indices_exact = start.abs() <= max_exact && end.abs() <= max_exact;

        if indices_exact && intervals >= 1.0 && intervals <= max_intervals {
            let count = (intervals as usize) + 1;
            let step = scale_tick(1.0, mantissa, exp)?;
            let mut ticks = Vec::with_capacity(count);
            for offset in 0..count {
                ticks.push(scale_tick(start + (offset as f64), mantissa, exp)?);
            }
            if let (Some(&d_min), Some(&d_max)) = (ticks.first(), ticks.last()) {
                let max_abs = d_min.abs().max(d_max.abs());
                if step > ulp_f64(max_abs) {
                    if !(d_max - d_min).is_finite() {
                        return Err(ChartError::InvalidInput {
                            field: "domain",
                            message: "snapped domain span overflows finite f64 range".to_owned(),
                        });
                    }
                    let domain = NiceLinearDomain {
                        min: d_min,
                        max: d_max,
                        step,
                        auto_format: mantissa.auto_format(exp),
                        ticks,
                    };
                    return Ok((domain, mantissa, exp));
                }
            }
        }

        (mantissa, exp) = mantissa.next(exp);
        if exp > MAX_DECIMAL_EXP {
            return Err(ChartError::InvalidInput {
                field: "domain",
                message: "nice step overflowed finite decimal scale".to_owned(),
            });
        }
    }
}

fn compute_two_tick_symmetric_domain(
    lo: f64,
    hi: f64,
) -> Result<(NiceLinearDomain, NiceMantissa, i32), ChartError> {
    let half_need = (-lo).max(hi);
    let mut exp = half_need.log10().floor() as i32;
    let frac = half_need / pow10_f64(exp)?;

    let candidates = [
        (NiceMantissa::One, NiceMantissa::Two, 0_i32, 0_i32),
        (NiceMantissa::TwoPointFive, NiceMantissa::Five, 0_i32, 1_i32),
        (NiceMantissa::Five, NiceMantissa::One, 1_i32, 0_i32),
    ];

    for (half_m, step_m, step_exp_offset, dec_offset) in candidates {
        if half_m.value() >= frac * (1.0 - NICE_BOUNDARY_REL_TOL) {
            let half = scale_tick(1.0, half_m, exp)?;
            if half >= half_need {
                let step_exp = exp.saturating_add(step_exp_offset);
                let step = scale_tick(1.0, step_m, step_exp)?;
                let d_min = normalize_f64_zero(-half);
                if !(half - d_min).is_finite() {
                    return Err(ChartError::InvalidInput {
                        field: "domain",
                        message: "snapped domain span overflows finite f64 range".to_owned(),
                    });
                }
                let auto_format =
                    LinearAutoFormat::from_raw_decimals(dec_offset.saturating_sub(exp));
                let domain = NiceLinearDomain {
                    min: d_min,
                    max: half,
                    step,
                    auto_format,
                    ticks: vec![d_min, half],
                };
                return Ok((domain, step_m, step_exp));
            }
        }
    }

    exp = exp.saturating_add(1);
    let half = scale_tick(1.0, NiceMantissa::One, exp)?;
    let step = scale_tick(1.0, NiceMantissa::Two, exp)?;
    let d_min = normalize_f64_zero(-half);
    if !(half - d_min).is_finite() {
        return Err(ChartError::InvalidInput {
            field: "domain",
            message: "snapped domain span overflows finite f64 range".to_owned(),
        });
    }
    let auto_format = LinearAutoFormat::from_raw_decimals(0_i32.saturating_sub(exp));
    let domain = NiceLinearDomain {
        min: d_min,
        max: half,
        step,
        auto_format,
        ticks: vec![d_min, half],
    };
    Ok((domain, NiceMantissa::Two, exp))
}

fn initial_nice_step(rough_step: f64) -> Result<(NiceMantissa, i32), ChartError> {
    if !rough_step.is_finite() || rough_step <= 0.0 {
        return Err(ChartError::InvalidInput {
            field: "domain",
            message: "rough tick step must be finite and positive".to_owned(),
        });
    }
    let exp = rough_step.log10().floor() as i32;
    if !(-MAX_DECIMAL_EXP..=MAX_DECIMAL_EXP).contains(&exp) {
        return Err(ChartError::InvalidInput {
            field: "domain",
            message: "domain exponent exceeds decimal scale bounds".to_owned(),
        });
    }
    let frac = rough_step / pow10_f64(exp)?;
    let threshold = frac * (1.0 - NICE_BOUNDARY_REL_TOL);
    for m in NiceMantissa::ALL {
        if m.value() >= threshold {
            return Ok((m, exp));
        }
    }
    Ok((NiceMantissa::One, exp.saturating_add(1)))
}

fn snap_start_index(lo: f64, mantissa: NiceMantissa, exp: i32) -> Result<f64, ChartError> {
    let step = scale_tick(1.0, mantissa, exp)?;
    let max_exact = mantissa.max_exact_index();
    let mut idx = (lo / step).floor();
    if idx.abs() <= max_exact {
        let next = idx + 1.0;
        if next.abs() <= max_exact
            && let Ok(next_val) = scale_tick(next, mantissa, exp)
            && next_val <= lo
        {
            idx = next;
        }
        while idx.abs() <= max_exact && scale_tick(idx, mantissa, exp)? > lo {
            let prev = idx - 1.0;
            if prev == idx {
                break;
            }
            idx = prev;
        }
    }
    Ok(normalize_f64_zero(idx))
}

fn snap_end_index(hi: f64, mantissa: NiceMantissa, exp: i32) -> Result<f64, ChartError> {
    let step = scale_tick(1.0, mantissa, exp)?;
    let max_exact = mantissa.max_exact_index();
    let mut idx = (hi / step).ceil();
    if idx.abs() <= max_exact {
        let prev = idx - 1.0;
        if prev.abs() <= max_exact
            && let Ok(prev_val) = scale_tick(prev, mantissa, exp)
            && prev_val >= hi
        {
            idx = prev;
        }
        while idx.abs() <= max_exact && scale_tick(idx, mantissa, exp)? < hi {
            let next = idx + 1.0;
            if next == idx {
                break;
            }
            idx = next;
        }
    }
    Ok(normalize_f64_zero(idx))
}

fn interior_ticks_for_step(
    lo: f64,
    hi: f64,
    mantissa: NiceMantissa,
    exp: i32,
    max_ticks: usize,
) -> Result<Vec<f64>, ChartError> {
    let step = scale_tick(1.0, mantissa, exp)?;
    let max_exact = mantissa.max_exact_index();
    let max_abs = lo.abs().max(hi.abs());
    if step <= ulp_f64(max_abs) {
        return Err(ChartError::InvalidInput {
            field: "explicit_lim",
            message: "interior tick step does not exceed f64 ULP spacing".to_owned(),
        });
    }

    let mut first = (lo / step).ceil();
    let mut last = (hi / step).floor();
    if first.abs() > max_exact || last.abs() > max_exact {
        return Err(ChartError::InvalidInput {
            field: "explicit_lim",
            message: "interior tick index exceeds exact f64 precision".to_owned(),
        });
    }

    while (first - 1.0).abs() <= max_exact && scale_tick(first - 1.0, mantissa, exp)? >= lo {
        first -= 1.0;
    }
    while first.abs() <= max_exact && scale_tick(first, mantissa, exp)? < lo {
        first += 1.0;
    }

    while (last + 1.0).abs() <= max_exact && scale_tick(last + 1.0, mantissa, exp)? <= hi {
        last += 1.0;
    }
    while last.abs() <= max_exact && scale_tick(last, mantissa, exp)? > hi {
        last -= 1.0;
    }

    if first.abs() > max_exact || last.abs() > max_exact {
        return Err(ChartError::InvalidInput {
            field: "explicit_lim",
            message: "interior tick index exceeds exact f64 precision".to_owned(),
        });
    }

    if last < first {
        return Ok(Vec::new());
    }
    let count_f = (last - first) + 1.0;
    if !count_f.is_finite() || count_f > (max_ticks as f64) {
        return Err(ChartError::InvalidInput {
            field: "explicit_lim",
            message: "interior tick count exceeds max_ticks".to_owned(),
        });
    }
    let count = count_f as usize;
    let mut ticks = Vec::with_capacity(count);
    for offset in 0..count {
        let val = scale_tick(first + (offset as f64), mantissa, exp)?;
        if val >= lo && val <= hi {
            ticks.push(val);
        }
    }
    Ok(ticks)
}

fn ulp_f64(value: f64) -> f64 {
    let abs = value.abs();
    abs.next_up() - abs
}

fn scale_tick(index: f64, mantissa: NiceMantissa, exp: i32) -> Result<f64, ChartError> {
    if !(-MAX_DECIMAL_EXP..=MAX_DECIMAL_EXP).contains(&exp) {
        return Err(ChartError::InvalidInput {
            field: "domain",
            message: format!("decimal exponent {exp} out of finite range"),
        });
    }
    let scaled_mantissa = index * mantissa.value();
    let value = if exp < 0 {
        let denom = 10_f64.powi(-exp);
        scaled_mantissa / denom
    } else {
        let factor = 10_f64.powi(exp);
        scaled_mantissa * factor
    };
    if !value.is_finite() {
        return Err(ChartError::InvalidInput {
            field: "domain",
            message: "scaled tick overflowed finite f64 range".to_owned(),
        });
    }
    Ok(normalize_f64_zero(value))
}

fn pow10_f64(exp: i32) -> Result<f64, ChartError> {
    if !(-MAX_DECIMAL_EXP..=MAX_DECIMAL_EXP).contains(&exp) {
        return Err(ChartError::InvalidInput {
            field: "domain",
            message: format!("decimal exponent {exp} out of finite range"),
        });
    }
    let val = if exp < 0 {
        1.0 / 10_f64.powi(-exp)
    } else {
        10_f64.powi(exp)
    };
    if !val.is_finite() || val == 0.0 {
        return Err(ChartError::InvalidInput {
            field: "domain",
            message: format!("10^{exp} is not representable as normal positive f64"),
        });
    }
    Ok(val)
}

fn fallback_endpoint_auto_format(lo: f64, hi: f64) -> LinearAutoFormat {
    let raw = decimal_places_of(lo).max(decimal_places_of(hi));
    LinearAutoFormat::from_raw_decimals(raw)
}

fn decimal_places_of(value: f64) -> i32 {
    let abs_val = value.abs();
    if abs_val == 0.0 || !abs_val.is_finite() {
        return 0;
    }
    let sci = format!("{abs_val:e}");
    let Some((mantissa, exp_str)) = sci.split_once('e') else {
        return 0;
    };
    let Ok(exp10) = exp_str.parse::<i32>() else {
        return 0;
    };
    let frac_digits = match mantissa.split_once('.') {
        Some((_, frac)) => i32::try_from(frac.trim_end_matches('0').len()).unwrap_or(i32::MAX),
        None => 0,
    };
    frac_digits.saturating_sub(exp10).max(0)
}

const fn floor_div_euclid_i64(a: i64, s: i64) -> i64 {
    a.div_euclid(s)
}

const fn ceil_div_euclid_i64(a: i64, s: i64) -> i64 {
    (a + s - 1).div_euclid(s)
}

/// Computes `digit * 10^exp` (`digit in 1..=9`, `exp in -307..=308`) with exact IEEE-754
/// nearest-even rounding, returning `None` if out of normal positive `f64` range.
fn digit_pow10(digit: u8, exp: i32) -> Option<f64> {
    if !(1..=9).contains(&digit) || !(MIN_LOG10_EXP..=MAX_LOG10_EXP).contains(&exp) {
        return None;
    }
    let val = if (-22..=22).contains(&exp) {
        if exp >= 0 {
            f64::from(digit) * 10_f64.powi(exp)
        } else {
            f64::from(digit) / 10_f64.powi(-exp)
        }
    } else {
        format!("{digit}e{exp}").parse::<f64>().ok()?
    };
    (val.is_finite() && val > 0.0 && val.is_normal()).then_some(val)
}

fn pow10_decade(exp: i32) -> Option<f64> {
    digit_pow10(1, exp)
}

fn ladder_125_value(idx: i32) -> Option<f64> {
    if !(MIN_125_IDX..=MAX_125_IDX).contains(&idx) {
        return None;
    }
    let k = idx.div_euclid(3);
    let m = idx.rem_euclid(3) as usize;
    let digit = LADDER_125_DIGITS.get(m).copied()?;
    digit_pow10(digit, k)
}

/// Largest `k in [MIN_LOG10_EXP, MAX_LOG10_EXP]` with `10^k <= x`.
fn floor_decade_exp_in_range(x: f64) -> Option<i32> {
    if !x.is_finite() || x <= 0.0 {
        return None;
    }
    let min_val = pow10_decade(MIN_LOG10_EXP)?;
    if x < min_val {
        return None;
    }
    let max_val = pow10_decade(MAX_LOG10_EXP)?;
    if x >= max_val {
        return Some(MAX_LOG10_EXP);
    }
    let mut k = (x.log10().floor() as i32).clamp(MIN_LOG10_EXP, MAX_LOG10_EXP);
    while k < MAX_LOG10_EXP && pow10_decade(k + 1).is_some_and(|v| v <= x) {
        k += 1;
    }
    while k > MIN_LOG10_EXP && pow10_decade(k).is_some_and(|v| v > x) {
        k -= 1;
    }
    pow10_decade(k).filter(|&v| v <= x).map(|_| k)
}

/// Smallest `k in [MIN_LOG10_EXP, MAX_LOG10_EXP]` with `10^k >= x`.
fn ceil_decade_exp_in_range(x: f64) -> Option<i32> {
    if !x.is_finite() || x <= 0.0 {
        return None;
    }
    let max_val = pow10_decade(MAX_LOG10_EXP)?;
    if x > max_val {
        return None;
    }
    let min_val = pow10_decade(MIN_LOG10_EXP)?;
    if x <= min_val {
        return Some(MIN_LOG10_EXP);
    }
    let mut k = (x.log10().ceil() as i32).clamp(MIN_LOG10_EXP, MAX_LOG10_EXP);
    while k > MIN_LOG10_EXP && pow10_decade(k - 1).is_some_and(|v| v >= x) {
        k -= 1;
    }
    while k < MAX_LOG10_EXP && pow10_decade(k).is_some_and(|v| v < x) {
        k += 1;
    }
    pow10_decade(k).filter(|&v| v >= x).map(|_| k)
}

/// Largest `idx in [MIN_125_IDX, MAX_125_IDX]` with `ladder_125_value(idx) <= x`.
fn floor_125_idx_in_range(x: f64) -> Option<i32> {
    if !x.is_finite() || x <= 0.0 {
        return None;
    }
    let min_val = ladder_125_value(MIN_125_IDX)?;
    if x < min_val {
        return None;
    }
    let max_val = ladder_125_value(MAX_125_IDX)?;
    if x >= max_val {
        return Some(MAX_125_IDX);
    }
    let k = floor_decade_exp_in_range(x)?;
    let mut idx = 3 * k;
    while idx < MAX_125_IDX && ladder_125_value(idx + 1).is_some_and(|v| v <= x) {
        idx += 1;
    }
    ladder_125_value(idx).filter(|&v| v <= x).map(|_| idx)
}

/// Smallest `idx in [MIN_125_IDX, MAX_125_IDX]` with `ladder_125_value(idx) >= x`.
fn ceil_125_idx_in_range(x: f64) -> Option<i32> {
    if !x.is_finite() || x <= 0.0 {
        return None;
    }
    let max_val = ladder_125_value(MAX_125_IDX)?;
    if x > max_val {
        return None;
    }
    let min_val = ladder_125_value(MIN_125_IDX)?;
    if x <= min_val {
        return Some(MIN_125_IDX);
    }
    let k = ceil_decade_exp_in_range(x)?;
    let mut idx = 3 * k;
    while idx > MIN_125_IDX && ladder_125_value(idx - 1).is_some_and(|v| v >= x) {
        idx -= 1;
    }
    ladder_125_value(idx).filter(|&v| v >= x).map(|_| idx)
}

fn compute_log10_minor_ticks(
    min: f64,
    max: f64,
    major_ticks: &[f64],
    spacing: LogTickSpacing,
) -> Vec<f64> {
    let Some(k_end) = floor_decade_exp_in_range(max) else {
        return Vec::new();
    };
    let is_major = |m: f64| major_ticks.iter().any(|&t| t.to_bits() == m.to_bits());

    match spacing {
        LogTickSpacing::NarrowLinearFallback => Vec::new(),
        LogTickSpacing::SubDecade125 => {
            let k_start = floor_decade_exp_in_range(min).unwrap_or(MIN_LOG10_EXP);
            if k_start > k_end || (i64::from(k_end) - i64::from(k_start)) > MAX_LOG_MINOR_DECADES {
                return Vec::new();
            }
            let mut out = Vec::new();
            for k in k_start..=k_end {
                for digit in [3_u8, 4, 6, 7, 8, 9] {
                    if let Some(m) = digit_pow10(digit, k)
                        && m > min
                        && m < max
                        && !is_major(m)
                    {
                        out.push(m);
                    }
                }
            }
            out
        }
        LogTickSpacing::Decade { stride } if stride <= 1 => {
            let k_start = floor_decade_exp_in_range(min).unwrap_or(MIN_LOG10_EXP);
            if k_start > k_end || (i64::from(k_end) - i64::from(k_start)) > MAX_LOG_MINOR_DECADES {
                return Vec::new();
            }
            let mut out = Vec::new();
            for k in k_start..=k_end {
                for digit in 2_u8..=9 {
                    if let Some(m) = digit_pow10(digit, k)
                        && m > min
                        && m < max
                        && !is_major(m)
                    {
                        out.push(m);
                    }
                }
            }
            out
        }
        LogTickSpacing::Decade { .. } => {
            let Some(k_start) = ceil_decade_exp_in_range(min) else {
                return Vec::new();
            };
            if k_start > k_end || (i64::from(k_end) - i64::from(k_start)) > MAX_LOG_MINOR_DECADES {
                return Vec::new();
            }
            let mut out = Vec::new();
            for k in k_start..=k_end {
                if let Some(m) = pow10_decade(k)
                    && m > min
                    && m < max
                    && !is_major(m)
                {
                    out.push(m);
                }
            }
            out
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::charts::scales::{
        BandScale, LinearAutoFormat, LinearScale, NiceLinearDomain, compute_explicit_linear_ticks,
        compute_nice_linear_domain, format_ticks,
    };
    use crate::charts::scene::ChartError;
    use crate::format::ValueFormatSpec;
    use crate::geometry::Pt;

    fn pt(v: f32) -> Pt {
        Pt::new("test", v).unwrap()
    }

    #[test]
    fn scenario_2_nice_domains_idempotence_degenerate_tiny_and_uniform_auto_decimals() {
        // Positive, negative-to-positive, degenerate, tiny, large, and idempotence boundary cases.
        let cases = [
            (0.0, 10.0),
            (0.0, 100.0),
            (-45.0, 85.0),
            (0.0, 0.0),
            (50.0, 50.0),
            (-25.0, -25.0),
            (0.0, 3e-12),
            (0.0, 1e15),
            (21.5, 31.5),
            (-10.0, 90.0),
            (36.0, 61.0),
            (3.9, 12.1),
            (18.2, 23.4),
        ];

        for (lo, hi) in cases {
            for max_ticks in 2..=8 {
                let d = compute_nice_linear_domain(lo, hi, max_ticks).unwrap();
                assert!(
                    d.min <= lo && d.max >= hi,
                    "domain {d:?} must enclose [{lo}, {hi}] for max_ticks={max_ticks}"
                );
                assert!(
                    d.ticks.len() >= 2 && d.ticks.len() <= max_ticks,
                    "tick count {} out of 2..={max_ticks} for [{lo}, {hi}]",
                    d.ticks.len()
                );
                assert_eq!(d.ticks.first().copied(), Some(d.min));
                assert_eq!(d.ticks.last().copied(), Some(d.max));
                for &tick in &d.ticks {
                    if tick == 0.0 {
                        assert_eq!(tick.to_bits(), 0.0_f64.to_bits(), "-0.0 leaked");
                    }
                }
                let again = compute_nice_linear_domain(d.min, d.max, max_ticks).unwrap();
                assert_eq!(
                    again, d,
                    "idempotence failed on [{lo}, {hi}] max_ticks={max_ticks}"
                );
            }
        }

        // Exact step-aware uniform auto decimals: step = 2.5 -> 1 decimal across every tick.
        let quarter = compute_nice_linear_domain(0.0, 10.0, 5).unwrap();
        assert_eq!(quarter.step, 2.5);
        assert_eq!(quarter.auto_format, LinearAutoFormat::Fixed { decimals: 1 });
        assert_eq!(quarter.ticks, vec![0.0, 2.5, 5.0, 7.5, 10.0]);
        assert_eq!(
            format_ticks(&quarter, None).unwrap(),
            vec!["0.0", "2.5", "5.0", "7.5", "10.0"]
        );

        // Tiny domain preserves exact 1e-12 precision with zero 1e10 truncation.
        let tiny = compute_nice_linear_domain(0.0, 3e-12, 5).unwrap();
        assert_eq!(tiny.min, 0.0);
        assert_eq!(tiny.max, 3e-12);
        assert_eq!(tiny.step, 1e-12);
        assert_eq!(tiny.auto_format, LinearAutoFormat::Fixed { decimals: 12 });
        assert_eq!(tiny.ticks, vec![0.0, 1e-12, 2e-12, 3e-12]);
        assert_eq!(
            format_ticks(&tiny, None).unwrap(),
            vec![
                "0.000000000000",
                "0.000000000001",
                "0.000000000002",
                "0.000000000003"
            ]
        );

        // Explicit ValueFormatSpec overrides auto_format.
        let fmt = ValueFormatSpec::parse("${:,.1f}M").unwrap();
        assert_eq!(
            format_ticks(&quarter, Some(&fmt)).unwrap(),
            vec!["$0.0M", "$2.5M", "$5.0M", "$7.5M", "$10.0M"]
        );
    }

    #[test]
    fn scenario_2_explicit_linear_ticks_stay_strictly_inside_limits() {
        let explicit = compute_explicit_linear_ticks(15.0, 85.0, 6).unwrap();
        assert_eq!(explicit.min, 15.0);
        assert_eq!(explicit.max, 85.0);
        assert_eq!(explicit.step, 20.0);
        assert_eq!(
            explicit.auto_format,
            LinearAutoFormat::Fixed { decimals: 0 }
        );
        assert_eq!(explicit.ticks, vec![20.0, 40.0, 60.0, 80.0]);
        assert!(explicit.ticks.iter().all(|&t| (15.0..=85.0).contains(&t)));

        // When fewer than 2 ticks fit at base nice step, step down one nice step.
        let stepped = compute_explicit_linear_ticks(15.0, 35.0, 3).unwrap();
        assert_eq!(stepped.min, 15.0);
        assert_eq!(stepped.max, 35.0);
        assert_eq!(stepped.step, 10.0);
        assert_eq!(stepped.ticks, vec![20.0, 30.0]);

        // When stepping down still produces < 2 interior ticks, fall back to [lo, hi].
        let fallback = compute_explicit_linear_ticks(15.25, 16.5, 2).unwrap();
        assert_eq!(fallback.min, 15.25);
        assert_eq!(fallback.max, 16.5);
        assert_eq!(fallback.ticks, vec![15.25, 16.5]);
        assert_eq!(
            fallback.auto_format,
            LinearAutoFormat::Fixed { decimals: 2 }
        );
        assert_eq!(
            format_ticks(&fallback, None).unwrap(),
            vec!["15.25", "16.50"]
        );
    }

    #[test]
    fn scenario_2_linear_scale_and_band_scale_exact_math_and_negative_zero_normalization() {
        let y_scale = LinearScale::new((0.0, 100.0), (pt(200.0), pt(20.0))).unwrap();
        assert_eq!(y_scale.domain(), (0.0, 100.0));
        assert_eq!(y_scale.range(), (pt(200.0), pt(20.0)));
        assert_eq!(y_scale.map(0.0).unwrap(), pt(200.0));
        assert_eq!(y_scale.map(50.0).unwrap(), pt(110.0));
        assert_eq!(y_scale.map(100.0).unwrap(), pt(20.0));

        let neg_zero_scale = LinearScale::new((-10.0, 10.0), (pt(-10.0), pt(10.0))).unwrap();
        let mapped_zero = neg_zero_scale.map(-0.0).unwrap();
        assert_eq!(mapped_zero.get().to_bits(), 0.0_f32.to_bits());

        let cats: Vec<String> = ["Q1", "Q2", "Q3", "Q4"]
            .into_iter()
            .map(str::to_owned)
            .collect();
        let band = BandScale::new(&cats, (pt(0.0), pt(400.0)), 0.2).unwrap();
        assert_eq!(band.categories(), cats.as_slice());
        assert_eq!(band.len(), 4);
        assert!(!band.is_empty());
        assert_eq!(band.range(), (pt(0.0), pt(400.0)));
        assert_eq!(band.step(), 100.0);
        assert_eq!(band.band_width(), pt(80.0));

        assert_eq!(band.slot_start(0), Some(pt(0.0)));
        assert_eq!(band.start(0), Some(pt(10.0)));
        assert_eq!(band.center(0), Some(pt(50.0)));

        assert_eq!(band.slot_start(2), Some(pt(200.0)));
        assert_eq!(band.start(2), Some(pt(210.0)));
        assert_eq!(band.center(2), Some(pt(250.0)));

        assert_eq!(band.slot_start(4), None);
        assert_eq!(band.start(4), None);
        assert_eq!(band.center(4), None);

        // Zero-padding band covers full slot.
        let tight = BandScale::new(&cats, (pt(10.0), pt(90.0)), -0.0).unwrap();
        assert_eq!(tight.step(), 20.0);
        assert_eq!(tight.band_width(), pt(20.0));
        assert_eq!(tight.slot_start(1), Some(pt(30.0)));
        assert_eq!(tight.start(1), Some(pt(30.0)));
        assert_eq!(tight.center(1), Some(pt(40.0)));
    }

    #[test]
    fn scenario_7_scale_error_paths_return_structured_chart_error() {
        assert!(matches!(
            compute_nice_linear_domain(f64::NAN, 10.0, 5),
            Err(ChartError::InvalidInput { .. })
        ));
        assert!(matches!(
            compute_nice_linear_domain(0.0, f64::INFINITY, 5),
            Err(ChartError::InvalidInput { .. })
        ));
        assert!(matches!(
            compute_nice_linear_domain(10.0, 5.0, 5),
            Err(ChartError::InvalidInput { .. })
        ));
        assert!(matches!(
            compute_nice_linear_domain(0.0, 10.0, 1),
            Err(ChartError::InvalidInput { .. })
        ));

        assert!(matches!(
            compute_explicit_linear_ticks(10.0, 10.0, 5),
            Err(ChartError::InvalidInput { .. })
        ));
        assert!(matches!(
            compute_explicit_linear_ticks(20.0, 10.0, 5),
            Err(ChartError::InvalidInput { .. })
        ));
        assert!(matches!(
            compute_explicit_linear_ticks(0.0, 10.0, 1),
            Err(ChartError::InvalidInput { .. })
        ));

        assert!(matches!(
            LinearScale::new((10.0, 10.0), (pt(0.0), pt(100.0))),
            Err(ChartError::InvalidInput { .. })
        ));
        assert!(matches!(
            LinearScale::new((f64::NAN, 10.0), (pt(0.0), pt(100.0))),
            Err(ChartError::InvalidInput { .. })
        ));
        let scale = LinearScale::new((0.0, 10.0), (pt(0.0), pt(100.0))).unwrap();
        assert!(matches!(
            scale.map(f64::NAN),
            Err(ChartError::InvalidInput { .. })
        ));

        let empty: Vec<String> = Vec::new();
        assert!(matches!(
            BandScale::new(&empty, (pt(0.0), pt(100.0)), 0.2),
            Err(ChartError::InvalidInput { .. })
        ));
        assert!(matches!(
            BandScale::new(&["   ".to_owned()], (pt(0.0), pt(100.0)), 0.2),
            Err(ChartError::InvalidInput { .. })
        ));
        assert!(BandScale::new(&["A\nB".to_owned()], (pt(0.0), pt(100.0)), 0.2).is_ok());
        assert!(matches!(
            BandScale::new(&["A\rB".to_owned()], (pt(0.0), pt(100.0)), 0.2),
            Err(ChartError::InvalidInput { .. })
        ));
        assert!(matches!(
            BandScale::new(&["A\n".to_owned()], (pt(0.0), pt(100.0)), 0.2),
            Err(ChartError::InvalidInput { .. })
        ));
        assert!(matches!(
            BandScale::new(&["\nA".to_owned()], (pt(0.0), pt(100.0)), 0.2),
            Err(ChartError::InvalidInput { .. })
        ));
        assert!(matches!(
            BandScale::new(&["A\n \nB".to_owned()], (pt(0.0), pt(100.0)), 0.2),
            Err(ChartError::InvalidInput { .. })
        ));
        assert!(matches!(
            BandScale::new(&["A".to_owned()], (pt(0.0), pt(100.0)), 1.0),
            Err(ChartError::InvalidInput { .. })
        ));
        assert!(matches!(
            BandScale::new(&["A".to_owned()], (pt(0.0), pt(100.0)), -0.1),
            Err(ChartError::InvalidInput { .. })
        ));
        assert!(matches!(
            BandScale::new(&["A".to_owned()], (pt(0.0), pt(100.0)), f64::NAN),
            Err(ChartError::InvalidInput { .. })
        ));
        assert!(matches!(
            BandScale::new(&["A".to_owned()], (pt(100.0), pt(0.0)), 0.2),
            Err(ChartError::InvalidInput { .. })
        ));

        let bad_domain = NiceLinearDomain {
            min: 0.0,
            max: 1.0,
            step: 1.0,
            auto_format: LinearAutoFormat::Fixed { decimals: 0 },
            ticks: vec![0.0, f64::NAN],
        };
        assert!(matches!(
            format_ticks(&bad_domain, None),
            Err(ChartError::Format(_))
        ));
    }

    #[test]
    fn regression_snapped_domain_span_overflow_fails_fast() {
        assert!(matches!(
            compute_nice_linear_domain(-6e307, 6e307, 6),
            Err(ChartError::InvalidInput {
                field: "domain",
                ..
            })
        ));
        assert!(matches!(
            compute_nice_linear_domain(-6e307, 6e307, 2),
            Err(ChartError::InvalidInput {
                field: "domain",
                ..
            })
        ));
    }

    #[test]
    fn regression_mantissa_aware_exact_index_bound_keeps_high_offset_ticks_uniform() {
        for (lo, hi, max_ticks) in [(1e15, 1e15 + 1.0, 5), (1e16, 1e16 + 10.0, 5)] {
            let d = compute_nice_linear_domain(lo, hi, max_ticks).unwrap();
            assert!(d.min <= lo && d.max >= hi);
            assert!(d.ticks.len() >= 2 && d.ticks.len() <= max_ticks);
            let gaps: Vec<f64> = d.ticks.windows(2).map(|w| w[1] - w[0]).collect();
            for &gap in &gaps {
                assert_eq!(
                    gap, d.step,
                    "expected exact uniform gap {} for ({lo}, {hi}, {max_ticks}), got gaps {gaps:?}",
                    d.step
                );
            }
            assert_eq!(
                compute_nice_linear_domain(d.min, d.max, max_ticks).unwrap(),
                d
            );
        }

        let explicit = compute_explicit_linear_ticks(1e15 + 0.1, 1e15 + 0.9, 3).unwrap();
        assert_eq!(explicit.min, 1e15 + 0.1);
        assert_eq!(explicit.max, 1e15 + 0.9);
        assert_eq!(explicit.ticks, vec![1e15 + 0.1, 1e15 + 0.9]);
    }

    #[test]
    fn regression_ulp_aware_initial_step_preserves_offset_domain_idempotence() {
        for (lo, hi, max_ticks) in [
            (100_000.0, 100_000.7, 5),
            (100_000.0, 100_000.09, 6),
            (10_000.0, 10_000.1, 2),
            (100.0, 100.0001, 2),
            (1.0, 1.0_f64.next_up(), 2),
        ] {
            let d = compute_nice_linear_domain(lo, hi, max_ticks).unwrap();
            assert!(d.min <= lo && d.max >= hi);
            assert!(d.ticks.len() >= 2 && d.ticks.len() <= max_ticks);
            assert_eq!(
                compute_nice_linear_domain(d.min, d.max, max_ticks).unwrap(),
                d,
                "idempotence failed on offset domain ({lo}, {hi}, max_ticks={max_ticks})"
            );
        }

        let explicit = compute_explicit_linear_ticks(100_000.0, 100_000.8, 5).unwrap();
        assert_eq!(explicit.step, 0.2);
        assert_eq!(
            explicit.auto_format,
            LinearAutoFormat::Fixed { decimals: 1 }
        );
        assert_eq!(
            explicit.ticks,
            vec![100_000.0, 100_000.2, 100_000.4, 100_000.6, 100_000.8]
        );
    }

    #[test]
    fn band_scale_slot_end_matches_next_slot_start_and_exact_final_edge() {
        for count in [1_usize, 2, 3, 4, 7, 11] {
            let cats: Vec<String> = (0..count).map(|i| format!("C{i}")).collect();
            let r0 = crate::geometry::Pt::new("r0", 37.3).unwrap();
            let r1 = crate::geometry::Pt::new("r1", 412.7).unwrap();
            let scale = BandScale::new(&cats, (r0, r1), 0.34).unwrap();

            assert_eq!(scale.slot_start(0), Some(r0));
            for i in 0..count - 1 {
                let end_i = scale.slot_end(i).unwrap();
                let start_next = scale.slot_start(i + 1).unwrap();
                assert_eq!(
                    end_i.get().to_bits(),
                    start_next.get().to_bits(),
                    "seam mismatch at count={count}, i={i}: {end_i:?} != {start_next:?}"
                );
            }
            assert_eq!(
                scale.slot_end(count - 1).unwrap().get().to_bits(),
                r1.get().to_bits(),
                "final slot end must equal exact range.1 for count={count}"
            );
            assert_eq!(scale.slot_end(count), None);
            assert_eq!(scale.slot_end(usize::MAX), None);
        }
    }

    #[test]
    fn validate_optional_chart_text_matches_validate_chart_text_prefix_on_control_and_blank() {
        use super::{validate_chart_text, validate_optional_chart_text};

        assert_eq!(validate_optional_chart_text("axis_label", None), Ok(()));
        assert_eq!(
            validate_optional_chart_text("axis_label", Some("Revenue ($M)")),
            Ok(())
        );
        assert_eq!(
            validate_optional_chart_text("axis_label", Some("   ")),
            validate_chart_text("axis_label", "axis_label", "   ")
        );
        assert_eq!(
            validate_optional_chart_text("axis_label", Some("Revenue\n($M)")),
            validate_chart_text("axis_label", "axis_label", "Revenue\n($M)")
        );
    }

    #[test]
    fn compensated_sum_eliminates_unit_partition_drift_and_detects_overflow() {
        use super::CompensatedSum;

        for partition in [
            [41.0, 23.0, 17.0, 13.0, 4.0, 3.0]
                .into_iter()
                .map(|v| v / 101.0)
                .collect::<Vec<_>>(),
            [5.0, 2.0, 2.0, 1.0, 0.0, 3.0]
                .into_iter()
                .map(|v| v / 13.0)
                .collect::<Vec<_>>(),
            vec![0.33, 0.56, 0.11],
        ] {
            let mut acc = CompensatedSum::default();
            for v in partition {
                acc.add(v).unwrap();
            }
            assert_eq!(acc.total(), 1.0);
        }

        let mut neg = CompensatedSum::default();
        for v in [-0.33, -0.56, -0.11] {
            neg.add(v).unwrap();
        }
        assert_eq!(neg.total(), -1.0);

        let mut zero = CompensatedSum::default();
        assert_eq!(zero.add(-0.0), Some(0.0));
        assert!(zero.total().is_sign_positive());

        let mut ov = CompensatedSum::default();
        assert!(ov.add(1.0e308).is_some());
        assert_eq!(ov.add(1.0e308), None);
        assert_eq!(ov.total(), 1.0e308);

        // Strict enclosing invariant in compute_nice_linear_domain remains intact on 1-ULP spans.
        let one_ulp = compute_nice_linear_domain(1.0, 1.0_f64.next_up(), 2).unwrap();
        assert!(one_ulp.min <= 1.0 && one_ulp.max >= 1.0_f64.next_up());
    }

    #[test]
    fn high_offset_auto_ticks_stay_distinct_and_explicit_half_ticks_round_half_away() {
        use std::collections::BTreeSet;

        for (lo, hi, max_ticks) in [
            (1e15, 1e15 + 1.0, 5),
            (1e16, 1e16 + 10.0, 5),
            (1.0, 1.0_f64.next_up(), 2),
        ] {
            let domain = compute_nice_linear_domain(lo, hi, max_ticks).unwrap();
            let labels = format_ticks(&domain, None).unwrap();
            assert_eq!(labels.len(), domain.ticks.len());
            let unique: BTreeSet<&str> = labels.iter().map(String::as_str).collect();
            assert_eq!(
                unique.len(),
                labels.len(),
                "expected strictly distinct auto tick labels for ({lo}, {hi}), got {labels:?}"
            );
            let parsed: Vec<f64> = labels
                .iter()
                .map(|label| label.replace(',', "").parse::<f64>().unwrap())
                .collect();
            assert_eq!(
                parsed, domain.ticks,
                "formatted auto ticks must round-trip exact domain ticks for ({lo}, {hi}): {labels:?}"
            );
        }

        // Explicit `{:.0f}` on [0, 10] with max_ticks = 5 (step = 2.5) rounds 2.5 -> "3", 7.5 -> "8".
        let quarter = compute_explicit_linear_ticks(0.0, 10.0, 5).unwrap();
        assert_eq!(quarter.step, 2.5);
        assert_eq!(quarter.ticks, vec![0.0, 2.5, 5.0, 7.5, 10.0]);
        let int_fmt = ValueFormatSpec::parse("{:.0f}").unwrap();
        assert_eq!(
            format_ticks(&quarter, Some(&int_fmt)).unwrap(),
            vec!["0", "3", "5", "8", "10"]
        );
    }

    #[test]
    fn format_ticks_with_mode_top_only_formats_terminal_tick_only() {
        use crate::charts::scales::format_ticks_with_mode;
        use crate::spec::TickUnitMode;

        let quarter = compute_nice_linear_domain(0.0, 10.0, 5).unwrap();
        let usd = ValueFormatSpec::parse("${:,.1f}M").unwrap();
        assert_eq!(
            format_ticks_with_mode(&quarter, Some(&usd), TickUnitMode::All).unwrap(),
            vec!["$0.0M", "$2.5M", "$5.0M", "$7.5M", "$10.0M"]
        );
        assert_eq!(
            format_ticks_with_mode(&quarter, Some(&usd), TickUnitMode::TopOnly).unwrap(),
            vec!["0.0", "2.5", "5.0", "7.5", "$10.0M"]
        );

        let pct = ValueFormatSpec::parse("{:.0%}").unwrap();
        let pct_domain = compute_nice_linear_domain(-0.2, 0.4, 5).unwrap();
        let top_only_pct =
            format_ticks_with_mode(&pct_domain, Some(&pct), TickUnitMode::TopOnly).unwrap();
        assert_eq!(top_only_pct.last().map(String::as_str), Some("40%"));
        for label in &top_only_pct[..top_only_pct.len() - 1] {
            assert!(!label.ends_with('%'), "unexpected `%` on bare tick {label}");
        }

        // Single-tick domain receives full affixes under TopOnly.
        let single = NiceLinearDomain {
            min: 5.0,
            max: 5.0,
            step: 1.0,
            auto_format: LinearAutoFormat::Fixed { decimals: 0 },
            ticks: vec![5.0],
        };
        assert_eq!(
            format_ticks_with_mode(&single, Some(&usd), TickUnitMode::TopOnly).unwrap(),
            vec!["$5.0M"]
        );

        // When value_fmt is None, TopOnly matches All identically.
        assert_eq!(
            format_ticks_with_mode(&quarter, None, TickUnitMode::TopOnly).unwrap(),
            format_ticks_with_mode(&quarter, None, TickUnitMode::All).unwrap()
        );

        // PercentageOverflow on non-terminal tick still errors under TopOnly.
        let overflow_domain = NiceLinearDomain {
            min: 0.0,
            max: 1e308,
            step: 5e307,
            auto_format: LinearAutoFormat::Fixed { decimals: 0 },
            ticks: vec![1e307, 1e308],
        };
        assert!(matches!(
            format_ticks_with_mode(&overflow_domain, Some(&pct), TickUnitMode::TopOnly),
            Err(ChartError::Format(_))
        ));
    }

    #[test]
    fn editorial_2b_scenario_1_log10_auto_domains_idempotence_degenerate_and_extreme_bounds() {
        use crate::charts::scales::{
            Log10Scale, LogTickSpacing, NiceAxisDomain, NumericScale, compute_explicit_log10_ticks,
            compute_nice_log10_domain, format_axis_ticks_with_mode,
        };
        use crate::spec::{NumericScaleKind, TickUnitMode};

        // Auto-domain enclosure, idempotence, strict tick ordering, and minor tick invariants.
        let valid_cases = [
            (10.0, 10.0),
            (0.001, 0.001),
            (37.0, 37.0),
            (10.0, 10.01),
            (1.0, 1.0_f64.next_up()),
            (1e15, 1e15 + 1.0),
            (1e15, 1e15 + 2.0),
            (0.5, 2.0),
            (3.0, 70.0),
            (0.2, 50.0),
            (1e-6, 1e6),
            (1e-6, 1e12),
            (1e-100, 1e100),
            (1e200, 1e308),
            (1.0, 1000.0),
            (0.01, 100.0),
        ];

        for (lo, hi) in valid_cases {
            for max_ticks in 2..=8 {
                let d = compute_nice_log10_domain(lo, hi, max_ticks).unwrap_or_else(|e| {
                    panic!("expected valid log10 auto domain for ({lo}, {hi}) max_ticks={max_ticks}, got {e}")
                });
                assert!(
                    d.min <= lo && d.max >= hi,
                    "domain {d:?} must enclose [{lo}, {hi}] for max_ticks={max_ticks}"
                );
                assert!(
                    d.min.log10() < d.max.log10(),
                    "domain {d:?} must have non-collapsed log10 span"
                );
                assert!(
                    (2..=max_ticks).contains(&d.ticks.len()),
                    "tick count {} out of 2..={max_ticks} for [{lo}, {hi}]",
                    d.ticks.len()
                );
                assert_eq!(d.ticks.first().copied(), Some(d.min));
                assert_eq!(d.ticks.last().copied(), Some(d.max));
                for pair in d.ticks.windows(2) {
                    assert!(
                        pair[0] < pair[1],
                        "ticks not strictly increasing: {:?}",
                        d.ticks
                    );
                }
                for &tick in &d.ticks {
                    assert!(tick.is_normal() && tick > 0.0, "non-normal tick {tick}");
                }
                for &m in &d.minor_ticks {
                    assert!(
                        m > d.min && m < d.max && m.is_normal(),
                        "minor tick {m} outside ({}, {})",
                        d.min,
                        d.max
                    );
                    assert!(
                        !d.ticks.iter().any(|&t| t.to_bits() == m.to_bits()),
                        "minor tick {m} collides with major tick in {:?}",
                        d.ticks
                    );
                }
                let again = compute_nice_log10_domain(d.min, d.max, max_ticks).unwrap();
                assert_eq!(
                    again, d,
                    "idempotence failed on [{lo}, {hi}] max_ticks={max_ticks}"
                );
            }
        }

        // Crossing-1.0 two-tick symmetry: [0.5, 2.0] with max_ticks=2 -> [0.1, 10.0], stride=2.
        let cross = compute_nice_log10_domain(0.5, 2.0, 2).unwrap();
        assert_eq!(cross.ticks, vec![0.1, 10.0]);
        assert_eq!(cross.spacing, LogTickSpacing::Decade { stride: 2 });
        assert_eq!(cross.minor_ticks, vec![1.0]);

        // Extreme out-of-range auto domains fail cleanly without inf/subnormals.
        for (lo, hi) in [
            (5e-324, 5e-324),
            (f64::MIN_POSITIVE, f64::MIN_POSITIVE),
            (1e-308, 1e-307),
            (1e308, 1e308),
            (f64::MAX, f64::MAX),
            (1e-307, 1e308),
            (0.0, 10.0),
            (-0.0, 10.0),
            (-5.0, 10.0),
            (10.0, 5.0),
            (f64::NAN, 10.0),
            (1.0, f64::INFINITY),
        ] {
            for max_ticks in 2..=8 {
                assert!(
                    matches!(
                        compute_nice_log10_domain(lo, hi, max_ticks),
                        Err(ChartError::InvalidInput { .. })
                    ),
                    "expected Err for auto log10 ({lo}, {hi}) max_ticks={max_ticks}"
                );
            }
        }
        assert!(matches!(
            compute_nice_log10_domain(1.0, 100.0, 1),
            Err(ChartError::InvalidInput { .. })
        ));

        // Explicit log10 limits: sub-decade, non-decade, anchored fallback, and extreme boundaries.
        let explicit_cases = [
            (3.0, 9.0),
            (1.01, 1.02),
            (1.000001, 1.000002),
            (3.0, 70.0),
            (0.2, 50.0),
            (3.0, 900.0),
            (10.0, 1000.0),
            (f64::MIN_POSITIVE, 1e-305),
            (1e307, 1.5e308),
            (1.1e308, 1.5e308),
            (1e-100, 1e100),
        ];
        for (lo, hi) in explicit_cases {
            for max_ticks in 2..=8 {
                let d = compute_explicit_log10_ticks(lo, hi, max_ticks).unwrap_or_else(|e| {
                    panic!("expected valid explicit log10 for ({lo}, {hi}) max_ticks={max_ticks}, got {e}")
                });
                assert_eq!(d.min, lo);
                assert_eq!(d.max, hi);
                assert!(
                    (2..=max_ticks).contains(&d.ticks.len()),
                    "explicit tick count {} out of 2..={max_ticks} for ({lo}, {hi})",
                    d.ticks.len()
                );
                for &t in &d.ticks {
                    assert!(
                        t >= lo && t <= hi && t > 0.0 && t.is_finite(),
                        "tick {t} out of [{lo}, {hi}]"
                    );
                }
                for pair in d.ticks.windows(2) {
                    assert!(
                        pair[0] < pair[1],
                        "explicit ticks not strictly increasing: {:?}",
                        d.ticks
                    );
                }
                for &m in &d.minor_ticks {
                    assert!(
                        m > lo && m < hi,
                        "explicit minor tick {m} not strictly in ({lo}, {hi})"
                    );
                    assert!(
                        !d.ticks.iter().any(|&t| t.to_bits() == m.to_bits()),
                        "explicit minor tick {m} duplicates major tick in {:?}",
                        d.ticks
                    );
                }
            }
        }

        // Narrow sub-decade explicit limits fall back to NarrowLinearFallback with empty minor_ticks.
        let narrow = compute_explicit_log10_ticks(3.0, 9.0, 5).unwrap();
        assert_eq!(narrow.spacing, LogTickSpacing::NarrowLinearFallback);
        assert!(narrow.minor_ticks.is_empty());

        // Non-decade explicit `[3, 70]` keeps `3` and `70` out of open-interval minor_ticks.
        let non_dec = compute_explicit_log10_ticks(3.0, 70.0, 6).unwrap();
        assert_eq!(non_dec.spacing, LogTickSpacing::SubDecade125);
        assert_eq!(non_dec.ticks, vec![5.0, 10.0, 20.0, 50.0]);
        assert_eq!(
            non_dec.minor_ticks,
            vec![4.0, 6.0, 7.0, 8.0, 9.0, 30.0, 40.0, 60.0]
        );

        // Non-decade explicit `[3, 900]` under Decade(stride=1) covers partial leading/trailing decades.
        let partial_dec = compute_explicit_log10_ticks(3.0, 900.0, 5).unwrap();
        assert_eq!(partial_dec.spacing, LogTickSpacing::Decade { stride: 1 });
        assert_eq!(partial_dec.ticks, vec![10.0, 100.0]);
        assert!(partial_dec.minor_ticks.contains(&4.0));
        assert!(partial_dec.minor_ticks.contains(&800.0));
        assert!(!partial_dec.minor_ticks.contains(&3.0));
        assert!(!partial_dec.minor_ticks.contains(&900.0));

        // Odd-`k_first` 2-tick explicit `[10, 1000]` triggers `k_first`-anchored fallback -> `[10, 1000]`.
        let anchored = compute_explicit_log10_ticks(10.0, 1000.0, 2).unwrap();
        assert_eq!(anchored.ticks, vec![10.0, 1000.0]);
        assert_eq!(anchored.spacing, LogTickSpacing::Decade { stride: 2 });
        assert_eq!(anchored.minor_ticks, vec![100.0]);

        // `(1e307, 1.5e308)` avoids evaluating `2e308` and emits normal ticks in range.
        let high_exp = compute_explicit_log10_ticks(1e307, 1.5e308, 6).unwrap();
        assert_eq!(high_exp.ticks, vec![1e307, 2e307, 5e307, 1e308]);

        // Explicit collapsed-log10 or non-positive limits fail fast.
        for (lo, hi) in [
            (0.0, 10.0),
            (-1.0, 10.0),
            (10.0, 10.0),
            (1e15, 1e15 + 1.0),
            (1e15, 1e15 + 2.0),
        ] {
            assert!(matches!(
                compute_explicit_log10_ticks(lo, hi, 5),
                Err(ChartError::InvalidInput { .. })
            ));
        }

        // `Log10Scale` and `NumericScale` map decades linearly in `Pt` and reject invalid domains/values.
        let log_scale = Log10Scale::new((1.0, 1000.0), (pt(0.0), pt(300.0))).unwrap();
        assert_eq!(log_scale.domain(), (1.0, 1000.0));
        assert_eq!(log_scale.transformed_domain(), (0.0, 3.0));
        assert_eq!(log_scale.range(), (pt(0.0), pt(300.0)));
        assert_eq!(log_scale.map(1.0).unwrap(), pt(0.0));
        assert_eq!(log_scale.map(10.0).unwrap(), pt(100.0));
        assert_eq!(log_scale.map(100.0).unwrap(), pt(200.0));
        assert_eq!(log_scale.map(1000.0).unwrap(), pt(300.0));
        assert!(matches!(
            log_scale.map(0.0),
            Err(ChartError::InvalidInput { .. })
        ));
        assert!(matches!(
            log_scale.map(-0.0),
            Err(ChartError::InvalidInput { .. })
        ));
        assert!(matches!(
            log_scale.map(-10.0),
            Err(ChartError::InvalidInput { .. })
        ));
        assert!(matches!(
            Log10Scale::new((1e15, 1e15 + 1.0), (pt(0.0), pt(100.0))),
            Err(ChartError::InvalidInput { .. })
        ));
        assert!(matches!(
            Log10Scale::new((0.0, 100.0), (pt(0.0), pt(100.0))),
            Err(ChartError::InvalidInput { .. })
        ));
        let num_scale =
            NumericScale::new(NumericScaleKind::Log10, (1.0, 100.0), (pt(200.0), pt(0.0))).unwrap();
        assert_eq!(num_scale.map(10.0).unwrap(), pt(100.0));
        assert_eq!(
            num_scale.as_transformed_linear_scale().map(1.0).unwrap(),
            pt(100.0)
        );

        // `format_axis_ticks_with_mode`: per-tick `format_number(tick, None)` (including sub-1e-100)
        // and explicit `value_fmt` with `TopOnly` + `PercentageOverflow`.
        let multi_dec =
            NiceAxisDomain::Log10(compute_nice_log10_domain(0.01, 10_000.0, 7).unwrap());
        assert_eq!(
            format_axis_ticks_with_mode(&multi_dec, None, TickUnitMode::All).unwrap(),
            vec!["0.01", "0.1", "1", "10", "100", "1,000", "10,000"]
        );
        assert_eq!(
            format_axis_ticks_with_mode(&multi_dec, None, TickUnitMode::TopOnly).unwrap(),
            vec!["0.01", "0.1", "1", "10", "100", "1,000", "10,000"]
        );

        let tiny_log = NiceAxisDomain::Log10(compute_nice_log10_domain(1e-105, 1e-101, 5).unwrap());
        let tiny_labels = format_axis_ticks_with_mode(&tiny_log, None, TickUnitMode::All).unwrap();
        for label in &tiny_labels {
            assert!(
                label.starts_with("0.") && label.ends_with('1'),
                "unexpected sub-1e-100 label {label}"
            );
        }

        let usd = ValueFormatSpec::parse("${:,.0f}M").unwrap();
        let rev_domain = NiceAxisDomain::Log10(compute_nice_log10_domain(1.0, 1000.0, 5).unwrap());
        assert_eq!(
            format_axis_ticks_with_mode(&rev_domain, Some(&usd), TickUnitMode::All).unwrap(),
            vec!["$1M", "$10M", "$100M", "$1,000M"]
        );
        assert_eq!(
            format_axis_ticks_with_mode(&rev_domain, Some(&usd), TickUnitMode::TopOnly).unwrap(),
            vec!["1", "10", "100", "$1,000M"]
        );

        let pct = ValueFormatSpec::parse("{:.0%}").unwrap();
        let huge_log = NiceAxisDomain::Log10(compute_nice_log10_domain(1e305, 1e308, 5).unwrap());
        assert!(matches!(
            format_axis_ticks_with_mode(&huge_log, Some(&pct), TickUnitMode::All),
            Err(ChartError::Format(_))
        ));
        assert!(matches!(
            format_axis_ticks_with_mode(&huge_log, Some(&pct), TickUnitMode::TopOnly),
            Err(ChartError::Format(_))
        ));
    }

    #[test]
    fn phase2_scenario_4_linear_auto_format_boundaries_and_scientific_ticks() {
        use std::collections::BTreeSet;

        use crate::charts::scales::{MAX_AUTO_FIXED_DECIMALS, format_ticks_with_mode};
        use crate::spec::TickUnitMode;

        assert_eq!(MAX_AUTO_FIXED_DECIMALS, 16);

        // 1. Fixed-point parity at <= 16 decimals: 0..4e-16, 0.5..0.5.next_up(),
        //    1.0..1.0.next_up() nice (15) & explicit fallback (16).
        let fixed_16 = compute_nice_linear_domain(0.0, 4e-16, 5).unwrap();
        assert_eq!(
            fixed_16.auto_format,
            LinearAutoFormat::Fixed { decimals: 16 }
        );
        assert_eq!(
            format_ticks(&fixed_16, None).unwrap(),
            vec![
                "0.0000000000000000",
                "0.0000000000000001",
                "0.0000000000000002",
                "0.0000000000000003",
                "0.0000000000000004",
            ]
        );

        let half_ulp = compute_nice_linear_domain(0.5, 0.5_f64.next_up(), 2).unwrap();
        assert_eq!(
            half_ulp.auto_format,
            LinearAutoFormat::Fixed { decimals: 16 }
        );
        let half_labels = format_ticks(&half_ulp, None).unwrap();
        assert!(half_labels.iter().all(|s| !s.contains('e')));

        let one_ulp_nice = compute_nice_linear_domain(1.0, 1.0_f64.next_up(), 2).unwrap();
        assert_eq!(
            one_ulp_nice.auto_format,
            LinearAutoFormat::Fixed { decimals: 15 }
        );
        let one_ulp_explicit = compute_explicit_linear_ticks(1.0, 1.0_f64.next_up(), 2).unwrap();
        assert_eq!(
            one_ulp_explicit.auto_format,
            LinearAutoFormat::Fixed { decimals: 16 }
        );
        let one_ulp_labels = format_ticks(&one_ulp_explicit, None).unwrap();
        assert_eq!(
            one_ulp_labels,
            vec!["1.0000000000000000", "1.0000000000000002"]
        );

        // 2. Boundary transition at 17 decimals -> Scientific.
        let sci_17 = compute_nice_linear_domain(0.0, 4e-17, 5).unwrap();
        assert_eq!(
            sci_17.auto_format,
            LinearAutoFormat::Scientific { decimals: 17 }
        );
        assert_eq!(
            format_ticks(&sci_17, None).unwrap(),
            vec!["0", "1e-17", "2e-17", "3e-17", "4e-17"]
        );

        // 3. Sub-5e-101, 1e-100, and 1e-307 domains emit compact distinct scientific labels.
        let tiny_105 = compute_nice_linear_domain(0.0, 2.24e-105, 6).unwrap();
        assert_eq!(
            tiny_105.auto_format,
            LinearAutoFormat::Scientific { decimals: 106 }
        );
        assert_eq!(
            format_ticks(&tiny_105, None).unwrap(),
            vec!["0", "5e-106", "1e-105", "1.5e-105", "2e-105", "2.5e-105"]
        );

        for (lo, hi, max_ticks) in [
            (0.0, 5e-100, 6),
            (1e-100, 5e-100, 6),
            (0.0, 2e-307, 5),
            (1e-307, 2e-307, 5),
            (1e-105, 1.000002e-105, 5),
        ] {
            let d = compute_nice_linear_domain(lo, hi, max_ticks).unwrap();
            assert!(matches!(d.auto_format, LinearAutoFormat::Scientific { .. }));
            let labels = format_ticks(&d, None).unwrap();
            let unique: BTreeSet<&str> = labels.iter().map(String::as_str).collect();
            assert_eq!(
                unique.len(),
                labels.len(),
                "duplicate ticks for ({lo}, {hi}): {labels:?}"
            );
            assert!(
                labels.iter().all(|s| s.len() <= 20),
                "non-compact scientific tick for ({lo}, {hi}): {labels:?}"
            );
            // TopOnly == All when value_fmt is None.
            assert_eq!(
                format_ticks_with_mode(&d, None, TickUnitMode::TopOnly).unwrap(),
                labels
            );
        }

        // 4. Two-tick symmetric negative-to-positive scientific domains.
        let sym_25 = compute_nice_linear_domain(-2.4e-105, 2.4e-105, 2).unwrap();
        assert_eq!(
            sym_25.auto_format,
            LinearAutoFormat::Scientific { decimals: 106 }
        );
        assert_eq!(
            format_ticks(&sym_25, None).unwrap(),
            vec!["-2.5e-105", "2.5e-105"]
        );

        let sym_50 = compute_nice_linear_domain(-2.5e-105, 2.5e-105, 2).unwrap();
        assert!(matches!(
            sym_50.auto_format,
            LinearAutoFormat::Scientific { .. }
        ));
        let sym_50_labels = format_ticks(&sym_50, None).unwrap();
        assert_eq!(sym_50_labels.len(), 2);
        assert_ne!(sym_50_labels[0], sym_50_labels[1]);
        assert!(sym_50_labels[0].starts_with('-') && sym_50_labels[0].contains("e-105"));
        assert!(sym_50_labels[1].contains("e-105"));

        let sym_carry = compute_nice_linear_domain(-6e-105, 6e-105, 2).unwrap();
        assert_eq!(
            sym_carry.auto_format,
            LinearAutoFormat::Scientific { decimals: 104 }
        );
        assert_eq!(
            format_ticks(&sym_carry, None).unwrap(),
            vec!["-1e-104", "1e-104"]
        );

        // 5. Explicit endpoint fallbacks (`[1.12345e-105, 1.12346e-105]` and `[6e-18, 1.9]`).
        let fb_tiny = compute_explicit_linear_ticks(1.12345e-105, 1.12346e-105, 2).unwrap();
        assert_eq!(fb_tiny.ticks, vec![1.12345e-105, 1.12346e-105]);
        assert_eq!(
            fb_tiny.auto_format,
            LinearAutoFormat::Scientific { decimals: 110 }
        );
        assert_eq!(
            format_ticks(&fb_tiny, None).unwrap(),
            vec!["1.12345e-105", "1.12346e-105"]
        );

        let fb_mixed = compute_explicit_linear_ticks(6e-18, 1.9, 2).unwrap();
        assert_eq!(fb_mixed.ticks, vec![6e-18, 1.9]);
        assert_eq!(
            fb_mixed.auto_format,
            LinearAutoFormat::Scientific { decimals: 18 }
        );
        assert_eq!(
            format_ticks(&fb_mixed, None).unwrap(),
            vec!["6e-18", "1.9e0"]
        );

        // 6. Explicit ValueFormatSpec still overrides Scientific LinearAutoFormat cleanly.
        let explicit_fmt = ValueFormatSpec::parse("${:.2f}").unwrap();
        assert_eq!(
            format_ticks_with_mode(&tiny_105, Some(&explicit_fmt), TickUnitMode::TopOnly).unwrap(),
            vec!["0.00", "0.00", "0.00", "0.00", "0.00", "$0.00"]
        );
    }
}
