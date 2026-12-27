//! Zero-regex numeric formatting (`ValueFormatSpec`) shared by charts and tables.
//!
//! Depends strictly on `std` and `thiserror`.

use std::cmp::Ordering;

/// Maximum decimal precision permitted in a `ValueFormatSpec`.
pub(crate) const MAX_FORMAT_DECIMALS: usize = 100;

/// Excel-parity significant decimal digit budget applied before `%` shifting and decimal rounding.
const EXCEL_SIG_FIGS: usize = 15;

/// Compact 21-range Unicode 16.0 General Category `Sc` (`Currency_Symbol`, 63 codepoints).
const UNICODE_SC_RANGES: &[(u32, u32)] = &[
    (0x0024, 0x0024),   // $
    (0x00A2, 0x00A5),   // ¢ £ ¤ ¥
    (0x058F, 0x058F),   // ֏
    (0x060B, 0x060B),   // ؋
    (0x07FE, 0x07FF),   // ߾ ߿
    (0x09F2, 0x09F3),   // ৲ ৳
    (0x09FB, 0x09FB),   // ৻
    (0x0AF1, 0x0AF1),   // ૱
    (0x0BF9, 0x0BF9),   // ௹
    (0x0E3F, 0x0E3F),   // ฿
    (0x17DB, 0x17DB),   // ៛
    (0x20A0, 0x20C0),   // ₠..⃀
    (0xA838, 0xA838),   // ꠸
    (0xFDFC, 0xFDFC),   // ﷼
    (0xFE69, 0xFE69),   // ﹩
    (0xFF04, 0xFF04),   // ＄
    (0xFFE0, 0xFFE1),   // ￠ ￡
    (0xFFE5, 0xFFE6),   // ￥ ￦
    (0x11FDD, 0x11FE0), // 𑿝..𑿠
    (0x1E2FF, 0x1E2FF), // 𞋿
    (0x1ECB0, 0x1ECB0), // 𞲰
];

/// Structured error returned when parsing or applying a `ValueFormatSpec`.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum FormatError {
    #[error("forbidden control character U+{code_point:04X} in format specifier")]
    ControlCharacter { code_point: u32 },
    #[error("invalid format specifier `{input}`")]
    InvalidSyntax { input: String },
    #[error("integer format specifier `d` cannot declare decimal precision in `{input}`")]
    PrecisionOnInteger { input: String },
    #[error("format precision {decimals} exceeds maximum {MAX_FORMAT_DECIMALS}")]
    PrecisionOutOfRange { decimals: usize },
    #[error("cannot format non-finite number")]
    NonFiniteValue,
    #[error("percentage scaling overflowed finite range")]
    PercentageOverflow,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum SignMode {
    MinusOnly,
    AlwaysPlus,
    AccountingParens,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum FormatKind {
    Default,
    Fixed,
    Integer,
    Percent,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum GroupingMode {
    None,
    Thousands,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum PositiveSignPolicy {
    SpecDefault,
    ForcePlus,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum AffixMode {
    Full,
    Bare,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum SigFigNormalization {
    Excel15,
    Exact,
}

/// Validated numeric format specification `<prefix>{:[+(]?[,]?[.<prec>]?[fd%]?}<suffix>`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ValueFormatSpec {
    raw: String,
    leading_prefix: String,
    currency_prefix: String,
    suffix: String,
    sign: SignMode,
    grouping: GroupingMode,
    decimals: Option<usize>,
    kind: FormatKind,
}

impl ValueFormatSpec {
    /// Parses and validates a format specification string without regex engines.
    pub fn parse(input: &str) -> Result<Self, FormatError> {
        for ch in input.chars() {
            if ch.is_control() {
                return Err(FormatError::ControlCharacter {
                    code_point: u32::from(ch),
                });
            }
        }

        let Some(open_idx) = input.find('{') else {
            return Err(FormatError::InvalidSyntax {
                input: input.to_owned(),
            });
        };
        let prefix = &input[..open_idx];
        if prefix.contains('}') {
            return Err(FormatError::InvalidSyntax {
                input: input.to_owned(),
            });
        }

        let after_open = &input[open_idx + 1..];
        let Some(close_rel) = after_open.find('}') else {
            return Err(FormatError::InvalidSyntax {
                input: input.to_owned(),
            });
        };
        let inner = &after_open[..close_rel];
        let suffix = &after_open[close_rel + 1..];

        if inner.contains('{') || suffix.contains('{') || suffix.contains('}') {
            return Err(FormatError::InvalidSyntax {
                input: input.to_owned(),
            });
        }

        let Some(mut rest) = inner.strip_prefix(':') else {
            return Err(FormatError::InvalidSyntax {
                input: input.to_owned(),
            });
        };

        let sign = if let Some(after_plus) = rest.strip_prefix('+') {
            rest = after_plus;
            SignMode::AlwaysPlus
        } else if let Some(after_paren) = rest.strip_prefix('(') {
            rest = after_paren;
            SignMode::AccountingParens
        } else {
            SignMode::MinusOnly
        };

        let grouping = if let Some(after_comma) = rest.strip_prefix(',') {
            rest = after_comma;
            GroupingMode::Thousands
        } else {
            GroupingMode::None
        };

        let parsed_decimals = if let Some(after_dot) = rest.strip_prefix('.') {
            let digit_len = after_dot.bytes().take_while(u8::is_ascii_digit).count();
            if digit_len == 0 {
                return Err(FormatError::InvalidSyntax {
                    input: input.to_owned(),
                });
            }
            let digits = &after_dot[..digit_len];
            rest = &after_dot[digit_len..];
            Some(digits.parse::<usize>().unwrap_or(usize::MAX))
        } else {
            None
        };

        let kind = match rest {
            "" => FormatKind::Default,
            "f" => FormatKind::Fixed,
            "d" => FormatKind::Integer,
            "%" => FormatKind::Percent,
            _ => {
                return Err(FormatError::InvalidSyntax {
                    input: input.to_owned(),
                });
            }
        };

        if kind == FormatKind::Integer && parsed_decimals.is_some() {
            return Err(FormatError::PrecisionOnInteger {
                input: input.to_owned(),
            });
        }

        if let Some(decimals) = parsed_decimals
            && decimals > MAX_FORMAT_DECIMALS
        {
            return Err(FormatError::PrecisionOutOfRange { decimals });
        }

        let decimals = match kind {
            FormatKind::Integer => Some(0),
            FormatKind::Default | FormatKind::Fixed | FormatKind::Percent => parsed_decimals,
        };

        let (leading_prefix, currency_prefix) = split_currency_prefix(prefix);

        Ok(Self {
            raw: input.to_owned(),
            leading_prefix: leading_prefix.to_owned(),
            currency_prefix: currency_prefix.to_owned(),
            suffix: suffix.to_owned(),
            sign,
            grouping,
            decimals,
            kind,
        })
    }

    /// Returns the original format specification string.
    pub fn as_str(&self) -> &str {
        &self.raw
    }

    /// Formats a finite `f64` according to this format specification.
    pub fn format(&self, value: f64) -> Result<String, FormatError> {
        self.format_inner(value, PositiveSignPolicy::SpecDefault, AffixMode::Full)
    }

    /// Formats a finite `f64` without leading prefix, currency prefix, `%`, or suffix while
    /// retaining percent `x100` scaling, `PercentageOverflow` checks, grouping, decimals,
    /// `-0.0` normalization, and sign formatting (`-`, `+`, or accounting parentheses).
    pub fn format_bare(&self, value: f64) -> Result<String, FormatError> {
        self.format_inner(value, PositiveSignPolicy::SpecDefault, AffixMode::Bare)
    }

    /// Formats a finite `f64` as a signed delta (`+` on positive, spec sign on negative, unsigned zero).
    pub fn format_signed_delta(&self, value: f64) -> Result<String, FormatError> {
        self.format_inner(value, PositiveSignPolicy::ForcePlus, AffixMode::Full)
    }

    fn format_inner(
        &self,
        value: f64,
        positive_sign: PositiveSignPolicy,
        affix_mode: AffixMode,
    ) -> Result<String, FormatError> {
        if !value.is_finite() {
            return Err(FormatError::NonFiniteValue);
        }

        let exp_shift = match self.kind {
            FormatKind::Percent => {
                if !(value * 100.0).is_finite() {
                    return Err(FormatError::PercentageOverflow);
                }
                2_i32
            }
            FormatKind::Default | FormatKind::Fixed | FormatKind::Integer => 0_i32,
        };
        let (digits, is_zero) = format_abs_decimal(
            value.abs(),
            self.decimals,
            exp_shift,
            self.grouping,
            SigFigNormalization::Excel15,
        );
        let (leading_prefix, currency_prefix, suffix, percent_str) = match affix_mode {
            AffixMode::Full => {
                let pct = match self.kind {
                    FormatKind::Percent => "%",
                    FormatKind::Default | FormatKind::Fixed | FormatKind::Integer => "",
                };
                (
                    self.leading_prefix.as_str(),
                    self.currency_prefix.as_str(),
                    self.suffix.as_str(),
                    pct,
                )
            }
            AffixMode::Bare => ("", "", "", ""),
        };

        if is_zero {
            let mut out = String::with_capacity(
                leading_prefix.len()
                    + currency_prefix.len()
                    + digits.len()
                    + percent_str.len()
                    + suffix.len(),
            );
            out.push_str(leading_prefix);
            out.push_str(currency_prefix);
            out.push_str(&digits);
            out.push_str(percent_str);
            out.push_str(suffix);
            return Ok(out);
        }

        if value < 0.0 {
            match self.sign {
                SignMode::AccountingParens => {
                    let mut out = String::with_capacity(
                        leading_prefix.len()
                            + currency_prefix.len()
                            + digits.len()
                            + percent_str.len()
                            + suffix.len()
                            + 2,
                    );
                    out.push_str(leading_prefix);
                    out.push('(');
                    out.push_str(currency_prefix);
                    out.push_str(&digits);
                    out.push_str(percent_str);
                    out.push_str(suffix);
                    out.push(')');
                    Ok(out)
                }
                SignMode::MinusOnly | SignMode::AlwaysPlus => {
                    let mut out = String::with_capacity(
                        leading_prefix.len()
                            + 1
                            + currency_prefix.len()
                            + digits.len()
                            + percent_str.len()
                            + suffix.len(),
                    );
                    out.push_str(leading_prefix);
                    out.push('-');
                    out.push_str(currency_prefix);
                    out.push_str(&digits);
                    out.push_str(percent_str);
                    out.push_str(suffix);
                    Ok(out)
                }
            }
        } else {
            let emit_plus = match positive_sign {
                PositiveSignPolicy::ForcePlus => true,
                PositiveSignPolicy::SpecDefault => match self.sign {
                    SignMode::AlwaysPlus => true,
                    SignMode::MinusOnly | SignMode::AccountingParens => false,
                },
            };
            let mut out = String::with_capacity(
                leading_prefix.len()
                    + usize::from(emit_plus)
                    + currency_prefix.len()
                    + digits.len()
                    + percent_str.len()
                    + suffix.len(),
            );
            out.push_str(leading_prefix);
            if emit_plus {
                out.push('+');
            }
            out.push_str(currency_prefix);
            out.push_str(&digits);
            out.push_str(percent_str);
            out.push_str(suffix);
            Ok(out)
        }
    }
}

/// Formats a finite `f64` using an optional `ValueFormatSpec` (defaults to grouped minimal decimals).
pub fn format_number(value: f64, spec: Option<&ValueFormatSpec>) -> Result<String, FormatError> {
    if let Some(spec) = spec {
        return spec.format(value);
    }
    format_default(
        value,
        None,
        GroupingMode::Thousands,
        PositiveSignPolicy::SpecDefault,
        SigFigNormalization::Excel15,
    )
}

/// Formats a finite `f64` as a signed delta using an optional `ValueFormatSpec`.
pub fn format_signed_delta(
    value: f64,
    spec: Option<&ValueFormatSpec>,
) -> Result<String, FormatError> {
    if let Some(spec) = spec {
        return spec.format_signed_delta(value);
    }
    format_default(
        value,
        None,
        GroupingMode::Thousands,
        PositiveSignPolicy::ForcePlus,
        SigFigNormalization::Excel15,
    )
}

/// Shared crate-internal fixed-precision grouped formatter used for uniform auto axis ticks.
pub(crate) fn format_fixed_grouped(value: f64, decimals: usize) -> Result<String, FormatError> {
    if decimals > MAX_FORMAT_DECIMALS {
        return Err(FormatError::PrecisionOutOfRange { decimals });
    }
    format_default(
        value,
        Some(decimals),
        GroupingMode::Thousands,
        PositiveSignPolicy::SpecDefault,
        SigFigNormalization::Exact,
    )
}

fn format_default(
    value: f64,
    decimals: Option<usize>,
    grouping: GroupingMode,
    positive_sign: PositiveSignPolicy,
    normalization: SigFigNormalization,
) -> Result<String, FormatError> {
    if !value.is_finite() {
        return Err(FormatError::NonFiniteValue);
    }
    let (digits, is_zero) = format_abs_decimal(value.abs(), decimals, 0, grouping, normalization);
    if is_zero {
        return Ok(digits);
    }
    if value < 0.0 {
        let mut out = String::with_capacity(digits.len() + 1);
        out.push('-');
        out.push_str(&digits);
        Ok(out)
    } else {
        match positive_sign {
            PositiveSignPolicy::ForcePlus => {
                let mut out = String::with_capacity(digits.len() + 1);
                out.push('+');
                out.push_str(&digits);
                Ok(out)
            }
            PositiveSignPolicy::SpecDefault => Ok(digits),
        }
    }
}

fn format_abs_decimal(
    abs_val: f64,
    decimals: Option<usize>,
    exp_shift: i32,
    grouping: GroupingMode,
    normalization: SigFigNormalization,
) -> (String, bool) {
    if abs_val == 0.0 {
        return (format_zero_digits(decimals), true);
    }

    let Some((mut digits, mut exp10)) = extract_scientific_digits(abs_val) else {
        return (format_zero_digits(decimals), true);
    };

    match normalization {
        SigFigNormalization::Excel15 => {
            round_sig_figs_half_away(&mut digits, &mut exp10, EXCEL_SIG_FIGS);
        }
        SigFigNormalization::Exact => {}
    }

    exp10 = exp10.saturating_add(exp_shift);

    if let Some(prec) = decimals {
        let keep_signed = i64::from(exp10) + (prec as i64) + 1;
        if keep_signed < 0 {
            return (format_zero_digits(Some(prec)), true);
        }
        if keep_signed == 0 {
            if digits.first().copied().is_some_and(|d| d >= b'5') {
                digits.clear();
                digits.push(b'1');
                exp10 = -(prec as i32);
            } else {
                return (format_zero_digits(Some(prec)), true);
            }
        } else {
            let keep = usize::try_from(keep_signed).unwrap_or(usize::MAX);
            round_sig_figs_half_away(&mut digits, &mut exp10, keep);
        }
    }

    (render_decimal(&digits, exp10, decimals, grouping), false)
}

fn format_zero_digits(decimals: Option<usize>) -> String {
    match decimals {
        None | Some(0) => "0".to_owned(),
        Some(prec) => {
            let mut out = String::with_capacity(2 + prec);
            out.push_str("0.");
            for _ in 0..prec {
                out.push('0');
            }
            out
        }
    }
}

fn extract_scientific_digits(abs_val: f64) -> Option<(Vec<u8>, i32)> {
    let sci = format!("{abs_val:e}");
    let (mantissa, exp_str) = sci.split_once('e')?;
    let exp10 = exp_str.parse::<i32>().ok()?;
    let mut digits = Vec::with_capacity(mantissa.len());
    for byte in mantissa.bytes() {
        if byte.is_ascii_digit() {
            digits.push(byte);
        }
    }
    while digits.last() == Some(&b'0') {
        digits.pop();
    }
    if digits.is_empty() {
        return None;
    }
    Some((digits, exp10))
}

/// Rounds `digits` (non-empty significant decimal digits with `digits[0]` at `10^exp10`)
/// to at most `keep` significant digits (`keep >= 1`) using half-away-from-zero,
/// propagating all-9 carries into `exp10` and stripping trailing zeros.
fn round_sig_figs_half_away(digits: &mut Vec<u8>, exp10: &mut i32, keep: usize) {
    if keep == 0 {
        return;
    }
    if let Some(&guard) = digits.get(keep) {
        digits.truncate(keep);
        if guard >= b'5' {
            let mut carry = true;
            for digit in digits.iter_mut().rev() {
                if *digit < b'9' {
                    *digit += 1;
                    carry = false;
                    break;
                }
                *digit = b'0';
            }
            if carry {
                digits.clear();
                digits.push(b'1');
                *exp10 = exp10.saturating_add(1);
            }
        }
    }
    while digits.last() == Some(&b'0') {
        digits.pop();
    }
}

fn render_decimal(
    digits: &[u8],
    exp10: i32,
    decimals: Option<usize>,
    grouping: GroupingMode,
) -> String {
    if exp10 >= 0 {
        let int_len = (exp10.unsigned_abs() as usize) + 1;
        let comma_count = match grouping {
            GroupingMode::None => 0,
            GroupingMode::Thousands => int_len.saturating_sub(1) / 3,
        };
        if let Some((int_bytes, frac_bytes)) = digits.split_at_checked(int_len) {
            let frac_len = match decimals {
                None => frac_bytes.len(),
                Some(prec) => prec,
            };
            let cap = int_len + comma_count + if frac_len > 0 { 1 + frac_len } else { 0 };
            let mut out = String::with_capacity(cap);
            push_integer_digits(&mut out, int_bytes, 0, grouping);
            if frac_len > 0 {
                out.push('.');
                for &b in frac_bytes.iter().take(frac_len) {
                    out.push(char::from(b));
                }
                for _ in frac_bytes.len()..frac_len {
                    out.push('0');
                }
            }
            out
        } else {
            let trailing_int_zeros = int_len.saturating_sub(digits.len());
            let frac_zeros = decimals.unwrap_or(0);
            let cap = int_len + comma_count + if frac_zeros > 0 { 1 + frac_zeros } else { 0 };
            let mut out = String::with_capacity(cap);
            push_integer_digits(&mut out, digits, trailing_int_zeros, grouping);
            if frac_zeros > 0 {
                out.push('.');
                for _ in 0..frac_zeros {
                    out.push('0');
                }
            }
            out
        }
    } else {
        let leading_frac_zeros = (exp10.unsigned_abs() as usize).saturating_sub(1);
        let written_frac = leading_frac_zeros + digits.len();
        let target_frac = decimals.unwrap_or(written_frac);
        if target_frac == 0 {
            return "0".to_owned();
        }
        let mut out = String::with_capacity(2 + target_frac);
        out.push_str("0.");
        let mut emitted = 0_usize;
        for _ in 0..leading_frac_zeros.min(target_frac) {
            out.push('0');
            emitted += 1;
        }
        for &b in digits.iter().take(target_frac.saturating_sub(emitted)) {
            out.push(char::from(b));
            emitted += 1;
        }
        for _ in emitted..target_frac {
            out.push('0');
        }
        out
    }
}

fn push_integer_digits(
    out: &mut String,
    prefix_digits: &[u8],
    trailing_zeros: usize,
    grouping: GroupingMode,
) {
    let total_len = prefix_digits.len() + trailing_zeros;
    let group_thousands = match grouping {
        GroupingMode::None => false,
        GroupingMode::Thousands => true,
    };
    for (idx, &digit) in prefix_digits.iter().enumerate() {
        if group_thousands && idx > 0 && (total_len - idx).is_multiple_of(3) {
            out.push(',');
        }
        out.push(char::from(digit));
    }
    for zero_offset in 0..trailing_zeros {
        let idx = prefix_digits.len() + zero_offset;
        if group_thousands && idx > 0 && (total_len - idx).is_multiple_of(3) {
            out.push(',');
        }
        out.push('0');
    }
}

fn is_currency_symbol(ch: char) -> bool {
    let cp = u32::from(ch);
    UNICODE_SC_RANGES
        .binary_search_by(|&(start, end)| {
            if cp < start {
                Ordering::Greater
            } else if cp > end {
                Ordering::Less
            } else {
                Ordering::Equal
            }
        })
        .is_ok()
}

/// Splits `<prefix>` into `(leading, currency)` when `<prefix>` ends with a Unicode `Sc`
/// currency symbol, optionally preceded by `[A-Z]{1,3}` bounded on the left by start-of-string
/// or `!ch.is_alphanumeric()`.
fn split_currency_prefix(prefix: &str) -> (&str, &str) {
    let Some((sym_idx, last_ch)) = prefix.char_indices().next_back() else {
        return (prefix, "");
    };
    if !is_currency_symbol(last_ch) {
        return (prefix, "");
    }

    let before_sym = &prefix[..sym_idx];
    let mut code_start = sym_idx;
    let mut upper_count = 0_usize;
    for (idx, ch) in before_sym.char_indices().rev() {
        if ch.is_ascii_uppercase() {
            code_start = idx;
            upper_count += 1;
        } else {
            break;
        }
    }

    if (1..=3).contains(&upper_count) {
        let left_bounded = before_sym[..code_start]
            .chars()
            .next_back()
            .is_none_or(|ch| !ch.is_alphanumeric());
        if left_bounded {
            return (&prefix[..code_start], &prefix[code_start..]);
        }
    }

    (&prefix[..sym_idx], &prefix[sym_idx..])
}

#[cfg(test)]
mod tests {
    use crate::format::{
        FormatError, MAX_FORMAT_DECIMALS, UNICODE_SC_RANGES, ValueFormatSpec, format_fixed_grouped,
        format_number, format_signed_delta, is_currency_symbol,
    };

    #[test]
    fn unicode_sc_table_has_expected_ranges_and_codepoint_count() {
        assert_eq!(UNICODE_SC_RANGES.len(), 21);
        let total: u32 = UNICODE_SC_RANGES
            .iter()
            .map(|&(start, end)| {
                assert!(start <= end);
                end - start + 1
            })
            .sum();
        assert_eq!(total, 63);
        for window in UNICODE_SC_RANGES.windows(2) {
            assert!(window[0].1 < window[1].0);
        }
        assert!(is_currency_symbol('$'));
        assert!(is_currency_symbol('€'));
        assert!(is_currency_symbol('£'));
        assert!(is_currency_symbol('¥'));
        assert!(is_currency_symbol('₹'));
        assert!(is_currency_symbol('₿'));
        assert!(!is_currency_symbol('A'));
        assert!(!is_currency_symbol(' '));
    }

    #[test]
    fn scenario_1_financial_currency_accounting_percent_and_delta_formatting() {
        let usd_1 = ValueFormatSpec::parse("${:,.1f}M").unwrap();
        assert_eq!(usd_1.as_str(), "${:,.1f}M");
        assert_eq!(usd_1.format(1234.56).unwrap(), "$1,234.6M");
        assert_eq!(usd_1.format(-45.0).unwrap(), "-$45.0M");
        assert_eq!(usd_1.format(0.0).unwrap(), "$0.0M");

        let usd_0 = ValueFormatSpec::parse("${:,.0f}M").unwrap();
        assert_eq!(usd_0.format(-45.0).unwrap(), "-$45M");
        assert_eq!(usd_0.format(1250.0).unwrap(), "$1,250M");

        let usd_plus = ValueFormatSpec::parse("${:+.0f}M").unwrap();
        assert_eq!(usd_plus.format(45.0).unwrap(), "+$45M");
        assert_eq!(usd_plus.format(-45.0).unwrap(), "-$45M");
        assert_eq!(usd_plus.format(0.0).unwrap(), "$0M");
        assert_eq!(usd_plus.format(-0.001).unwrap(), "$0M");

        let acct_plain = ValueFormatSpec::parse("{:(,.1f}").unwrap();
        assert_eq!(acct_plain.format(-45.0).unwrap(), "(45.0)");
        assert_eq!(acct_plain.format(45.0).unwrap(), "45.0");
        assert_eq!(acct_plain.format(-0.001).unwrap(), "0.0");

        let acct_usd = ValueFormatSpec::parse("${:(,.0f}M").unwrap();
        assert_eq!(acct_usd.format(-45.0).unwrap(), "($45M)");
        assert_eq!(acct_usd.format(45.0).unwrap(), "$45M");
        assert_eq!(acct_usd.format_signed_delta(38.0).unwrap(), "+$38M");
        assert_eq!(acct_usd.format_signed_delta(-14.0).unwrap(), "($14M)");
        assert_eq!(acct_usd.format_signed_delta(0.0).unwrap(), "$0M");
        assert_eq!(acct_usd.format_signed_delta(-0.001).unwrap(), "$0M");

        let prefixed_acct = ValueFormatSpec::parse("Rev: US${:(,.0f}M").unwrap();
        assert_eq!(prefixed_acct.format(-45.0).unwrap(), "Rev: (US$45M)");
        assert_eq!(prefixed_acct.format(45.0).unwrap(), "Rev: US$45M");
        assert_eq!(
            prefixed_acct.format_signed_delta(45.0).unwrap(),
            "Rev: +US$45M"
        );

        let prefixed_minus = ValueFormatSpec::parse("Rev: US${:,.0f}M").unwrap();
        assert_eq!(prefixed_minus.format(-45.0).unwrap(), "Rev: -US$45M");

        let eur = ValueFormatSpec::parse("€{:,.2f}").unwrap();
        assert_eq!(eur.format(-1234.5).unwrap(), "-€1,234.50");
        assert_eq!(eur.format(1234.5).unwrap(), "€1,234.50");

        let abcd_usd = ValueFormatSpec::parse("ABCD${:,.0f}").unwrap();
        assert_eq!(abcd_usd.format(-45.0).unwrap(), "ABCD-$45");

        let alnum_left = ValueFormatSpec::parse("fooUS${:,.0f}").unwrap();
        assert_eq!(alnum_left.format(-45.0).unwrap(), "fooUS-$45");

        let pct = ValueFormatSpec::parse("{:.1%}").unwrap();
        assert_eq!(pct.format(0.342).unwrap(), "34.2%");
        assert_eq!(pct.format(-0.342).unwrap(), "-34.2%");
        assert_eq!(pct.format(-0.0001).unwrap(), "0.0%");

        let int_grouped = ValueFormatSpec::parse("{:,d}").unwrap();
        assert_eq!(int_grouped.format(12345.6).unwrap(), "12,346");
        assert_eq!(int_grouped.format(-12345.4).unwrap(), "-12,345");
        assert_eq!(int_grouped.format(-0.1).unwrap(), "0");

        // Omitted precision / type variants and multi-letter currency codes.
        let bare = ValueFormatSpec::parse("{:}").unwrap();
        assert_eq!(bare.format(1234.5).unwrap(), "1234.5");
        assert_eq!(bare.format(-0.0).unwrap(), "0");

        let grouped_bare = ValueFormatSpec::parse("{:,}").unwrap();
        assert_eq!(grouped_bare.format(1234.5).unwrap(), "1,234.5");

        let hkd = ValueFormatSpec::parse("HK${:,.0f}").unwrap();
        assert_eq!(hkd.format(-50.0).unwrap(), "-HK$50");

        let cad = ValueFormatSpec::parse("CAD${:(,.0f}").unwrap();
        assert_eq!(cad.format(-50.0).unwrap(), "(CAD$50)");

        let gbp = ValueFormatSpec::parse("£{:,.2f}").unwrap();
        assert_eq!(gbp.format(-12.5).unwrap(), "-£12.50");

        let jpy = ValueFormatSpec::parse("¥{:,.0f}").unwrap();
        assert_eq!(jpy.format(-5000.0).unwrap(), "-¥5,000");

        let inr = ValueFormatSpec::parse("₹{:,.0f}").unwrap();
        assert_eq!(inr.format(-250.0).unwrap(), "-₹250");
    }

    #[test]
    fn scenario_1_post_rounding_negative_zero_large_numbers_and_default_helpers() {
        let fixed_1 = ValueFormatSpec::parse("{:.1f}").unwrap();
        assert_eq!(fixed_1.format(-0.001).unwrap(), "0.0");
        assert_eq!(fixed_1.format(-0.0).unwrap(), "0.0");
        assert_eq!(fixed_1.format(0.0).unwrap(), "0.0");

        let grouped_0 = ValueFormatSpec::parse("{:,.0f}").unwrap();
        assert_eq!(
            grouped_0.format(1e22).unwrap(),
            "10,000,000,000,000,000,000,000"
        );
        assert_eq!(
            grouped_0.format(-1e22).unwrap(),
            "-10,000,000,000,000,000,000,000"
        );

        assert_eq!(format_number(45.25, None).unwrap(), "45.25");
        assert_eq!(format_number(-0.0, None).unwrap(), "0");
        assert_eq!(format_number(-1234.5, None).unwrap(), "-1,234.5");
        assert_eq!(
            format_number(1e22, None).unwrap(),
            "10,000,000,000,000,000,000,000"
        );
        assert_eq!(format_number(-45.0, Some(&grouped_0)).unwrap(), "-45");

        assert_eq!(format_signed_delta(38.0, None).unwrap(), "+38");
        assert_eq!(format_signed_delta(-14.5, None).unwrap(), "-14.5");
        assert_eq!(format_signed_delta(-0.0, None).unwrap(), "0");
        let acct_usd = ValueFormatSpec::parse("${:(,.0f}M").unwrap();
        assert_eq!(format_signed_delta(38.0, Some(&acct_usd)).unwrap(), "+$38M");
        assert_eq!(
            format_signed_delta(-14.0, Some(&acct_usd)).unwrap(),
            "($14M)"
        );
        assert_eq!(format_signed_delta(0.0, Some(&acct_usd)).unwrap(), "$0M");

        let max_prec = ValueFormatSpec::parse(&format!("{{:.{MAX_FORMAT_DECIMALS}f}}")).unwrap();
        assert!(max_prec.format(1.5).unwrap().starts_with("1.500000"));
        assert_eq!(format_fixed_grouped(2.5, 1).unwrap(), "2.5");
        assert_eq!(format_fixed_grouped(-0.001, 1).unwrap(), "0.0");
    }

    #[test]
    fn scenario_1_rejects_invalid_specs_and_non_finite_or_overflow_values() {
        for (bad, expected_cp) in [
            ("\t{:.1f}", 0x0009),
            ("{:.1f}\n", 0x000A),
            ("\0{:.1f}", 0x0000),
            ("{:\x1F}", 0x001F),
        ] {
            assert_eq!(
                ValueFormatSpec::parse(bad).unwrap_err(),
                FormatError::ControlCharacter {
                    code_point: expected_cp
                }
            );
        }

        for bad in [
            "",
            "plain",
            "{}",
            "{.1f}",
            "{:.1f",
            ":.1f}",
            "{{:.1f}}",
            "{:.1f}{:.1f}",
            "}{:.1f}",
            "{:.f}",
            "{:.}",
            "{:+(,.1f}",
            "{:,,f}",
            "{:.1g}",
            "{:05d}",
        ] {
            assert_eq!(
                ValueFormatSpec::parse(bad).unwrap_err(),
                FormatError::InvalidSyntax {
                    input: bad.to_owned()
                },
                "expected InvalidSyntax for `{bad}`"
            );
        }

        assert_eq!(
            ValueFormatSpec::parse("{:.2d}").unwrap_err(),
            FormatError::PrecisionOnInteger {
                input: "{:.2d}".to_owned()
            }
        );
        assert_eq!(
            ValueFormatSpec::parse("{:.0d}").unwrap_err(),
            FormatError::PrecisionOnInteger {
                input: "{:.0d}".to_owned()
            }
        );
        assert_eq!(
            ValueFormatSpec::parse("{:.101f}").unwrap_err(),
            FormatError::PrecisionOutOfRange { decimals: 101 }
        );
        assert_eq!(
            ValueFormatSpec::parse("{:.999999999999999999999999999f}").unwrap_err(),
            FormatError::PrecisionOutOfRange {
                decimals: usize::MAX
            }
        );

        let fixed = ValueFormatSpec::parse("{:.1f}").unwrap();
        let pct = ValueFormatSpec::parse("{:.1%}").unwrap();
        for non_finite in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            assert_eq!(
                fixed.format(non_finite).unwrap_err(),
                FormatError::NonFiniteValue
            );
            assert_eq!(
                fixed.format_signed_delta(non_finite).unwrap_err(),
                FormatError::NonFiniteValue
            );
            assert_eq!(
                pct.format(non_finite).unwrap_err(),
                FormatError::NonFiniteValue
            );
            assert_eq!(
                format_number(non_finite, None).unwrap_err(),
                FormatError::NonFiniteValue
            );
            assert_eq!(
                format_signed_delta(non_finite, None).unwrap_err(),
                FormatError::NonFiniteValue
            );
        }

        assert_eq!(
            pct.format(1e308).unwrap_err(),
            FormatError::PercentageOverflow
        );
        assert_eq!(
            pct.format(-1e308).unwrap_err(),
            FormatError::PercentageOverflow
        );
    }

    #[test]
    fn scenario_1_percent_without_precision_uses_exact_decimal_shift() {
        let pct = ValueFormatSpec::parse("{:%}").unwrap();
        let pct_grouped = ValueFormatSpec::parse("{:,%}").unwrap();
        let pct_signed = ValueFormatSpec::parse("{:+%}").unwrap();

        for (value, expected) in [
            (0.29, "29%"),
            (0.14, "14%"),
            (0.57, "57%"),
            (0.07, "7%"),
            (0.125, "12.5%"),
            (0.005, "0.5%"),
            (1.2, "120%"),
            (12.3456, "1234.56%"),
            (-0.29, "-29%"),
            (-0.0, "0%"),
            (0.0, "0%"),
        ] {
            assert_eq!(
                pct.format(value).unwrap(),
                expected,
                "unexpected `{{:%}}` output for {value}"
            );
        }
        assert_eq!(pct_grouped.format(12.3456).unwrap(), "1,234.56%");
        assert_eq!(pct_grouped.format(0.29).unwrap(), "29%");
        assert_eq!(pct_signed.format(0.29).unwrap(), "+29%");
        assert_eq!(pct_signed.format(-0.0).unwrap(), "0%");
        let pct_parens = ValueFormatSpec::parse("{:(%}").unwrap();
        assert_eq!(pct_parens.format(-0.29).unwrap(), "(29%)");
        assert_eq!(pct_parens.format(-0.0).unwrap(), "0%");
        assert_eq!(pct.format(1e-10).unwrap(), "0.00000001%");
        assert_eq!(pct.format(1e25).unwrap(), "1000000000000000000000000000%");
        let min_sub = pct.format(5e-324).unwrap();
        assert_eq!(min_sub, format!("0.{}5%", "0".repeat(321)));
        assert_eq!(pct.format_signed_delta(0.14).unwrap(), "+14%");
        assert_eq!(
            pct.format(1e308).unwrap_err(),
            FormatError::PercentageOverflow
        );
        assert_eq!(
            pct.format(-1e308).unwrap_err(),
            FormatError::PercentageOverflow
        );
        assert_eq!(
            pct_grouped.format(1e308).unwrap_err(),
            FormatError::PercentageOverflow
        );
    }

    #[test]
    fn excel_parity_midpoints_and_binary64_arithmetic() {
        let pct_1 = ValueFormatSpec::parse("{:.1%}").unwrap();
        let pp_1 = ValueFormatSpec::parse("{:+.1f} pp").unwrap();
        let pp_unsigned = ValueFormatSpec::parse("{:.1f} pp").unwrap();
        let pct_0 = ValueFormatSpec::parse("{:.0%}").unwrap();
        let fixed_2 = ValueFormatSpec::parse("{:.2f}").unwrap();
        let fixed_1 = ValueFormatSpec::parse("{:.1f}").unwrap();
        let fixed_0 = ValueFormatSpec::parse("{:.0f}").unwrap();
        let int_d = ValueFormatSpec::parse("{:d}").unwrap();

        assert_eq!(pct_1.format(0.7 + 0.1435).unwrap(), "84.4%");
        assert_eq!(pct_1.format(0.8435).unwrap(), "84.4%");
        assert_eq!(pp_1.format(14.35).unwrap(), "+14.4 pp");
        assert_eq!(pct_1.format(0.1435).unwrap(), "14.4%");
        assert_eq!(pct_0.format(0.145).unwrap(), "15%");
        assert_eq!(pct_0.format(0.285).unwrap(), "29%");
        assert_eq!(fixed_2.format(2.675).unwrap(), "2.68");
        assert_eq!(fixed_1.format(1.25).unwrap(), "1.3");
        assert_eq!(fixed_0.format(2.5).unwrap(), "3");
        assert_eq!(fixed_0.format(-2.5).unwrap(), "-3");
        assert_eq!(int_d.format(2.5).unwrap(), "3");
        assert_eq!(int_d.format(-2.5).unwrap(), "-3");

        assert_eq!(format_number(0.7 + 0.1435, Some(&pct_1)).unwrap(), "84.4%");
        assert_eq!(format_number(14.35, Some(&pp_1)).unwrap(), "+14.4 pp");
        assert_eq!(
            format_signed_delta(14.35, Some(&pp_unsigned)).unwrap(),
            "+14.4 pp"
        );
        assert_eq!(format_signed_delta(2.5, Some(&fixed_0)).unwrap(), "+3");
        assert_eq!(format_signed_delta(-2.5, Some(&fixed_0)).unwrap(), "-3");
        assert_eq!(format_signed_delta(2.5, Some(&int_d)).unwrap(), "+3");
        assert_eq!(format_signed_delta(-2.5, Some(&int_d)).unwrap(), "-3");
    }

    #[test]
    fn excel_parity_omitted_precision_default_and_percent_normalization() {
        let bare = ValueFormatSpec::parse("{:}").unwrap();
        let pct = ValueFormatSpec::parse("{:%}").unwrap();

        assert_eq!(format_number(0.1 + 0.2, None).unwrap(), "0.3");
        assert_eq!(bare.format(0.1 + 0.2).unwrap(), "0.3");
        assert_eq!(format_number(0.7 + 0.1435, None).unwrap(), "0.8435");
        assert_eq!(bare.format(0.7 + 0.1435).unwrap(), "0.8435");
        assert_eq!(pct.format(0.7 + 0.1435).unwrap(), "84.35%");
        assert_eq!(pct.format(0.29).unwrap(), "29%");
        assert_eq!(pct.format(0.0).unwrap(), "0%");
        assert_eq!(pct.format(-0.0).unwrap(), "0%");
        assert_eq!(
            format_number(1_234_567_890_123_456.0, None).unwrap(),
            "1,234,567,890,123,460"
        );
        assert_eq!(
            bare.format(1_234_567_890_123_456.0).unwrap(),
            "1234567890123460"
        );
        assert_eq!(
            format_number(1e22, None).unwrap(),
            "10,000,000,000,000,000,000,000"
        );
        assert_eq!(bare.format(1e22).unwrap(), "10000000000000000000000");
        assert_eq!(pct.format(1e25).unwrap(), "1000000000000000000000000000%");
        assert_eq!(
            pct.format(5e-324).unwrap(),
            format!("0.{}5%", "0".repeat(321))
        );
    }

    #[test]
    fn excel_parity_carry_post_rounding_zero_and_max_precision() {
        let bare = ValueFormatSpec::parse("{:}").unwrap();
        let fixed_2 = ValueFormatSpec::parse("{:.2f}").unwrap();
        let fixed_1 = ValueFormatSpec::parse("{:.1f}").unwrap();
        let grouped_1 = ValueFormatSpec::parse("{:,.1f}").unwrap();
        let plus_usd_0 = ValueFormatSpec::parse("${:+.0f}").unwrap();
        let parens_1 = ValueFormatSpec::parse("{:(.1f}").unwrap();
        let fixed_20 = ValueFormatSpec::parse("{:.20f}").unwrap();
        let fixed_100 = ValueFormatSpec::parse("{:.100f}").unwrap();
        let fixed_0 = ValueFormatSpec::parse("{:.0f}").unwrap();

        assert_eq!(fixed_2.format(0.9999999999999999).unwrap(), "1.00");
        assert_eq!(bare.format(0.9999999999999999).unwrap(), "1");
        assert_eq!(fixed_1.format(9.95).unwrap(), "10.0");
        assert_eq!(grouped_1.format(999.95).unwrap(), "1,000.0");
        assert_eq!(fixed_1.format(-0.05).unwrap(), "-0.1");
        assert_eq!(fixed_1.format(-0.049).unwrap(), "0.0");
        assert_eq!(fixed_1.format(-0.001).unwrap(), "0.0");
        assert_eq!(plus_usd_0.format(-0.001).unwrap(), "$0");
        assert_eq!(plus_usd_0.format(0.001).unwrap(), "$0");
        assert_eq!(parens_1.format(-0.049).unwrap(), "0.0");
        assert_eq!(fixed_20.format(0.1).unwrap(), "0.10000000000000000000");
        assert_eq!(
            fixed_100.format(1.5).unwrap(),
            format!("1.5{}", "0".repeat(99))
        );
        assert_eq!(
            fixed_100.format(5e-101).unwrap(),
            format!("0.{}1", "0".repeat(99))
        );
        assert_eq!(
            fixed_100.format(-5e-101).unwrap(),
            format!("-0.{}1", "0".repeat(99))
        );
        assert_eq!(
            fixed_100.format(-4.9e-101).unwrap(),
            format!("0.{}", "0".repeat(100))
        );

        let max_formatted = fixed_0.format(f64::MAX).unwrap();
        assert_eq!(max_formatted.len(), 309);
        assert_eq!(max_formatted, format!("179769313486232{}", "0".repeat(294)));
    }

    #[test]
    fn format_fixed_grouped_uses_exact_half_away_without_excel15_rounding() {
        assert_eq!(format_fixed_grouped(2.5, 0).unwrap(), "3");
        assert_eq!(format_fixed_grouped(-2.5, 0).unwrap(), "-3");
        assert_eq!(format_fixed_grouped(1.25, 1).unwrap(), "1.3");
        assert_eq!(format_fixed_grouped(-0.05, 1).unwrap(), "-0.1");
        assert_eq!(format_fixed_grouped(-0.049, 1).unwrap(), "0.0");
        assert_eq!(
            format_fixed_grouped(1_234_567_890_123_456.0, 0).unwrap(),
            "1,234,567,890,123,456"
        );
        assert_eq!(
            format_fixed_grouped(1.0_f64.next_up(), 16).unwrap(),
            "1.0000000000000002"
        );

        // Contrast against Excel15 ValueFormatSpec on the same 16-digit safe integer.
        let grouped_0 = ValueFormatSpec::parse("{:,.0f}").unwrap();
        assert_eq!(
            grouped_0.format(1_234_567_890_123_456.0).unwrap(),
            "1,234,567,890,123,460"
        );
    }

    #[test]
    fn format_bare_strips_affixes_while_retaining_scaling_signs_grouping_and_errors() {
        let usd = ValueFormatSpec::parse("${:,.1f}M").unwrap();
        assert_eq!(usd.format_bare(1234.56).unwrap(), "1,234.6");
        assert_eq!(usd.format_bare(-45.0).unwrap(), "-45.0");
        assert_eq!(usd.format_bare(0.0).unwrap(), "0.0");
        assert_eq!(usd.format_bare(-0.0).unwrap(), "0.0");
        assert_eq!(usd.format_bare(-0.001).unwrap(), "0.0");

        let acct = ValueFormatSpec::parse("${:(,.0f}M").unwrap();
        assert_eq!(acct.format_bare(-45.0).unwrap(), "(45)");
        assert_eq!(acct.format_bare(45.0).unwrap(), "45");
        assert_eq!(acct.format_bare(0.0).unwrap(), "0");
        assert_eq!(acct.format_bare(-0.001).unwrap(), "0");

        let prefixed_plus = ValueFormatSpec::parse("Rev: US${:+.0f}M").unwrap();
        assert_eq!(prefixed_plus.format_bare(45.0).unwrap(), "+45");
        assert_eq!(prefixed_plus.format_bare(-45.0).unwrap(), "-45");
        assert_eq!(prefixed_plus.format_bare(0.0).unwrap(), "0");

        let pct_1 = ValueFormatSpec::parse("{:.1%}").unwrap();
        assert_eq!(pct_1.format_bare(0.342).unwrap(), "34.2");
        assert_eq!(pct_1.format_bare(-0.342).unwrap(), "-34.2");
        assert_eq!(pct_1.format_bare(0.0).unwrap(), "0.0");
        assert_eq!(
            pct_1.format_bare(1e308).unwrap_err(),
            FormatError::PercentageOverflow
        );
        assert_eq!(
            pct_1.format_bare(-1e308).unwrap_err(),
            FormatError::PercentageOverflow
        );

        let pct_0 = ValueFormatSpec::parse("{:.0%}").unwrap();
        assert_eq!(pct_0.format_bare(0.5).unwrap(), "50");
        assert_eq!(pct_0.format_bare(-0.25).unwrap(), "-25");

        let mult = ValueFormatSpec::parse("{:.1f}x").unwrap();
        assert_eq!(mult.format_bare(12.5).unwrap(), "12.5");
        assert_eq!(mult.format_bare(-3.25).unwrap(), "-3.3");

        let bps = ValueFormatSpec::parse("{:,d} bps").unwrap();
        assert_eq!(bps.format_bare(1250.0).unwrap(), "1,250");
        assert_eq!(bps.format_bare(-50.0).unwrap(), "-50");
        assert_eq!(bps.format_bare(-0.1).unwrap(), "0");

        for non_finite in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            assert_eq!(
                usd.format_bare(non_finite).unwrap_err(),
                FormatError::NonFiniteValue
            );
            assert_eq!(
                pct_1.format_bare(non_finite).unwrap_err(),
                FormatError::NonFiniteValue
            );
        }
    }
}
