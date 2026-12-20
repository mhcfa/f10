//! Unconditional hermetic `TextFill` slot validation, shaping, geometry, and `check_text_fills` audit.
//!
//! Compiled regardless of Cargo feature flags so `CompiledDocument::check_text_fills` and
//! `RasterSession` dynamic `box -> text` rendering share one exact `parley` + `FontSet` layout engine.

use std::num::NonZeroU32;

use serde::{Deserialize, Serialize};

#[cfg(any(feature = "raster", test))]
use crate::compiler::bind::BoundRunStyle;
use crate::compiler::bind::{BoundBox, BoundDocument, BoundNode, BoundText};
use crate::compiler::inspect::{PageSelector, laid_out_box_inner_rect, resolve_page_selector};
use crate::compiler::layout::LaidOutDocument;
#[cfg(any(feature = "raster", test))]
use crate::compiler::layout::{
    align_offset, pt_add_coord, pt_add_non_neg, pt_non_neg_f64, size_non_neg,
};
use crate::diagnostic::Severity;
use crate::error::F10Error;
use crate::fonts::FontSet;
#[cfg(any(feature = "raster", test))]
use crate::geometry::Point;
use crate::geometry::Rect;
use crate::id::NodeId;
use crate::spec::Align;
use crate::text::{
    ParagraphSpec, ShapedParagraph, ShapingRun, ShapingRunStyle, TextShaper, TextWidthConstraint,
    format_missing_glyphs_message,
};

/// Surface sizing policy for dynamic `TextFill` overrides on `box -> text` slots.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TextFillFit {
    #[default]
    Fixed,
    Hug,
}

/// Dynamic plain-text replacement override targeting a `box -> text` slot.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TextFill {
    pub text: String,
    #[serde(default)]
    pub fit: TextFillFit,
}

/// Diagnostic code emitted by `CompiledDocument::check_text_fills`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum TextFillDiagnosticCode {
    MissingGlyph,
    LineLimitExceeded,
    Overflow,
}

/// Single slot-fill cue submitted to `CompiledDocument::check_text_fills`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TextFillCheckEntry {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    pub page: PageSelector,
    pub target: String,
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_lines: Option<NonZeroU32>,
}

/// Request payload for `CompiledDocument::check_text_fills`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TextFillCheckRequest {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_lines: Option<NonZeroU32>,
    pub entries: Vec<TextFillCheckEntry>,
}

/// Structured diagnostic returned by `CompiledDocument::check_text_fills`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TextFillDiagnostic {
    pub code: TextFillDiagnosticCode,
    pub severity: Severity,
    pub entry_index: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub entry_id: Option<String>,
    pub line_count: usize,
    pub message: String,
}

/// Per-entry wrap, overflow, and missing-glyph summary returned by `check_text_fills`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TextFillCheckEntryResult {
    pub entry_index: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub entry_id: Option<String>,
    pub line_count: usize,
    pub overflows_box: bool,
    pub missing_glyph_count: usize,
}

/// Aggregate slot verification report returned by `CompiledDocument::check_text_fills`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TextFillCheckReport {
    pub has_errors: bool,
    pub error_count: usize,
    pub warning_count: usize,
    pub entries: Vec<TextFillCheckEntryResult>,
    pub diagnostics: Vec<TextFillDiagnostic>,
}

/// Complete resolved dynamic `TextFill` layout shared by `RasterSession` painting,
/// `compute_subtree_bounds`, and `EmphasisBox` bounds resolution.
///
/// Strictly `Send + Sync + 'static` (zero `parley` state) so `RasterCaches` can retain it across frames.
#[cfg(any(feature = "raster", test))]
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct LaidOutTextFill {
    pub surface_rect: Option<Rect>,
    pub text_origin: Point,
    pub paragraph: ShapedParagraph,
    pub base_style: BoundRunStyle,
}

struct ShapedTextFillSlot<'a> {
    #[cfg(any(feature = "raster", test))]
    bound_box: &'a BoundBox,
    #[cfg(any(feature = "raster", test))]
    bound_text: &'a BoundText,
    #[cfg(any(feature = "raster", test))]
    outer_rect: Rect,
    inner_rect: Rect,
    paragraph: ShapedParagraph,
    overflows_box: bool,
    #[cfg(not(any(feature = "raster", test)))]
    _marker: std::marker::PhantomData<&'a ()>,
}

/// Resolves `node_id` as a `box -> text` slot, returning `(bound_box, child_node_id, bound_text)`
/// iff `node_id` is a `BoundNode::Box` whose sole child is a `BoundNode::Text`.
pub(crate) fn resolve_bound_text_fill_slot(
    doc: &BoundDocument,
    node_id: NodeId,
) -> Option<(&BoundBox, NodeId, &BoundText)> {
    let bound_node = doc.node(node_id)?;
    let BoundNode::Box(bound_box) = &bound_node.kind else {
        return None;
    };
    let child_id = bound_box.child?;
    let child_node = doc.node(child_id)?;
    let BoundNode::Text(bound_text) = &child_node.kind else {
        return None;
    };
    Some((bound_box, child_id, bound_text))
}

/// Validates WYSIWYG `TextFill` text allowing `\n` (`NewlinePolicy::AllowLineFeed`)
/// and rejecting all other C0/DEL/C1 Unicode control characters with `INVALID_FRAME_STATE`.
pub(crate) fn validate_text_fill_text(text: &str, context: &str) -> Result<(), F10Error> {
    for ch in text.chars() {
        if ch.is_control() && ch != '\n' {
            return Err(F10Error::InvalidFrameState {
                reason: format!(
                    "forbidden control character U+{:04X} in {context}",
                    u32::from(ch)
                ),
            });
        }
    }
    Ok(())
}

fn validate_no_control_chars(value: &str, context: &str) -> Result<(), F10Error> {
    for ch in value.chars() {
        if ch.is_control() {
            return Err(F10Error::InvalidFrameState {
                reason: format!(
                    "forbidden control character U+{:04X} in {context}",
                    u32::from(ch)
                ),
            });
        }
    }
    Ok(())
}

fn shape_text_fill_slot<'a>(
    doc: &'a BoundDocument,
    layout: &LaidOutDocument,
    shaper: &TextShaper<'_>,
    node_id: NodeId,
    text: &str,
) -> Result<ShapedTextFillSlot<'a>, F10Error> {
    let Some((bound_box, _child_id, bound_text)) = resolve_bound_text_fill_slot(doc, node_id)
    else {
        return Err(F10Error::InvalidFrameState {
            reason: format!("node {node_id} is not a `box` whose sole child is a `text` node"),
        });
    };
    let Some(laid_out_box) = layout.node(node_id) else {
        return Err(F10Error::InvalidFrameState {
            reason: format!("missing laid-out geometry for slot node {node_id}"),
        });
    };
    let Some(inner_rect) = laid_out_box_inner_rect(&laid_out_box.kind) else {
        return Err(F10Error::InvalidFrameState {
            reason: format!("layout kind mismatch for box slot node {node_id}"),
        });
    };

    let families: Vec<&str> = doc
        .font_stack(bound_text.base_style.font_stack)
        .map(|stack| {
            stack
                .families
                .iter()
                .map(|family| family.canonical_name.as_str())
                .collect()
        })
        .unwrap_or_default();

    let run_style = ShapingRunStyle {
        families: &families,
        size: bound_text.base_style.size,
        weight: bound_text.base_style.weight,
        italic: bound_text.base_style.italic,
        letter_spacing: bound_text.base_style.letter_spacing,
        tnum: bound_text.base_style.tnum,
        superscript: bound_text.base_style.superscript,
    };
    let runs = [ShapingRun {
        text,
        style: run_style,
        run_index: 0,
        link_index: None,
    }];
    let spec = ParagraphSpec {
        base_style: run_style,
        leading: bound_text.leading,
        align: bound_text.align,
        runs: &runs,
    };

    let inner_w = inner_rect.width();
    let inner_h = inner_rect.height();
    let width_constraint = if bound_box.align == Align::Stretch {
        TextWidthConstraint::Tight(inner_w)
    } else {
        TextWidthConstraint::Loose(inner_w)
    };

    let paragraph = shaper.shape_paragraph(&spec, width_constraint);
    let overflows_box = paragraph.width > inner_w || paragraph.height > inner_h;

    Ok(ShapedTextFillSlot {
        #[cfg(any(feature = "raster", test))]
        bound_box,
        #[cfg(any(feature = "raster", test))]
        bound_text,
        #[cfg(any(feature = "raster", test))]
        outer_rect: laid_out_box.rect,
        inner_rect,
        paragraph,
        overflows_box,
        #[cfg(not(any(feature = "raster", test)))]
        _marker: std::marker::PhantomData,
    })
}

/// Shapes and computes `Fixed` or `Hug` surface and text placement for a validated `box -> text` slot.
#[cfg(any(feature = "raster", test))]
pub(crate) fn layout_text_fill(
    doc: &BoundDocument,
    layout: &LaidOutDocument,
    shaper: &TextShaper<'_>,
    node_id: NodeId,
    fill: &TextFill,
) -> Result<LaidOutTextFill, F10Error> {
    let slot = shape_text_fill_slot(doc, layout, shaper, node_id, &fill.text)?;
    let (stroke_top, _stroke_right, _stroke_bottom, stroke_left) = slot.bound_box.stroke_weights();
    let inset_left = pt_add_non_neg(slot.bound_box.padding.left, stroke_left);
    let inset_top = pt_add_non_neg(slot.bound_box.padding.top, stroke_top);

    let inner_w = slot.inner_rect.width();
    let inner_h = slot.inner_rect.height();
    let alloc_w = if slot.bound_box.align == Align::Stretch {
        inner_w
    } else {
        slot.paragraph.width.min(inner_w)
    };
    let alloc_h = if slot.bound_box.valign == Align::Stretch {
        inner_h
    } else {
        slot.paragraph.height.min(inner_h)
    };

    let (surface_rect, text_origin) = match fill.fit {
        TextFillFit::Fixed => {
            let dx = pt_add_coord(
                inset_left,
                align_offset(slot.bound_box.align, inner_w, alloc_w),
            );
            let dy = pt_add_coord(
                inset_top,
                align_offset(slot.bound_box.valign, inner_h, alloc_h),
            );
            let origin = Point {
                x: pt_add_coord(slot.outer_rect.x(), dx),
                y: pt_add_coord(slot.outer_rect.y(), dy),
            };
            (Some(slot.outer_rect), origin)
        }
        TextFillFit::Hug => {
            if fill.text.is_empty() {
                (None, slot.inner_rect.origin())
            } else {
                let (insets_w_f64, insets_h_f64) = slot.bound_box.insets_f64();
                let outer_w = slot.outer_rect.width();
                let outer_h = slot.outer_rect.height();
                let pill_w = pt_non_neg_f64(f64::from(alloc_w.get()) + insets_w_f64).min(outer_w);
                let pill_h = pt_non_neg_f64(f64::from(alloc_h.get()) + insets_h_f64).min(outer_h);
                let pill_x = pt_add_coord(
                    slot.outer_rect.x(),
                    align_offset(slot.bound_box.align, outer_w, pill_w),
                );
                let pill_y = pt_add_coord(
                    slot.outer_rect.y(),
                    align_offset(slot.bound_box.valign, outer_h, pill_h),
                );
                let pill_rect = Rect::from_origin_size(
                    Point {
                        x: pill_x,
                        y: pill_y,
                    },
                    size_non_neg(pill_w, pill_h),
                );
                let origin = Point {
                    x: pt_add_coord(pill_x, inset_left),
                    y: pt_add_coord(pill_y, inset_top),
                };
                (Some(pill_rect), origin)
            }
        }
    };

    Ok(LaidOutTextFill {
        surface_rect,
        text_origin,
        paragraph: slot.paragraph,
        base_style: slot.bound_text.base_style,
    })
}

/// Audits a batch of dynamic `TextFill` entries against authored `box -> text` slots and the
/// document's hermetic `FontSet` (`--no-default-features` safe).
pub(crate) fn check_text_fills(
    doc: &BoundDocument,
    layout: &LaidOutDocument,
    fonts: &FontSet,
    request: &TextFillCheckRequest,
) -> Result<TextFillCheckReport, F10Error> {
    let shaper = TextShaper::new(fonts);
    let mut entry_results = Vec::with_capacity(request.entries.len());
    let mut diagnostics = Vec::new();
    let mut error_count = 0_usize;
    let mut warning_count = 0_usize;

    for (entry_index, entry) in request.entries.iter().enumerate() {
        if let Some(id) = &entry.id {
            validate_no_control_chars(id, &format!("entries[{entry_index}].id"))?;
        }
        let page_idx = resolve_page_selector(doc, &entry.page)?;
        let Some(bound_page) = doc.pages.get(page_idx) else {
            return Err(F10Error::InvalidFrameState {
                reason: format!("page index {page_idx} out of bounds"),
            });
        };
        let Some(&node_id) = bound_page.node_by_element_id.get(entry.target.as_str()) else {
            return Err(F10Error::InvalidFrameState {
                reason: format!(
                    "entries[{entry_index}]: unknown target `{}` on page {}",
                    entry.target,
                    page_idx + 1
                ),
            });
        };
        if resolve_bound_text_fill_slot(doc, node_id).is_none() {
            return Err(F10Error::InvalidFrameState {
                reason: format!(
                    "entries[{entry_index}]: target `{}` on page {} is not a `box` whose sole child is a `text` node",
                    entry.target,
                    page_idx + 1
                ),
            });
        }
        validate_text_fill_text(&entry.text, &format!("entries[{entry_index}].text"))?;

        let slot = shape_text_fill_slot(doc, layout, &shaper, node_id, &entry.text)?;
        let line_count = slot.paragraph.lines.len();
        let overflows_box = slot.overflows_box;
        let missing_glyph_count = slot.paragraph.missing_glyphs.len();

        entry_results.push(TextFillCheckEntryResult {
            entry_index,
            entry_id: entry.id.clone(),
            line_count,
            overflows_box,
            missing_glyph_count,
        });

        if let Some(msg) = format_missing_glyphs_message(&slot.paragraph.missing_glyphs) {
            error_count += 1;
            diagnostics.push(TextFillDiagnostic {
                code: TextFillDiagnosticCode::MissingGlyph,
                severity: Severity::Error,
                entry_index,
                entry_id: entry.id.clone(),
                line_count,
                message: msg,
            });
        }

        if let Some(max_lines) = entry.max_lines.or(request.max_lines)
            && line_count > max_lines.get() as usize
        {
            warning_count += 1;
            diagnostics.push(TextFillDiagnostic {
                code: TextFillDiagnosticCode::LineLimitExceeded,
                severity: Severity::Warning,
                entry_index,
                entry_id: entry.id.clone(),
                line_count,
                message: format!(
                    "text fill wraps to {line_count} lines, exceeding maxLines ({})",
                    max_lines.get()
                ),
            });
        }

        if overflows_box {
            error_count += 1;
            diagnostics.push(TextFillDiagnostic {
                code: TextFillDiagnosticCode::Overflow,
                severity: Severity::Error,
                entry_index,
                entry_id: entry.id.clone(),
                line_count,
                message: format!(
                    "text fill ({:.1}x{:.1}pt) overflows slot `{}` inner bounds ({:.1}x{:.1}pt)",
                    slot.paragraph.width.get(),
                    slot.paragraph.height.get(),
                    entry.target,
                    slot.inner_rect.width().get(),
                    slot.inner_rect.height().get(),
                ),
            });
        }
    }

    Ok(TextFillCheckReport {
        has_errors: error_count > 0,
        error_count,
        warning_count,
        entries: entry_results,
        diagnostics,
    })
}

#[cfg(test)]
mod tests {
    use std::num::NonZeroU32;

    use serde_json::json;

    use crate::compile;
    use crate::compiler::inspect::PageSelector;
    use crate::compiler::text_fill::{
        TextFill, TextFillCheckEntry, TextFillCheckRequest, TextFillDiagnosticCode, TextFillFit,
        layout_text_fill,
    };
    use crate::diagnostic::Severity;
    use crate::error::ErrorCode;
    use crate::fonts::FontSet;
    use crate::images::ImageAssets;
    use crate::text::TextShaper;

    fn latin_fonts() -> FontSet {
        let mut fonts = FontSet::new();
        for bundled in f10_fonts::DEFAULT_LATIN_FONTS {
            fonts.register(bundled.bytes).unwrap();
        }
        fonts
    }

    fn base_themes() -> serde_json::Value {
        json!({
            "light": {
                "colors": { "ink": "#111827", "bg": "#ffffff", "bar": "#111827", "onDark": "#f9fafb" },
                "fonts": { "sans": ["Instrument Sans"] },
                "textStyles": {
                    "caption": {
                        "fontRole": "sans",
                        "size": 12.0,
                        "weight": 500,
                        "leading": 16.0,
                        "color": "onDark"
                    }
                },
                "tableStyles": {}
            }
        })
    }

    fn slot_doc_spec() -> serde_json::Value {
        json!({
            "defaultPageSize": { "width": 400.0, "height": 200.0 },
            "themes": base_themes(),
            "defaultTheme": "light",
            "pages": [{
                "type": "page",
                "id": "p1",
                "root": {
                    "type": "stack",
                    "children": [
                        {
                            "node": {
                                "type": "box",
                                "id": "slot-bar",
                                "width": 200.0,
                                "height": 52.0,
                                "padding": { "top": 10.0, "right": 12.0, "bottom": 10.0, "left": 12.0 },
                                "align": "center",
                                "valign": "end",
                                "fill": { "type": "solid", "color": "bar" },
                                "child": {
                                    "type": "text",
                                    "id": "slot-bar-text",
                                    "textStyle": "caption",
                                    "align": "center",
                                    "runs": [{ "type": "text", "text": "" }]
                                }
                            }
                        },
                        {
                            "node": {
                                "type": "box",
                                "id": "empty-box",
                                "width": 100.0,
                                "height": 20.0
                            }
                        },
                        {
                            "node": {
                                "type": "box",
                                "id": "stack-box",
                                "width": 100.0,
                                "height": 30.0,
                                "child": {
                                    "type": "stack",
                                    "children": []
                                }
                            }
                        },
                        {
                            "node": {
                                "type": "text",
                                "id": "leaf-text",
                                "textStyle": "caption",
                                "runs": [{ "type": "text", "text": "leaf" }]
                            }
                        }
                    ]
                }
            }]
        })
    }

    #[test]
    fn check_text_fills_reports_missing_glyph_overflow_and_line_limit_unconditionally() {
        let fonts = latin_fonts();
        let images = ImageAssets::new();
        let compiled = compile(&slot_doc_spec().to_string(), &fonts, &images).unwrap();

        let p1 = PageSelector::Number(NonZeroU32::new(1).unwrap());
        let report = compiled
            .check_text_fills(&TextFillCheckRequest {
                max_lines: NonZeroU32::new(1),
                entries: vec![
                    TextFillCheckEntry {
                        id: Some("ok".to_owned()),
                        page: p1.clone(),
                        target: "slot-bar".to_owned(),
                        text: "Short cue.".to_owned(),
                        max_lines: None,
                    },
                    TextFillCheckEntry {
                        id: Some("two-lines-fits".to_owned()),
                        page: p1.clone(),
                        target: "slot-bar".to_owned(),
                        text: "Line one\nLine two".to_owned(),
                        max_lines: None,
                    },
                    TextFillCheckEntry {
                        id: Some("overflow".to_owned()),
                        page: p1.clone(),
                        target: "slot-bar".to_owned(),
                        text: "Line 1\nLine 2\nLine 3".to_owned(),
                        max_lines: NonZeroU32::new(3),
                    },
                    TextFillCheckEntry {
                        id: Some("missing-glyph".to_owned()),
                        page: p1.clone(),
                        target: "slot-bar".to_owned(),
                        text: "\u{4E2D}\u{6587}".to_owned(),
                        max_lines: None,
                    },
                ],
            })
            .unwrap();

        assert!(report.has_errors);
        assert_eq!(report.error_count, 2);
        assert_eq!(report.warning_count, 1);
        assert_eq!(report.entries.len(), 4);

        assert_eq!(report.entries[0].line_count, 1);
        assert!(!report.entries[0].overflows_box);
        assert_eq!(report.entries[0].missing_glyph_count, 0);

        // Two lines (32pt) fits inside 52 - 20 = 32pt inner height, exceeding maxLines=1 warning only.
        assert_eq!(report.entries[1].line_count, 2);
        assert!(!report.entries[1].overflows_box);
        assert!(report.diagnostics.iter().any(|d| {
            d.entry_index == 1
                && d.code == TextFillDiagnosticCode::LineLimitExceeded
                && d.severity == Severity::Warning
        }));

        // Three lines (48pt) > 32pt inner height -> Overflow Error, while entry maxLines=3 suppresses LineLimitExceeded.
        assert_eq!(report.entries[2].line_count, 3);
        assert!(report.entries[2].overflows_box);
        assert!(report.diagnostics.iter().any(|d| {
            d.entry_index == 2
                && d.code == TextFillDiagnosticCode::Overflow
                && d.severity == Severity::Error
        }));
        assert!(!report.diagnostics.iter().any(|d| {
            d.entry_index == 2 && d.code == TextFillDiagnosticCode::LineLimitExceeded
        }));

        assert_eq!(report.entries[3].missing_glyph_count, 2);
        assert!(report.diagnostics.iter().any(|d| {
            d.entry_index == 3
                && d.code == TextFillDiagnosticCode::MissingGlyph
                && d.severity == Severity::Error
        }));

        // max_lines: None disables line-limit warnings while still checking overflow & glyphs.
        let no_limit = compiled
            .check_text_fills(&TextFillCheckRequest {
                max_lines: None,
                entries: vec![TextFillCheckEntry {
                    id: None,
                    page: PageSelector::Id("p1".to_owned()),
                    target: "slot-bar".to_owned(),
                    text: "Line one\nLine two".to_owned(),
                    max_lines: None,
                }],
            })
            .unwrap();
        assert!(!no_limit.has_errors);
        assert_eq!(no_limit.warning_count, 0);
        assert!(no_limit.diagnostics.is_empty());
    }

    #[test]
    fn check_text_fills_validates_targets_pages_and_control_characters() {
        let fonts = latin_fonts();
        let images = ImageAssets::new();
        let compiled = compile(&slot_doc_spec().to_string(), &fonts, &images).unwrap();
        let p1 = PageSelector::Number(NonZeroU32::new(1).unwrap());

        for bad_target in ["empty-box", "stack-box", "leaf-text", "missing-id"] {
            let err = compiled
                .check_text_fills(&TextFillCheckRequest {
                    max_lines: None,
                    entries: vec![TextFillCheckEntry {
                        id: None,
                        page: p1.clone(),
                        target: bad_target.to_owned(),
                        text: "Hello".to_owned(),
                        max_lines: None,
                    }],
                })
                .unwrap_err();
            assert_eq!(
                err.code(),
                ErrorCode::InvalidFrameState,
                "bad target `{bad_target}` must fail with INVALID_FRAME_STATE"
            );
        }

        let bad_ctrl = compiled
            .check_text_fills(&TextFillCheckRequest {
                max_lines: None,
                entries: vec![TextFillCheckEntry {
                    id: None,
                    page: p1.clone(),
                    target: "slot-bar".to_owned(),
                    text: "bad\u{0007}bell".to_owned(),
                    max_lines: None,
                }],
            })
            .unwrap_err();
        assert_eq!(bad_ctrl.code(), ErrorCode::InvalidFrameState);

        let bad_id_ctrl = compiled
            .check_text_fills(&TextFillCheckRequest {
                max_lines: None,
                entries: vec![TextFillCheckEntry {
                    id: Some("bad\nid".to_owned()),
                    page: p1,
                    target: "slot-bar".to_owned(),
                    text: "ok".to_owned(),
                    max_lines: None,
                }],
            })
            .unwrap_err();
        assert_eq!(bad_id_ctrl.code(), ErrorCode::InvalidFrameState);

        let bad_page = compiled
            .check_text_fills(&TextFillCheckRequest {
                max_lines: None,
                entries: vec![TextFillCheckEntry {
                    id: None,
                    page: PageSelector::Id("no-such-page".to_owned()),
                    target: "slot-bar".to_owned(),
                    text: "ok".to_owned(),
                    max_lines: None,
                }],
            })
            .unwrap_err();
        assert_eq!(bad_page.code(), ErrorCode::InvalidPageSelector);
    }

    #[test]
    fn layout_text_fill_hug_geometry_collapses_empty_and_anchors_non_empty() {
        let fonts = latin_fonts();
        let images = ImageAssets::new();
        let compiled = compile(&slot_doc_spec().to_string(), &fonts, &images).unwrap();
        let slot_id = *compiled.doc().pages[0]
            .node_by_element_id
            .get("slot-bar")
            .unwrap();
        let shaper = TextShaper::new(&fonts);

        let empty_hug = layout_text_fill(
            compiled.doc(),
            compiled.layout(),
            &shaper,
            slot_id,
            &TextFill {
                text: String::new(),
                fit: TextFillFit::Hug,
            },
        )
        .unwrap();
        assert_eq!(empty_hug.surface_rect, None);

        let one_line = layout_text_fill(
            compiled.doc(),
            compiled.layout(),
            &shaper,
            slot_id,
            &TextFill {
                text: "Hi".to_owned(),
                fit: TextFillFit::Hug,
            },
        )
        .unwrap();
        let two_lines = layout_text_fill(
            compiled.doc(),
            compiled.layout(),
            &shaper,
            slot_id,
            &TextFill {
                text: "Hi\nThere".to_owned(),
                fit: TextFillFit::Hug,
            },
        )
        .unwrap();
        let r1 = one_line.surface_rect.unwrap();
        let r2 = two_lines.surface_rect.unwrap();
        assert!(r1.width() < compiled.layout().node(slot_id).unwrap().rect.width());
        assert!(r2.height() > r1.height());
        assert_eq!(
            (r1.y().get() + r1.height().get()).round(),
            (r2.y().get() + r2.height().get()).round()
        );
        assert_eq!(one_line.text_origin.x.get(), r1.x().get() + 12.0);
        assert_eq!(one_line.text_origin.y.get(), r1.y().get() + 10.0);
    }
}
