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
