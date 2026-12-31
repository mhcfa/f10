//! Hermetic `parley 0.13` paragraph shaper and `FontMeasurer` implementation.

use std::borrow::Cow;
use std::cell::RefCell;
use std::fmt;
use std::iter::Peekable;
use std::ops::Range;

use parley::fontique;
use parley::layout::BreakReason;
use parley::setting::Tag;
use parley::{
    Alignment, AlignmentOptions, Cluster, FontContext, FontFamily, FontFamilyName, FontFeature,
    FontFeatures, FontStyle, FontVariation, FontVariations, FontWeight, Layout, LayoutContext,
    LineHeight, OverflowWrap, TextStyle, TextWrapMode, VerticalAlign, WhiteSpaceCollapse,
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
    TextWidthConstraint, WrappedLine, WrappedText, half_leading, resolve_physical_align,
};

const TNUM_ON: [FontFeature; 1] = [FontFeature::new(Tag::new(b"tnum"), 1)];
const OPSZ_TAG: [u8; 4] = *b"opsz";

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

impl ParleyState {
    fn new(fonts: &FontSet) -> Self {
        Self {
            font_cx: fonts.to_parley_font_context(),
            layout_cx: LayoutContext::new(),
            layout: Layout::new(),
        }
    }

    fn shape_paragraph(
        &mut self,
        fonts: &FontSet,
        spec: &ParagraphSpec<'_>,
        width: TextWidthConstraint,
    ) -> ShapedParagraph {
        let (text, run_spans) = concat_runs(spec.runs);
        if text.is_empty() {
            return ShapedParagraph::empty();
        }

        build_parley_layout(self, spec, &text, &run_spans);
        let (paragraph, _) =
            extract_shaped_paragraph(fonts, &mut self.layout, spec, text, &run_spans, width);
        paragraph
    }
}

/// Owned `'static + Send + Sync` hermetic paragraph shaper sharing `ParleyState` with `TextShaper`
/// without locks (lazily allocated by `RasterSession` for live chart numeric label ticking).
#[cfg(any(feature = "raster", test))]
pub(crate) struct OwnedTextShaper(ParleyState);

#[cfg(any(feature = "raster", test))]
impl fmt::Debug for OwnedTextShaper {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("OwnedTextShaper").finish_non_exhaustive()
    }
}

#[cfg(any(feature = "raster", test))]
impl OwnedTextShaper {
    pub(crate) fn new(fonts: &FontSet) -> Self {
        Self(ParleyState::new(fonts))
    }

    pub(crate) fn shape_paragraph(
        &mut self,
        fonts: &FontSet,
        spec: &ParagraphSpec<'_>,
        width: TextWidthConstraint,
    ) -> ShapedParagraph {
        self.0.shape_paragraph(fonts, spec, width)
    }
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
            state: RefCell::new(ParleyState::new(fonts)),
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
        self.state
            .borrow_mut()
            .shape_paragraph(self.fonts, spec, width)
    }

    /// Measures and shapes a single-style string in one pass, returning both `MeasuredText` metrics
    /// and its unbounded `ShapedParagraph`.
    #[cfg(any(feature = "pptx", test))]
    pub(crate) fn measure_and_shape_text(
        &self,
        text: &str,
        style: &TextMeasureStyle<'_>,
    ) -> (MeasuredText, ShapedParagraph) {
        self.with_single_style_layout(
            text,
            style,
            |measured| (measured, ShapedParagraph::empty()),
            |state, prep, spec, run_spans| {
                let (paragraph, (ascent, descent)) = extract_shaped_paragraph(
                    self.fonts,
                    &mut state.layout,
                    spec,
                    text.to_owned(),
                    run_spans,
                    TextWidthConstraint::Unbounded,
                );
                let measured = finish_measured_text(
                    prep,
                    paragraph.width,
                    ascent,
                    descent,
                    paragraph.missing_glyphs.clone(),
                );
                (measured, paragraph)
            },
        )
    }

    fn with_single_style_layout<R>(
        &self,
        text: &str,
        style: &TextMeasureStyle<'_>,
        on_empty: impl FnOnce(MeasuredText) -> R,
        on_non_empty: impl FnOnce(
            &mut ParleyState,
            &SingleStyleMeasurePrep<'_>,
            &ParagraphSpec<'_>,
            &[RunByteSpan],
        ) -> R,
    ) -> R {
        let mut state_guard = self.state.borrow_mut();
        let state = &mut *state_guard;

        let prep = prepare_single_style_measure(self.fonts, &mut state.font_cx, style);
        if text.is_empty() {
            return on_empty(measure_empty_text(state, &prep));
        }

        let runs = [ShapingRun {
            text,
            style: prep.run_style,
            run_index: 0,
            link_index: None,
        }];
        let spec = ParagraphSpec {
            base_style: prep.run_style,
            leading: prep.effective_size,
            align: TextAlign::Start,
            runs: &runs,
        };
        let run_spans = [RunByteSpan {
            range: 0..text.len(),
            run_index: 0,
            spec_index: 0,
        }];

        build_parley_layout(state, &spec, text, &run_spans);
        on_non_empty(state, &prep, &spec, &run_spans)
    }
}

impl FontMeasurer for TextShaper<'_> {
    fn measure_text(&self, text: &str, style: &TextMeasureStyle<'_>) -> MeasuredText {
        self.with_single_style_layout(
            text,
            style,
            |measured| measured,
            |state, prep, spec, run_spans| {
                let (width, (ascent, descent), missing_glyphs) =
                    extract_measured_metrics(self.fonts, &mut state.layout, spec, text, run_spans);
                finish_measured_text(prep, width, ascent, descent, missing_glyphs)
            },
        )
    }

    fn cap_height_pt(&self, style: &TextMeasureStyle<'_>) -> Pt {
        if !style.size.is_positive() {
            return Pt::ZERO;
        }
        let mut state = self.state.borrow_mut();
        resolve_cap_height_with_context(self.fonts, &mut state.font_cx, style)
    }

    fn wrap_text(&self, text: &str, style: &TextMeasureStyle<'_>, max_width: Pt) -> WrappedText {
        self.with_single_style_layout(
            text,
            style,
            |_| WrappedText {
                lines: Vec::new(),
                missing_glyphs: Vec::new(),
            },
            |state, prep, spec, run_spans| {
                extract_wrapped_text(self.fonts, state, prep, spec, text, run_spans, max_width)
            },
        )
    }
}

struct SingleStyleMeasurePrep<'a> {
    positive_size: bool,
    effective_size: Pt,
    cap_height: Pt,
    run_style: ShapingRunStyle<'a>,
}

fn prepare_single_style_measure<'a>(
    fonts: &FontSet,
    font_cx: &mut FontContext,
    style: &'a TextMeasureStyle<'a>,
) -> SingleStyleMeasurePrep<'a> {
    let positive_size = style.size.is_positive();
    let effective_size = if positive_size { style.size } else { Pt::ZERO };
    let cap_height = if positive_size {
        resolve_cap_height_with_context(fonts, font_cx, style)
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
    SingleStyleMeasurePrep {
        positive_size,
        effective_size,
        cap_height,
        run_style,
    }
}

fn measure_empty_text(state: &mut ParleyState, prep: &SingleStyleMeasurePrep<'_>) -> MeasuredText {
    if !prep.positive_size {
        return MeasuredText {
            width: Pt::ZERO,
            ascent: Pt::ZERO,
            descent: Pt::ZERO,
            cap_height: Pt::ZERO,
            missing_glyphs: Vec::new(),
        };
    }

    let mut family_buf = Vec::new();
    let mut opsz_buf = [FontVariation::new(Tag::new(&OPSZ_TAG), 0.0)];
    let mut builder = state
        .layout_cx
        .style_run_builder(&mut state.font_cx, "", 1.0, false);
    builder.push_style(make_parley_style(
        &prep.run_style,
        prep.effective_size,
        prep.effective_size,
        RunBrush::default(),
        &mut family_buf,
        &mut opsz_buf,
    ));
    builder.build_into(&mut state.layout, "");

    let (ascent, descent) = root_ascent_descent(&state.layout, prep.effective_size);
    MeasuredText {
        width: Pt::ZERO,
        ascent: pt_non_negative_or_zero("ascent", ascent),
        descent: pt_non_negative_or_zero("descent", descent),
        cap_height: prep.cap_height,
        missing_glyphs: Vec::new(),
    }
}

fn finish_measured_text(
    prep: &SingleStyleMeasurePrep<'_>,
    width: Pt,
    ascent: f32,
    descent: f32,
    missing_glyphs: Vec<MissingGlyph>,
) -> MeasuredText {
    if !prep.positive_size {
        MeasuredText {
            width: Pt::ZERO,
            ascent: Pt::ZERO,
            descent: Pt::ZERO,
            cap_height: Pt::ZERO,
            missing_glyphs,
        }
    } else {
        MeasuredText {
            width,
            ascent: pt_non_negative_or_zero("ascent", ascent),
            descent: pt_non_negative_or_zero("descent", descent),
            cap_height: prep.cap_height,
            missing_glyphs,
        }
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
    let mut opsz_buf = [FontVariation::new(Tag::new(&OPSZ_TAG), 0.0)];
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
        &mut opsz_buf,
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
        let parley_style = make_parley_style(
            &run.style,
            run_font_size,
            leading,
            brush,
            &mut family_buf,
            &mut opsz_buf,
        );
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
    opsz_buf: &'b mut [FontVariation; 1],
) -> TextStyle<'b, 'b, RunBrush>
where
    'a: 'b,
{
    family_buf.clear();
    family_buf.extend(style.families.iter().copied().map(FontFamilyName::named));

    // Auto-bind OpenType `opsz` to the run's effective point size (matching CSS `font-optical-sizing: auto`
    // and embedded SVG rendering); faces without an `opsz` axis ignore it.
    let font_variations = if font_size.is_positive() {
        *opsz_buf = [FontVariation::new(Tag::new(&OPSZ_TAG), font_size.get())];
        FontVariations::List(Cow::Borrowed(opsz_buf.as_slice()))
    } else {
        FontVariations::empty()
    };

    TextStyle {
        font_family: FontFamily::List(Cow::Borrowed(family_buf.as_slice())),
        font_size: font_size.get(),
        font_weight: FontWeight::new(f32::from(style.weight)),
        font_style: if style.italic {
            FontStyle::Italic
        } else {
            FontStyle::Normal
        },
        font_variations,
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
    let variations =
        canonicalize_run_variations(fonts, blob_id, font.index, font.synthesis, style.size);
    cap_height_pt_at(fonts, blob_id, font.index, style.size, &variations)
}

fn canonicalize_run_variations(
    fonts: &FontSet,
    blob_id: FontBlobId,
    face_index: u32,
    synthesis: fontique::Synthesis,
    font_size: Pt,
) -> Vec<FontVariationCoord> {
    let face_axes = fonts.face_axes(blob_id, face_index);
    if face_axes.is_empty() {
        return Vec::new();
    }
    let settings = synthesis.variation_settings();
    let include_opsz = font_size.is_positive();
    let total = settings.len() + usize::from(include_opsz);
    if total == 0 {
        return Vec::new();
    }
    // `fontique::Synthesis` yields at most 4 coordinates (`wdth`/`wght`/`ital`/`slnt`), plus
    // auto-bound `opsz`; convert on the stack to avoid per-run heap allocation, falling back to
    // `Vec` if expanded.
    let mut stack_buf = [([0_u8; 4], 0.0_f32); 5];
    if total <= stack_buf.len() {
        for (dst, &(tag, value)) in stack_buf.iter_mut().zip(settings.iter()) {
            *dst = (tag.to_be_bytes(), value);
        }
        if include_opsz && let Some(slot) = stack_buf.get_mut(settings.len()) {
            *slot = (OPSZ_TAG, font_size.get());
        }
        return canonicalize_variations(face_axes, &stack_buf[..total]);
    }
    let mut raw: Vec<([u8; 4], f32)> = Vec::with_capacity(total);
    raw.extend(
        settings
            .iter()
            .map(|&(tag, value)| (tag.to_be_bytes(), value)),
    );
    if include_opsz {
        raw.push((OPSZ_TAG, font_size.get()));
    }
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
    ascent: Pt,
    descent: Pt,
    is_rtl: bool,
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
            is_rtl: face.is_rtl,
            x: pt_from_f32_or_zero("glyph_run_x", finished.x_f32),
            baseline_y,
            ascent: face.ascent,
            descent: face.descent,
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

fn extract_measured_metrics(
    fonts: &FontSet,
    layout: &mut Layout<RunBrush>,
    spec: &ParagraphSpec<'_>,
    text: &str,
    run_spans: &[RunByteSpan],
) -> (Pt, (f32, f32), Vec<MissingGlyph>) {
    layout.set_alignment(
        Alignment::Left,
        AlignmentOptions {
            align_when_overflowing: false,
            last_line_alignment: None,
        },
    );
    layout.break_all_lines(None);

    let width = pt_non_negative_or_zero("paragraph_width", layout.width());
    let root_base_size = pt_non_negative_or_zero("font_size", spec.base_style.size.get());
    let root_metrics = root_ascent_descent(layout, root_base_size);
    let missing_glyphs = collect_layout_missing_glyphs(fonts, layout, spec, text, run_spans);

    (width, root_metrics, missing_glyphs)
}

fn collect_layout_missing_glyphs(
    fonts: &FontSet,
    layout: &Layout<RunBrush>,
    spec: &ParagraphSpec<'_>,
    text: &str,
    run_spans: &[RunByteSpan],
) -> Vec<MissingGlyph> {
    let mut missing_glyphs = Vec::new();
    collect_unmatched_stack_missing_glyphs(fonts, spec, run_spans, &mut missing_glyphs);

    for line in layout.lines() {
        for run in line.runs() {
            let parley_font = run.font();
            if fonts
                .blob_id_for_parley_blob(parley_font.data.id())
                .is_none()
            {
                continue;
            }
            let is_rtl = run.is_rtl();
            let mut clusters = run.visual_clusters().peekable();
            while let Some((primary_cluster, atom_range)) = next_cluster_atom(&mut clusters, is_rtl)
            {
                if !primary_cluster.glyphs().any(|glyph| glyph.id == 0) {
                    continue;
                }
                let brush = cluster_brush(layout, &primary_cluster);
                record_atom_missing_glyphs(
                    text,
                    &atom_range,
                    run_spans,
                    brush.run_index,
                    &mut missing_glyphs,
                );
            }
        }
    }

    finalize_missing_glyphs(&mut missing_glyphs);
    missing_glyphs
}

fn trim_wrapped_line_slice(raw: &str, reason: BreakReason) -> &str {
    match reason {
        BreakReason::Regular => raw.trim_end_matches([' ', '\t', '\u{3000}']),
        BreakReason::Explicit => raw.trim_end_matches(['\n', '\r', '\u{2028}', '\u{2029}']),
        BreakReason::None | BreakReason::Emergency => raw,
    }
}

fn measure_standalone_line_width(
    state: &mut ParleyState,
    prep: &SingleStyleMeasurePrep<'_>,
    line_text: &str,
) -> Pt {
    if !prep.positive_size || line_text.is_empty() {
        return Pt::ZERO;
    }
    let runs = [ShapingRun {
        text: line_text,
        style: prep.run_style,
        run_index: 0,
        link_index: None,
    }];
    let spec = ParagraphSpec {
        base_style: prep.run_style,
        leading: prep.effective_size,
        align: TextAlign::Start,
        runs: &runs,
    };
    let run_spans = [RunByteSpan {
        range: 0..line_text.len(),
        run_index: 0,
        spec_index: 0,
    }];
    build_parley_layout(state, &spec, line_text, &run_spans);
    state.layout.set_alignment(
        Alignment::Left,
        AlignmentOptions {
            align_when_overflowing: false,
            last_line_alignment: None,
        },
    );
    state.layout.break_all_lines(None);
    pt_non_negative_or_zero("wrapped_line_width", state.layout.width())
}

fn extract_wrapped_text(
    fonts: &FontSet,
    state: &mut ParleyState,
    prep: &SingleStyleMeasurePrep<'_>,
    spec: &ParagraphSpec<'_>,
    text: &str,
    run_spans: &[RunByteSpan],
    max_width: Pt,
) -> WrappedText {
    let clamped_max = pt_non_negative_or_zero("max_width", max_width.get()).get();
    state.layout.set_alignment(
        Alignment::Left,
        AlignmentOptions {
            align_when_overflowing: false,
            last_line_alignment: None,
        },
    );
    state.layout.break_all_lines(Some(clamped_max));

    let (ascent, descent, cap_height) = if prep.positive_size {
        let root_base_size = pt_non_negative_or_zero("font_size", spec.base_style.size.get());
        let (asc, desc) = root_ascent_descent(&state.layout, root_base_size);
        (
            pt_non_negative_or_zero("ascent", asc),
            pt_non_negative_or_zero("descent", desc),
            prep.cap_height,
        )
    } else {
        (Pt::ZERO, Pt::ZERO, Pt::ZERO)
    };
    let missing_glyphs = collect_layout_missing_glyphs(fonts, &state.layout, spec, text, run_spans);

    let single_line_width = pt_non_negative_or_zero("wrapped_line_width", state.layout.width());
    let mut raw_lines: Vec<(String, f32)> = Vec::with_capacity(state.layout.len());
    for line in state.layout.lines() {
        let slice = text.get(line.text_range()).unwrap_or("");
        let trimmed = trim_wrapped_line_slice(slice, line.break_reason());
        raw_lines.push((trimmed.to_owned(), line.metrics().hanging_advance));
    }

    let reuse_single_line = raw_lines.len() == 1
        && raw_lines
            .first()
            .is_some_and(|(line_text, hanging)| line_text == text && *hanging == 0.0);

    let mut lines = Vec::with_capacity(raw_lines.len());
    for (line_text, _) in raw_lines {
        let width = if !prep.positive_size || line_text.is_empty() {
            Pt::ZERO
        } else if reuse_single_line {
            single_line_width
        } else {
            measure_standalone_line_width(state, prep, &line_text)
        };
        lines.push(WrappedLine {
            text: line_text,
            width,
            ascent,
            descent,
            cap_height,
        });
    }

    WrappedText {
        lines,
        missing_glyphs,
    }
}

fn next_cluster_atom<'a, I>(
    clusters: &mut Peekable<I>,
    is_rtl: bool,
) -> Option<(Cluster<'a, RunBrush>, Range<usize>)>
where
    I: Iterator<Item = Cluster<'a, RunBrush>>,
{
    let cluster = clusters.next()?;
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
    Some((primary_cluster, atom_range))
}

fn cluster_brush(layout: &Layout<RunBrush>, cluster: &Cluster<'_, RunBrush>) -> RunBrush {
    let style_idx = usize::from(cluster.style_index());
    layout
        .styles()
        .get(style_idx)
        .map_or_else(RunBrush::default, |style| style.brush)
}

fn record_atom_missing_glyphs(
    text: &str,
    atom_range: &Range<usize>,
    run_spans: &[RunByteSpan],
    fallback_run_index: u32,
    missing_glyphs: &mut Vec<MissingGlyph>,
) {
    if let Some(slice) = text.get(atom_range.clone()) {
        for (local_offset, ch) in slice.char_indices() {
            if ch == '\n' {
                continue;
            }
            let byte_offset = atom_range.start + local_offset;
            let run_index =
                run_index_for_byte(run_spans, byte_offset).unwrap_or(fallback_run_index);
            missing_glyphs.push(MissingGlyph {
                codepoint: ch,
                byte_offset,
                run_index,
            });
        }
    }
}

fn finalize_missing_glyphs(missing_glyphs: &mut Vec<MissingGlyph>) {
    missing_glyphs.sort_by_key(|mg| (mg.byte_offset, mg.codepoint, mg.run_index));
    missing_glyphs.dedup();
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
    let mut atom_glyphs = Vec::new();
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
            let font_size = pt_non_negative_or_zero("font_size", run.font_size());
            let variations = canonicalize_run_variations(
                fonts,
                blob_id,
                parley_font.index,
                run.synthesis(),
                font_size,
            );
            let is_rtl = run.is_rtl();
            let face = RunFaceMetrics {
                blob_id,
                face_index: parley_font.index,
                font_size,
                ascent: pt_non_negative_or_zero("glyph_run_ascent", font_metrics.ascent),
                descent: pt_non_negative_or_zero("glyph_run_descent", font_metrics.descent),
                is_rtl,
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

            let mut active_run: Option<ActiveGlyphRun> = None;
            let mut clusters = run.visual_clusters().peekable();

            while let Some((primary_cluster, atom_range)) = next_cluster_atom(&mut clusters, is_rtl)
            {
                atom_glyphs.clear();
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

                let brush = cluster_brush(layout, &primary_cluster);

                if has_missing_glyph {
                    record_atom_missing_glyphs(
                        &text,
                        &atom_range,
                        run_spans,
                        brush.run_index,
                        &mut missing_glyphs,
                    );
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
                current.glyphs.append(&mut atom_glyphs);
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

    finalize_missing_glyphs(&mut missing_glyphs);

    let height = pt_non_negative_or_zero("paragraph_height", (lines.len() as f32) * leading_f32);

    (
        ShapedParagraph {
            text,
            width,
            height,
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
