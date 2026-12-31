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
use crate::geometry::{Point, Pt, Rect};
use crate::id::FontBlobId;
use crate::spec::TextAlign;

#[cfg(test)]
pub(crate) use metrics::{CAP_HEIGHT_FALLBACK_RATIO, cap_height_pt};
#[cfg(any(feature = "raster", test))]
pub(crate) use shaper::OwnedTextShaper;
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

impl ShapedLine {
    /// Returns the `(start_x, end_x)` visible-glyph horizontal span in paragraph-local `f64`
    /// points, excluding hanging trailing whitespace on the logical line end.
    pub(crate) fn visible_x_span_f64(&self, is_rtl: bool) -> (f64, f64) {
        let off_x = f64::from(self.offset_x.get());
        let vis_w = f64::from(self.visible_advance.get());
        if is_rtl {
            let adv = f64::from(self.advance.get());
            let hanging = (adv - vis_w).max(0.0);
            (off_x + hanging, off_x + adv)
        } else {
            (off_x, off_x + vis_w)
        }
    }
}

/// Contiguous visual run of glyphs sharing font face, size, baseline, variations, and caller `run_index`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ShapedGlyphRun {
    pub run_index: u32,
    pub blob_id: FontBlobId,
    pub face_index: u32,
    pub font_size: Pt,
    pub is_rtl: bool,
    pub x: Pt,
    pub baseline_y: Pt,
    pub ascent: Pt,
    pub descent: Pt,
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

#[derive(Clone, Copy)]
struct SpanSegment {
    start_x: f32,
    end_x: f32,
    top_y: f32,
    bottom_y: f32,
}

fn push_clamped_span_rect(
    seg: SpanSegment,
    vis_start_x: f64,
    vis_end_x: f64,
    origin_x: f64,
    origin_y: f64,
    out: &mut Vec<Rect>,
) {
    let clamped_start = f64::from(seg.start_x).max(vis_start_x);
    let clamped_end = f64::from(seg.end_x).min(vis_end_x);
    let width_f64 = clamped_end - clamped_start;
    let height_f64 = f64::from(seg.bottom_y) - f64::from(seg.top_y);
    if !width_f64.is_finite() || !height_f64.is_finite() || width_f64 <= 0.0 || height_f64 <= 0.0 {
        return;
    }
    let x_f32 = (origin_x + clamped_start) as f32;
    let y_f32 = (origin_y + f64::from(seg.top_y)) as f32;
    let w_f32 = width_f64 as f32;
    let h_f32 = height_f64 as f32;
    if let (Ok(x), Ok(y), Ok(w), Ok(h)) = (
        Pt::new("span_x", x_f32),
        Pt::new("span_y", y_f32),
        Pt::non_negative("span_w", w_f32),
        Pt::non_negative("span_h", h_f32),
    ) && w.is_positive()
        && h.is_positive()
        && let Ok(rect) = Rect::new(x, y, w, h)
    {
        out.push(rect);
    }
}

/// Extracts tight post-shaping per-line page-space rects for UTF-8 byte range `byte_start..byte_end`
/// inside `paragraph` placed at `origin`.
pub(crate) fn extract_span_rects(
    paragraph: &ShapedParagraph,
    origin: Point,
    byte_start: usize,
    byte_end: usize,
) -> Vec<Rect> {
    if byte_start >= byte_end {
        return Vec::new();
    }
    let Some(span_slice) = paragraph.text.get(byte_start..byte_end) else {
        return Vec::new();
    };
    if span_slice.trim().is_empty() {
        return Vec::new();
    }

    let origin_x = f64::from(origin.x.get());
    let origin_y = f64::from(origin.y.get());
    let mut rects = Vec::new();

    for line in &paragraph.lines {
        let (vis_start_x, vis_end_x) = line.visible_x_span_f64(paragraph.is_rtl);

        let mut active: Option<SpanSegment> = None;

        for run in &line.glyph_runs {
            let mut cur_x = run.x.get();
            let run_top = run.baseline_y.get() - run.ascent.get();
            let run_bottom = run.baseline_y.get() + run.descent.get();

            for glyph in &run.glyphs {
                let gx0 = cur_x;
                let gx1 = cur_x + glyph.x_advance.get();
                cur_x = gx1;

                let matches =
                    glyph.text_range.start < byte_end && byte_start < glyph.text_range.end;
                if matches {
                    let (lo, hi) = if gx0 <= gx1 { (gx0, gx1) } else { (gx1, gx0) };
                    match active.as_mut() {
                        Some(seg) if lo <= seg.end_x + 1e-2 && hi >= seg.start_x - 1e-2 => {
                            seg.start_x = seg.start_x.min(lo);
                            seg.end_x = seg.end_x.max(hi);
                            seg.top_y = seg.top_y.min(run_top);
                            seg.bottom_y = seg.bottom_y.max(run_bottom);
                        }
                        Some(_) => {
                            if let Some(seg) = active.take() {
                                push_clamped_span_rect(
                                    seg,
                                    vis_start_x,
                                    vis_end_x,
                                    origin_x,
                                    origin_y,
                                    &mut rects,
                                );
                            }
                            active = Some(SpanSegment {
                                start_x: lo,
                                end_x: hi,
                                top_y: run_top,
                                bottom_y: run_bottom,
                            });
                        }
                        None => {
                            active = Some(SpanSegment {
                                start_x: lo,
                                end_x: hi,
                                top_y: run_top,
                                bottom_y: run_bottom,
                            });
                        }
                    }
                } else if let Some(seg) = active.take() {
                    push_clamped_span_rect(
                        seg,
                        vis_start_x,
                        vis_end_x,
                        origin_x,
                        origin_y,
                        &mut rects,
                    );
                }
            }
        }

        if let Some(seg) = active.take() {
            push_clamped_span_rect(seg, vis_start_x, vis_end_x, origin_x, origin_y, &mut rects);
        }
    }

    rects
}
