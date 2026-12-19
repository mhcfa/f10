//! Pass 4 deterministic Debug X-Ray PDF emitter (`CompiledDocument::emit_debug_pdf`).

use std::collections::{BTreeMap, BTreeSet};
use std::f32::consts::SQRT_2;
use std::fmt::Write as _;

#[cfg(feature = "svg")]
use indexmap::IndexMap;
use indexmap::IndexSet;
use krilla::geom::{PathBuilder, Rect as KrillaRect, Transform};
#[cfg(feature = "svg")]
use krilla::graphic::Graphic;
use krilla::page::{PageLabel, PageSettings};
use krilla::paint::FillRule;
use krilla::surface::Surface;
use krilla::text::KrillaGlyph;

#[cfg(feature = "svg")]
use crate::compiler::bind::ImageAssetId;
use crate::compiler::bind::{
    BoundConnector, BoundDocument, BoundIndexedNode, BoundNode, BoundPage, BoundStrokeSide,
};
use crate::compiler::emit::common::SharedTextShaper;
use crate::compiler::emit::pdf::{
    GlyphRunDrawArgs, PageBodyEmitArgs, PreparedPdfDocument, VariableFontCache, draw_line_segment,
    draw_shaped_glyph_run, make_stroke, paint_page_body, prepare_pdf_document, rounded_rect_path,
    solid_fill,
};
use crate::compiler::ingest::ValidatedGridItems;
use crate::compiler::inspect::{
    AvailSize, CollapsedNode, DebugPdfOptions, OVERFLOW_THRESHOLD_PT, SLACK_THRESHOLD_PT,
    SelectedPages, WrapperDisplay, collect_node_diag_codes, format_positive_delta,
    laid_out_box_inner_rect, laid_out_chart_scene, laid_out_diagram_payload, laid_out_grid_payload,
    normalize_inline, resolve_box_inner_bounds, resolve_collapsed_node, resolve_selected_pages,
};
use crate::compiler::layout::{
    LaidOutConnector, LaidOutConnectorCollision, LaidOutDiagram, LaidOutDocument,
    LaidOutGridItemPlacement, LaidOutGridRows, LaidOutNode, LaidOutPage,
};
use crate::diagnostic::{Diagnostic, DiagnosticCode, Severity};
use crate::error::F10Error;
use crate::fonts::{FontFaceInfo, FontSet, FontSlant};
use crate::geometry::{Point, Pt, Rect, format_pt, format_pt_f64};
use crate::id::NodeId;
use crate::spec::{Rgba, StrokeStyle, TextAlign};
use crate::text::{
    ParagraphSpec, ShapedParagraph, ShapingRun, ShapingRunStyle, TextShaper, TextWidthConstraint,
};

pub(in crate::compiler::emit) const PASTEBOARD_LEFT: f32 = 24.0;
const PASTEBOARD_RIGHT: f32 = 24.0;
const HEADER_HEIGHT: f32 = 22.0;
const HEADER_GAP: f32 = 14.0;
const PASTEBOARD_TOP: f32 = HEADER_HEIGHT + HEADER_GAP;
pub(in crate::compiler::emit) const PASTEBOARD_BOTTOM: f32 = 24.0;

const MIN_SLACK_DRAWN_DIM_PT: f32 = 0.5;
const SIGNIFICANT_SLACK_PILL_PT: f64 = 12.0;
const SLACK_HATCH_STEP_PT: f32 = 6.0;
const OVERFLOW_HATCH_STEP_PT: f32 = 5.0;
const MAX_HATCH_LINES: usize = 2000;
const CROSSHAIR_ARM_PT: f32 = 8.0;
const CROSSHAIR_DIAMOND_PT: f32 = 3.0;
const PORT_MARKER_HALF_PT: f32 = 2.25;

const HEADER_FONT_SIZE_PT: f32 = 8.0;
const HEADER_PAD_X_PT: f32 = 6.0;
const DIAG_PILL_FONT_SIZE_PT: f32 = 6.5;
const SLACK_PILL_FONT_SIZE_PT: f32 = 6.0;
const DIAG_PILL_HEIGHT_PT: f32 = 10.0;
const SLACK_PILL_HEIGHT_PT: f32 = 8.0;
const PILL_PAD_X_PT: f32 = 3.5;
const PILL_RADIUS_PT: f32 = 2.0;
const PILL_NUDGE_GAP_PT: f32 = 2.0;
const PILL_MAX_NUDGE_STEPS: usize = 6;
const SLACK_PILL_MARGIN_H_PT: f32 = 4.0;
const SLACK_PILL_MARGIN_V_PT: f32 = 2.0;
const MAX_DIAG_PILL_CHARS: usize = 48;
const MAX_LABEL_PILL_CHARS: usize = 40;
const MONOSPACE_ADVANCE_TOL_PT: f32 = 0.01;
const FONT_PROBE_SIZE_PT: f32 = 10.0;

const COLOR_PASTEBOARD: Rgba = Rgba {
    r: 0xE8,
    g: 0xEC,
    b: 0xF1,
    a: 255,
};
const COLOR_PAGE_BG: Rgba = Rgba {
    r: 0xFF,
    g: 0xFF,
    b: 0xFF,
    a: 255,
};
const COLOR_PAGE_TRIM: Rgba = Rgba {
    r: 0x33,
    g: 0x41,
    b: 0x55,
    a: 255,
};
const COLOR_HEADER_OK: Rgba = Rgba {
    r: 0x0F,
    g: 0x17,
    b: 0x2A,
    a: 255,
};
const COLOR_HEADER_ERR: Rgba = Rgba {
    r: 0x99,
    g: 0x1B,
    b: 0x1B,
    a: 255,
};
const COLOR_WHITE: Rgba = Rgba {
    r: 0xFF,
    g: 0xFF,
    b: 0xFF,
    a: 255,
};
const COLOR_SLACK_FILL: Rgba = Rgba {
    r: 0x06,
    g: 0xB6,
    b: 0xD4,
    a: 28,
};
const COLOR_SLACK_HATCH: Rgba = Rgba {
    r: 0x08,
    g: 0x91,
    b: 0xB2,
    a: 72,
};
const COLOR_BOX_OUTER: Rgba = Rgba {
    r: 0x4F,
    g: 0x46,
    b: 0xE5,
    a: 140,
};
const COLOR_BOX_INNER: Rgba = Rgba {
    r: 0x63,
    g: 0x66,
    b: 0xF1,
    a: 110,
};
const COLOR_CONTAINER: Rgba = Rgba {
    r: 0x47,
    g: 0x55,
    b: 0x69,
    a: 120,
};
const COLOR_GRID_OUTER: Rgba = Rgba {
    r: 0x4F,
    g: 0x46,
    b: 0xE5,
    a: 140,
};
const COLOR_GRID_TRACK: Rgba = Rgba {
    r: 0x4F,
    g: 0x46,
    b: 0xE5,
    a: 90,
};
const COLOR_LEAF: Rgba = Rgba {
    r: 0x64,
    g: 0x74,
    b: 0x8B,
    a: 90,
};
const COLOR_CHART_PLOT_BOX: Rgba = Rgba {
    r: 0x0D,
    g: 0x94,
    b: 0x88,
    a: 165,
};
const COLOR_DIAGRAM_SCOPE: Rgba = Rgba {
    r: 0x0D,
    g: 0x94,
    b: 0x88,
    a: 180,
};
const COLOR_PILL_ANCHOR: Rgba = Rgba {
    r: 0x0F,
    g: 0x76,
    b: 0x6E,
    a: 225,
};
const COLOR_WARNING_FILL: Rgba = Rgba {
    r: 0xF5,
    g: 0x9E,
    b: 0x0B,
    a: 44,
};
const COLOR_OVERFLOW_FILL: Rgba = Rgba {
    r: 0xEF,
    g: 0x44,
    b: 0x44,
    a: 48,
};
const COLOR_OVERFLOW_HATCH: Rgba = Rgba {
    r: 0xDC,
    g: 0x26,
    b: 0x26,
    a: 180,
};
const COLOR_ERROR_BORDER: Rgba = Rgba {
    r: 0xDC,
    g: 0x26,
    b: 0x26,
    a: 230,
};
const COLOR_COLLISION_FILL: Rgba = Rgba {
    r: 0xE1,
    g: 0x1D,
    b: 0x48,
    a: 40,
};
const COLOR_COLLISION_BORDER: Rgba = Rgba {
    r: 0xE1,
    g: 0x1D,
    b: 0x48,
    a: 235,
};
const COLOR_AMBER_BORDER: Rgba = Rgba {
    r: 0xD9,
    g: 0x77,
    b: 0x06,
    a: 230,
};
const COLOR_PILL_ERROR: Rgba = Rgba {
    r: 0xDC,
    g: 0x26,
    b: 0x26,
    a: 255,
};
const COLOR_PILL_AMBER: Rgba = Rgba {
    r: 0xB4,
    g: 0x53,
    b: 0x09,
    a: 255,
};
const COLOR_PILL_LABEL: Rgba = Rgba {
    r: 0x0F,
    g: 0x17,
    b: 0x2A,
    a: 215,
};
const COLOR_PILL_SLACK: Rgba = Rgba {
    r: 0x0E,
    g: 0x74,
    b: 0x90,
    a: 215,
};

#[derive(Debug, Clone, Copy)]
enum FlexAxis {
    Vertical,
    Horizontal,
}

#[derive(Debug, Clone, Copy)]
struct F32Rect {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
}

impl F32Rect {
    fn from_xywh(x: f32, y: f32, w: f32, h: f32) -> Option<Self> {
        if !x.is_finite()
            || !y.is_finite()
            || !w.is_finite()
            || !h.is_finite()
            || w <= 0.0
            || h <= 0.0
        {
            return None;
        }
        let r = x + w;
        let b = y + h;
        if !r.is_finite() || !b.is_finite() {
            return None;
        }
        Some(Self { x, y, w, h })
    }

    fn from_ltrb_f64(left: f64, top: f64, right: f64, bottom: f64) -> Option<Self> {
        if !left.is_finite() || !top.is_finite() || !right.is_finite() || !bottom.is_finite() {
            return None;
        }
        let w = right - left;
        let h = bottom - top;
        if w <= 0.0 || h <= 0.0 {
            return None;
        }
        Self::from_xywh(left as f32, top as f32, w as f32, h as f32)
    }

    fn right(self) -> f32 {
        self.x + self.w
    }

    fn bottom(self) -> f32 {
        self.y + self.h
    }

    fn intersect(self, other: Self) -> Option<Self> {
        let l = self.x.max(other.x);
        let t = self.y.max(other.y);
        let r = self.right().min(other.right());
        let b = self.bottom().min(other.bottom());
        if r > l && b > t {
            Self::from_xywh(l, t, r - l, b - t)
        } else {
            None
        }
    }

    fn overlaps(self, other: Self) -> bool {
        self.x < other.right()
            && other.x < self.right()
            && self.y < other.bottom()
            && other.y < self.bottom()
    }

    fn area(self) -> f64 {
        f64::from(self.w) * f64::from(self.h)
    }
}

struct SlackPillSpec {
    rect: F32Rect,
    delta_pt: f64,
}

enum StructureOverlay {
    RectStroke {
        rect: F32Rect,
        color: Rgba,
        weight: f32,
        style: StrokeStyle,
    },
    GridGuides {
        outer: F32Rect,
        col_spans: Vec<(f32, f32)>,
        row_spans: Vec<(f32, f32)>,
    },
    PortMarker {
        cx: f32,
        cy: f32,
        color: Rgba,
    },
}

enum DiagnosticOverlay {
    OverflowStrip(F32Rect),
    RectBorder {
        rect: F32Rect,
        color: Rgba,
        weight: f32,
        style: StrokeStyle,
    },
    FilledBorderRect {
        rect: F32Rect,
        fill: Rgba,
        border: Rgba,
        weight: f32,
        style: StrokeStyle,
    },
    Crosshair {
        cx: f32,
        cy: f32,
        color: Rgba,
    },
    SegmentHighlight {
        x1: f32,
        y1: f32,
        x2: f32,
        y2: f32,
        color: Rgba,
        weight: f32,
    },
}

struct NodePillSpec {
    anchor_x: f32,
    anchor_y: f32,
    bg: Rgba,
    text: String,
}

struct PageOverlays {
    slack_rects: Vec<F32Rect>,
    slack_pills: Vec<SlackPillSpec>,
    structure: Vec<StructureOverlay>,
    diagnostics: Vec<DiagnosticOverlay>,
    diag_pills: Vec<NodePillSpec>,
    label_pills: Vec<NodePillSpec>,
}

struct PageDiagSummary {
    error_count: usize,
    warning_count: usize,
    codes: BTreeSet<DiagnosticCode>,
}

struct OverlayCollector<'a> {
    doc: &'a BoundDocument,
    layout: &'a LaidOutDocument,
    wrappers: WrapperDisplay,
    node_diag_codes: &'a [IndexSet<DiagnosticCode>],
    content_bounds: F32Rect,
    out: PageOverlays,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct FontRankKey {
    non_monospace: bool,
    non_normal_slant: bool,
    weight_diff_from_400: u16,
    registration_order: usize,
}

/// Selects a deterministic ASCII-capable font stack purely from glyph metrics (zero string heuristics).
///
/// Ranking order: `(is_monospace desc, has_normal_slant desc, min_weight_diff_from_400 asc, registration_order asc)`.
/// Returns `None` when no registered family in `fonts` covers printable ASCII (`0x20..=0x7E`).
pub(in crate::compiler::emit) fn select_debug_font_stack<'a>(
    fonts: &'a FontSet,
    shaper: &TextShaper<'a>,
) -> Option<Vec<&'a str>> {
    let probe_size = Pt::positive("debug_probe_size", FONT_PROBE_SIZE_PT).ok()?;
    let ascii_probe: String = (0x20_u8..=0x7E_u8).map(char::from).collect();

    let mut best: Option<(FontRankKey, &'a str)> = None;

    for (reg_order, family) in fonts.family_names().enumerate() {
        if !family_covers_ascii(shaper, family, &ascii_probe, probe_size) {
            continue;
        }
        let is_monospace = family_is_monospace_by_metrics(shaper, family, probe_size);

        let mut has_normal_slant = false;
        let mut min_normal_weight_diff = u16::MAX;
        let mut min_any_weight_diff = u16::MAX;
        if let Some(face_ids) = fonts.family_faces(family) {
            for &face_id in face_ids {
                if let Some(face) = fonts.face(face_id) {
                    let diff = face_weight_diff_from_400(face);
                    min_any_weight_diff = min_any_weight_diff.min(diff);
                    match face.slant {
                        FontSlant::Normal => {
                            has_normal_slant = true;
                            min_normal_weight_diff = min_normal_weight_diff.min(diff);
                        }
                        FontSlant::Italic | FontSlant::Oblique => {}
                    }
                }
            }
        }
        let min_weight_diff = if has_normal_slant {
            min_normal_weight_diff
        } else {
            min_any_weight_diff
        };

        let key = FontRankKey {
            non_monospace: !is_monospace,
            non_normal_slant: !has_normal_slant,
            weight_diff_from_400: min_weight_diff,
            registration_order: reg_order,
        };
        let replace = match best {
            None => true,
            Some((best_key, _)) => key < best_key,
        };
        if replace {
            best = Some((key, family));
        }
    }

    let (_, primary) = best?;
    let mut stack = Vec::new();
    stack.push(primary);
    for family in fonts.family_names() {
        if family != primary {
            stack.push(family);
        }
    }
    Some(stack)
}

fn face_weight_diff_from_400(face: &FontFaceInfo) -> u16 {
    const TARGET: f32 = 400.0;
    if let Some(wght) = face.axes.iter().find(|axis| axis.tag == "wght") {
        if wght.min <= TARGET && TARGET <= wght.max {
            return 0;
        }
        let nearest = if TARGET < wght.min {
            wght.min
        } else {
            wght.max
        };
        return (nearest - TARGET)
            .abs()
            .round()
            .clamp(0.0, f32::from(u16::MAX)) as u16;
    }
    face.weight.abs_diff(400)
}

fn family_covers_ascii(shaper: &TextShaper<'_>, family: &str, ascii_probe: &str, size: Pt) -> bool {
    let families = [family];
    let shaped = shape_single_line(shaper, &families, ascii_probe, size, size);
    shaped.missing_glyphs.is_empty()
        && shaped
            .lines
            .iter()
            .any(|line| line.glyph_runs.iter().any(|run| !run.glyphs.is_empty()))
}

fn family_is_monospace_by_metrics(shaper: &TextShaper<'_>, family: &str, size: Pt) -> bool {
    const SAMPLES: [&str; 4] = ["i", "W", "0", " "];
    let families = [family];
    let mut min_adv = f32::INFINITY;
    let mut max_adv = f32::NEG_INFINITY;

    for sample in SAMPLES {
        let shaped = shape_single_line(shaper, &families, sample, size, size);
        if !shaped.missing_glyphs.is_empty() {
            return false;
        }
        let adv: f32 = shaped
            .lines
            .iter()
            .flat_map(|line| &line.glyph_runs)
            .flat_map(|run| &run.glyphs)
            .map(|g| g.x_advance.get())
            .sum();
        if !adv.is_finite() || adv <= 0.0 {
            return false;
        }
        min_adv = min_adv.min(adv);
        max_adv = max_adv.max(adv);
    }

    (max_adv - min_adv) <= MONOSPACE_ADVANCE_TOL_PT
}

fn shape_single_line(
    shaper: &TextShaper<'_>,
    families: &[&str],
    text: &str,
    size: Pt,
    leading: Pt,
) -> ShapedParagraph {
    let style = ShapingRunStyle {
        families,
        size,
        weight: 400,
        italic: false,
        letter_spacing: Pt::ZERO,
        tnum: false,
        superscript: false,
    };
    let runs = [ShapingRun {
        text,
        style,
        run_index: 0,
        link_index: None,
    }];
    let spec = ParagraphSpec {
        base_style: style,
        leading,
        align: TextAlign::Start,
        runs: &runs,
    };
    shaper.shape_paragraph(&spec, TextWidthConstraint::Unbounded)
}

pub(in crate::compiler::emit) fn emit_debug_pdf(
    doc: &BoundDocument,
    layout: &LaidOutDocument,
    diagnostics: &[Diagnostic],
    fonts: &FontSet,
    options: &DebugPdfOptions,
) -> Result<Vec<u8>, F10Error> {
    if doc.pages.is_empty() {
        return Err(F10Error::PdfEmitFailed {
            reason: "cannot emit PDF with zero pages".to_owned(),
        });
    }
    if doc.pages.len() != layout.pages.len() {
        return Err(F10Error::PdfEmitFailed {
            reason: format!(
                "bound page count ({}) does not match laid-out page count ({})",
                doc.pages.len(),
                layout.pages.len()
            ),
        });
    }

    let selected = resolve_selected_pages(doc, options.pages.as_deref())?;
    let selected_pages: Vec<usize> = match selected {
        SelectedPages::All => (0..doc.pages.len()).collect(),
        SelectedPages::Filtered(set) => set.into_iter().collect(),
    };
    if selected_pages.is_empty() {
        return Err(F10Error::InvalidPageSelector {
            selector: "[]".to_owned(),
            reason: "debug PDF page selection must contain at least one page".to_owned(),
        });
    }

    let PreparedPdfDocument {
        mut pdf_doc,
        page_index_map,
        has_custom_page_labels,
    } = prepare_pdf_document(doc, &selected_pages)?;

    let shaper = TextShaper::new(fonts);
    let debug_font_stack = select_debug_font_stack(fonts, &shaper);
    let node_diag_codes = collect_node_diag_codes(doc, diagnostics);
    let page_diag_summaries = collect_page_diag_summaries(doc.pages.len(), diagnostics);

    let mut variable_fonts = VariableFontCache::new();
    #[cfg(feature = "svg")]
    let mut svg_graphics: IndexMap<ImageAssetId, Option<Graphic>> =
        IndexMap::with_capacity(doc.images().len());

    let mut glyph_buf = Vec::new();

    for &orig_page_idx in &selected_pages {
        let (Some(bound_page), Some(laid_out_page)) = (
            doc.pages.get(orig_page_idx),
            layout.pages.get(orig_page_idx),
        ) else {
            return Err(F10Error::PdfEmitFailed {
                reason: format!("selected page index {orig_page_idx} out of bounds"),
            });
        };

        let page_w = laid_out_page.size.width().get();
        let page_h = laid_out_page.size.height().get();
        let debug_w = page_w + PASTEBOARD_LEFT + PASTEBOARD_RIGHT;
        let debug_h = page_h + PASTEBOARD_TOP + PASTEBOARD_BOTTOM;
        if !debug_w.is_finite() || !debug_h.is_finite() {
            return Err(F10Error::PdfEmitFailed {
                reason: format!(
                    "debug pasteboard dimensions ({debug_w}pt x {debug_h}pt) overflow f32 on page {}",
                    orig_page_idx + 1
                ),
            });
        }

        let Some((initial_page_bbox, mut page_settings)) =
            KrillaRect::from_xywh(0.0, 0.0, debug_w, debug_h).and_then(|rect| {
                rect.transform(Transform::from_row(1.0, 0.0, 0.0, -1.0, 0.0, debug_h))?;
                Some((rect, PageSettings::from_wh(debug_w, debug_h)?))
            })
        else {
            return Err(F10Error::PdfEmitFailed {
                reason: format!(
                    "invalid debug page dimensions ({debug_w}pt x {debug_h}pt) on page {}",
                    orig_page_idx + 1
                ),
            });
        };

        let Some(content_bounds) = F32Rect::from_xywh(
            -PASTEBOARD_LEFT,
            -HEADER_GAP,
            debug_w,
            debug_h - HEADER_HEIGHT,
        ) else {
            return Err(F10Error::PdfEmitFailed {
                reason: format!("invalid debug content bounds on page {}", orig_page_idx + 1),
            });
        };

        if has_custom_page_labels {
            page_settings = page_settings.with_page_label(PageLabel::new(
                None,
                Some(bound_page.page_number.clone()),
                None,
            ));
        }

        let overlays = collect_page_overlays(
            doc,
            layout,
            bound_page,
            laid_out_page,
            options.wrappers,
            &node_diag_codes,
            content_bounds,
        );

        let page_summary = page_diag_summaries.get(orig_page_idx);

        let mut page = pdf_doc.start_page_with(page_settings);
        let mut page_links = Vec::new();

        {
            let mut surface = page.surface();

            // 1. Pasteboard fill + white page canvas backdrop at [24, 36, page_w, page_h].
            fill_solid_rect(&mut surface, 0.0, 0.0, debug_w, debug_h, COLOR_PASTEBOARD);
            fill_solid_rect(
                &mut surface,
                PASTEBOARD_LEFT,
                PASTEBOARD_TOP,
                page_w,
                page_h,
                COLOR_PAGE_BG,
            );

            // 2. Normal page fill + root content under Transform::from_translate(24, 36).
            paint_page_body(PageBodyEmitArgs {
                doc,
                layout,
                fonts,
                shaper: SharedTextShaper::Borrowed(&shaper),
                bound_page,
                laid_out_page,
                surface: &mut surface,
                links: &mut page_links,
                variable_fonts: &mut variable_fonts,
                #[cfg(feature = "svg")]
                svg_graphics: &mut svg_graphics,
                offset_x: PASTEBOARD_LEFT,
                offset_y: PASTEBOARD_TOP,
                emitted_page_height: debug_h,
                initial_page_bbox,
                page_index_map: Some(&page_index_map),
            })?;

            // 3. Page trim frame (0.75pt #334155).
            if let Some(trim_rect) =
                F32Rect::from_xywh(PASTEBOARD_LEFT, PASTEBOARD_TOP, page_w, page_h)
            {
                stroke_rect(
                    &mut surface,
                    trim_rect,
                    0.75,
                    COLOR_PAGE_TRIM,
                    StrokeStyle::Solid,
                )?;
            }

            // 4. X-Ray overlays under Transform::from_translate(24, 36), clipped to debug content area.
            surface.push_transform(&Transform::from_translate(PASTEBOARD_LEFT, PASTEBOARD_TOP));
            let overlay_result = (|| -> Result<(), F10Error> {
                let Some(clip_path) = rounded_rect_path(
                    content_bounds.x,
                    content_bounds.y,
                    content_bounds.w,
                    content_bounds.h,
                    0.0,
                ) else {
                    return Err(F10Error::PdfEmitFailed {
                        reason: format!(
                            "failed to build debug overlay clip path on page {}",
                            orig_page_idx + 1
                        ),
                    });
                };
                surface.push_clip_path(&clip_path, &FillRule::NonZero);
                let paint_res = paint_overlays(
                    &mut surface,
                    OverlayPaintContext {
                        fonts,
                        shaper: &shaper,
                        font_stack: debug_font_stack.as_deref(),
                        overlays: &overlays,
                        content_bounds,
                        variable_fonts: &mut variable_fonts,
                    },
                    &mut glyph_buf,
                );
                surface.pop();
                paint_res
            })();
            surface.pop();
            overlay_result?;

            // 5. Top status bar [0, 0, debug_w, 22].
            paint_status_header(
                &mut surface,
                HeaderPaintArgs {
                    fonts,
                    shaper: &shaper,
                    font_stack: debug_font_stack.as_deref(),
                    orig_page_idx,
                    bound_page,
                    summary: page_summary,
                    debug_w,
                    variable_fonts: &mut variable_fonts,
                },
                &mut glyph_buf,
            )?;

            surface.finish();
        }

        for link in page_links {
            page.add_annotation(link.into());
        }
        page.finish();
    }

    pdf_doc.finish().map_err(|err| F10Error::PdfEmitFailed {
        reason: err.to_string(),
    })
}

fn collect_page_diag_summaries(
    page_count: usize,
    diagnostics: &[Diagnostic],
) -> Vec<PageDiagSummary> {
    let mut summaries: Vec<PageDiagSummary> = (0..page_count)
        .map(|_| PageDiagSummary {
            error_count: 0,
            warning_count: 0,
            codes: BTreeSet::new(),
        })
        .collect();

    for diag in diagnostics {
        let Some(page_idx) = diag
            .page
            .and_then(|p| usize::try_from(p.get()).ok())
            .and_then(|n| n.checked_sub(1))
        else {
            continue;
        };
        let Some(entry) = summaries.get_mut(page_idx) else {
            continue;
        };
        match diag.severity {
            Severity::Error => entry.error_count += 1,
            Severity::Warning => entry.warning_count += 1,
        }
        entry.codes.insert(diag.code);
    }

    summaries
}

fn format_status_header(
    orig_page_idx: usize,
    bound_page: &BoundPage,
    summary: Option<&PageDiagSummary>,
) -> String {
    let page_num = orig_page_idx + 1;
    let mut out = format!("Page {page_num}");
    if let Some(page_id) = &bound_page.id {
        let _ = write!(out, " ({})", page_id.as_str());
    }
    if bound_page.page_number != page_num.to_string() {
        let normalized = normalize_inline(&bound_page.page_number);
        let _ = write!(out, " number=\"{normalized}\"");
    }
    let _ = write!(
        out,
        " | {}x{}pt | {} | ",
        format_pt(bound_page.size.width()),
        format_pt(bound_page.size.height()),
        bound_page.active_theme,
    );

    let (error_count, warning_count) = summary.map_or((0, 0), |s| (s.error_count, s.warning_count));
    if error_count == 0 && warning_count == 0 {
        out.push_str("OK");
        return out;
    }

    if error_count > 0 {
        let unit = if error_count == 1 { "error" } else { "errors" };
        let _ = write!(out, "{error_count} {unit}");
    }
    if warning_count > 0 {
        if error_count > 0 {
            out.push_str(", ");
        }
        let unit = if warning_count == 1 {
            "warning"
        } else {
            "warnings"
        };
        let _ = write!(out, "{warning_count} {unit}");
    }
    if let Some(summary) = summary
        && !summary.codes.is_empty()
    {
        out.push_str(": ");
        for (idx, &code) in summary.codes.iter().enumerate() {
            if idx > 0 {
                out.push_str(", ");
            }
            out.push_str(code.as_str());
        }
    }
    out
}

struct HeaderPaintArgs<'f, 'a> {
    fonts: &'f FontSet,
    shaper: &'a TextShaper<'f>,
    font_stack: Option<&'a [&'f str]>,
    orig_page_idx: usize,
    bound_page: &'a BoundPage,
    summary: Option<&'a PageDiagSummary>,
    debug_w: f32,
    variable_fonts: &'a mut VariableFontCache,
}

fn paint_status_header(
    surface: &mut Surface<'_>,
    args: HeaderPaintArgs<'_, '_>,
    glyph_buf: &mut Vec<KrillaGlyph>,
) -> Result<(), F10Error> {
    let error_count = args.summary.map_or(0, |s| s.error_count);
    let bar_color = if error_count > 0 {
        COLOR_HEADER_ERR
    } else {
        COLOR_HEADER_OK
    };
    fill_solid_rect(surface, 0.0, 0.0, args.debug_w, HEADER_HEIGHT, bar_color);

    let Some(families) = args.font_stack else {
        return Ok(());
    };
    let clip_w = (args.debug_w - 2.0 * HEADER_PAD_X_PT).max(0.0);
    if clip_w <= 0.0 {
        return Ok(());
    }
    let Some(clip_path) = rounded_rect_path(HEADER_PAD_X_PT, 0.0, clip_w, HEADER_HEIGHT, 0.0)
    else {
        return Ok(());
    };

    let text = format_status_header(args.orig_page_idx, args.bound_page, args.summary);
    let font_size = positive_pt(HEADER_FONT_SIZE_PT)?;
    let leading = positive_pt(HEADER_HEIGHT)?;
    let shaped = shape_single_line(args.shaper, families, &text, font_size, leading);

    surface.push_clip_path(&clip_path, &FillRule::NonZero);
    let draw_res = draw_debug_paragraph(
        surface,
        DebugParagraphDrawArgs {
            fonts: args.fonts,
            paragraph: &shaped,
            origin_x: HEADER_PAD_X_PT,
            origin_y: 0.0,
            offset: (0.0, 0.0),
            color: COLOR_WHITE,
        },
        args.variable_fonts,
        glyph_buf,
    );
    surface.pop();
    draw_res
}

fn collect_page_overlays(
    doc: &BoundDocument,
    layout: &LaidOutDocument,
    bound_page: &BoundPage,
    laid_out_page: &LaidOutPage,
    wrappers: WrapperDisplay,
    node_diag_codes: &[IndexSet<DiagnosticCode>],
    content_bounds: F32Rect,
) -> PageOverlays {
    let mut collector = OverlayCollector {
        doc,
        layout,
        wrappers,
        node_diag_codes,
        content_bounds,
        out: PageOverlays {
            slack_rects: Vec::new(),
            slack_pills: Vec::new(),
            structure: Vec::new(),
            diagnostics: Vec::new(),
            diag_pills: Vec::new(),
            label_pills: Vec::new(),
        },
    };

    if let Some(root_id) = laid_out_page.root {
        collector.visit_node(
            root_id,
            Some(AvailSize::from_size(bound_page.size)),
            Some((0.0, 0.0)),
        );
    }

    collector.out
}

impl OverlayCollector<'_> {
    fn visit_node(
        &mut self,
        node_id: NodeId,
        enclosing_avail: Option<AvailSize>,
        enclosing_origin: Option<(f64, f64)>,
    ) {
        let Some(CollapsedNode {
            bound,
            laid_out,
            enclosing_avail,
            enclosing_origin,
        }) = resolve_collapsed_node(
            self.doc,
            self.layout,
            self.wrappers,
            self.node_diag_codes,
            node_id,
            enclosing_avail,
            enclosing_origin,
        )
        else {
            return;
        };

        let rx = f64::from(laid_out.rect.x().get());
        let ry = f64::from(laid_out.rect.y().get());
        let rw = f64::from(laid_out.rect.width().get());
        let rh = f64::from(laid_out.rect.height().get());
        let node_rect_opt = F32Rect::from_ltrb_f64(rx, ry, rx + rw, ry + rh);

        let grid_cell_rects = self.collect_structure_and_slack(
            bound,
            laid_out,
            node_rect_opt,
            enclosing_avail,
            enclosing_origin,
        );
        self.collect_node_diagnostics_and_pills(bound, laid_out, node_rect_opt);
        self.visit_children(
            bound,
            laid_out,
            grid_cell_rects.as_ref(),
            enclosing_avail,
            enclosing_origin,
        );
    }

    fn collect_structure_and_slack(
        &mut self,
        bound: &BoundIndexedNode,
        laid_out: &LaidOutNode,
        node_rect_opt: Option<F32Rect>,
        enclosing_avail: Option<AvailSize>,
        enclosing_origin: Option<(f64, f64)>,
    ) -> Option<(Vec<(f64, f64)>, GridRowLookup)> {
        let rect = laid_out.rect;
        let content_size = laid_out.content_size;
        let rx = f64::from(rect.x().get());
        let ry = f64::from(rect.y().get());
        let rw = f64::from(rect.width().get());
        let rh = f64::from(rect.height().get());

        // Layer 1 (Slack) + Layer 2 (Structure) + child recursion prep.
        let mut grid_cell_rects: Option<(Vec<(f64, f64)>, GridRowLookup)> = None;

        match &bound.kind {
            BoundNode::Box(bound_box) => {
                if let Some(r) = node_rect_opt {
                    self.out.structure.push(StructureOverlay::RectStroke {
                        rect: r,
                        color: COLOR_BOX_OUTER,
                        weight: 0.5,
                        style: StrokeStyle::Solid,
                    });
                }
                if let Some(inner_rect) = laid_out_box_inner_rect(&laid_out.kind) {
                    if inner_rect != rect
                        && let Some(ir) = F32Rect::from_xywh(
                            inner_rect.x().get(),
                            inner_rect.y().get(),
                            inner_rect.width().get(),
                            inner_rect.height().get(),
                        )
                    {
                        self.out.structure.push(StructureOverlay::RectStroke {
                            rect: ir,
                            color: COLOR_BOX_INNER,
                            weight: 0.4,
                            style: StrokeStyle::Dashed,
                        });
                    }
                    if let Some(child_id) = bound_box.child
                        && let Some(child_lo) = self.layout.node(child_id)
                    {
                        let (avail, (ix, iy)) = resolve_box_inner_bounds(
                            bound_box,
                            inner_rect,
                            enclosing_avail,
                            enclosing_origin,
                        );
                        let delta_v = avail.height - f64::from(child_lo.rect.height().get());
                        if delta_v >= SLACK_THRESHOLD_PT {
                            let iw = avail.width;
                            let ib = iy + avail.height;
                            let ct = f64::from(child_lo.rect.y().get());
                            let cb = ct + f64::from(child_lo.rect.height().get());
                            let mut bands = Vec::new();
                            if let Some(above) = F32Rect::from_ltrb_f64(ix, iy, ix + iw, ct.min(ib))
                            {
                                bands.push(above);
                            }
                            if let Some(below) = F32Rect::from_ltrb_f64(ix, cb.max(iy), ix + iw, ib)
                            {
                                bands.push(below);
                            }
                            self.push_slack_bands(&bands, delta_v);
                        }
                    }
                }
            }
            BoundNode::Stack(stack) => {
                if let Some(r) = node_rect_opt {
                    self.out.structure.push(StructureOverlay::RectStroke {
                        rect: r,
                        color: COLOR_CONTAINER,
                        weight: 0.5,
                        style: StrokeStyle::Dashed,
                    });
                }
                let avail_h = enclosing_avail.map_or(rh, |a| a.height);
                let slack_v = avail_h - f64::from(content_size.height().get());
                if slack_v >= SLACK_THRESHOLD_PT {
                    let avail_top = enclosing_origin.map_or(ry, |(_, oy)| oy).min(ry);
                    let avail_bottom = enclosing_origin
                        .map_or(ry + avail_h, |(_, oy)| oy + avail_h)
                        .max(ry + rh);
                    let bands =
                        self.collect_stack_slack_bands(stack, rx, rw, avail_top, avail_bottom);
                    self.push_slack_bands(&bands, slack_v);
                }
            }
            BoundNode::Row(row) => {
                if let Some(r) = node_rect_opt {
                    self.out.structure.push(StructureOverlay::RectStroke {
                        rect: r,
                        color: COLOR_CONTAINER,
                        weight: 0.5,
                        style: StrokeStyle::Dashed,
                    });
                }
                let avail_w = enclosing_avail.map_or(rw, |a| a.width);
                let avail_h = enclosing_avail.map_or(rh, |a| a.height);
                let slack_h = avail_w - f64::from(content_size.width().get());
                let slack_v = avail_h - f64::from(content_size.height().get());

                let (min_child_y, max_child_bottom) = self.row_children_y_extent(row, ry, rh);

                if slack_h >= SLACK_THRESHOLD_PT {
                    let avail_left = enclosing_origin.map_or(rx, |(ox, _)| ox).min(rx);
                    let avail_right = enclosing_origin
                        .map_or(rx + avail_w, |(ox, _)| ox + avail_w)
                        .max(rx + rw);
                    let h_top = if slack_v >= SLACK_THRESHOLD_PT && max_child_bottom > min_child_y {
                        min_child_y
                    } else {
                        ry
                    };
                    let h_bottom =
                        if slack_v >= SLACK_THRESHOLD_PT && max_child_bottom > min_child_y {
                            max_child_bottom
                        } else {
                            ry + rh
                        };
                    let bands = self.collect_row_h_slack_bands(
                        row,
                        avail_left,
                        avail_right,
                        h_top,
                        h_bottom,
                    );
                    self.push_slack_bands(&bands, slack_h);
                }
                if slack_v >= SLACK_THRESHOLD_PT {
                    let avail_top = enclosing_origin.map_or(ry, |(_, oy)| oy).min(ry);
                    let avail_bottom = enclosing_origin
                        .map_or(ry + avail_h, |(_, oy)| oy + avail_h)
                        .max(ry + rh);
                    let mut bands = Vec::new();
                    if row.children.is_empty() {
                        if let Some(full) =
                            F32Rect::from_ltrb_f64(rx, avail_top, rx + rw, avail_bottom)
                        {
                            bands.push(full);
                        }
                    } else {
                        if let Some(above) =
                            F32Rect::from_ltrb_f64(rx, avail_top, rx + rw, min_child_y)
                        {
                            bands.push(above);
                        }
                        if let Some(below) =
                            F32Rect::from_ltrb_f64(rx, max_child_bottom, rx + rw, avail_bottom)
                        {
                            bands.push(below);
                        }
                    }
                    self.push_slack_bands(&bands, slack_v);
                }
            }
            BoundNode::Grid(grid) => {
                if let Some(laid_out_grid) = laid_out_grid_payload(&laid_out.kind) {
                    let col_gap_f64 = f64::from(grid.col_gap.get());
                    let mut col_spans_f64 = Vec::with_capacity(laid_out_grid.col_widths.len());
                    let mut cx_f64 = rx;
                    for (idx, &col_w) in laid_out_grid.col_widths.iter().enumerate() {
                        if idx > 0 {
                            cx_f64 += col_gap_f64;
                        }
                        let w_f64 = f64::from(col_w.get());
                        col_spans_f64.push((cx_f64, cx_f64 + w_f64));
                        cx_f64 += w_f64;
                    }

                    let row_gap_f64 = f64::from(grid.row_gap.get());
                    let (row_lookup, row_spans_f32) = match &laid_out_grid.rows {
                        LaidOutGridRows::Explicit(heights) => {
                            let mut spans_f64 = Vec::with_capacity(heights.len());
                            let mut spans_f32 = Vec::with_capacity(heights.len());
                            let mut cy_f64 = ry;
                            for (idx, &row_h) in heights.iter().enumerate() {
                                if idx > 0 {
                                    cy_f64 += row_gap_f64;
                                }
                                let h_f64 = f64::from(row_h.get());
                                spans_f64.push((cy_f64, cy_f64 + h_f64));
                                spans_f32.push((cy_f64 as f32, (cy_f64 + h_f64) as f32));
                                cy_f64 += h_f64;
                            }
                            (GridRowLookup::Explicit(spans_f64), spans_f32)
                        }
                        LaidOutGridRows::Implicit(map) => {
                            let mut spans_map = BTreeMap::new();
                            let mut spans_f32 = Vec::with_capacity(map.len());
                            let mut cum_heights_f64 = 0.0_f64;
                            for (&row_idx, &row_h) in map {
                                let start_f64 =
                                    ry + cum_heights_f64 + f64::from(row_idx) * row_gap_f64;
                                let h_f64 = f64::from(row_h.get());
                                spans_map.insert(row_idx, (start_f64, start_f64 + h_f64));
                                spans_f32.push((start_f64 as f32, (start_f64 + h_f64) as f32));
                                cum_heights_f64 += h_f64;
                            }
                            (GridRowLookup::Implicit(spans_map), spans_f32)
                        }
                    };

                    if let Some(outer) = node_rect_opt {
                        let col_spans_f32: Vec<(f32, f32)> = col_spans_f64
                            .iter()
                            .map(|&(s, e)| (s as f32, e as f32))
                            .collect();
                        self.out.structure.push(StructureOverlay::GridGuides {
                            outer,
                            col_spans: col_spans_f32,
                            row_spans: row_spans_f32,
                        });
                    }
                    grid_cell_rects = Some((col_spans_f64, row_lookup));
                } else if let Some(outer) = node_rect_opt {
                    self.out.structure.push(StructureOverlay::RectStroke {
                        rect: outer,
                        color: COLOR_GRID_OUTER,
                        weight: 0.5,
                        style: StrokeStyle::Dashed,
                    });
                }
            }
            BoundNode::Layer(_) => {
                if let Some(r) = node_rect_opt {
                    self.out.structure.push(StructureOverlay::RectStroke {
                        rect: r,
                        color: COLOR_CONTAINER,
                        weight: 0.5,
                        style: StrokeStyle::Dashed,
                    });
                }
            }
            BoundNode::Diagram(_) => {
                if let Some(r) = node_rect_opt {
                    self.out.structure.push(StructureOverlay::RectStroke {
                        rect: r,
                        color: COLOR_DIAGRAM_SCOPE,
                        weight: 0.75,
                        style: StrokeStyle::Dashed,
                    });
                }
                if let Some(laid_diag) = laid_out_diagram_payload(&laid_out.kind) {
                    let mut port_points: IndexSet<Point> = IndexSet::new();
                    for conn in &laid_diag.connectors {
                        match conn {
                            LaidOutConnector::Edge {
                                from_point,
                                to_point,
                                projected: _,
                                overflowed: _,
                                render_points: _,
                                label_nodes: _,
                            } => {
                                port_points.insert(*from_point);
                                port_points.insert(*to_point);
                            }
                            LaidOutConnector::Bus {
                                from_point,
                                branch_points,
                                bar_coord: _,
                                overflowed: _,
                                trunk: _,
                                crossbar: _,
                                drops: _,
                                trunk_label_nodes: _,
                                branch_label_nodes: _,
                            } => {
                                port_points.insert(*from_point);
                                for &bp in branch_points {
                                    port_points.insert(bp);
                                }
                            }
                        }
                    }
                    for pt in port_points {
                        let cx = clamp_range(
                            pt.x.get(),
                            self.content_bounds.x + PORT_MARKER_HALF_PT,
                            self.content_bounds.right() - PORT_MARKER_HALF_PT,
                        );
                        let cy = clamp_range(
                            pt.y.get(),
                            self.content_bounds.y + PORT_MARKER_HALF_PT,
                            self.content_bounds.bottom() - PORT_MARKER_HALF_PT,
                        );
                        self.out.structure.push(StructureOverlay::PortMarker {
                            cx,
                            cy,
                            color: COLOR_DIAGRAM_SCOPE,
                        });
                    }
                }
            }
            BoundNode::Text(_)
            | BoundNode::List(_)
            | BoundNode::Table(_)
            | BoundNode::Image(_)
            | BoundNode::Chart(_) => {
                if (bound.label.is_some() || is_expanded_wrappers(self.wrappers))
                    && let Some(r) = node_rect_opt
                {
                    self.out.structure.push(StructureOverlay::RectStroke {
                        rect: r,
                        color: COLOR_LEAF,
                        weight: 0.4,
                        style: StrokeStyle::Solid,
                    });
                }
                if let Some(scene) = laid_out_chart_scene(&laid_out.kind) {
                    let pb_x = rx + f64::from(scene.plot_box.x().get());
                    let pb_y = ry + f64::from(scene.plot_box.y().get());
                    let pb_w = f64::from(scene.plot_box.width().get());
                    let pb_h = f64::from(scene.plot_box.height().get());
                    if let Some(pb_rect) =
                        F32Rect::from_ltrb_f64(pb_x, pb_y, pb_x + pb_w, pb_y + pb_h)
                    {
                        self.out.structure.push(StructureOverlay::RectStroke {
                            rect: pb_rect,
                            color: COLOR_CHART_PLOT_BOX,
                            weight: 0.5,
                            style: StrokeStyle::Dashed,
                        });
                    }
                }
                let avail_h = enclosing_avail.map_or(rh, |a| a.height);
                let slack_v = avail_h - f64::from(content_size.height().get());
                if slack_v >= SLACK_THRESHOLD_PT {
                    let avail_top = enclosing_origin.map_or(ry, |(_, oy)| oy).min(ry);
                    let avail_bottom = enclosing_origin
                        .map_or(ry + avail_h, |(_, oy)| oy + avail_h)
                        .max(ry + rh);
                    let content_bottom = ry + f64::from(content_size.height().get());
                    let mut bands = Vec::new();
                    if let Some(above) = F32Rect::from_ltrb_f64(rx, avail_top, rx + rw, ry) {
                        bands.push(above);
                    }
                    if let Some(below) =
                        F32Rect::from_ltrb_f64(rx, content_bottom, rx + rw, avail_bottom)
                    {
                        bands.push(below);
                    }
                    self.push_slack_bands(&bands, slack_v);
                }
            }
            BoundNode::Rule(_) => {
                if (bound.label.is_some() || is_expanded_wrappers(self.wrappers))
                    && let Some(r) = node_rect_opt
                {
                    self.out.structure.push(StructureOverlay::RectStroke {
                        rect: r,
                        color: COLOR_LEAF,
                        weight: 0.4,
                        style: StrokeStyle::Solid,
                    });
                }
            }
        }

        grid_cell_rects
    }

    fn collect_node_diagnostics_and_pills(
        &mut self,
        bound: &BoundIndexedNode,
        laid_out: &LaidOutNode,
        node_rect_opt: Option<F32Rect>,
    ) {
        let rect = laid_out.rect;
        let content_size = laid_out.content_size;
        let rx = f64::from(rect.x().get());
        let ry = f64::from(rect.y().get());
        let rw = f64::from(rect.width().get());
        let rh = f64::from(rect.height().get());
        let node_codes = self
            .node_diag_codes
            .get(bound.id.as_usize())
            .filter(|set| !set.is_empty());

        // Layer 3 (Diagnostics & overflow excess) + Layer 4 (Diagnostic & label pills).
        let over_h = f64::from(content_size.width().get()) - rw;
        let over_v = f64::from(content_size.height().get()) - rh;
        let has_geo_h = over_h.is_finite() && over_h >= OVERFLOW_THRESHOLD_PT;
        let has_geo_v = over_v.is_finite() && over_v >= OVERFLOW_THRESHOLD_PT;

        // Collect diagram collision overlays unconditionally whenever `collisions` is non-empty
        // (including `LabelObstacle`-only diagrams whose `diagram` node carries no direct diagnostic),
        // emitted before `node_codes` overlays so any coexisting red error outline paints on top.
        if let BoundNode::Diagram(_) = &bound.kind
            && let Some(laid_diag) = laid_out_diagram_payload(&laid_out.kind)
            && !laid_diag.collisions.is_empty()
        {
            self.collect_diagram_collision_overlays(laid_diag);
        }

        if let Some(codes) = node_codes {
            let mut drew_crosshair = false;
            let clamped_node_rect = node_rect_opt.and_then(|r| r.intersect(self.content_bounds));
            let center_x = clamp_range(
                (rx + rw * 0.5) as f32,
                self.content_bounds.x + CROSSHAIR_ARM_PT,
                self.content_bounds.right() - CROSSHAIR_ARM_PT,
            );
            let center_y = clamp_range(
                (ry + rh * 0.5) as f32,
                self.content_bounds.y + CROSSHAIR_ARM_PT,
                self.content_bounds.bottom() - CROSSHAIR_ARM_PT,
            );

            // Emit lower-priority amber overlays before red/crimson error overlays so a node carrying
            // both (e.g. list marker-gutter OVERFLOW + MISSING_GLYPH) keeps its red error outline visible.
            let ordered_codes = codes
                .iter()
                .copied()
                .filter(|&c| !is_error_red_code(c))
                .chain(codes.iter().copied().filter(|&c| is_error_red_code(c)));

            for code in ordered_codes {
                match code {
                    DiagnosticCode::Overflow => {
                        if has_geo_h || has_geo_v {
                            if has_geo_h {
                                let strip_h = if has_geo_v { rh } else { rh.max(4.0) };
                                if let Some(strip) = F32Rect::from_ltrb_f64(
                                    rx + rw,
                                    ry,
                                    rx + rw + over_h,
                                    ry + strip_h,
                                )
                                .and_then(|s| s.intersect(self.content_bounds))
                                {
                                    self.out
                                        .diagnostics
                                        .push(DiagnosticOverlay::OverflowStrip(strip));
                                }
                            }
                            if has_geo_v {
                                let extra_w = if has_geo_h { over_h } else { 0.0 };
                                let strip_w = rw.max(4.0) + extra_w;
                                if let Some(strip) = F32Rect::from_ltrb_f64(
                                    rx,
                                    ry + rh,
                                    rx + strip_w,
                                    ry + rh + over_v,
                                )
                                .and_then(|s| s.intersect(self.content_bounds))
                                {
                                    self.out
                                        .diagnostics
                                        .push(DiagnosticOverlay::OverflowStrip(strip));
                                }
                            }
                            if let Some(r) = clamped_node_rect {
                                self.out.diagnostics.push(DiagnosticOverlay::RectBorder {
                                    rect: r,
                                    color: COLOR_ERROR_BORDER,
                                    weight: 1.0,
                                    style: StrokeStyle::Solid,
                                });
                            }
                        } else if let Some(r) = clamped_node_rect {
                            self.out.diagnostics.push(DiagnosticOverlay::RectBorder {
                                rect: r,
                                color: COLOR_ERROR_BORDER,
                                weight: 1.0,
                                style: StrokeStyle::Solid,
                            });
                        }
                    }
                    DiagnosticCode::GridCollision => {
                        if let Some(r) = clamped_node_rect {
                            self.out
                                .diagnostics
                                .push(DiagnosticOverlay::FilledBorderRect {
                                    rect: r,
                                    fill: COLOR_COLLISION_FILL,
                                    border: COLOR_COLLISION_BORDER,
                                    weight: 1.25,
                                    style: StrokeStyle::Solid,
                                });
                        }
                    }
                    DiagnosticCode::GridOutOfBounds => {
                        if let Some(r) = clamped_node_rect {
                            self.out.diagnostics.push(DiagnosticOverlay::RectBorder {
                                rect: r,
                                color: COLOR_COLLISION_BORDER,
                                weight: 1.25,
                                style: StrokeStyle::Dashed,
                            });
                        } else {
                            drew_crosshair = true;
                            self.out.diagnostics.push(DiagnosticOverlay::Crosshair {
                                cx: center_x,
                                cy: center_y,
                                color: COLOR_COLLISION_BORDER,
                            });
                        }
                    }
                    DiagnosticCode::UnboundedSize => {
                        if rw > 0.0
                            && rh > 0.0
                            && let Some(r) = clamped_node_rect
                        {
                            self.out.diagnostics.push(DiagnosticOverlay::RectBorder {
                                rect: r,
                                color: COLOR_AMBER_BORDER,
                                weight: 1.0,
                                style: StrokeStyle::Dashed,
                            });
                        } else {
                            drew_crosshair = true;
                            self.out.diagnostics.push(DiagnosticOverlay::Crosshair {
                                cx: center_x,
                                cy: center_y,
                                color: COLOR_AMBER_BORDER,
                            });
                        }
                    }
                    DiagnosticCode::MissingGlyph
                    | DiagnosticCode::ChartLabelCollision
                    | DiagnosticCode::ConnectorCollision => {
                        if let Some(r) = clamped_node_rect {
                            self.out.diagnostics.push(DiagnosticOverlay::RectBorder {
                                rect: r,
                                color: COLOR_AMBER_BORDER,
                                weight: 1.0,
                                style: StrokeStyle::Solid,
                            });
                        }
                    }
                    DiagnosticCode::ChartTooSmall => {
                        if let Some(r) = clamped_node_rect {
                            self.out.diagnostics.push(DiagnosticOverlay::RectBorder {
                                rect: r,
                                color: COLOR_ERROR_BORDER,
                                weight: 1.0,
                                style: StrokeStyle::Solid,
                            });
                        }
                    }
                }
            }

            let is_red = codes.iter().any(|&c| is_error_red_code(c));
            let pill_text =
                format_diagnostic_pill_text(bound.label.as_deref(), codes, over_h, over_v);
            let (anchor_x, anchor_y) = if drew_crosshair {
                (
                    center_x + CROSSHAIR_ARM_PT + 2.0,
                    center_y - DIAG_PILL_HEIGHT_PT * 0.5,
                )
            } else {
                (rx as f32, (ry as f32) - DIAG_PILL_HEIGHT_PT - 1.0)
            };
            self.out.diag_pills.push(NodePillSpec {
                anchor_x,
                anchor_y,
                bg: if is_red {
                    COLOR_PILL_ERROR
                } else {
                    COLOR_PILL_AMBER
                },
                text: pill_text,
            });
        } else if let BoundNode::Box(bound_box) = &bound.kind
            && let Some(anchor) = &bound_box.anchor
        {
            let raw = match &bound.label {
                Some(label) => format!("box ({}) #{}", normalize_inline(label), anchor.as_str()),
                None => format!("#{}", anchor.as_str()),
            };
            let text = truncate_chars(&raw, MAX_LABEL_PILL_CHARS);
            self.out.label_pills.push(NodePillSpec {
                anchor_x: rx as f32,
                anchor_y: (ry as f32) - DIAG_PILL_HEIGHT_PT - 1.0,
                bg: COLOR_PILL_ANCHOR,
                text,
            });
        } else if let Some(label) = &bound.label {
            let text = truncate_chars(
                &format!("{} ({})", bound.kind.kind_str(), normalize_inline(label)),
                MAX_LABEL_PILL_CHARS,
            );
            self.out.label_pills.push(NodePillSpec {
                anchor_x: rx as f32,
                anchor_y: (ry as f32) - DIAG_PILL_HEIGHT_PT - 1.0,
                bg: COLOR_PILL_LABEL,
                text,
            });
        }
    }

    fn collect_diagram_collision_overlays(&mut self, laid_diag: &LaidOutDiagram) {
        let mut segments: IndexSet<(Point, Point)> = IndexSet::new();
        let mut obstacle_rects: IndexSet<Rect> = IndexSet::new();
        let mut label_border_rects: IndexSet<Rect> = IndexSet::new();
        let mut overlap_rects: IndexSet<Rect> = IndexSet::new();

        for collision in &laid_diag.collisions {
            match collision {
                LaidOutConnectorCollision::SegmentObstacle {
                    connector_index: _,
                    segments: segs,
                    obstacle_node: _,
                    obstacle_rect,
                } => {
                    for &(a, b) in segs {
                        let canonical = if (a.x, a.y) <= (b.x, b.y) {
                            (a, b)
                        } else {
                            (b, a)
                        };
                        segments.insert(canonical);
                    }
                    obstacle_rects.insert(*obstacle_rect);
                }
                LaidOutConnectorCollision::LabelObstacle {
                    connector_index: _,
                    label_node: _,
                    obstacle_node: _,
                    obstacle_rect,
                    overlap_rect,
                } => {
                    obstacle_rects.insert(*obstacle_rect);
                    overlap_rects.insert(*overlap_rect);
                }
                LaidOutConnectorCollision::LabelLabel {
                    connector_a: _,
                    label_a: _,
                    rect_a,
                    connector_b: _,
                    label_b: _,
                    rect_b,
                    overlap_rect,
                } => {
                    label_border_rects.insert(*rect_a);
                    label_border_rects.insert(*rect_b);
                    overlap_rects.insert(*overlap_rect);
                }
            }
        }

        for rect in obstacle_rects {
            if let Some(clamped) = rect_to_clamped_f32(rect, self.content_bounds) {
                self.out
                    .diagnostics
                    .push(DiagnosticOverlay::FilledBorderRect {
                        rect: clamped,
                        fill: COLOR_WARNING_FILL,
                        border: COLOR_AMBER_BORDER,
                        weight: 1.25,
                        style: StrokeStyle::Solid,
                    });
            }
        }

        for rect in label_border_rects {
            if let Some(clamped) = rect_to_clamped_f32(rect, self.content_bounds) {
                self.out.diagnostics.push(DiagnosticOverlay::RectBorder {
                    rect: clamped,
                    color: COLOR_AMBER_BORDER,
                    weight: 1.25,
                    style: StrokeStyle::Solid,
                });
            }
        }

        for rect in overlap_rects {
            if let Some(clamped) = rect_to_clamped_f32(rect, self.content_bounds) {
                self.out
                    .diagnostics
                    .push(DiagnosticOverlay::FilledBorderRect {
                        rect: clamped,
                        fill: COLOR_WARNING_FILL,
                        border: COLOR_AMBER_BORDER,
                        weight: 1.0,
                        style: StrokeStyle::Dashed,
                    });
            }
        }

        for (a, b) in segments {
            let x1 = a.x.get();
            let y1 = a.y.get();
            let x2 = b.x.get();
            let y2 = b.y.get();
            if x1.is_finite()
                && y1.is_finite()
                && x2.is_finite()
                && y2.is_finite()
                && ((x2 - x1) != 0.0 || (y2 - y1) != 0.0)
            {
                self.out
                    .diagnostics
                    .push(DiagnosticOverlay::SegmentHighlight {
                        x1,
                        y1,
                        x2,
                        y2,
                        color: COLOR_AMBER_BORDER,
                        weight: 2.5,
                    });
            }
        }
    }

    fn visit_children(
        &mut self,
        bound: &BoundIndexedNode,
        laid_out: &LaidOutNode,
        grid_cell_rects: Option<&(Vec<(f64, f64)>, GridRowLookup)>,
        enclosing_avail: Option<AvailSize>,
        enclosing_origin: Option<(f64, f64)>,
    ) {
        match &bound.kind {
            BoundNode::Box(bound_box) => {
                if let Some(child_id) = bound_box.child {
                    self.visit_node(child_id, None, None);
                }
            }
            BoundNode::Stack(stack) => {
                for item in &stack.children {
                    self.visit_node(item.node, None, None);
                }
            }
            BoundNode::Row(row) => {
                for item in &row.children {
                    self.visit_node(item.node, None, None);
                }
            }
            BoundNode::Grid(grid) => {
                let placements = laid_out_grid_payload(&laid_out.kind)
                    .map(|g| g.item_placements.as_slice())
                    .unwrap_or(&[]);
                match &grid.items {
                    ValidatedGridItems::Pinned(items) => {
                        for (idx, item) in items.iter().enumerate() {
                            let placement = placements
                                .get(idx)
                                .copied()
                                .unwrap_or(LaidOutGridItemPlacement::OutOfBounds);
                            self.visit_grid_child(item.node, placement, grid_cell_rects);
                        }
                    }
                    ValidatedGridItems::Auto(items) => {
                        for (idx, item) in items.iter().enumerate() {
                            let placement = placements
                                .get(idx)
                                .copied()
                                .unwrap_or(LaidOutGridItemPlacement::OutOfBounds);
                            self.visit_grid_child(item.node, placement, grid_cell_rects);
                        }
                    }
                }
            }
            BoundNode::Layer(layer) => {
                for item in &layer.children {
                    self.visit_node(item.node, None, None);
                }
            }
            BoundNode::Diagram(diagram) => {
                self.visit_node(diagram.child, enclosing_avail, enclosing_origin);
                for connector in &diagram.connectors {
                    match connector {
                        BoundConnector::Edge(edge) => {
                            for label in &edge.labels {
                                self.visit_node(label.node, None, None);
                            }
                        }
                        BoundConnector::Bus(bus) => {
                            for label in &bus.labels {
                                self.visit_node(label.node, None, None);
                            }
                            for branch in &bus.branches {
                                for label in &branch.labels {
                                    self.visit_node(label.node, None, None);
                                }
                            }
                        }
                    }
                }
            }
            BoundNode::Text(_)
            | BoundNode::List(_)
            | BoundNode::Table(_)
            | BoundNode::Image(_)
            | BoundNode::Chart(_)
            | BoundNode::Rule(_) => {}
        }
    }

    fn visit_grid_child(
        &mut self,
        child_id: NodeId,
        placement: LaidOutGridItemPlacement,
        grid_lookup: Option<&(Vec<(f64, f64)>, GridRowLookup)>,
    ) {
        let (avail, origin) = match placement {
            LaidOutGridItemPlacement::Placed {
                col,
                row,
                col_span: _,
                row_span: _,
                cell_size,
            } => {
                let origin = grid_lookup.and_then(|(cols, rows)| {
                    let col_idx = usize::try_from(col).ok()?;
                    let &(cx, _) = cols.get(col_idx)?;
                    let (cy, _) = rows.row_span(row)?;
                    Some((cx, cy))
                });
                (Some(AvailSize::from_size(cell_size)), origin)
            }
            LaidOutGridItemPlacement::OutOfBounds => (None, None),
        };
        self.visit_node(child_id, avail, origin);
    }

    fn collect_stack_slack_bands(
        &self,
        stack: &crate::compiler::ingest::ValidatedStack,
        rx: f64,
        rw: f64,
        avail_top: f64,
        avail_bottom: f64,
    ) -> Vec<F32Rect> {
        let mut bands = Vec::new();
        if stack.children.is_empty() {
            if let Some(full) = F32Rect::from_ltrb_f64(rx, avail_top, rx + rw, avail_bottom) {
                bands.push(full);
            }
            return bands;
        }

        let gap_f64 = f64::from(stack.gap.get());
        let mut first_top: Option<f64> = None;
        let mut prev_bottom: Option<f64> = None;

        for item in &stack.children {
            let Some(child_lo) = self.layout.node(item.node) else {
                continue;
            };
            let ct = f64::from(child_lo.rect.y().get());
            let cb = ct + f64::from(child_lo.rect.height().get());

            if first_top.is_none() {
                first_top = Some(ct);
            }
            if let Some(pb) = prev_bottom {
                let extra_gap = ct - pb - gap_f64;
                if extra_gap >= SLACK_THRESHOLD_PT
                    && let Some(gap_band) = F32Rect::from_ltrb_f64(rx, pb + gap_f64, rx + rw, ct)
                {
                    bands.push(gap_band);
                }
            }
            if item.size.is_flexible()
                && is_empty_flex_spacer(self.doc, item.node, FlexAxis::Vertical)
                && let Some(spacer_band) = F32Rect::from_ltrb_f64(rx, ct, rx + rw, cb)
            {
                bands.push(spacer_band);
            }
            prev_bottom = Some(prev_bottom.map_or(cb, |p| p.max(cb)));
        }

        if let Some(ft) = first_top
            && let Some(leading) = F32Rect::from_ltrb_f64(rx, avail_top, rx + rw, ft)
        {
            bands.push(leading);
        }
        if let Some(lb) = prev_bottom
            && let Some(trailing) = F32Rect::from_ltrb_f64(rx, lb, rx + rw, avail_bottom)
        {
            bands.push(trailing);
        }
        bands
    }

    fn collect_row_h_slack_bands(
        &self,
        row: &crate::compiler::ingest::ValidatedRow,
        avail_left: f64,
        avail_right: f64,
        top: f64,
        bottom: f64,
    ) -> Vec<F32Rect> {
        let mut bands = Vec::new();
        if bottom <= top {
            return bands;
        }
        if row.children.is_empty() {
            if let Some(full) = F32Rect::from_ltrb_f64(avail_left, top, avail_right, bottom) {
                bands.push(full);
            }
            return bands;
        }

        let gap_f64 = f64::from(row.gap.get());
        let mut first_left: Option<f64> = None;
        let mut prev_right: Option<f64> = None;

        for item in &row.children {
            let Some(child_lo) = self.layout.node(item.node) else {
                continue;
            };
            let cl = f64::from(child_lo.rect.x().get());
            let cr = cl + f64::from(child_lo.rect.width().get());

            if first_left.is_none() {
                first_left = Some(cl);
            }
            if let Some(pr) = prev_right {
                let extra_gap = cl - pr - gap_f64;
                if extra_gap >= SLACK_THRESHOLD_PT
                    && let Some(gap_band) = F32Rect::from_ltrb_f64(pr + gap_f64, top, cl, bottom)
                {
                    bands.push(gap_band);
                }
            }
            if item.size.is_flexible()
                && is_empty_flex_spacer(self.doc, item.node, FlexAxis::Horizontal)
                && let Some(spacer_band) = F32Rect::from_ltrb_f64(cl, top, cr, bottom)
            {
                bands.push(spacer_band);
            }
            prev_right = Some(prev_right.map_or(cr, |p| p.max(cr)));
        }

        if let Some(fl) = first_left
            && let Some(leading) = F32Rect::from_ltrb_f64(avail_left, top, fl, bottom)
        {
            bands.push(leading);
        }
        if let Some(lr) = prev_right
            && let Some(trailing) = F32Rect::from_ltrb_f64(lr, top, avail_right, bottom)
        {
            bands.push(trailing);
        }
        bands
    }

    fn row_children_y_extent(
        &self,
        row: &crate::compiler::ingest::ValidatedRow,
        ry: f64,
        rh: f64,
    ) -> (f64, f64) {
        let mut min_y = f64::INFINITY;
        let mut max_bottom = f64::NEG_INFINITY;
        for item in &row.children {
            if let Some(child_lo) = self.layout.node(item.node) {
                let ct = f64::from(child_lo.rect.y().get());
                let cb = ct + f64::from(child_lo.rect.height().get());
                min_y = min_y.min(ct);
                max_bottom = max_bottom.max(cb);
            }
        }
        if min_y.is_finite() && max_bottom.is_finite() {
            (min_y, max_bottom)
        } else {
            (ry, ry + rh)
        }
    }

    fn push_slack_bands(&mut self, bands: &[F32Rect], delta_pt: f64) {
        let mut best_for_pill: Option<F32Rect> = None;
        for &band in bands {
            let Some(clamped) = band.intersect(self.content_bounds) else {
                continue;
            };
            if clamped.w < MIN_SLACK_DRAWN_DIM_PT || clamped.h < MIN_SLACK_DRAWN_DIM_PT {
                continue;
            }
            self.out.slack_rects.push(clamped);
            let replace = match best_for_pill {
                None => true,
                Some(prev) => clamped.area() > prev.area(),
            };
            if replace {
                best_for_pill = Some(clamped);
            }
        }

        if delta_pt >= SIGNIFICANT_SLACK_PILL_PT
            && let Some(rect) = best_for_pill
        {
            self.out.slack_pills.push(SlackPillSpec { rect, delta_pt });
        }
    }
}

enum GridRowLookup {
    Explicit(Vec<(f64, f64)>),
    Implicit(BTreeMap<u32, (f64, f64)>),
}

impl GridRowLookup {
    fn row_span(&self, row: u32) -> Option<(f64, f64)> {
        match self {
            Self::Explicit(spans) => usize::try_from(row)
                .ok()
                .and_then(|idx| spans.get(idx).copied()),
            Self::Implicit(map) => map.get(&row).copied(),
        }
    }
}

const fn is_expanded_wrappers(wrappers: WrapperDisplay) -> bool {
    match wrappers {
        WrapperDisplay::Collapsed => false,
        WrapperDisplay::Expanded => true,
    }
}

fn is_empty_flex_spacer(doc: &BoundDocument, node_id: NodeId, axis: FlexAxis) -> bool {
    let Some(node) = doc.node(node_id) else {
        return false;
    };
    match &node.kind {
        BoundNode::Box(b) => {
            let explicit_main = match axis {
                FlexAxis::Vertical => b.has_explicit_height(),
                FlexAxis::Horizontal => b.has_explicit_width(),
            };
            b.child.is_none() && !b.is_painted_leaf() && !explicit_main
        }
        BoundNode::Stack(_)
        | BoundNode::Row(_)
        | BoundNode::Grid(_)
        | BoundNode::Layer(_)
        | BoundNode::Diagram(_)
        | BoundNode::Text(_)
        | BoundNode::List(_)
        | BoundNode::Table(_)
        | BoundNode::Image(_)
        | BoundNode::Chart(_)
        | BoundNode::Rule(_) => false,
    }
}

const fn is_error_red_code(code: DiagnosticCode) -> bool {
    match code {
        DiagnosticCode::Overflow
        | DiagnosticCode::GridCollision
        | DiagnosticCode::GridOutOfBounds
        | DiagnosticCode::ChartTooSmall => true,
        DiagnosticCode::UnboundedSize
        | DiagnosticCode::MissingGlyph
        | DiagnosticCode::ChartLabelCollision
        | DiagnosticCode::ConnectorCollision => false,
    }
}

fn format_diagnostic_pill_text(
    label: Option<&str>,
    codes: &IndexSet<DiagnosticCode>,
    over_h: f64,
    over_v: f64,
) -> String {
    let mut raw = String::new();
    if let Some(label) = label {
        let normalized = normalize_inline(label);
        raw.push_str(&normalized);
        raw.push_str(": ");
    }
    for (idx, &code) in codes.iter().enumerate() {
        if idx > 0 {
            raw.push_str(", ");
        }
        raw.push('!');
        raw.push_str(code.as_str());
        match code {
            DiagnosticCode::Overflow => {
                if let Some(h_str) = format_positive_delta(over_h, OVERFLOW_THRESHOLD_PT) {
                    let _ = write!(raw, " +{h_str}pt h");
                }
                if let Some(v_str) = format_positive_delta(over_v, OVERFLOW_THRESHOLD_PT) {
                    let _ = write!(raw, " +{v_str}pt v");
                }
            }
            DiagnosticCode::UnboundedSize
            | DiagnosticCode::GridCollision
            | DiagnosticCode::GridOutOfBounds
            | DiagnosticCode::MissingGlyph
            | DiagnosticCode::ChartTooSmall
            | DiagnosticCode::ChartLabelCollision
            | DiagnosticCode::ConnectorCollision => {}
        }
    }
    truncate_chars(&raw, MAX_DIAG_PILL_CHARS)
}

fn truncate_chars(raw: &str, max_chars: usize) -> String {
    if raw.chars().count() <= max_chars {
        return raw.to_owned();
    }
    let keep = max_chars.saturating_sub(3);
    let mut out: String = raw.chars().take(keep).collect();
    out.push_str("...");
    out
}

struct OverlayPaintContext<'f, 'a> {
    fonts: &'f FontSet,
    shaper: &'a TextShaper<'f>,
    font_stack: Option<&'a [&'f str]>,
    overlays: &'a PageOverlays,
    content_bounds: F32Rect,
    variable_fonts: &'a mut VariableFontCache,
}

fn paint_overlays(
    surface: &mut Surface<'_>,
    ctx: OverlayPaintContext<'_, '_>,
    glyph_buf: &mut Vec<KrillaGlyph>,
) -> Result<(), F10Error> {
    let OverlayPaintContext {
        fonts,
        shaper,
        font_stack,
        overlays,
        content_bounds,
        variable_fonts,
    } = ctx;

    // Layer 1: Slack fills + 45-degree hatches.
    for &rect in &overlays.slack_rects {
        fill_solid_rect(surface, rect.x, rect.y, rect.w, rect.h, COLOR_SLACK_FILL);
        paint_hatched_rect(surface, rect, COLOR_SLACK_HATCH, 0.4, SLACK_HATCH_STEP_PT)?;
    }

    // Layer 2: Structure wireframes & grid track guides.
    for item in &overlays.structure {
        match item {
            StructureOverlay::RectStroke {
                rect,
                color,
                weight,
                style,
            } => {
                if let Some(clamped) = rect.intersect(content_bounds) {
                    stroke_rect(surface, clamped, *weight, *color, *style)?;
                }
            }
            StructureOverlay::GridGuides {
                outer,
                col_spans,
                row_spans,
            } => {
                if let Some(clamped) = outer.intersect(content_bounds) {
                    stroke_rect(surface, clamped, 0.5, COLOR_GRID_OUTER, StrokeStyle::Dashed)?;
                }
                paint_grid_track_guides(surface, *outer, col_spans, row_spans, content_bounds)?;
            }
            StructureOverlay::PortMarker { cx, cy, color } => {
                paint_diamond(surface, *cx, *cy, PORT_MARKER_HALF_PT, *color);
            }
        }
    }

    // Layer 3: Diagnostics & overflow excess.
    for item in &overlays.diagnostics {
        match item {
            DiagnosticOverlay::OverflowStrip(rect) => {
                fill_solid_rect(surface, rect.x, rect.y, rect.w, rect.h, COLOR_OVERFLOW_FILL);
                paint_hatched_rect(
                    surface,
                    *rect,
                    COLOR_OVERFLOW_HATCH,
                    0.6,
                    OVERFLOW_HATCH_STEP_PT,
                )?;
                stroke_rect(surface, *rect, 1.0, COLOR_ERROR_BORDER, StrokeStyle::Solid)?;
            }
            DiagnosticOverlay::RectBorder {
                rect,
                color,
                weight,
                style,
            } => {
                stroke_rect(surface, *rect, *weight, *color, *style)?;
            }
            DiagnosticOverlay::FilledBorderRect {
                rect,
                fill,
                border,
                weight,
                style,
            } => {
                fill_solid_rect(surface, rect.x, rect.y, rect.w, rect.h, *fill);
                stroke_rect(surface, *rect, *weight, *border, *style)?;
            }
            DiagnosticOverlay::Crosshair { cx, cy, color } => {
                paint_crosshair(surface, *cx, *cy, *color)?;
            }
            DiagnosticOverlay::SegmentHighlight {
                x1,
                y1,
                x2,
                y2,
                color,
                weight,
            } => {
                draw_line_segment(
                    surface,
                    (*x1, *y1),
                    (*x2, *y2),
                    BoundStrokeSide {
                        weight: positive_pt(*weight)?,
                        color: *color,
                        style: StrokeStyle::Solid,
                    },
                )?;
            }
        }
    }

    // Layer 4: Pills (only when an ASCII-capable font exists in FontSet).
    let Some(families) = font_stack else {
        return Ok(());
    };

    let diag_font_size = positive_pt(DIAG_PILL_FONT_SIZE_PT)?;
    let diag_leading = positive_pt(DIAG_PILL_HEIGHT_PT)?;
    let slack_font_size = positive_pt(SLACK_PILL_FONT_SIZE_PT)?;
    let slack_leading = positive_pt(SLACK_PILL_HEIGHT_PT)?;

    let mut placed_pills: Vec<F32Rect> = Vec::new();

    for spec in overlays.diag_pills.iter().chain(&overlays.label_pills) {
        let shaped = shape_single_line(shaper, families, &spec.text, diag_font_size, diag_leading);
        let text_w = shaped_line_width(&shaped);
        let pill_w = (text_w + 2.0 * PILL_PAD_X_PT).min((content_bounds.w - 4.0).max(8.0));
        let pill_h = DIAG_PILL_HEIGHT_PT;

        let init_x = clamp_range(
            spec.anchor_x,
            content_bounds.x + 2.0,
            content_bounds.right() - pill_w - 2.0,
        );
        let init_y = clamp_range(
            spec.anchor_y,
            content_bounds.y + 2.0,
            content_bounds.bottom() - pill_h - 2.0,
        );
        let placed = place_pill_with_nudging(
            init_x,
            init_y,
            pill_w,
            pill_h,
            content_bounds,
            &placed_pills,
        );
        placed_pills.push(placed);
        paint_pill(
            surface,
            fonts,
            &shaped,
            placed,
            spec.bg,
            variable_fonts,
            glyph_buf,
        )?;
    }

    for spec in &overlays.slack_pills {
        let text = format!("slack +{}pt", format_pt_f64(spec.delta_pt));
        let shaped = shape_single_line(shaper, families, &text, slack_font_size, slack_leading);
        let text_w = shaped_line_width(&shaped);
        let pill_w = text_w + 2.0 * PILL_PAD_X_PT;
        let pill_h = SLACK_PILL_HEIGHT_PT;

        if spec.rect.w < pill_w + 2.0 * SLACK_PILL_MARGIN_H_PT
            || spec.rect.h < pill_h + 2.0 * SLACK_PILL_MARGIN_V_PT
        {
            continue;
        }
        let cx = spec.rect.x + (spec.rect.w - pill_w) * 0.5;
        let cy = spec.rect.y + (spec.rect.h - pill_h) * 0.5;
        let Some(candidate) = F32Rect::from_xywh(cx, cy, pill_w, pill_h) else {
            continue;
        };
        let placed = place_slack_pill_in_rect(candidate, spec.rect, &placed_pills);
        let Some(final_rect) = placed else {
            continue;
        };
        placed_pills.push(final_rect);
        paint_pill(
            surface,
            fonts,
            &shaped,
            final_rect,
            COLOR_PILL_SLACK,
            variable_fonts,
            glyph_buf,
        )?;
    }

    Ok(())
}

fn place_pill_with_nudging(
    init_x: f32,
    init_y: f32,
    pill_w: f32,
    pill_h: f32,
    bounds: F32Rect,
    placed: &[F32Rect],
) -> F32Rect {
    let base = F32Rect {
        x: init_x,
        y: init_y,
        w: pill_w,
        h: pill_h,
    };
    find_non_overlapping_y(base, bounds.y + 2.0, bounds.bottom() - pill_h - 2.0, placed)
        .unwrap_or(base)
}

fn place_slack_pill_in_rect(
    centered: F32Rect,
    slack_rect: F32Rect,
    placed: &[F32Rect],
) -> Option<F32Rect> {
    find_non_overlapping_y(
        centered,
        slack_rect.y + SLACK_PILL_MARGIN_V_PT,
        slack_rect.bottom() - centered.h - SLACK_PILL_MARGIN_V_PT,
        placed,
    )
}

fn find_non_overlapping_y(
    base: F32Rect,
    min_y: f32,
    max_y: f32,
    placed: &[F32Rect],
) -> Option<F32Rect> {
    if !overlaps_any(base, placed) {
        return Some(base);
    }

    let step = base.h + PILL_NUDGE_GAP_PT;
    for k in 1..=PILL_MAX_NUDGE_STEPS {
        let offset = (k as f32) * step;
        let down_y = base.y + offset;
        if down_y <= max_y {
            let candidate = F32Rect { y: down_y, ..base };
            if !overlaps_any(candidate, placed) {
                return Some(candidate);
            }
        }
        let up_y = base.y - offset;
        if up_y >= min_y {
            let candidate = F32Rect { y: up_y, ..base };
            if !overlaps_any(candidate, placed) {
                return Some(candidate);
            }
        }
    }

    None
}

fn overlaps_any(candidate: F32Rect, placed: &[F32Rect]) -> bool {
    placed.iter().any(|&existing| candidate.overlaps(existing))
}

fn paint_pill(
    surface: &mut Surface<'_>,
    fonts: &FontSet,
    shaped: &ShapedParagraph,
    rect: F32Rect,
    bg: Rgba,
    variable_fonts: &mut VariableFontCache,
    glyph_buf: &mut Vec<KrillaGlyph>,
) -> Result<(), F10Error> {
    let Some(bg_path) = rounded_rect_path(rect.x, rect.y, rect.w, rect.h, PILL_RADIUS_PT) else {
        return Ok(());
    };
    surface.set_stroke(None);
    surface.set_fill(Some(solid_fill(bg)));
    surface.draw_path(&bg_path);

    let clip_w = (rect.w - 2.0 * PILL_PAD_X_PT).max(0.0);
    if clip_w <= 0.0 {
        return Ok(());
    }
    let Some(clip_path) = rounded_rect_path(rect.x + PILL_PAD_X_PT, rect.y, clip_w, rect.h, 0.0)
    else {
        return Ok(());
    };
    surface.push_clip_path(&clip_path, &FillRule::NonZero);
    let draw_res = draw_debug_paragraph(
        surface,
        DebugParagraphDrawArgs {
            fonts,
            paragraph: shaped,
            origin_x: rect.x + PILL_PAD_X_PT,
            origin_y: rect.y,
            offset: (PASTEBOARD_LEFT, PASTEBOARD_TOP),
            color: COLOR_WHITE,
        },
        variable_fonts,
        glyph_buf,
    );
    surface.pop();
    draw_res
}

fn paint_grid_track_guides(
    surface: &mut Surface<'_>,
    outer: F32Rect,
    col_spans: &[(f32, f32)],
    row_spans: &[(f32, f32)],
    content_bounds: F32Rect,
) -> Result<(), F10Error> {
    let guide_side = BoundStrokeSide {
        weight: positive_pt(0.4)?,
        color: COLOR_GRID_TRACK,
        style: StrokeStyle::Dashed,
    };

    let y_min = outer.y.max(content_bounds.y);
    let y_max = outer.bottom().min(content_bounds.bottom());

    if y_max > y_min {
        let mut drawn_xs: Vec<f32> = Vec::new();
        for &(s, e) in col_spans {
            for x in [s, e] {
                if !x.is_finite()
                    || x <= outer.x + 0.01
                    || x >= outer.right() - 0.01
                    || x < content_bounds.x
                    || x > content_bounds.right()
                {
                    continue;
                }
                if drawn_xs.iter().any(|&prev| (prev - x).abs() < 0.01) {
                    continue;
                }
                drawn_xs.push(x);
                draw_line_segment(surface, (x, y_min), (x, y_max), guide_side)?;
            }
        }
    }

    let x_min = outer.x.max(content_bounds.x);
    let x_max = outer.right().min(content_bounds.right());

    if x_max > x_min {
        let mut drawn_ys: Vec<f32> = Vec::new();
        for &(s, e) in row_spans {
            for y in [s, e] {
                if !y.is_finite()
                    || y <= outer.y + 0.01
                    || y >= outer.bottom() - 0.01
                    || y < content_bounds.y
                    || y > content_bounds.bottom()
                {
                    continue;
                }
                if drawn_ys.iter().any(|&prev| (prev - y).abs() < 0.01) {
                    continue;
                }
                drawn_ys.push(y);
                draw_line_segment(surface, (x_min, y), (x_max, y), guide_side)?;
            }
        }
    }

    Ok(())
}

fn paint_hatched_rect(
    surface: &mut Surface<'_>,
    rect: F32Rect,
    color: Rgba,
    weight: f32,
    perp_step: f32,
) -> Result<(), F10Error> {
    let Some(clip_path) = rounded_rect_path(rect.x, rect.y, rect.w, rect.h, 0.0) else {
        return Ok(());
    };
    let span = rect.w + rect.h;
    if !span.is_finite() || span <= 0.0 {
        return Ok(());
    }

    let mut axis_step = perp_step * SQRT_2;
    let max_lines_f32 = MAX_HATCH_LINES as f32;
    if span / axis_step > max_lines_f32 {
        axis_step = span / max_lines_f32;
    }
    if !axis_step.is_finite() || axis_step <= 0.0 {
        return Ok(());
    }

    let mut pb = PathBuilder::new();
    let mut c = axis_step * 0.5;
    let mut count = 0_usize;
    while c < span && count < MAX_HATCH_LINES {
        let x1 = rect.x + (c - rect.h).max(0.0);
        let y1 = rect.y + c.min(rect.h);
        let x2 = rect.x + c.min(rect.w);
        let y2 = rect.y + (c - rect.w).max(0.0);
        if x1.is_finite() && y1.is_finite() && x2.is_finite() && y2.is_finite() {
            pb.move_to(x1, y1);
            pb.line_to(x2, y2);
        }
        c += axis_step;
        count += 1;
    }
    let Some(hatch_path) = pb.finish() else {
        return Ok(());
    };

    let krilla_stroke = make_stroke(BoundStrokeSide {
        weight: positive_pt(weight)?,
        color,
        style: StrokeStyle::Solid,
    })?;

    surface.push_clip_path(&clip_path, &FillRule::NonZero);
    surface.set_fill(None);
    surface.set_stroke(Some(krilla_stroke));
    surface.draw_path(&hatch_path);
    surface.pop();
    Ok(())
}

fn paint_crosshair(
    surface: &mut Surface<'_>,
    cx: f32,
    cy: f32,
    color: Rgba,
) -> Result<(), F10Error> {
    if !cx.is_finite() || !cy.is_finite() {
        return Ok(());
    }
    let arm_side = BoundStrokeSide {
        weight: positive_pt(1.25)?,
        color,
        style: StrokeStyle::Solid,
    };
    draw_line_segment(
        surface,
        (cx - CROSSHAIR_ARM_PT, cy),
        (cx + CROSSHAIR_ARM_PT, cy),
        arm_side,
    )?;
    draw_line_segment(
        surface,
        (cx, cy - CROSSHAIR_ARM_PT),
        (cx, cy + CROSSHAIR_ARM_PT),
        arm_side,
    )?;

    paint_diamond(surface, cx, cy, CROSSHAIR_DIAMOND_PT, color);
    Ok(())
}

fn paint_diamond(surface: &mut Surface<'_>, cx: f32, cy: f32, half: f32, color: Rgba) {
    if !cx.is_finite() || !cy.is_finite() || !half.is_finite() || half <= 0.0 {
        return;
    }
    let mut pb = PathBuilder::new();
    pb.move_to(cx, cy - half);
    pb.line_to(cx + half, cy);
    pb.line_to(cx, cy + half);
    pb.line_to(cx - half, cy);
    pb.close();
    if let Some(diamond) = pb.finish() {
        surface.set_stroke(None);
        surface.set_fill(Some(solid_fill(color)));
        surface.draw_path(&diamond);
    }
}

fn rect_to_clamped_f32(rect: Rect, bounds: F32Rect) -> Option<F32Rect> {
    let rx = f64::from(rect.x().get());
    let ry = f64::from(rect.y().get());
    let rw = f64::from(rect.width().get());
    let rh = f64::from(rect.height().get());
    F32Rect::from_ltrb_f64(rx, ry, rx + rw, ry + rh).and_then(|r| r.intersect(bounds))
}

struct DebugParagraphDrawArgs<'a> {
    fonts: &'a FontSet,
    paragraph: &'a ShapedParagraph,
    origin_x: f32,
    origin_y: f32,
    offset: (f32, f32),
    color: Rgba,
}

fn draw_debug_paragraph(
    surface: &mut Surface<'_>,
    args: DebugParagraphDrawArgs<'_>,
    variable_fonts: &mut VariableFontCache,
    glyph_buf: &mut Vec<KrillaGlyph>,
) -> Result<(), F10Error> {
    for line in &args.paragraph.lines {
        for glyph_run in &line.glyph_runs {
            draw_shaped_glyph_run(
                surface,
                GlyphRunDrawArgs {
                    fonts: args.fonts,
                    paragraph_text: &args.paragraph.text,
                    glyph_run,
                    origin_x: args.origin_x + glyph_run.x.get(),
                    origin_y: args.origin_y + glyph_run.baseline_y.get(),
                    offset_x: args.offset.0,
                    offset_y: args.offset.1,
                    color: args.color,
                },
                variable_fonts,
                glyph_buf,
            )?;
        }
    }
    Ok(())
}

fn shaped_line_width(shaped: &ShapedParagraph) -> f32 {
    shaped.lines.first().map_or(shaped.width.get(), |line| {
        line.visible_advance.get().max(shaped.width.get())
    })
}

fn fill_solid_rect(surface: &mut Surface<'_>, x: f32, y: f32, w: f32, h: f32, color: Rgba) {
    if let Some(path) = rounded_rect_path(x, y, w, h, 0.0) {
        surface.set_stroke(None);
        surface.set_fill(Some(solid_fill(color)));
        surface.draw_path(&path);
    }
}

fn stroke_rect(
    surface: &mut Surface<'_>,
    rect: F32Rect,
    weight: f32,
    color: Rgba,
    style: StrokeStyle,
) -> Result<(), F10Error> {
    let Some(path) = rounded_rect_path(rect.x, rect.y, rect.w, rect.h, 0.0) else {
        return Ok(());
    };
    let krilla_stroke = make_stroke(BoundStrokeSide {
        weight: positive_pt(weight)?,
        color,
        style,
    })?;
    surface.set_fill(None);
    surface.set_stroke(Some(krilla_stroke));
    surface.draw_path(&path);
    Ok(())
}

fn positive_pt(value: f32) -> Result<Pt, F10Error> {
    Pt::positive("debug_pt", value).map_err(F10Error::InvalidGeometry)
}

fn clamp_range(value: f32, min: f32, max: f32) -> f32 {
    if !value.is_finite() {
        return min;
    }
    if min >= max {
        min
    } else {
        value.clamp(min, max)
    }
}
