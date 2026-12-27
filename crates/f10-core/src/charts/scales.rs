//! `f64` Cartesian linear/band scales, nice-domain snapping, and step-aware tick formatting.

use crate::charts::scene::{ChartAxisBounds, ChartError, pt_from_f64, pt_non_neg_from_f64};
use crate::format::{MAX_FORMAT_DECIMALS, ValueFormatSpec, format_fixed_grouped};
use crate::geometry::Pt;
use crate::spec::TickUnitMode;

/// Largest power-of-ten exponent representable finitely in IEEE-754 `f64`.
const MAX_DECIMAL_EXP: i32 = 308;

/// Relative tolerance guarding `log10` / ratio boundary drift at exact nice multiples.
const NICE_BOUNDARY_REL_TOL: f64 = 1e-12;

/// Resolved nice linear axis domain, step size, uniform auto decimal count, and tick positions.
#[derive(Debug, Clone, PartialEq)]
pub struct NiceLinearDomain {
    pub min: f64,
    pub max: f64,
    pub step: f64,
    pub auto_decimals: u8,
    pub ticks: Vec<f64>,
}

impl NiceLinearDomain {
    /// Converts this resolved domain's `[min, max]` interval into validated `ChartAxisBounds`.
    pub(crate) fn bounds(&self) -> Result<ChartAxisBounds, ChartError> {
        ChartAxisBounds::new(self.min, self.max)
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

    fn auto_decimals(self, exp: i32) -> u8 {
        let raw = match self {
            Self::TwoPointFive => 1_i32.saturating_sub(exp),
            Self::One | Self::Two | Self::Five => 0_i32.saturating_sub(exp),
        };
        clamp_decimals_u8(raw)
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
            auto_decimals: nice.auto_decimals,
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
            auto_decimals: down_m.auto_decimals(down_exp),
            ticks: down_ticks,
        });
    }

    Ok(NiceLinearDomain {
        min: lo,
        max: hi,
        step: span,
        auto_decimals: fallback_endpoint_decimals(lo, hi),
        ticks: vec![lo, hi],
    })
}

/// Formats every tick in `domain` with either an explicit `ValueFormatSpec` or uniform
/// `domain.auto_decimals` grouped decimals, repeating unit affixes on every tick.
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
            let decimals = usize::from(domain.auto_decimals);
            for &tick in &domain.ticks {
                formatted.push(format_fixed_grouped(tick, decimals)?);
            }
        }
    }
    Ok(formatted)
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

pub(crate) fn normalize_f64_zero(value: f64) -> f64 {
    if value == 0.0 { 0.0 } else { value }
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
                        auto_decimals: mantissa.auto_decimals(exp),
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
                let auto_decimals = clamp_decimals_u8(dec_offset.saturating_sub(exp));
                let domain = NiceLinearDomain {
                    min: d_min,
                    max: half,
                    step,
                    auto_decimals,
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
    let auto_decimals = clamp_decimals_u8(0_i32.saturating_sub(exp));
    let domain = NiceLinearDomain {
        min: d_min,
        max: half,
        step,
        auto_decimals,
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

fn fallback_endpoint_decimals(lo: f64, hi: f64) -> u8 {
    let dec_lo = decimal_places_of(lo);
    let dec_hi = decimal_places_of(hi);
    dec_lo.max(dec_hi).min(MAX_FORMAT_DECIMALS as u8)
}

fn decimal_places_of(value: f64) -> u8 {
    let s = format!("{}", value.abs());
    match s.split_once('.') {
        Some((_, frac)) => frac.len().min(MAX_FORMAT_DECIMALS) as u8,
        None => 0,
    }
}

fn clamp_decimals_u8(raw: i32) -> u8 {
    raw.clamp(0, MAX_FORMAT_DECIMALS as i32) as u8
}

#[cfg(test)]
mod tests {
    use crate::charts::scales::{
        BandScale, LinearScale, NiceLinearDomain, compute_explicit_linear_ticks,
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
        assert_eq!(quarter.auto_decimals, 1);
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
        assert_eq!(tiny.auto_decimals, 12);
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

        // Explicit ValueFormatSpec overrides auto_decimals.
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
        assert_eq!(explicit.auto_decimals, 0);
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
        assert_eq!(fallback.auto_decimals, 2);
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
            auto_decimals: 0,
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
        assert_eq!(explicit.auto_decimals, 1);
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
            auto_decimals: 0,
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
            auto_decimals: 0,
            ticks: vec![1e307, 1e308],
        };
        assert!(matches!(
            format_ticks_with_mode(&overflow_domain, Some(&pct), TickUnitMode::TopOnly),
            Err(ChartError::Format(_))
        ));
    }
}
