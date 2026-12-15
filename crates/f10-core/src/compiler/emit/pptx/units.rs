//! Typed OOXML DrawingML unit newtypes and checked `Pt` conversions.

use std::fmt;

use crate::error::F10Error;
use crate::geometry::Pt;

/// English Metric Units per PostScript point (`914_400 EMU/in / 72 pt/in`).
pub(super) const EMU_PER_PT: f64 = 12_700.0;

/// OOXML `ST_SlideSizeCoordinate` bounds (`1in..=56in` == `72pt..=4032pt`).
pub(super) const MIN_SLIDE_SIZE_EMU: i64 = 914_400;
pub(super) const MAX_SLIDE_SIZE_EMU: i64 = 51_206_400;

/// OOXML `ST_Coordinate` bounds (`±27_273_042_329_600` EMU).
const MAX_COORD_EMU: i64 = 27_273_042_329_600;

/// OOXML `ST_Coordinate32` non-negative maximum (`i32::MAX` == `2_147_483_647` EMU).
const MAX_COORD32_EMU: i64 = i32::MAX as i64;

/// OOXML `ST_LineWidth` maximum (`1584pt` == `20_116_800` EMU).
const MAX_LINE_WIDTH_EMU: i64 = 20_116_800;

/// OOXML `ST_TextMargin` / `ST_TextIndent` maximum magnitude (`4032pt` == `51_206_400` EMU).
const MAX_TEXT_MARGIN_EMU: i64 = 51_206_400;

/// OOXML `ST_TextFontSize` / `ST_TextBulletSizePoint` bounds (`1pt..=4000pt`).
const MIN_FONT_SIZE_HUNDREDTHS: i32 = 100;
const MAX_FONT_SIZE_HUNDREDTHS: i32 = 400_000;

/// OOXML `ST_TextSpacingPoint` bounds (`0pt..=1584pt`).
const MAX_SPACING_HUNDREDTHS: i32 = 158_400;

/// OOXML `ST_TextPoint` magnitude bound for letter spacing (`±4000pt`).
const MAX_LETTER_SPACING_HUNDREDTHS: i32 = 400_000;

/// OOXML `ST_PositiveFixedAngle` exclusive upper bound (`360 * 60_000`).
pub(super) const MAX_ANGLE_60K: i32 = 21_600_000;

/// OOXML `ST_PositiveFixedPercentage` full value (`100%`).
pub(super) const FULL_PCT_100K: i32 = 100_000;

/// OOXML `roundRect` `adj` maximum (`50%` of shorter edge).
const MAX_ROUND_RECT_ADJ: i32 = 50_000;

/// English Metric Units (`1 pt = 12_700 EMU`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Emu(i64);

impl Emu {
    pub(super) const fn get(self) -> i64 {
        self.0
    }

    pub(super) fn from_pt(field: &str, value: Pt) -> Result<Self, F10Error> {
        Self::from_pt_f64(field, f64::from(value.get()))
    }

    pub(super) fn from_pt_f64(field: &str, value: f64) -> Result<Self, F10Error> {
        let rounded = checked_emu_f64(field, value)?;
        if !(-MAX_COORD_EMU..=MAX_COORD_EMU).contains(&rounded) {
            return Err(F10Error::PptxEmitFailed {
                reason: format!(
                    "{field} ({value}pt -> {rounded} EMU) exceeds OOXML coordinate bounds"
                ),
            });
        }
        Ok(Self(rounded))
    }

    pub(super) fn from_non_negative_pt(field: &str, value: Pt) -> Result<Self, F10Error> {
        Self::from_non_negative_pt_f64(field, f64::from(value.get()))
    }

    pub(super) fn from_non_negative_pt_f64(field: &str, value: f64) -> Result<Self, F10Error> {
        let rounded = checked_emu_f64(field, value)?;
        Self::from_raw_non_negative(field, rounded)
    }

    pub(super) fn from_raw_coord(field: &str, value: i64) -> Result<Self, F10Error> {
        if !(-MAX_COORD_EMU..=MAX_COORD_EMU).contains(&value) {
            return Err(F10Error::PptxEmitFailed {
                reason: format!("{field} ({value} EMU) exceeds OOXML coordinate bounds"),
            });
        }
        Ok(Self(value))
    }

    pub(super) fn from_raw_non_negative(field: &str, value: i64) -> Result<Self, F10Error> {
        if !(0..=MAX_COORD_EMU).contains(&value) {
            return Err(F10Error::PptxEmitFailed {
                reason: format!("{field} ({value} EMU) outside OOXML positive coordinate bounds"),
            });
        }
        Ok(Self(value))
    }

    pub(super) fn from_slide_dim_pt(field: &str, value: Pt) -> Result<Self, F10Error> {
        let rounded = checked_emu_f64(field, f64::from(value.get()))?;
        if !(MIN_SLIDE_SIZE_EMU..=MAX_SLIDE_SIZE_EMU).contains(&rounded) {
            return Err(F10Error::PptxEmitFailed {
                reason: format!(
                    "{field} ({value} -> {rounded} EMU) outside OOXML slide size bounds (72pt..=4032pt / {MIN_SLIDE_SIZE_EMU}..={MAX_SLIDE_SIZE_EMU} EMU)"
                ),
            });
        }
        Ok(Self(rounded))
    }

    pub(super) fn from_line_width_pt(value: Pt) -> Result<Self, F10Error> {
        Self::from_line_width_pt_f64(f64::from(value.get()))
    }

    pub(super) fn from_line_width_pt_f64(value_pt: f64) -> Result<Self, F10Error> {
        let rounded = checked_emu_f64("line width", value_pt)?;
        if value_pt < 0.0 || !(0..=MAX_LINE_WIDTH_EMU).contains(&rounded) {
            return Err(F10Error::PptxEmitFailed {
                reason: format!(
                    "line width ({value_pt}pt -> {rounded} EMU) outside OOXML line width bounds (0..={MAX_LINE_WIDTH_EMU} EMU)"
                ),
            });
        }
        Ok(Self(rounded))
    }

    pub(super) fn from_coord32_non_negative_pt_f64(
        field: &str,
        value_pt: f64,
    ) -> Result<Self, F10Error> {
        let rounded = checked_emu_f64(field, value_pt)?;
        if value_pt < 0.0 || !(0..=MAX_COORD32_EMU).contains(&rounded) {
            return Err(F10Error::PptxEmitFailed {
                reason: format!(
                    "{field} ({value_pt}pt -> {rounded} EMU) outside OOXML ST_Coordinate32 non-negative bounds (0..={MAX_COORD32_EMU} EMU)"
                ),
            });
        }
        Ok(Self(rounded))
    }

    pub(super) fn from_text_margin_pt_f64(value: f64) -> Result<Self, F10Error> {
        let rounded = checked_emu_f64("marL", value)?;
        if !(0..=MAX_TEXT_MARGIN_EMU).contains(&rounded) {
            return Err(F10Error::PptxEmitFailed {
                reason: format!(
                    "paragraph margin ({value}pt -> {rounded} EMU) outside OOXML ST_TextMargin bounds (0..={MAX_TEXT_MARGIN_EMU} EMU)"
                ),
            });
        }
        Ok(Self(rounded))
    }

    pub(super) fn from_text_indent_pt_f64(value: f64) -> Result<Self, F10Error> {
        let rounded = checked_emu_f64("indent", value)?;
        if !(-MAX_TEXT_MARGIN_EMU..=MAX_TEXT_MARGIN_EMU).contains(&rounded) {
            return Err(F10Error::PptxEmitFailed {
                reason: format!(
                    "paragraph indent ({value}pt -> {rounded} EMU) outside OOXML ST_TextIndent bounds (±{MAX_TEXT_MARGIN_EMU} EMU)"
                ),
            });
        }
        Ok(Self(rounded))
    }
}

impl fmt::Display for Emu {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// Hundredths of a PostScript point (`1 pt = 100`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct HundredthsPt(i32);

impl HundredthsPt {
    pub(super) const fn get(self) -> i32 {
        self.0
    }

    pub(super) fn from_font_size_pt(value: f32) -> Result<Self, F10Error> {
        let value_f64 = f64::from(value);
        if !value_f64.is_finite() || value_f64 <= 0.0 {
            return Err(F10Error::PptxEmitFailed {
                reason: format!("invalid font size ({value}pt) for PPTX emission"),
            });
        }
        let raw = (value_f64 * 100.0).round();
        let clamped = raw.clamp(
            f64::from(MIN_FONT_SIZE_HUNDREDTHS),
            f64::from(MAX_FONT_SIZE_HUNDREDTHS),
        ) as i32;
        Ok(Self(clamped))
    }

    pub(super) fn from_spacing_pt(value: f32) -> Result<Self, F10Error> {
        let value_f64 = f64::from(value);
        if !value_f64.is_finite() || value_f64 < 0.0 {
            return Err(F10Error::PptxEmitFailed {
                reason: format!("invalid paragraph spacing ({value}pt) for PPTX emission"),
            });
        }
        let raw = (value_f64 * 100.0).round();
        let clamped = raw.clamp(0.0, f64::from(MAX_SPACING_HUNDREDTHS)) as i32;
        Ok(Self(clamped))
    }

    pub(super) fn from_letter_spacing_pt(value: f32) -> Result<Self, F10Error> {
        let value_f64 = f64::from(value);
        if !value_f64.is_finite() {
            return Err(F10Error::PptxEmitFailed {
                reason: format!("non-finite letter spacing ({value}pt) for PPTX emission"),
            });
        }
        let raw = (value_f64 * 100.0).round();
        let clamped = raw.clamp(
            f64::from(-MAX_LETTER_SPACING_HUNDREDTHS),
            f64::from(MAX_LETTER_SPACING_HUNDREDTHS),
        ) as i32;
        Ok(Self(clamped))
    }
}

impl fmt::Display for HundredthsPt {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// Positive fixed OOXML angle in 1/60,000th of a degree (`0..21_600_000`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct SixtyThousandthsDeg(i32);

impl SixtyThousandthsDeg {
    pub(super) fn from_radians(radians: f64) -> Result<Self, F10Error> {
        if !radians.is_finite() {
            return Err(F10Error::PptxEmitFailed {
                reason: format!("non-finite gradient angle ({radians} rad) for PPTX emission"),
            });
        }
        let deg = radians.to_degrees().rem_euclid(360.0);
        let raw = (deg * 60_000.0).round() as i64;
        let wrapped = raw.rem_euclid(i64::from(MAX_ANGLE_60K)) as i32;
        Ok(Self(wrapped))
    }
}

impl fmt::Display for SixtyThousandthsDeg {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// OOXML percentage in 1/1,000th of a percent (`100% = 100_000`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct ThousandthsPct(i32);

impl ThousandthsPct {
    pub(super) const ZERO: Self = Self(0);
    pub(super) const FULL: Self = Self(FULL_PCT_100K);

    pub(super) const fn get(self) -> i32 {
        self.0
    }

    pub(super) fn from_unit_interval(value: f64) -> Result<Self, F10Error> {
        if !value.is_finite() {
            return Err(F10Error::PptxEmitFailed {
                reason: format!("non-finite unit percentage ({value}) for PPTX emission"),
            });
        }
        let raw = (value * f64::from(FULL_PCT_100K)).round();
        let clamped = raw.clamp(0.0, f64::from(FULL_PCT_100K)) as i32;
        Ok(Self(clamped))
    }

    pub(super) fn from_round_rect_adj(
        clamped_radius: f32,
        width: f32,
        height: f32,
    ) -> Result<Self, F10Error> {
        let r = f64::from(clamped_radius);
        let w = f64::from(width);
        let h = f64::from(height);
        if !r.is_finite() || !w.is_finite() || !h.is_finite() {
            return Err(F10Error::PptxEmitFailed {
                reason: "non-finite roundRect geometry for PPTX emission".to_owned(),
            });
        }
        let min_dim = w.min(h);
        if min_dim <= 0.0 || r <= 0.0 {
            return Ok(Self::ZERO);
        }
        let raw = ((r / min_dim) * f64::from(FULL_PCT_100K)).round();
        let clamped = raw.clamp(0.0, f64::from(MAX_ROUND_RECT_ADJ)) as i32;
        Ok(Self(clamped))
    }

    pub(super) fn from_signed_ratio(ratio: f64) -> Result<Self, F10Error> {
        if !ratio.is_finite() {
            return Err(F10Error::PptxEmitFailed {
                reason: format!("non-finite signed percentage ratio ({ratio}) for PPTX emission"),
            });
        }
        let raw = (ratio * f64::from(FULL_PCT_100K)).round();
        let clamped = raw.clamp(f64::from(-FULL_PCT_100K), f64::from(FULL_PCT_100K)) as i32;
        Ok(Self(clamped))
    }
}

impl fmt::Display for ThousandthsPct {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

fn checked_emu_f64(field: &str, value_pt: f64) -> Result<i64, F10Error> {
    if !value_pt.is_finite() {
        return Err(F10Error::PptxEmitFailed {
            reason: format!("non-finite {field} ({value_pt}pt) for PPTX emission"),
        });
    }
    let scaled = (value_pt * EMU_PER_PT).round();
    if !scaled.is_finite() || scaled < (i64::MIN as f64) || scaled > (i64::MAX as f64) {
        return Err(F10Error::PptxEmitFailed {
            reason: format!("{field} ({value_pt}pt) overflows EMU range"),
        });
    }
    Ok(scaled as i64)
}

#[cfg(test)]
mod tests {
    use std::f64::consts::PI;

    use crate::compiler::emit::pptx::units::{
        Emu, HundredthsPt, MAX_ANGLE_60K, MAX_SLIDE_SIZE_EMU, MIN_SLIDE_SIZE_EMU,
        SixtyThousandthsDeg, ThousandthsPct,
    };
    use crate::error::ErrorCode;
    use crate::geometry::Pt;

    fn pt(v: f32) -> Pt {
        Pt::new("test", v).unwrap()
    }

    #[test]
    fn emu_conversions_validate_slide_line_margin_and_coord_bounds() {
        assert_eq!(Emu::from_pt("x", pt(1.0)).unwrap().get(), 12_700);
        assert_eq!(Emu::from_pt("x", pt(-2.0)).unwrap().get(), -25_400);
        assert_eq!(
            Emu::from_slide_dim_pt("w", pt(72.0)).unwrap().get(),
            MIN_SLIDE_SIZE_EMU
        );
        assert_eq!(
            Emu::from_slide_dim_pt("w", pt(4032.0)).unwrap().get(),
            MAX_SLIDE_SIZE_EMU
        );
        assert_eq!(
            Emu::from_slide_dim_pt("w", pt(71.9)).unwrap_err().code(),
            ErrorCode::PptxEmitFailed
        );
        assert_eq!(
            Emu::from_slide_dim_pt("w", pt(4032.1)).unwrap_err().code(),
            ErrorCode::PptxEmitFailed
        );
        assert_eq!(
            Emu::from_non_negative_pt("cx", pt(-1.0))
                .unwrap_err()
                .code(),
            ErrorCode::PptxEmitFailed
        );
        assert_eq!(
            Emu::from_line_width_pt(pt(1584.0)).unwrap().get(),
            20_116_800
        );
        assert_eq!(
            Emu::from_line_width_pt(pt(1585.0)).unwrap_err().code(),
            ErrorCode::PptxEmitFailed
        );
        assert_eq!(Emu::from_line_width_pt_f64(0.0).unwrap().get(), 0);
        assert_eq!(Emu::from_line_width_pt_f64(-0.0).unwrap().get(), 0);
        assert_eq!(Emu::from_line_width_pt_f64(2.5).unwrap().get(), 31_750);
        assert_eq!(
            Emu::from_line_width_pt_f64(1584.0).unwrap().get(),
            20_116_800
        );
        for bad_w in [-1.0, -1e-9, 1584.0001, f64::NAN, f64::INFINITY] {
            assert_eq!(
                Emu::from_line_width_pt_f64(bad_w).unwrap_err().code(),
                ErrorCode::PptxEmitFailed,
                "expected line width error for {bad_w}"
            );
        }
        assert_eq!(
            Emu::from_coord32_non_negative_pt_f64("marL", 0.0)
                .unwrap()
                .get(),
            0
        );
        assert_eq!(
            Emu::from_coord32_non_negative_pt_f64("marL", -0.0)
                .unwrap()
                .get(),
            0
        );
        assert_eq!(
            Emu::from_coord32_non_negative_pt_f64("marL", 6.0)
                .unwrap()
                .get(),
            76_200
        );
        // Exact i32::MAX boundary (`2_147_483_647 / 12_700 = 169_093.2005511811... pt`).
        let max_coord32_pt = f64::from(i32::MAX) / 12_700.0;
        assert_eq!(
            Emu::from_coord32_non_negative_pt_f64("marL", max_coord32_pt)
                .unwrap()
                .get(),
            i64::from(i32::MAX)
        );
        let over_coord32_pt = (f64::from(i32::MAX) + 1.0) / 12_700.0;
        for bad_m in [
            -1.0,
            -1e-9,
            over_coord32_pt,
            f64::NAN,
            f64::INFINITY,
            f64::NEG_INFINITY,
        ] {
            assert_eq!(
                Emu::from_coord32_non_negative_pt_f64("marL", bad_m)
                    .unwrap_err()
                    .code(),
                ErrorCode::PptxEmitFailed,
                "expected ST_Coordinate32 margin error for {bad_m}"
            );
        }
        assert_eq!(
            Emu::from_text_margin_pt_f64(4032.0).unwrap().get(),
            51_206_400
        );
        assert_eq!(
            Emu::from_text_margin_pt_f64(-0.1).unwrap_err().code(),
            ErrorCode::PptxEmitFailed
        );
        assert_eq!(Emu::from_text_indent_pt_f64(-12.0).unwrap().get(), -152_400);
        assert_eq!(
            Emu::from_text_indent_pt_f64(-4033.0).unwrap_err().code(),
            ErrorCode::PptxEmitFailed
        );
    }

    #[test]
    fn hundredths_pt_clamps_bounds_and_rejects_invalid_inputs() {
        assert_eq!(HundredthsPt::from_font_size_pt(10.5).unwrap().get(), 1050);
        assert_eq!(HundredthsPt::from_font_size_pt(0.25).unwrap().get(), 100);
        assert_eq!(
            HundredthsPt::from_font_size_pt(5000.0).unwrap().get(),
            400_000
        );
        assert_eq!(
            HundredthsPt::from_font_size_pt(0.0).unwrap_err().code(),
            ErrorCode::PptxEmitFailed
        );
        assert_eq!(
            HundredthsPt::from_font_size_pt(f32::NAN)
                .unwrap_err()
                .code(),
            ErrorCode::PptxEmitFailed
        );

        assert_eq!(HundredthsPt::from_spacing_pt(0.0).unwrap().get(), 0);
        assert_eq!(HundredthsPt::from_spacing_pt(14.0).unwrap().get(), 1400);
        assert_eq!(
            HundredthsPt::from_spacing_pt(2000.0).unwrap().get(),
            158_400
        );
        assert_eq!(
            HundredthsPt::from_spacing_pt(-1.0).unwrap_err().code(),
            ErrorCode::PptxEmitFailed
        );

        assert_eq!(
            HundredthsPt::from_letter_spacing_pt(-0.5).unwrap().get(),
            -50
        );
        assert_eq!(
            HundredthsPt::from_letter_spacing_pt(f32::INFINITY)
                .unwrap_err()
                .code(),
            ErrorCode::PptxEmitFailed
        );
    }

    #[test]
    fn angles_and_percentages_stay_strictly_within_ooxml_bounds() {
        assert_eq!(
            SixtyThousandthsDeg::from_radians(0.0).unwrap().to_string(),
            "0"
        );
        assert_eq!(
            SixtyThousandthsDeg::from_radians(PI / 2.0)
                .unwrap()
                .to_string(),
            "5400000"
        );
        assert_eq!(
            SixtyThousandthsDeg::from_radians(-PI / 2.0)
                .unwrap()
                .to_string(),
            "16200000"
        );
        // Near-360° must wrap to 0, never 21_600_000.
        let near_360 = SixtyThousandthsDeg::from_radians((360.0 - 1e-8_f64).to_radians()).unwrap();
        assert_eq!(near_360.to_string(), "0");
        assert!(near_360.0 < MAX_ANGLE_60K);
        assert_eq!(
            SixtyThousandthsDeg::from_radians(f64::NAN)
                .unwrap_err()
                .code(),
            ErrorCode::PptxEmitFailed
        );

        assert_eq!(
            ThousandthsPct::from_unit_interval(0.5).unwrap().to_string(),
            "50000"
        );
        assert_eq!(
            ThousandthsPct::from_unit_interval(1.5).unwrap(),
            ThousandthsPct::FULL
        );
        assert_eq!(
            ThousandthsPct::from_unit_interval(-0.2).unwrap(),
            ThousandthsPct::ZERO
        );
        assert_eq!(
            ThousandthsPct::from_round_rect_adj(10.0, 100.0, 20.0)
                .unwrap()
                .to_string(),
            "50000"
        );
        assert_eq!(
            ThousandthsPct::from_signed_ratio(f64::from(
                crate::text::SUPERSCRIPT_BASELINE_SHIFT_RATIO
            ))
            .unwrap()
            .to_string(),
            "35000"
        );
    }
}
