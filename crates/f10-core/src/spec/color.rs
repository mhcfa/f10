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
