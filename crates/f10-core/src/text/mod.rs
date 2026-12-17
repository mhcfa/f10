//! Hermetic in-memory text shaping, OpenType cap-height metrics, and `FontMeasurer`.
//!
//! Decoupled from `crate::compiler::*` and leaks zero `parley` types across module boundaries.

mod metrics;
mod shaper;

#[cfg(test)]
mod tests;

use std::fmt::Write as _;
use std::ops::Range;

use indexmap::IndexSet;

use crate::fonts::FontVariationCoord;
use crate::geometry::{Pt, Rect};
use crate::id::FontBlobId;
use crate::spec::TextAlign;

#[cfg(test)]
pub(crate) use metrics::{CAP_HEIGHT_FALLBACK_RATIO, cap_height_pt};
pub(crate) use shaper::TextShaper;

/// Maximum unique codepoints listed inline in a `MISSING_GLYPH` diagnostic message.
pub(crate) const MAX_INLINE_MISSING_GLYPHS: usize = 8;

/// Superscript font-size scale factor relative to the run's base `size`.
pub(crate) const SUPERSCRIPT_SIZE_SCALE: f32 = 0.65;

/// Superscript upward baseline shift relative to the run's base `size`.
pub(crate) const SUPERSCRIPT_BASELINE_SHIFT_RATIO: f32 = 0.35;

/// Physical horizontal alignment after resolving logical `TextAlign` against paragraph direction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum PhysicalTextAlign {
    Left,
    Center,
    Right,
}

/// Resolves logical `TextAlign` (`Start` / `Center` / `End`) against paragraph RTL direction.
pub(crate) const fn resolve_physical_align(align: TextAlign, is_rtl: bool) -> PhysicalTextAlign {
    match (align, is_rtl) {
        (TextAlign::Start, false) | (TextAlign::End, true) => PhysicalTextAlign::Left,
        (TextAlign::Center, _) => PhysicalTextAlign::Center,
        (TextAlign::End, false) | (TextAlign::Start, true) => PhysicalTextAlign::Right,
    }
}

/// Computes symmetric half-leading `(leading - (ascent + descent)) / 2.0`.
pub(crate) fn half_leading(leading: f32, ascent: f32, descent: f32) -> f32 {
    (leading - (ascent + descent)) / 2.0
}

/// Backend-agnostic single-style query for `FontMeasurer`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextMeasureStyle<'a> {
    pub families: &'a [&'a str],
    pub size: Pt,
    pub weight: u16,
    pub italic: bool,
    pub letter_spacing: Pt,
    pub tnum: bool,
}

/// Missing glyph occurrence (`glyph.id == 0` or unmatched stack) recorded during shaping/measurement.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MissingGlyph {
    pub codepoint: char,
    pub byte_offset: usize,
    pub run_index: u32,
}

impl MissingGlyph {
    /// Formats codepoint as `U+XXXX` (uppercase hex, minimum 4 digits) for diagnostics.
    #[cfg(test)]
    pub(crate) fn unicode_escape(self) -> String {
        format!("U+{:04X}", u32::from(self.codepoint))
    }
}

/// Formats deduplicated missing glyph occurrences into the canonical `MISSING_GLYPH` message.
///
/// Preserves first-seen codepoint order and truncates after `MAX_INLINE_MISSING_GLYPHS` entries
/// with `(+N more)`. Returns `None` when `missing` is empty.
pub fn format_missing_glyphs_message(missing: &[MissingGlyph]) -> Option<String> {
    if missing.is_empty() {
        return None;
    }
    let unique: IndexSet<char> = missing.iter().map(|entry| entry.codepoint).collect();
    let count = unique.len();
    let message = if count == 1 {
        let mut out = String::from("missing glyph: ");
        if let Some(&ch) = unique.first() {
            let _ = write!(out, "U+{:04X}", u32::from(ch));
        }
        out
    } else if count <= MAX_INLINE_MISSING_GLYPHS {
        let mut out = String::from("missing glyphs: ");
        write_codepoint_list(&mut out, unique.iter().copied());
        out
    } else {
        let rest = count - MAX_INLINE_MISSING_GLYPHS;
        let mut out = format!("missing {count} unique glyphs: ");
        write_codepoint_list(
            &mut out,
            unique.iter().copied().take(MAX_INLINE_MISSING_GLYPHS),
        );
        let _ = write!(out, " (+{rest} more)");
        out
    };
    Some(message)
}

fn write_codepoint_list(out: &mut String, iter: impl Iterator<Item = char>) {
    for (idx, ch) in iter.enumerate() {
        if idx > 0 {
            out.push_str(", ");
        }
        let _ = write!(out, "U+{:04X}", u32::from(ch));
    }
}

/// Single-style text metrics returned by `FontMeasurer::measure_text`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MeasuredText {
    pub width: Pt,
    pub ascent: Pt,
    pub descent: Pt,
    pub cap_height: Pt,
    pub missing_glyphs: Vec<MissingGlyph>,
}

/// Single wrapped line produced by `FontMeasurer::wrap_text`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WrappedLine {
    pub text: String,
    pub width: Pt,
    pub ascent: Pt,
    pub descent: Pt,
    pub cap_height: Pt,
}

/// Multi-line word-wrapped text measurement result returned by `FontMeasurer::wrap_text`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WrappedText {
    pub lines: Vec<WrappedLine>,
    pub missing_glyphs: Vec<MissingGlyph>,
}

/// Backend-agnostic font measurement contract consumed by `charts` and list/text helpers.
pub trait FontMeasurer {
    fn measure_text(&self, text: &str, style: &TextMeasureStyle<'_>) -> MeasuredText;
    fn cap_height_pt(&self, style: &TextMeasureStyle<'_>) -> Pt;

    fn wrap_text(&self, text: &str, style: &TextMeasureStyle<'_>, _max_width: Pt) -> WrappedText {
        let measured = self.measure_text(text, style);
        let lines = if text.is_empty() {
            Vec::new()
        } else {
            vec![WrappedLine {
                text: text.to_owned(),
                width: measured.width,
                ascent: measured.ascent,
                descent: measured.descent,
                cap_height: measured.cap_height,
            }]
        };
        WrappedText {
            lines,
            missing_glyphs: measured.missing_glyphs,
        }
    }
}

/// Intrinsic unwrapped/min-wrapped width bounds for a paragraph.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ContentWidths {
    pub min: Pt,
    pub max: Pt,
}

/// Horizontal width constraint passed to `TextShaper::shape_paragraph`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TextWidthConstraint {
    Unbounded,
    Loose(Pt),
    Tight(Pt),
}

/// Shaping-only run style decoupled from Pass 2 `BoundRunStyle` / `FontStackId`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ShapingRunStyle<'a> {
    pub families: &'a [&'a str],
    pub size: Pt,
    pub weight: u16,
    pub italic: bool,
    pub letter_spacing: Pt,
    pub tnum: bool,
    pub superscript: bool,
}

/// Single borrowed input run with opaque caller tags (`run_index`, `link_index`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ShapingRun<'a> {
    pub text: &'a str,
    pub style: ShapingRunStyle<'a>,
    pub run_index: u32,
    pub link_index: Option<u32>,
}

/// Borrowed paragraph input to `TextShaper::measure_content_widths` and `shape_paragraph`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ParagraphSpec<'a> {
    pub base_style: ShapingRunStyle<'a>,
    pub leading: Pt,
    pub align: TextAlign,
    pub runs: &'a [ShapingRun<'a>],
}

/// Shaped paragraph geometry and missing glyph occurrences in paragraph-local top-left `pt`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ShapedParagraph {
    pub text: String,
    pub width: Pt,
    pub height: Pt,
    #[cfg(any(feature = "pptx", test))]
    pub is_rtl: bool,
    #[cfg(any(feature = "pptx", test))]
    pub top_half_leading: Pt,
    pub lines: Vec<ShapedLine>,
    pub missing_glyphs: Vec<MissingGlyph>,
}

impl ShapedParagraph {
    pub(crate) fn empty() -> Self {
        Self {
            text: String::new(),
            width: Pt::ZERO,
            height: Pt::ZERO,
            #[cfg(any(feature = "pptx", test))]
            is_rtl: false,
            #[cfg(any(feature = "pptx", test))]
            top_half_leading: Pt::ZERO,
            lines: Vec::new(),
            missing_glyphs: Vec::new(),
        }
    }

    pub(crate) fn first_baseline(&self) -> Option<Pt> {
        self.lines.first().map(|line| line.baseline)
    }
}

/// Single laid-out line within `ShapedParagraph`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ShapedLine {
    pub top: Pt,
    pub height: Pt,
    pub baseline: Pt,
    pub offset_x: Pt,
    pub advance: Pt,
    pub visible_advance: Pt,
    pub text_range: Range<usize>,
    pub glyph_runs: Vec<ShapedGlyphRun>,
    pub link_spans: Vec<ShapedLinkSpan>,
}

/// Contiguous visual run of glyphs sharing font face, size, baseline, variations, and caller `run_index`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ShapedGlyphRun {
    pub run_index: u32,
    pub blob_id: FontBlobId,
    pub face_index: u32,
    pub font_size: Pt,
    pub x: Pt,
    pub baseline_y: Pt,
    pub advance: Pt,
    pub underline_offset: Pt,
    pub underline_thickness: Pt,
    pub variations: Vec<FontVariationCoord>,
    pub glyphs: Vec<ShapedGlyph>,
}

/// Single positioned OpenType glyph with exact cluster UTF-8 range into `ShapedParagraph.text`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ShapedGlyph {
    pub id: u32,
    pub x_offset: Pt,
    pub y_offset: Pt,
    pub x_advance: Pt,
    pub text_range: Range<usize>,
}

/// Contiguous per-line bounding rect for one inline link (`link_index`) in paragraph-local `pt`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ShapedLinkSpan {
    pub link_index: u32,
    pub rect: Rect,
}
