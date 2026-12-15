//! Hermetic `parley 0.13` paragraph shaper and `FontMeasurer` implementation.

use std::borrow::Cow;
use std::cell::RefCell;
use std::fmt;
use std::ops::Range;

use parley::fontique;
use parley::setting::Tag;
use parley::{
    Alignment, AlignmentOptions, FontContext, FontFamily, FontFamilyName, FontFeature,
    FontFeatures, FontStyle, FontWeight, Layout, LayoutContext, LineHeight, OverflowWrap,
    TextStyle, TextWrapMode, VerticalAlign, WhiteSpaceCollapse,
};

use crate::fonts::{FontSet, FontVariationCoord, canonicalize_variations};
use crate::geometry::{Pt, Rect};
use crate::id::FontBlobId;
use crate::spec::TextAlign;
use crate::text::metrics::{
    cap_height_pt_at, fallback_cap_height_pt, pt_from_f32_or_zero, pt_non_negative_or_zero,
};
use crate::text::{
    ContentWidths, FontMeasurer, MeasuredText, MissingGlyph, ParagraphSpec, PhysicalTextAlign,
    SUPERSCRIPT_BASELINE_SHIFT_RATIO, SUPERSCRIPT_SIZE_SCALE, ShapedGlyph, ShapedGlyphRun,
    ShapedLine, ShapedLinkSpan, ShapedParagraph, ShapingRun, ShapingRunStyle, TextMeasureStyle,
    TextWidthConstraint, half_leading, resolve_physical_align,
};

const TNUM_ON: [FontFeature; 1] = [FontFeature::new(Tag::new(b"tnum"), 1)];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct RunBrush {
    run_index: u32,
    link_index: Option<u32>,
    superscript: bool,
    base_size: Pt,
}

impl Default for RunBrush {
    fn default() -> Self {
        Self {
            run_index: 0,
            link_index: None,
            superscript: false,
            base_size: Pt::ZERO,
        }
    }
}

struct ParleyState {
    font_cx: FontContext,
    layout_cx: LayoutContext<RunBrush>,
    layout: Layout<RunBrush>,
}

/// Reusable hermetic text shaper over a `FontSet` (exposes zero `parley` types).
pub struct TextShaper<'a> {
    fonts: &'a FontSet,
    state: RefCell<ParleyState>,
}

impl fmt::Debug for TextShaper<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TextShaper")
            .field("font_faces", &self.fonts.face_count())
            .finish()
    }
}

impl<'a> TextShaper<'a> {
    /// Creates a reusable hermetic `TextShaper` backed strictly by `fonts`.
    pub fn new(fonts: &'a FontSet) -> Self {
        Self {
            fonts,
            state: RefCell::new(ParleyState {
                font_cx: fonts.to_parley_font_context(),
                layout_cx: LayoutContext::new(),
                layout: Layout::new(),
            }),
        }
    }

    pub(crate) fn measure_content_widths(&self, spec: &ParagraphSpec<'_>) -> ContentWidths {
        let (text, run_spans) = concat_runs(spec.runs);
        if text.is_empty() {
            return ContentWidths {
                min: Pt::ZERO,
                max: Pt::ZERO,
            };
        }

        let mut state = self.state.borrow_mut();
        build_parley_layout(&mut state, spec, &text, &run_spans);
        let widths = state.layout.calculate_content_widths();
        let min = pt_non_negative_or_zero("min_width", widths.min);
        let max = pt_non_negative_or_zero("max_width", widths.max).max(min);
        ContentWidths { min, max }
    }

    pub(crate) fn shape_paragraph(
        &self,
        spec: &ParagraphSpec<'_>,
        width: TextWidthConstraint,
    ) -> ShapedParagraph {
        let (text, run_spans) = concat_runs(spec.runs);
        if text.is_empty() {
            return ShapedParagraph::empty();
        }

        let mut state = self.state.borrow_mut();
        build_parley_layout(&mut state, spec, &text, &run_spans);
        let (paragraph, _) =
            extract_shaped_paragraph(self.fonts, &mut state.layout, spec, text, &run_spans, width);
        paragraph
    }

    /// Measures and shapes a single-style string in one pass, returning both `MeasuredText` metrics
    /// and its unbounded `ShapedParagraph`.
    pub(crate) fn measure_and_shape_text(
        &self,
        text: &str,
        style: &TextMeasureStyle<'_>,
    ) -> (MeasuredText, ShapedParagraph) {
        let mut state_guard = self.state.borrow_mut();
        let state = &mut *state_guard;

        let positive_size = style.size.is_positive();
        let effective_size = if positive_size { style.size } else { Pt::ZERO };
        let cap_height = if positive_size {
            resolve_cap_height_with_context(self.fonts, &mut state.font_cx, style)
        } else {
            Pt::ZERO
        };

        let run_style = ShapingRunStyle {
            families: style.families,
            size: effective_size,
            weight: style.weight,
            italic: style.italic,
            letter_spacing: if positive_size {
                style.letter_spacing
            } else {
                Pt::ZERO
            },
            tnum: style.tnum,
            superscript: false,
        };

        if text.is_empty() {
            if !positive_size {
                return (
                    MeasuredText {
                        width: Pt::ZERO,
                        ascent: Pt::ZERO,
                        descent: Pt::ZERO,
                        cap_height: Pt::ZERO,
                        missing_glyphs: Vec::new(),
                    },
                    ShapedParagraph::empty(),
                );
            }

            let mut family_buf = Vec::new();
            let mut builder = state
                .layout_cx
                .style_run_builder(&mut state.font_cx, "", 1.0, false);
            builder.push_style(make_parley_style(
                &run_style,
                effective_size,
                effective_size,
                RunBrush::default(),
                &mut family_buf,
            ));
            builder.build_into(&mut state.layout, "");

            let (ascent, descent) = root_ascent_descent(&state.layout, effective_size);
            return (
                MeasuredText {
                    width: Pt::ZERO,
                    ascent: pt_non_negative_or_zero("ascent", ascent),
                    descent: pt_non_negative_or_zero("descent", descent),
                    cap_height,
                    missing_glyphs: Vec::new(),
                },
                ShapedParagraph::empty(),
            );
        }

        let runs = [ShapingRun {
            text,
            style: run_style,
            run_index: 0,
            link_index: None,
        }];
        let spec = ParagraphSpec {
            base_style: run_style,
            leading: effective_size,
            align: TextAlign::Start,
            runs: &runs,
        };
        let run_spans = [RunByteSpan {
            range: 0..text.len(),
            run_index: 0,
            spec_index: 0,
        }];

        build_parley_layout(state, &spec, text, &run_spans);
        let (paragraph, (ascent, descent)) = extract_shaped_paragraph(
            self.fonts,
            &mut state.layout,
            &spec,
            text.to_owned(),
            &run_spans,
            TextWidthConstraint::Unbounded,
        );

        let measured = if !positive_size {
            MeasuredText {
                width: Pt::ZERO,
                ascent: Pt::ZERO,
                descent: Pt::ZERO,
                cap_height: Pt::ZERO,
                missing_glyphs: paragraph.missing_glyphs.clone(),
            }
        } else {
            MeasuredText {
                width: paragraph.width,
                ascent: pt_non_negative_or_zero("ascent", ascent),
                descent: pt_non_negative_or_zero("descent", descent),
                cap_height,
                missing_glyphs: paragraph.missing_glyphs.clone(),
            }
        };

        (measured, paragraph)
    }
}

impl FontMeasurer for TextShaper<'_> {
    fn measure_text(&self, text: &str, style: &TextMeasureStyle<'_>) -> MeasuredText {
        self.measure_and_shape_text(text, style).0
    }

    fn cap_height_pt(&self, style: &TextMeasureStyle<'_>) -> Pt {
        if !style.size.is_positive() {
            return Pt::ZERO;
        }
        let mut state = self.state.borrow_mut();
        resolve_cap_height_with_context(self.fonts, &mut state.font_cx, style)
    }
}

#[derive(Debug, Clone)]
struct RunByteSpan {
    range: Range<usize>,
    run_index: u32,
    spec_index: usize,
}

fn concat_runs(runs: &[ShapingRun<'_>]) -> (String, Vec<RunByteSpan>) {
    let total_len: usize = runs.iter().map(|run| run.text.len()).sum();
    let mut text = String::with_capacity(total_len);
    let mut spans = Vec::with_capacity(runs.len());
    for (spec_index, run) in runs.iter().enumerate() {
        if run.text.is_empty() {
            continue;
        }
        let start = text.len();
        text.push_str(run.text);
        let end = text.len();
        spans.push(RunByteSpan {
            range: start..end,
            run_index: run.run_index,
            spec_index,
        });
    }
    (text, spans)
}

fn build_parley_layout(
    state: &mut ParleyState,
    spec: &ParagraphSpec<'_>,
    text: &str,
    run_spans: &[RunByteSpan],
) {
    let mut family_buf = Vec::new();
    let mut builder = state
        .layout_cx
        .style_run_builder(&mut state.font_cx, text, 1.0, false);
    builder.reserve(run_spans.len() + 1, run_spans.len());

    // `style_table[0]`: root strut controlling uniform paragraph baseline metrics.
    let leading = pt_non_negative_or_zero("leading", spec.leading.get());
    let root_font_size = pt_non_negative_or_zero("font_size", spec.base_style.size.get());
    let root_style = make_parley_style(
        &spec.base_style,
        root_font_size,
        leading,
        RunBrush::default(),
        &mut family_buf,
    );
    builder.push_style(root_style);

    for span in run_spans {
        let Some(run) = spec.runs.get(span.spec_index) else {
            continue;
        };
        let run_base_size = pt_non_negative_or_zero("font_size", run.style.size.get());
        let brush = RunBrush {
            run_index: run.run_index,
            link_index: run.link_index,
            superscript: run.style.superscript,
            base_size: run_base_size,
        };
        let run_font_size = if run.style.superscript {
            pt_non_negative_or_zero(
                "superscript_font_size",
                run_base_size.get() * SUPERSCRIPT_SIZE_SCALE,
            )
        } else {
            run_base_size
        };
        let parley_style =
            make_parley_style(&run.style, run_font_size, leading, brush, &mut family_buf);
        let style_idx = builder.push_style(parley_style);
        builder.push_style_run(style_idx, span.range.clone());
    }

    builder.build_into(&mut state.layout, text);
}

fn make_parley_style<'a, 'b>(
    style: &'a ShapingRunStyle<'a>,
    font_size: Pt,
    leading: Pt,
    brush: RunBrush,
    family_buf: &'b mut Vec<FontFamilyName<'a>>,
) -> TextStyle<'b, 'static, RunBrush>
where
    'a: 'b,
{
    family_buf.clear();
    family_buf.extend(style.families.iter().copied().map(FontFamilyName::named));

    TextStyle {
        font_family: FontFamily::List(Cow::Borrowed(family_buf.as_slice())),
        font_size: font_size.get(),
        font_weight: FontWeight::new(f32::from(style.weight)),
        font_style: if style.italic {
            FontStyle::Italic
        } else {
            FontStyle::Normal
        },
        font_features: if style.tnum {
            FontFeatures::List(Cow::Borrowed(&TNUM_ON))
        } else {
            FontFeatures::empty()
        },
        brush,
        line_height: LineHeight::Absolute(leading.get()),
        vertical_align: VerticalAlign::BASELINE,
        letter_spacing: style.letter_spacing.get(),
        overflow_wrap: OverflowWrap::Normal,
        text_wrap_mode: TextWrapMode::Wrap,
        white_space_collapse: WhiteSpaceCollapse::Preserve,
        ..TextStyle::default()
    }
}

fn resolve_cap_height_with_context(
    fonts: &FontSet,
    font_cx: &mut FontContext,
    style: &TextMeasureStyle<'_>,
) -> Pt {
    let fallback = fallback_cap_height_pt(style.size);
    let mut query = font_cx.collection.query(&mut font_cx.source_cache);
    query.set_families(
        style
            .families
            .iter()
            .copied()
            .map(fontique::QueryFamily::Named),
    );
    query.set_attributes(fontique::Attributes {
        width: fontique::FontWidth::NORMAL,
        weight: fontique::FontWeight::new(f32::from(style.weight)),
        style: if style.italic {
            fontique::FontStyle::Italic
        } else {
            fontique::FontStyle::Normal
        },
    });

    let Some(font) = query.first_available_font() else {
        return fallback;
    };
    let Some(blob_id) = fonts.blob_id_for_parley_blob(font.blob.id()) else {
        return fallback;
    };
    let variations = canonicalize_fontique_variations(fonts, blob_id, font.index, font.synthesis);
    cap_height_pt_at(fonts, blob_id, font.index, style.size, &variations)
}

fn canonicalize_fontique_variations(
    fonts: &FontSet,
    blob_id: FontBlobId,
    face_index: u32,
    synthesis: fontique::Synthesis,
) -> Vec<FontVariationCoord> {
    let settings = synthesis.variation_settings();
    if settings.is_empty() {
        return Vec::new();
    }
    let face_axes = fonts.face_axes(blob_id, face_index);
    if face_axes.is_empty() {
        return Vec::new();
    }
    // `fontique::Synthesis` yields at most 4 variation coordinates (`wdth`/`wght`/`ital`/`slnt`);
    // convert on the stack to avoid per-run heap allocation, falling back to `Vec` if expanded.
    let mut stack_buf = [([0_u8; 4], 0.0_f32); 4];
    if settings.len() <= stack_buf.len() {
        for (dst, &(tag, value)) in stack_buf.iter_mut().zip(settings.iter()) {
            *dst = (tag.to_be_bytes(), value);
        }
        return canonicalize_variations(face_axes, &stack_buf[..settings.len()]);
    }
    let raw: Vec<([u8; 4], f32)> = settings
        .iter()
        .map(|&(tag, value)| (tag.to_be_bytes(), value))
        .collect();
    canonicalize_variations(face_axes, &raw)
}

fn root_ascent_descent(layout: &Layout<RunBrush>, base_size: Pt) -> (f32, f32) {
    match layout.root_span_metrics() {
        Some(root) => (root.ascent, root.descent),
        None => (base_size.get() * 0.8, base_size.get() * 0.2),
    }
}

struct ActiveGlyphRun {
    brush: RunBrush,
    x_f32: f32,
    advance_f32: f32,
    glyphs: Vec<ShapedGlyph>,
}

struct ActiveLinkSpan {
    link_index: u32,
    start_x: f32,
    end_x: f32,
}

#[derive(Clone, Copy)]
struct RunFaceMetrics<'a> {
    blob_id: FontBlobId,
    face_index: u32,
    font_size: Pt,
    underline_offset: Pt,
    underline_thickness: Pt,
    variations: &'a [FontVariationCoord],
}

struct LineContext {
    top: Pt,
    height: Pt,
    baseline: Pt,
    visible_start_x: f32,
    visible_end_x: f32,
    glyph_runs: Vec<ShapedGlyphRun>,
    link_spans: Vec<ShapedLinkSpan>,
    active_link: Option<ActiveLinkSpan>,
}

impl LineContext {
    fn new(top: Pt, height: Pt, baseline: Pt, visible_start_x: f32, visible_end_x: f32) -> Self {
        Self {
            top,
            height,
            baseline,
            visible_start_x,
            visible_end_x,
            glyph_runs: Vec::new(),
            link_spans: Vec::new(),
            active_link: None,
        }
    }

    fn flush_glyph_run(&mut self, finished: ActiveGlyphRun, face: RunFaceMetrics<'_>) {
        let run_end_x = finished.x_f32 + finished.advance_f32;
        let baseline_y = if finished.brush.superscript {
            pt_from_f32_or_zero(
                "superscript_baseline_y",
                self.baseline.get()
                    - finished.brush.base_size.get() * SUPERSCRIPT_BASELINE_SHIFT_RATIO,
            )
        } else {
            self.baseline
        };

        self.glyph_runs.push(ShapedGlyphRun {
            run_index: finished.brush.run_index,
            blob_id: face.blob_id,
            face_index: face.face_index,
            font_size: face.font_size,
            x: pt_from_f32_or_zero("glyph_run_x", finished.x_f32),
            baseline_y,
            advance: pt_non_negative_or_zero("glyph_run_advance", finished.advance_f32),
            underline_offset: face.underline_offset,
            underline_thickness: face.underline_thickness,
            variations: face.variations.to_vec(),
            glyphs: finished.glyphs,
        });

        match finished.brush.link_index {
            Some(link_index) => {
                if let Some(current) = self.active_link.as_mut()
                    && current.link_index == link_index
                {
                    current.start_x = current.start_x.min(finished.x_f32);
                    current.end_x = current.end_x.max(run_end_x);
                } else {
                    self.flush_active_link();
                    self.active_link = Some(ActiveLinkSpan {
                        link_index,
                        start_x: finished.x_f32,
                        end_x: run_end_x,
                    });
                }
            }
            None => self.flush_active_link(),
        }
    }

    fn flush_active_link(&mut self) {
        let Some(span) = self.active_link.take() else {
            return;
        };
        let clamped_start_x = span.start_x.max(self.visible_start_x);
        let clamped_end_x = span.end_x.min(self.visible_end_x);
        let raw_width = clamped_end_x - clamped_start_x;
        if !raw_width.is_finite() || raw_width <= 0.0 {
            return;
        }

        let x = pt_from_f32_or_zero("link_x", clamped_start_x);
        let width = pt_non_negative_or_zero("link_width", raw_width);
        if !width.is_positive() {
            return;
        }

        if let Ok(rect) = Rect::new(x, self.top, width, self.height) {
            self.link_spans.push(ShapedLinkSpan {
                link_index: span.link_index,
                rect,
            });
        }
    }
}

fn extract_shaped_paragraph(
    fonts: &FontSet,
    layout: &mut Layout<RunBrush>,
    spec: &ParagraphSpec<'_>,
    text: String,
    run_spans: &[RunByteSpan],
    width_constraint: TextWidthConstraint,
) -> (ShapedParagraph, (f32, f32)) {
    let break_max = match width_constraint {
        TextWidthConstraint::Unbounded => None,
        TextWidthConstraint::Loose(max_w) | TextWidthConstraint::Tight(max_w) => {
            Some(pt_non_negative_or_zero("max_width", max_w.get()).get())
        }
    };
    layout.set_alignment(
        Alignment::Left,
        AlignmentOptions {
            align_when_overflowing: false,
            last_line_alignment: None,
        },
    );
    layout.break_all_lines(break_max);

    let width = pt_non_negative_or_zero("paragraph_width", layout.width());
    let target_width_f32 = match width_constraint {
        TextWidthConstraint::Unbounded => width.get(),
        TextWidthConstraint::Loose(max_w) => width
            .min(pt_non_negative_or_zero("max_width", max_w.get()))
            .get(),
        TextWidthConstraint::Tight(tight_w) => {
            pt_non_negative_or_zero("tight_width", tight_w.get()).get()
        }
    };

    let leading = pt_non_negative_or_zero("leading", spec.leading.get());
    let leading_f32 = leading.get();
    let root_base_size = pt_non_negative_or_zero("font_size", spec.base_style.size.get());
    let (root_ascent, root_descent) = root_ascent_descent(layout, root_base_size);
    let top_half_leading_f32 = half_leading(leading_f32, root_ascent, root_descent);
    let root_over = root_ascent + top_half_leading_f32;
    #[cfg(any(feature = "pptx", test))]
    let top_half_leading =
        pt_non_negative_or_zero("top_half_leading", top_half_leading_f32.max(0.0));

    let mut missing_glyphs = Vec::new();
    collect_unmatched_stack_missing_glyphs(fonts, spec, run_spans, &mut missing_glyphs);

    let layout_is_rtl = layout.is_rtl();
    let mut lines = Vec::with_capacity(layout.len());
    for (line_idx, line) in layout.lines().enumerate() {
        let metrics = line.metrics();
        let top = pt_non_negative_or_zero("line_top", (line_idx as f32) * leading_f32);
        let height = leading;
        let baseline = pt_from_f32_or_zero("line_baseline", top.get() + root_over);

        let advance = pt_non_negative_or_zero("line_advance", metrics.advance);
        let visible_advance_f32 = (metrics.advance - metrics.hanging_advance).max(0.0);
        let visible_advance = pt_non_negative_or_zero("line_visible_advance", visible_advance_f32);

        let free_f32 = (target_width_f32 - visible_advance_f32).max(0.0);
        let visible_start_x = match resolve_physical_align(spec.align, layout_is_rtl) {
            PhysicalTextAlign::Left => 0.0,
            PhysicalTextAlign::Center => free_f32 * 0.5,
            PhysicalTextAlign::Right => free_f32,
        };
        let line_origin_x = if layout_is_rtl {
            visible_start_x - metrics.hanging_advance
        } else {
            visible_start_x
        };
        let offset_x = pt_from_f32_or_zero("line_offset_x", line_origin_x);
        let (line_visible_start_x, line_visible_end_x) = if layout_is_rtl {
            (
                line_origin_x + metrics.hanging_advance,
                line_origin_x + metrics.advance,
            )
        } else {
            (line_origin_x, line_origin_x + visible_advance_f32)
        };

        let mut line_ctx = LineContext::new(
            top,
            height,
            baseline,
            line_visible_start_x,
            line_visible_end_x,
        );
        let mut cursor_x = 0.0_f32;

        for run in line.runs() {
            let parley_font = run.font();
            let Some(blob_id) = fonts.blob_id_for_parley_blob(parley_font.data.id()) else {
                cursor_x += run.advance();
                continue;
            };
            let font_metrics = run.font_metrics();
            let variations = canonicalize_fontique_variations(
                fonts,
                blob_id,
                parley_font.index,
                run.synthesis(),
            );
            let face = RunFaceMetrics {
                blob_id,
                face_index: parley_font.index,
                font_size: pt_non_negative_or_zero("font_size", run.font_size()),
                underline_offset: pt_from_f32_or_zero(
                    "underline_offset",
                    -font_metrics.underline_offset,
                ),
                underline_thickness: pt_non_negative_or_zero(
                    "underline_thickness",
                    font_metrics.underline_size,
                ),
                variations: &variations,
            };

            let is_rtl = run.is_rtl();
            let mut active_run: Option<ActiveGlyphRun> = None;
            let mut clusters = run.visual_clusters().peekable();

            while let Some(cluster) = clusters.next() {
                let mut atom_range = cluster.text_range();
                let primary_cluster = if !is_rtl {
                    if cluster.is_ligature_start() {
                        while let Some(next) = clusters.peek() {
                            if !next.is_ligature_continuation() {
                                break;
                            }
                            let next_range = next.text_range();
                            atom_range.start = atom_range.start.min(next_range.start);
                            atom_range.end = atom_range.end.max(next_range.end);
                            clusters.next();
                        }
                    }
                    cluster
                } else if cluster.is_ligature_continuation() {
                    let mut head = cluster;
                    while let Some(next) = clusters.peek() {
                        if next.is_ligature_continuation() {
                            let next_range = next.text_range();
                            atom_range.start = atom_range.start.min(next_range.start);
                            atom_range.end = atom_range.end.max(next_range.end);
                            clusters.next();
                        } else if next.is_ligature_start() {
                            let next_range = next.text_range();
                            atom_range.start = atom_range.start.min(next_range.start);
                            atom_range.end = atom_range.end.max(next_range.end);
                            if let Some(start_cluster) = clusters.next() {
                                head = start_cluster;
                            }
                            break;
                        } else {
                            break;
                        }
                    }
                    head
                } else {
                    cluster
                };

                let mut atom_glyphs = Vec::new();
                let mut atom_advance = 0.0_f32;
                let mut has_missing_glyph = false;
                for glyph in primary_cluster.glyphs() {
                    if glyph.id == 0 {
                        has_missing_glyph = true;
                    }
                    atom_advance += glyph.advance;
                    atom_glyphs.push(ShapedGlyph {
                        id: glyph.id,
                        x_offset: pt_from_f32_or_zero("x_offset", glyph.x),
                        y_offset: pt_from_f32_or_zero("y_offset", glyph.y),
                        x_advance: pt_from_f32_or_zero("x_advance", glyph.advance),
                        text_range: atom_range.clone(),
                    });
                }

                if atom_glyphs.is_empty() {
                    continue;
                }

                let style_idx = usize::from(primary_cluster.style_index());
                let brush = layout
                    .styles()
                    .get(style_idx)
                    .map_or_else(RunBrush::default, |style| style.brush);

                if has_missing_glyph && let Some(slice) = text.get(atom_range.clone()) {
                    for (local_offset, ch) in slice.char_indices() {
                        if ch == '\n' {
                            continue;
                        }
                        let byte_offset = atom_range.start + local_offset;
                        let run_index =
                            run_index_for_byte(run_spans, byte_offset).unwrap_or(brush.run_index);
                        missing_glyphs.push(MissingGlyph {
                            codepoint: ch,
                            byte_offset,
                            run_index,
                        });
                    }
                }

                let split_run = active_run
                    .as_ref()
                    .is_some_and(|current| current.brush != brush);
                if split_run && let Some(finished) = active_run.take() {
                    line_ctx.flush_glyph_run(finished, face);
                }

                let current = active_run.get_or_insert_with(|| ActiveGlyphRun {
                    brush,
                    x_f32: line_origin_x + cursor_x,
                    advance_f32: 0.0,
                    glyphs: Vec::new(),
                });
                current.glyphs.extend(atom_glyphs);
                current.advance_f32 += atom_advance;
                cursor_x += atom_advance;
            }

            if let Some(finished) = active_run.take() {
                line_ctx.flush_glyph_run(finished, face);
            }
        }

        line_ctx.flush_active_link();

        lines.push(ShapedLine {
            top,
            height,
            baseline,
            offset_x,
            advance,
            visible_advance,
            text_range: line.text_range(),
            glyph_runs: line_ctx.glyph_runs,
            link_spans: line_ctx.link_spans,
        });
    }

    missing_glyphs.sort_by_key(|mg| (mg.byte_offset, mg.codepoint, mg.run_index));
    missing_glyphs.dedup();

    let height = pt_non_negative_or_zero("paragraph_height", (lines.len() as f32) * leading_f32);

    (
        ShapedParagraph {
            text,
            width,
            height,
            #[cfg(any(feature = "pptx", test))]
            is_rtl: layout_is_rtl,
            #[cfg(any(feature = "pptx", test))]
            top_half_leading,
            lines,
            missing_glyphs,
        },
        (root_ascent, root_descent),
    )
}

fn collect_unmatched_stack_missing_glyphs(
    fonts: &FontSet,
    spec: &ParagraphSpec<'_>,
    run_spans: &[RunByteSpan],
    missing_glyphs: &mut Vec<MissingGlyph>,
) {
    for span in run_spans {
        let Some(run) = spec.runs.get(span.spec_index) else {
            continue;
        };
        let has_registered_family = run
            .style
            .families
            .iter()
            .any(|family| fonts.has_family(family));
        if has_registered_family {
            continue;
        }
        for (local_offset, ch) in run.text.char_indices() {
            if ch == '\n' {
                continue;
            }
            missing_glyphs.push(MissingGlyph {
                codepoint: ch,
                byte_offset: span.range.start + local_offset,
                run_index: run.run_index,
            });
        }
    }
}

fn run_index_for_byte(run_spans: &[RunByteSpan], byte_offset: usize) -> Option<u32> {
    let idx = run_spans.partition_point(|span| span.range.end <= byte_offset);
    let span = run_spans.get(idx)?;
    span.range.contains(&byte_offset).then_some(span.run_index)
}
