//! Finite, `-0.0`-normalized PostScript point geometry (`1pt = 1/72in`).

use std::cmp::Ordering;
use std::fmt;
use std::hash::{Hash, Hasher};

use serde::{Deserialize, Serialize};

/// Validation failure reason for geometry values.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum GeometryErrorKind {
    NonFinite,
    Negative,
    NonPositive,
}

impl fmt::Display for GeometryErrorKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NonFinite => f.write_str("must be finite"),
            Self::Negative => f.write_str("must be non-negative"),
            Self::NonPositive => f.write_str("must be positive"),
        }
    }
}

/// Structured error returned when constructing invalid geometry values.
#[derive(Debug, Clone, Copy, PartialEq, thiserror::Error)]
#[error("invalid geometry for `{field}` ({value}): {kind}")]
pub struct GeometryError {
    pub field: &'static str,
    pub value: f32,
    pub kind: GeometryErrorKind,
}

/// Finite, `-0.0`-normalized PostScript points (`1pt = 1/72in`).
#[derive(Debug, Clone, Copy, Serialize)]
#[serde(transparent)]
pub struct Pt(f32);

impl Pt {
    pub const ZERO: Self = Self(0.0);
    pub(crate) const MIN: Self = Self(-f32::MAX);
    pub(crate) const MAX: Self = Self(f32::MAX);

    /// Constructs a finite `Pt` value, normalizing `-0.0` to `+0.0`.
    pub fn new(field: &'static str, value: f32) -> Result<Self, GeometryError> {
        if !value.is_finite() {
            return Err(GeometryError {
                field,
                value,
                kind: GeometryErrorKind::NonFinite,
            });
        }
        Ok(Self(normalize_f32_zero(value)))
    }

    /// Constructs a finite non-negative (`>= 0.0`) `Pt` value, normalizing `-0.0` to `+0.0`.
    pub fn non_negative(field: &'static str, value: f32) -> Result<Self, GeometryError> {
        let pt = Self::new(field, value)?;
        if pt.0 < 0.0 {
            return Err(GeometryError {
                field,
                value,
                kind: GeometryErrorKind::Negative,
            });
        }
        Ok(pt)
    }

    /// Constructs a finite strictly positive (`> 0.0`) `Pt` value.
    pub fn positive(field: &'static str, value: f32) -> Result<Self, GeometryError> {
        let pt = Self::new(field, value)?;
        if pt.0 <= 0.0 {
            return Err(GeometryError {
                field,
                value,
                kind: GeometryErrorKind::NonPositive,
            });
        }
        Ok(pt)
    }

    /// Compile-time constructor for strictly positive finite `Pt` constants.
    pub(crate) const fn from_positive_const(value: f32) -> Self {
        assert!(
            value > 0.0 && value < f32::INFINITY,
            "Pt::from_positive_const requires a finite positive f32"
        );
        Self(value)
    }

    pub const fn get(self) -> f32 {
        self.0
    }

    pub fn is_non_negative(self) -> bool {
        self.0 >= 0.0
    }

    pub fn is_positive(self) -> bool {
        self.0 > 0.0
    }

    pub fn min(self, other: Self) -> Self {
        if self <= other { self } else { other }
    }

    pub fn max(self, other: Self) -> Self {
        if self >= other { self } else { other }
    }

    /// Clamps an `f64` coordinate into `[min, max]` and rounds to a finite `-0.0`-normalized `Pt`.
    pub(crate) fn clamp_f64(value: f64, min: Self, max: Self) -> Self {
        let (lo, hi) = if min <= max { (min, max) } else { (max, min) };
        if value.is_nan() {
            return lo;
        }
        let clamped = value.clamp(f64::from(lo.0), f64::from(hi.0));
        Self(normalize_f32_zero(clamped as f32))
    }

    /// Converts an `f64` coordinate into a finite `-0.0`-normalized `Pt`, mapping `NaN` to `0.0`
    /// and saturating out-of-range magnitudes to `[Pt::MIN, Pt::MAX]`.
    pub(crate) fn from_f64_saturated(value: f64) -> Self {
        if value.is_nan() {
            return Self::ZERO;
        }
        if value >= f64::from(f32::MAX) {
            return Self::MAX;
        }
        if value <= f64::from(-f32::MAX) {
            return Self::MIN;
        }
        Self(normalize_f32_zero(value as f32))
    }

    /// Converts an `f64` extent into a finite non-negative `-0.0`-normalized `Pt`, mapping `NaN`
    /// and non-positive values to `0.0` and saturating `>= f32::MAX` to `Pt::MAX`.
    pub(crate) fn non_negative_from_f64_saturated(value: f64) -> Self {
        if value.is_nan() || value <= 0.0 {
            return Self::ZERO;
        }
        if value >= f64::from(f32::MAX) {
            return Self::MAX;
        }
        Self(normalize_f32_zero(value as f32))
    }

    /// Adds two point values, returning `None` if the result overflows to non-finite.
    pub fn checked_add(self, rhs: Self) -> Option<Self> {
        let sum = self.0 + rhs.0;
        sum.is_finite().then(|| Self(normalize_f32_zero(sum)))
    }

    /// Subtracts `rhs` from `self`, returning `None` if the result overflows to non-finite.
    pub fn checked_sub(self, rhs: Self) -> Option<Self> {
        let diff = self.0 - rhs.0;
        diff.is_finite().then(|| Self(normalize_f32_zero(diff)))
    }

    /// Multiplies `self` by a finite scalar, returning `None` on non-finite input or overflow.
    pub fn checked_mul(self, factor: f32) -> Option<Self> {
        if !factor.is_finite() {
            return None;
        }
        let product = self.0 * factor;
        product
            .is_finite()
            .then(|| Self(normalize_f32_zero(product)))
    }
}

/// Normalizes `-0.0_f32` to `+0.0_f32`, leaving all other values (including `NaN`) unchanged.
pub(crate) const fn normalize_f32_zero(value: f32) -> f32 {
    if value == 0.0 { 0.0 } else { value }
}

/// Normalizes `-0.0_f64` to `+0.0_f64`, leaving all other values (including `NaN`) unchanged.
pub(crate) const fn normalize_f64_zero(value: f64) -> f64 {
    if value == 0.0 { 0.0 } else { value }
}

impl PartialEq for Pt {
    fn eq(&self, other: &Self) -> bool {
        self.0.to_bits() == other.0.to_bits()
    }
}

impl Eq for Pt {}

impl PartialOrd for Pt {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Pt {
    fn cmp(&self, other: &Self) -> Ordering {
        self.0.total_cmp(&other.0)
    }
}

impl Hash for Pt {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.0.to_bits().hash(state);
    }
}

impl fmt::Display for Pt {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}pt", self.0)
    }
}

/// Top-left 2D point in PostScript points.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
pub struct Point {
    pub x: Pt,
    pub y: Pt,
}

/// Non-negative 2D dimensions in PostScript points.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
pub struct Size {
    width: Pt,
    height: Pt,
}

impl Size {
    pub const ZERO: Self = Self {
        width: Pt::ZERO,
        height: Pt::ZERO,
    };

    /// Constructs a `Size`, rejecting negative `width` or `height`.
    pub fn new(width: Pt, height: Pt) -> Result<Self, GeometryError> {
        if !width.is_non_negative() {
            return Err(GeometryError {
                field: "width",
                value: width.get(),
                kind: GeometryErrorKind::Negative,
            });
        }
        if !height.is_non_negative() {
            return Err(GeometryError {
                field: "height",
                value: height.get(),
                kind: GeometryErrorKind::Negative,
            });
        }
        Ok(Self { width, height })
    }

    pub const fn width(self) -> Pt {
        self.width
    }

    pub const fn height(self) -> Pt {
        self.height
    }
}

/// Axis-aligned top-left rectangle with non-negative dimensions in PostScript points.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
pub struct Rect {
    x: Pt,
    y: Pt,
    width: Pt,
    height: Pt,
}

impl Rect {
    pub const ZERO: Self = Self::from_origin_size(
        Point {
            x: Pt::ZERO,
            y: Pt::ZERO,
        },
        Size::ZERO,
    );

    /// Constructs a `Rect`, rejecting negative `width` or `height`.
    pub fn new(x: Pt, y: Pt, width: Pt, height: Pt) -> Result<Self, GeometryError> {
        let size = Size::new(width, height)?;
        Ok(Self::from_origin_size(Point { x, y }, size))
    }

    pub const fn from_origin_size(origin: Point, size: Size) -> Self {
        Self {
            x: origin.x,
            y: origin.y,
            width: size.width,
            height: size.height,
        }
    }

    pub const fn x(self) -> Pt {
        self.x
    }

    pub const fn y(self) -> Pt {
        self.y
    }

    pub const fn width(self) -> Pt {
        self.width
    }

    pub const fn height(self) -> Pt {
        self.height
    }

    pub const fn origin(self) -> Point {
        Point {
            x: self.x,
            y: self.y,
        }
    }

    pub const fn size(self) -> Size {
        Size {
            width: self.width,
            height: self.height,
        }
    }

    /// Returns `x + width`, or `None` if the sum overflows `f32`.
    pub fn right(self) -> Option<Pt> {
        self.x.checked_add(self.width)
    }

    /// Returns `y + height`, or `None` if the sum overflows `f32`.
    pub fn bottom(self) -> Option<Pt> {
        self.y.checked_add(self.height)
    }
}

/// Largest exact tenths magnitude representable in IEEE-754 `f64` (`2^53`).
const MAX_EXACT_TENTHS_F64: f64 = 9_007_199_254_740_992.0;

/// Formats a `Pt` value to compact tenths (omitting trailing `.0`, normalizing `-0` to `"0"`).
pub(crate) fn format_pt(value: Pt) -> String {
    format_pt_f64(f64::from(value.get()))
}

/// Formats an `f64` point quantity to compact tenths (omitting trailing `.0`, normalizing `-0` to `"0"`).
pub(crate) fn format_pt_f64(value: f64) -> String {
    if !value.is_finite() {
        return "0".to_owned();
    }
    let scaled = (value * 10.0).round();
    if !scaled.is_finite() {
        let normalized = normalize_f64_zero(value.round());
        return format!("{normalized:.0}");
    }
    if scaled == 0.0 {
        return "0".to_owned();
    }
    if scaled.abs() <= MAX_EXACT_TENTHS_F64 {
        let tenths = scaled as i64;
        let abs = tenths.unsigned_abs();
        let whole = abs / 10;
        let frac = abs % 10;
        let sign = if tenths < 0 { "-" } else { "" };
        if frac == 0 {
            format!("{sign}{whole}")
        } else {
            format!("{sign}{whole}.{frac}")
        }
    } else {
        let normalized = normalize_f64_zero(value.round());
        format!("{normalized:.0}")
    }
}

#[cfg(test)]
mod tests {
    use std::cmp::Ordering;
    use std::collections::hash_map::DefaultHasher;
    use std::hash::{Hash, Hasher};

    use crate::geometry::{
        GeometryError, GeometryErrorKind, Point, Pt, Rect, Size, normalize_f32_zero,
        normalize_f64_zero,
    };

    fn hash_of<T: Hash>(value: &T) -> u64 {
        let mut hasher = DefaultHasher::new();
        value.hash(&mut hasher);
        hasher.finish()
    }

    #[test]
    fn pt_rejects_non_finite_values() {
        for invalid in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            let err_new = Pt::new("x", invalid).unwrap_err();
            assert_eq!(err_new.field, "x");
            assert_eq!(err_new.kind, GeometryErrorKind::NonFinite);

            let err_non_neg = Pt::non_negative("w", invalid).unwrap_err();
            assert_eq!(err_non_neg.field, "w");
            assert_eq!(err_non_neg.kind, GeometryErrorKind::NonFinite);

            let err_pos = Pt::positive("weight", invalid).unwrap_err();
            assert_eq!(err_pos.field, "weight");
            assert_eq!(err_pos.kind, GeometryErrorKind::NonFinite);
        }
    }

    #[test]
    fn pt_enforces_non_negative_and_positive_bounds() {
        assert_eq!(Pt::non_negative("w", 0.0).unwrap(), Pt::ZERO);
        assert_eq!(Pt::non_negative("w", -0.0).unwrap(), Pt::ZERO);
        assert_eq!(
            Pt::non_negative("w", -0.5).unwrap_err(),
            GeometryError {
                field: "w",
                value: -0.5,
                kind: GeometryErrorKind::Negative,
            }
        );

        assert_eq!(
            Pt::positive("weight", 0.0).unwrap_err(),
            GeometryError {
                field: "weight",
                value: 0.0,
                kind: GeometryErrorKind::NonPositive,
            }
        );
        assert_eq!(
            Pt::positive("weight", -0.0).unwrap_err(),
            GeometryError {
                field: "weight",
                value: -0.0,
                kind: GeometryErrorKind::NonPositive,
            }
        );
        assert_eq!(
            Pt::positive("weight", -2.0).unwrap_err(),
            GeometryError {
                field: "weight",
                value: -2.0,
                kind: GeometryErrorKind::NonPositive,
            }
        );

        let positive = Pt::positive("weight", 1.25).unwrap();
        assert!(positive.is_positive());
        assert!(positive.is_non_negative());
        assert!(!Pt::ZERO.is_positive());
        assert!(Pt::ZERO.is_non_negative());
        assert!(!Pt::new("x", -1.0).unwrap().is_non_negative());
    }

    #[test]
    fn pt_normalizes_negative_zero_across_constructors_and_arithmetic() {
        let neg_zero = Pt::new("x", -0.0).unwrap();
        let non_neg_zero = Pt::non_negative("x", -0.0).unwrap();
        let mul_neg_zero = Pt::new("x", -1.0).unwrap().checked_mul(0.0).unwrap();
        let mul_zero_neg = Pt::ZERO.checked_mul(-1.0).unwrap();
        let sub_neg_zero = Pt::new("x", -1.0)
            .unwrap()
            .checked_sub(Pt::new("x", -1.0).unwrap())
            .unwrap();

        for candidate in [
            neg_zero,
            non_neg_zero,
            mul_neg_zero,
            mul_zero_neg,
            sub_neg_zero,
        ] {
            assert_eq!(candidate.get().to_bits(), 0.0_f32.to_bits());
            assert_eq!(candidate, Pt::ZERO);
            assert_eq!(candidate.cmp(&Pt::ZERO), Ordering::Equal);
            assert_eq!(hash_of(&candidate), hash_of(&Pt::ZERO));
        }
    }

    #[test]
    fn pt_ordering_min_max_display_and_serde() {
        let neg = Pt::new("a", -5.5).unwrap();
        let zero = Pt::ZERO;
        let pos = Pt::new("b", 12.25).unwrap();

        assert!(neg < zero);
        assert!(zero < pos);
        assert_eq!(neg.min(pos), neg);
        assert_eq!(neg.max(pos), pos);
        assert_eq!(pos.to_string(), "12.25pt");
        assert_eq!(serde_json::to_string(&pos).unwrap(), "12.25");
        assert_eq!(
            serde_json::to_string(&GeometryErrorKind::NonPositive).unwrap(),
            "\"NON_POSITIVE\""
        );
    }

    #[test]
    fn pt_checked_arithmetic_detects_overflow_and_non_finite_factor() {
        let max = Pt::new("max", f32::MAX).unwrap();
        let neg_max = Pt::new("min", -f32::MAX).unwrap();
        let two = Pt::new("two", 2.0).unwrap();

        assert_eq!(max.checked_add(max), None);
        assert_eq!(neg_max.checked_sub(max), None);
        assert_eq!(max.checked_mul(2.0), None);
        assert_eq!(two.checked_mul(f32::NAN), None);
        assert_eq!(two.checked_mul(f32::INFINITY), None);
        assert_eq!(Pt::ZERO.checked_mul(f32::INFINITY), None);

        assert_eq!(
            Pt::new("a", 3.5)
                .unwrap()
                .checked_add(Pt::new("b", 1.5).unwrap()),
            Some(Pt::new("sum", 5.0).unwrap())
        );
        assert_eq!(
            Pt::new("a", 3.5)
                .unwrap()
                .checked_sub(Pt::new("b", 5.0).unwrap()),
            Some(Pt::new("diff", -1.5).unwrap())
        );
        assert_eq!(
            Pt::new("a", 2.5).unwrap().checked_mul(-4.0),
            Some(Pt::new("prod", -10.0).unwrap())
        );
    }

    #[test]
    fn size_and_rect_reject_negative_dimensions_and_check_edges() {
        let neg = Pt::new("neg", -1.0).unwrap();
        let pos = Pt::new("pos", 10.0).unwrap();

        assert_eq!(
            Size::new(neg, pos).unwrap_err(),
            GeometryError {
                field: "width",
                value: -1.0,
                kind: GeometryErrorKind::Negative,
            }
        );
        assert_eq!(
            Size::new(pos, neg).unwrap_err(),
            GeometryError {
                field: "height",
                value: -1.0,
                kind: GeometryErrorKind::Negative,
            }
        );
        assert_eq!(
            Rect::new(neg, neg, neg, pos).unwrap_err(),
            GeometryError {
                field: "width",
                value: -1.0,
                kind: GeometryErrorKind::Negative,
            }
        );
        assert_eq!(
            Rect::new(neg, neg, pos, neg).unwrap_err(),
            GeometryError {
                field: "height",
                value: -1.0,
                kind: GeometryErrorKind::Negative,
            }
        );

        let rect = Rect::new(neg, Pt::new("y", 4.0).unwrap(), pos, Pt::ZERO).unwrap();
        assert_eq!(
            rect.origin(),
            Point {
                x: neg,
                y: Pt::new("y", 4.0).unwrap(),
            }
        );
        assert_eq!(rect.size(), Size::new(pos, Pt::ZERO).unwrap());
        assert_eq!(rect.x(), neg);
        assert_eq!(rect.y(), Pt::new("y", 4.0).unwrap());
        assert_eq!(rect.width(), pos);
        assert_eq!(rect.height(), Pt::ZERO);
        assert_eq!(rect.right(), Some(Pt::new("right", 9.0).unwrap()));
        assert_eq!(rect.bottom(), Some(Pt::new("bottom", 4.0).unwrap()));

        let huge = Pt::new("huge", f32::MAX).unwrap();
        let overflow_rect = Rect::new(huge, huge, huge, huge).unwrap();
        assert_eq!(overflow_rect.right(), None);
        assert_eq!(overflow_rect.bottom(), None);
    }

    #[test]
    fn pt_clamp_f64_clamps_bounds_handles_non_finite_and_normalizes_negative_zero() {
        let lo = Pt::new("lo", -10.0).unwrap();
        let hi = Pt::new("hi", 20.0).unwrap();
        assert_eq!(Pt::clamp_f64(5.5, lo, hi), Pt::new("mid", 5.5).unwrap());
        assert_eq!(Pt::clamp_f64(-999.0, lo, hi), lo);
        assert_eq!(Pt::clamp_f64(999.0, lo, hi), hi);
        assert_eq!(Pt::clamp_f64(f64::NAN, lo, hi), lo);
        assert_eq!(Pt::clamp_f64(f64::INFINITY, lo, hi), hi);
        assert_eq!(Pt::clamp_f64(f64::NEG_INFINITY, lo, hi), lo);
        assert_eq!(Pt::clamp_f64(f64::INFINITY, hi, lo), hi);
        assert_eq!(Pt::clamp_f64(f64::NEG_INFINITY, hi, lo), lo);
        assert_eq!(
            Pt::clamp_f64(-0.0, lo, hi).get().to_bits(),
            0.0_f32.to_bits()
        );
        assert_eq!(Pt::clamp_f64(5.0, hi, lo), Pt::new("swapped", 5.0).unwrap());
    }

    #[test]
    fn pt_saturated_f64_conversions_and_zero_normalization_cover_boundaries() {
        let max_f64 = f64::from(f32::MAX);
        let min_f64 = f64::from(-f32::MAX);

        assert_eq!(normalize_f32_zero(-0.0_f32).to_bits(), 0.0_f32.to_bits());
        assert_eq!(normalize_f32_zero(0.0_f32).to_bits(), 0.0_f32.to_bits());
        assert_eq!(normalize_f32_zero(-3.5_f32).to_bits(), (-3.5_f32).to_bits());
        assert!(normalize_f32_zero(f32::NAN).is_nan());

        assert_eq!(normalize_f64_zero(-0.0_f64).to_bits(), 0.0_f64.to_bits());
        assert_eq!(normalize_f64_zero(0.0_f64).to_bits(), 0.0_f64.to_bits());
        assert_eq!(normalize_f64_zero(-3.5_f64).to_bits(), (-3.5_f64).to_bits());
        assert!(normalize_f64_zero(f64::NAN).is_nan());

        // Signed saturation: NaN -> +0.0, underflow/-0.0 -> +0.0, boundaries -> MIN/MAX.
        for zero_input in [-0.0_f64, -1e-100, 1e-100, f64::NAN, -f64::NAN] {
            let signed = Pt::from_f64_saturated(zero_input);
            assert_eq!(
                signed.get().to_bits(),
                0.0_f32.to_bits(),
                "from_f64_saturated({zero_input:?}) must normalize to +0.0"
            );
            let non_neg = Pt::non_negative_from_f64_saturated(zero_input);
            assert_eq!(
                non_neg.get().to_bits(),
                0.0_f32.to_bits(),
                "non_negative_from_f64_saturated({zero_input:?}) must normalize to +0.0"
            );
        }

        for high in [
            max_f64.next_down(),
            max_f64,
            max_f64.next_up(),
            4e38_f64,
            f64::INFINITY,
        ] {
            assert_eq!(Pt::from_f64_saturated(high), Pt::MAX);
            assert_eq!(Pt::non_negative_from_f64_saturated(high), Pt::MAX);
        }

        for low in [
            min_f64.next_up(),
            min_f64,
            min_f64.next_down(),
            -4e38_f64,
            f64::NEG_INFINITY,
        ] {
            assert_eq!(Pt::from_f64_saturated(low), Pt::MIN);
            assert_eq!(
                Pt::non_negative_from_f64_saturated(low).get().to_bits(),
                0.0_f32.to_bits()
            );
        }

        assert_eq!(
            Pt::from_f64_saturated(12.25),
            Pt::new("pos", 12.25).unwrap()
        );
        assert_eq!(Pt::from_f64_saturated(-7.5), Pt::new("neg", -7.5).unwrap());
        assert_eq!(
            Pt::non_negative_from_f64_saturated(12.25),
            Pt::new("pos", 12.25).unwrap()
        );
        assert_eq!(
            Pt::non_negative_from_f64_saturated(-7.5).get().to_bits(),
            0.0_f32.to_bits()
        );
    }
}
