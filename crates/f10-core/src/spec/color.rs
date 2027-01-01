//! Validated color values and canonical fill JSON DTOs.

use serde::{Deserialize, Serialize};

use crate::spec::id::ColorId;

/// Validated 8-bit sRGBA color literal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
pub struct Rgba {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

/// Parses a strict `#RRGGBB` or `#RRGGBBAA` hex literal into an 8-bit `Rgba` color.
pub(crate) fn parse_hex_rgba(raw: &str) -> Option<Rgba> {
    let hex = raw.strip_prefix('#')?;
    let bytes = hex.as_bytes();
    match bytes {
        [r1, r2, g1, g2, b1, b2] => Some(Rgba {
            r: parse_hex_byte(*r1, *r2)?,
            g: parse_hex_byte(*g1, *g2)?,
            b: parse_hex_byte(*b1, *b2)?,
            a: 255,
        }),
        [r1, r2, g1, g2, b1, b2, a1, a2] => Some(Rgba {
            r: parse_hex_byte(*r1, *r2)?,
            g: parse_hex_byte(*g1, *g2)?,
            b: parse_hex_byte(*b1, *b2)?,
            a: parse_hex_byte(*a1, *a2)?,
        }),
        _ => None,
    }
}

fn parse_hex_byte(hi: u8, lo: u8) -> Option<u8> {
    Some((hex_nibble(hi)? << 4) | hex_nibble(lo)?)
}

fn hex_nibble(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

const SRGB_LINEAR_THRESHOLD: f64 = 0.04045;

fn linearize_srgb_channel(channel: f64) -> f64 {
    let clamped = channel.clamp(0.0, 1.0);
    if clamped <= SRGB_LINEAR_THRESHOLD {
        clamped / 12.92
    } else {
        ((clamped + 0.055) / 1.055).powf(2.4)
    }
}

/// Computes the WCAG 2.1 relative luminance for normalized sRGB channels `[r, g, b]` in `[0.0, 1.0]`.
pub(crate) fn srgb_relative_luminance([r, g, b]: [f64; 3]) -> f64 {
    0.2126 * linearize_srgb_channel(r)
        + 0.7152 * linearize_srgb_channel(g)
        + 0.0722 * linearize_srgb_channel(b)
}

/// Disjoint validated color reference: either a theme token or a concrete RGBA literal.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum ColorSpec {
    Token(ColorId),
    Literal(Rgba),
}

/// Canonical fill specification (`solid` or normalized `linearGradient`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
pub enum FillSpec {
    Solid {
        color: String,
    },
    LinearGradient {
        start: GradientPointSpec,
        end: GradientPointSpec,
        stops: Vec<GradientStopSpec>,
    },
}

/// Normalized `[0.0, 1.0] x [0.0, 1.0]` endpoint for a linear gradient.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GradientPointSpec {
    pub x: f32,
    pub y: f32,
}

/// Color stop along a linear gradient (`offset` in `0.0..=1.0`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GradientStopSpec {
    pub offset: f32,
    pub color: String,
}

#[cfg(test)]
mod tests {
    use super::srgb_relative_luminance;

    #[test]
    fn srgb_relative_luminance_clamps_channels_and_matches_wcag_reference_points() {
        assert_eq!(srgb_relative_luminance([0.0, 0.0, 0.0]), 0.0);
        assert_eq!(srgb_relative_luminance([-0.5, -1.0, -0.1]), 0.0);
        assert!((srgb_relative_luminance([1.0, 1.0, 1.0]) - 1.0).abs() < 1e-12);
        assert!((srgb_relative_luminance([1.5, 2.0, 1.1]) - 1.0).abs() < 1e-12);
        assert!((srgb_relative_luminance([1.0, 0.0, 0.0]) - 0.2126).abs() < 1e-12);
        assert!((srgb_relative_luminance([0.0, 1.0, 0.0]) - 0.7152).abs() < 1e-12);
        assert!((srgb_relative_luminance([0.0, 0.0, 1.0]) - 0.0722).abs() < 1e-12);
        let at_threshold = 0.04045 / 12.92;
        assert!(
            (srgb_relative_luminance([0.04045, 0.04045, 0.04045]) - at_threshold).abs() < 1e-12
        );
    }
}
