//! Exhaustive Pass 3 layout solver tests covering Scenarios 2–7.

use std::num::NonZeroU32;

use f10_fonts::DEFAULT_LATIN_FONTS;
use serde_json::{Value, json};

use crate::compiler::bind::{BoundDocument, BoundNode, bind_document};
use crate::compiler::ingest::ingest_json;
use crate::compiler::layout::{
    AxisConstraint, LaidOutNode, LaidOutNodeKind, LayoutOutput, layout_document,
};
use crate::diagnostic::{Diagnostic, DiagnosticCode, Severity, sort_diagnostics};
use crate::fonts::FontSet;
use crate::geometry::{Pt, Rect, Size};
use crate::id::NodeId;

fn default_latin_fonts() -> FontSet {
    let mut font_set = FontSet::new();
    for bundled in DEFAULT_LATIN_FONTS {
        font_set.register(bundled.bytes).unwrap();
    }
    font_set
}

fn pt(value: f32) -> Pt {
    Pt::new("test", value).unwrap()
}

fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::new(pt(x), pt(y), pt(w), pt(h)).unwrap()
}

fn size(w: f32, h: f32) -> Size {
    Size::new(pt(w), pt(h)).unwrap()
}

fn base_doc(default_w: f32, default_h: f32, pages: Value) -> Value {
    json!({
        "defaultPageSize": { "width": default_w, "height": default_h },
        "themes": {
            "light": {
                "colors": {
                    "bg": "#ffffff",
                    "ink": "#111827",
                    "accent": "#2563eb",
                    "border": "#d1d5db"
                },
                "fonts": {
                    "sans": ["Instrument Sans"],
                    "mono": ["IBM Plex Mono"]
                },
                "textStyles": {
                    "body": {
                        "fontRole": "sans",
                        "size": 10.0,
                        "weight": 400,
                        "leading": 14.0,
                        "color": "ink"
                    },
                    "mono": {
                        "fontRole": "mono",
                        "size": 10.0,
                        "weight": 400,
                        "leading": 12.0,
                        "color": "ink"
                    }
                }
            }
        },
        "defaultTheme": "light",
        "pages": pages
    })
}

fn bind_value(value: &Value, fonts: &FontSet) -> BoundDocument {
    let raw = serde_json::to_string(value).unwrap();
    let validated = ingest_json(&raw).unwrap();
    bind_document(&validated, fonts).unwrap()
}

fn layout_value(value: &Value, fonts: &FontSet) -> (BoundDocument, LayoutOutput) {
    let bound = bind_value(value, fonts);
    let output = layout_document(&bound, fonts);
    assert_arena_invariants(&bound, &output);
    (bound, output)
}

fn node_by_label<'a>(
    bound: &BoundDocument,
    output: &'a LayoutOutput,
    label: &str,
) -> &'a LaidOutNode {
    let found = bound
        .nodes()
        .iter()
        .find(|n| n.label.as_deref() == Some(label))
        .unwrap_or_else(|| panic!("missing node with label {label:?}"));
    output
        .layout
        .node(found.id)
        .unwrap_or_else(|| panic!("missing laid out node for label {label:?}"))
}

fn inner_rect_of(node: &LaidOutNode) -> Rect {
    match &node.kind {
        LaidOutNodeKind::Box { inner_rect } => *inner_rect,
        other => panic!("expected Box node {}, got {other:?}", node.id),
    }
}

fn assert_no_neg_zero_pt(val: Pt) {
    assert!(val.get().is_finite());
    assert_ne!(val.get().to_bits(), (-0.0_f32).to_bits());
}

fn assert_arena_invariants(bound: &BoundDocument, output: &LayoutOutput) {
    assert_eq!(output.layout.pages.len(), bound.pages.len());
    assert_eq!(output.layout.node_count(), bound.node_count());
    assert_eq!(output.layout.nodes().len(), bound.node_count());

    for (idx, bound_node) in bound.nodes().iter().enumerate() {
        let id = NodeId::new(u32::try_from(idx).unwrap());
        let laid_out = output.layout.node(id).unwrap();
        assert_eq!(laid_out.id, bound_node.id);
        assert_no_neg_zero_pt(laid_out.rect.x());
        assert_no_neg_zero_pt(laid_out.rect.y());
        assert_no_neg_zero_pt(laid_out.rect.width());
        assert_no_neg_zero_pt(laid_out.rect.height());
        assert_no_neg_zero_pt(laid_out.content_size.width());
        assert_no_neg_zero_pt(laid_out.content_size.height());
        match &bound_node.kind {
            BoundNode::Box(_) => {
                let LaidOutNodeKind::Box { inner_rect } = laid_out.kind else {
                    panic!(
                        "node {} kind mismatch: expected Box, got {:?}",
                        bound_node.id, laid_out.kind
                    );
                };
                assert_no_neg_zero_pt(inner_rect.x());
                assert_no_neg_zero_pt(inner_rect.y());
                assert_no_neg_zero_pt(inner_rect.width());
                assert_no_neg_zero_pt(inner_rect.height());
            }
            BoundNode::Stack(_) => assert!(
                matches!(laid_out.kind, LaidOutNodeKind::Stack),
                "node {} kind mismatch: expected Stack, got {:?}",
                bound_node.id,
                laid_out.kind
            ),
            BoundNode::Row(_) => assert!(
                matches!(laid_out.kind, LaidOutNodeKind::Row),
                "node {} kind mismatch: expected Row, got {:?}",
                bound_node.id,
                laid_out.kind
            ),
            BoundNode::Text(_) => assert!(
                matches!(laid_out.kind, LaidOutNodeKind::Text(_)),
                "node {} kind mismatch: expected Text, got {:?}",
                bound_node.id,
                laid_out.kind
            ),
            BoundNode::Rule(_) => assert!(
                matches!(laid_out.kind, LaidOutNodeKind::Rule),
                "node {} kind mismatch: expected Rule, got {:?}",
                bound_node.id,
                laid_out.kind
            ),
        }
    }

    let mut resorted = output.diagnostics.clone();
    sort_diagnostics(&mut resorted);
    assert_eq!(output.diagnostics, resorted);
}

fn assert_rect_approx(actual: Rect, expected: Rect) {
    let eps = 1e-4;
    assert!(
        (actual.x().get() - expected.x().get()).abs() < eps
            && (actual.y().get() - expected.y().get()).abs() < eps
            && (actual.width().get() - expected.width().get()).abs() < eps
            && (actual.height().get() - expected.height().get()).abs() < eps,
        "rect mismatch:\n  actual:   {actual:?}\n  expected: {expected:?}"
    );
}

#[test]
fn axis_constraint_helpers_preserve_core_law_3_semantics() {
    assert_eq!(
        AxisConstraint::Tight(pt(100.0)).max_bound(),
        Some(pt(100.0))
    );
    assert_eq!(
        AxisConstraint::Loose(pt(100.0)).max_bound(),
        Some(pt(100.0))
    );
    assert_eq!(AxisConstraint::Unbounded.max_bound(), None);

    assert_eq!(
        AxisConstraint::Tight(pt(200.0)).cap_max(pt(120.0)),
        AxisConstraint::Tight(pt(120.0))
    );
    assert_eq!(
        AxisConstraint::Tight(pt(80.0)).cap_max(pt(120.0)),
        AxisConstraint::Tight(pt(80.0))
    );
    assert_eq!(
        AxisConstraint::Loose(pt(200.0)).cap_max(pt(120.0)),
        AxisConstraint::Loose(pt(120.0))
    );
    assert_eq!(
        AxisConstraint::Unbounded.cap_max(pt(120.0)),
        AxisConstraint::Loose(pt(120.0))
    );
}

// ---------------------------------------------------------------------------
// Scenario 2: Page root layout, empty pages, and multi-page spatial isolation
// ---------------------------------------------------------------------------

#[test]
fn scenario_2_page_root_empty_pages_determinism_and_spatial_isolation() {
    let fonts = default_latin_fonts();

    let make_doc = |page4_height: f32| {
        base_doc(
            792.0,
            612.0,
            json!([
                {
                    "type": "page",
                    "id": "p-empty"
                },
                {
                    "type": "page",
                    "id": "p-full-bleed",
                    "root": {
                        "type": "box",
                        "label": "full-bleed-root",
                        "padding": { "top": 20.0, "right": 30.0, "bottom": 40.0, "left": 50.0 },
                        "align": "stretch",
                        "valign": "start",
                        "child": {
                            "type": "text",
                            "label": "p2-title",
                            "textStyle": "body",
                            "runs": [{ "type": "text", "text": "Full bleed page" }]
                        }
                    }
                },
                {
                    "type": "page",
                    "id": "p-explicit",
                    "size": { "width": 612.0, "height": 792.0 },
                    "root": {
                        "type": "box",
                        "label": "explicit-root",
                        "width": 400.0,
                        "height": 300.0
                    }
                },
                {
                    "type": "page",
                    "id": "p-overflow",
                    "root": {
                        "type": "box",
                        "label": "overflow-root",
                        "width": 200.0,
                        "height": page4_height
                    }
                }
            ]),
        )
    };

    let bound_a = bind_value(&make_doc(700.0), &fonts);
    let out_a1 = layout_document(&bound_a, &fonts);
    let out_a2 = layout_document(&bound_a, &fonts);
    assert_arena_invariants(&bound_a, &out_a1);

    // Bit-for-bit determinism across repeated runs.
    assert_eq!(out_a1, out_a2);

    // 1:1 LaidOutPage entries.
    assert_eq!(out_a1.layout.pages.len(), 4);
    assert_eq!(out_a1.layout.pages[0].page_index, 0);
    assert_eq!(out_a1.layout.pages[0].size, size(792.0, 612.0));
    assert_eq!(out_a1.layout.pages[0].root, None);

    assert_eq!(out_a1.layout.pages[1].page_index, 1);
    assert_eq!(out_a1.layout.pages[1].size, size(792.0, 612.0));
    assert!(out_a1.layout.pages[1].root.is_some());

    assert_eq!(out_a1.layout.pages[2].page_index, 2);
    assert_eq!(out_a1.layout.pages[2].size, size(612.0, 792.0));
    assert!(out_a1.layout.pages[2].root.is_some());

    // Page 2: full-bleed box fills 792x612, inner_rect inset by padding, stretched text gets inner width 712.
    let p2_root = node_by_label(&bound_a, &out_a1, "full-bleed-root");
    assert_eq!(p2_root.rect, rect(0.0, 0.0, 792.0, 612.0));
    assert_eq!(inner_rect_of(p2_root), rect(50.0, 20.0, 712.0, 552.0));
    let p2_title = node_by_label(&bound_a, &out_a1, "p2-title");
    assert_eq!(p2_title.rect, rect(50.0, 20.0, 712.0, 14.0));

    // Page 3: explicit 400x300 box stays 400x300 at (0, 0) on 612x792 page.
    let p3_root = node_by_label(&bound_a, &out_a1, "explicit-root");
    assert_eq!(p3_root.rect, rect(0.0, 0.0, 400.0, 300.0));
    assert_eq!(inner_rect_of(p3_root), rect(0.0, 0.0, 400.0, 300.0));
    assert_eq!(p3_root.content_size, size(400.0, 300.0));

    // Page 4: height 700 overflows 612 by +88.0pt.
    assert_eq!(out_a1.diagnostics.len(), 1);
    let p4_diag = &out_a1.diagnostics[0];
    assert_eq!(p4_diag.code, DiagnosticCode::Overflow);
    assert_eq!(p4_diag.severity, Severity::Error);
    assert_eq!(p4_diag.page, NonZeroU32::new(4));
    assert_eq!(p4_diag.page_id.as_deref(), Some("p-overflow"));
    assert_eq!(p4_diag.label.as_deref(), Some("overflow-root"));
    assert_eq!(p4_diag.message, "vertical overflow by +88.0pt");

    // Mutate page 4 to 800pt (changing its overflow to +188.0pt): pages 1–3 must be bit-for-bit identical.
    let (bound_b, out_b) = layout_value(&make_doc(800.0), &fonts);
    assert_eq!(out_b.diagnostics.len(), 1);
    assert_eq!(
        out_b.diagnostics[0].message,
        "vertical overflow by +188.0pt"
    );

    for page_idx in 0..3 {
        assert_eq!(out_a1.layout.pages[page_idx], out_b.layout.pages[page_idx]);
    }
    for label in ["full-bleed-root", "p2-title", "explicit-root"] {
        assert_eq!(
            node_by_label(&bound_a, &out_a1, label),
            node_by_label(&bound_b, &out_b, label)
        );
    }
    let p1_to_3_diags_a: Vec<&Diagnostic> = out_a1
        .diagnostics
        .iter()
        .filter(|d| d.page.is_some_and(|p| p.get() <= 3))
        .collect();
    let p1_to_3_diags_b: Vec<&Diagnostic> = out_b
        .diagnostics
        .iter()
        .filter(|d| d.page.is_some_and(|p| p.get() <= 3))
        .collect();
    assert_eq!(p1_to_3_diags_a, p1_to_3_diags_b);
    assert!(p1_to_3_diags_a.is_empty());
}

// ---------------------------------------------------------------------------
// Scenario 3: box border-box sizing, insets, maxWidth, align/valign, aspect
// ---------------------------------------------------------------------------

#[test]
fn scenario_3_box_border_box_insets_max_width_align_and_aspect() {
    let fonts = default_latin_fonts();

    // (a) Uniform + PerSide strokes combined with padding; (b) insets > width & height;
    // (c) maxWidth capping Tight, Loose, and Unbounded; (d) align/valign inside inner_rect.
    let doc = base_doc(
        500.0,
        500.0,
        json!([
            {
                "type": "page",
                "id": "p-box-core",
                "root": {
                    "type": "stack",
                    "align": "start",
                    "children": [
                        {
                            "node": {
                                "type": "box",
                                "label": "uniform-stroke-box",
                                "width": 120.0,
                                "height": 80.0,
                                "padding": { "top": 5.0, "right": 6.0, "bottom": 7.0, "left": 8.0 },
                                "stroke": {
                                    "top": { "weight": 2.0, "color": "border" },
                                    "right": { "weight": 2.0, "color": "border" },
                                    "bottom": { "weight": 2.0, "color": "border" },
                                    "left": { "weight": 2.0, "color": "border" }
                                },
                                "align": "center",
                                "valign": "end",
                                "child": {
                                    "type": "box",
                                    "label": "uniform-child",
                                    "width": 40.0,
                                    "height": 20.0
                                }
                            }
                        },
                        {
                            "node": {
                                "type": "box",
                                "label": "perside-stroke-box",
                                "width": 100.0,
                                "height": 60.0,
                                "padding": { "top": 4.0, "right": 5.0, "bottom": 6.0, "left": 7.0 },
                                "stroke": {
                                    "top": { "weight": 3.0, "color": "border" },
                                    "left": { "weight": 1.0, "color": "border" }
                                },
                                "align": "stretch",
                                "valign": "stretch",
                                "child": {
                                    "type": "box",
                                    "label": "perside-stretched-child"
                                }
                            }
                        },
                        {
                            "node": {
                                "type": "box",
                                "label": "insets-overflow-box",
                                "width": 20.0,
                                "height": 15.0,
                                "padding": { "top": 10.0, "right": 12.0, "bottom": 10.0, "left": 12.0 },
                                "stroke": {
                                    "left": { "weight": 2.0, "color": "border" },
                                    "right": { "weight": 2.0, "color": "border" }
                                },
                                "child": {
                                    "type": "box",
                                    "label": "insets-overflow-child"
                                }
                            }
                        },
                        {
                            "node": {
                                "type": "box",
                                "label": "loose-shrink-stretch-box",
                                "padding": { "top": 4.0, "right": 4.0, "bottom": 4.0, "left": 4.0 },
                                "align": "stretch",
                                "valign": "stretch",
                                "child": {
                                    "type": "box",
                                    "label": "loose-shrink-child",
                                    "width": 30.0,
                                    "height": 10.0
                                }
                            }
                        }
                    ]
                }
            },
            {
                "type": "page",
                "id": "p-maxwidth",
                "root": {
                    "type": "stack",
                    "align": "stretch",
                    "children": [
                        {
                            "node": {
                                "type": "box",
                                "label": "mw-tight-capped",
                                "maxWidth": 150.0,
                                "height": 20.0
                            }
                        },
                        {
                            "node": {
                                "type": "box",
                                "label": "mw-tight-uncapped",
                                "maxWidth": 800.0,
                                "height": 20.0
                            }
                        },
                        {
                            "node": {
                                "type": "box",
                                "label": "mw-loose-parent",
                                "align": "center",
                                "height": 40.0,
                                "child": {
                                    "type": "box",
                                    "label": "mw-loose-capped",
                                    "maxWidth": 100.0,
                                    "child": {
                                        "type": "box",
                                        "label": "mw-loose-inner",
                                        "width": 60.0,
                                        "height": 20.0
                                    }
                                }
                            }
                        },
                        {
                            "node": {
                                "type": "row",
                                "children": [
                                    {
                                        "node": {
                                            "type": "box",
                                            "label": "mw-unbounded-capped",
                                            "maxWidth": 40.0,
                                            "child": {
                                                "type": "text",
                                                "label": "mw-unbounded-text",
                                                "textStyle": "mono",
                                                "runs": [{ "type": "text", "text": "alpha beta gamma" }]
                                            }
                                        }
                                    }
                                ]
                            }
                        }
                    ]
                }
            },
            {
                "type": "page",
                "id": "p-aspect",
                "root": {
                    "type": "stack",
                    "align": "start",
                    "children": [
                        {
                            "node": {
                                "type": "box",
                                "label": "aspect-from-width",
                                "width": 160.0,
                                "aspect": 2.0
                            }
                        },
                        {
                            "node": {
                                "type": "box",
                                "label": "aspect-from-height",
                                "height": 50.0,
                                "aspect": 2.0,
                                "maxWidth": 80.0
                            }
                        },
                        {
                            "node": {
                                "type": "box",
                                "label": "aspect-inscribed-parent-w",
                                "width": 200.0,
                                "height": 120.0,
                                "align": "center",
                                "valign": "center",
                                "child": {
                                    "type": "box",
                                    "label": "aspect-inscribed-wide",
                                    "aspect": 2.0
                                }
                            }
                        },
                        {
                            "node": {
                                "type": "box",
                                "label": "aspect-inscribed-parent-h",
                                "width": 200.0,
                                "height": 60.0,
                                "align": "end",
                                "valign": "center",
                                "child": {
                                    "type": "box",
                                    "label": "aspect-inscribed-tall",
                                    "aspect": 2.0
                                }
                            }
                        },
                        {
                            "node": {
                                "type": "box",
                                "label": "aspect-one-axis-w",
                                "width": 120.0,
                                "child": {
                                    "type": "box",
                                    "label": "aspect-derived-h-from-bound",
                                    "aspect": 3.0
                                }
                            }
                        },
                        {
                            "node": {
                                "type": "row",
                                "children": [
                                    {
                                        "node": {
                                            "type": "box",
                                            "label": "aspect-one-axis-h",
                                            "height": 40.0,
                                            "child": {
                                                "type": "box",
                                                "label": "aspect-derived-w-from-bound",
                                                "aspect": 2.5
                                            }
                                        }
                                    },
                                    {
                                        "node": {
                                            "type": "box",
                                            "label": "aspect-unbounded-both",
                                            "aspect": 2.0,
                                            "child": {
                                                "type": "box",
                                                "label": "aspect-unbounded-child",
                                                "width": 30.0,
                                                "height": 15.0
                                            }
                                        }
                                    }
                                ]
                            }
                        }
                    ]
                }
            }
        ]),
    );

    let (bound, out) = layout_value(&doc, &fonts);

    // (a) Uniform stroke: insets L=10, R=8, T=7, B=9 -> inner_w=102, inner_h=64.
    // Child 40x20 centered horizontally (+31) and bottom-aligned vertically (+44).
    let uniform = node_by_label(&bound, &out, "uniform-stroke-box");
    assert_eq!(uniform.rect, rect(0.0, 0.0, 120.0, 80.0));
    assert_eq!(inner_rect_of(uniform), rect(10.0, 7.0, 102.0, 64.0));
    let uniform_child = node_by_label(&bound, &out, "uniform-child");
    assert_eq!(uniform_child.rect, rect(41.0, 51.0, 40.0, 20.0));

    // PerSide stroke: insets L=8, R=5, T=7, B=6 -> inner_w=87, inner_h=47.
    let perside = node_by_label(&bound, &out, "perside-stroke-box");
    assert_eq!(perside.rect, rect(0.0, 80.0, 100.0, 60.0));
    assert_eq!(inner_rect_of(perside), rect(8.0, 87.0, 87.0, 47.0));
    let perside_child = node_by_label(&bound, &out, "perside-stretched-child");
    assert_eq!(perside_child.rect, rect(8.0, 87.0, 87.0, 47.0));

    // (b) Insets > width (28 > 20, +8.0pt) and > height (20 > 15, +5.0pt): inner clamped to 0x0.
    let inset_ov = node_by_label(&bound, &out, "insets-overflow-box");
    assert_eq!(inset_ov.rect, rect(0.0, 140.0, 20.0, 15.0));
    assert_eq!(inner_rect_of(inset_ov), rect(14.0, 150.0, 0.0, 0.0));
    assert_eq!(inset_ov.content_size, size(28.0, 20.0));
    let inset_child = node_by_label(&bound, &out, "insets-overflow-child");
    assert_eq!(inset_child.rect, rect(14.0, 150.0, 0.0, 0.0));

    // Shrink-wrapping box with align/valign: stretch under Loose does NOT expand to parent 500pt.
    let loose_shrink = node_by_label(&bound, &out, "loose-shrink-stretch-box");
    assert_eq!(loose_shrink.rect, rect(0.0, 155.0, 38.0, 18.0));
    assert_eq!(inner_rect_of(loose_shrink), rect(4.0, 159.0, 30.0, 10.0));

    // (c) maxWidth capping Tight(500), Loose(500), and Unbounded.
    assert_eq!(
        node_by_label(&bound, &out, "mw-tight-capped").rect,
        rect(0.0, 0.0, 150.0, 20.0)
    );
    assert_eq!(
        node_by_label(&bound, &out, "mw-tight-uncapped").rect,
        rect(0.0, 20.0, 500.0, 20.0)
    );
    // Centered inside 500pt parent: child shrink-wraps to 60pt (< maxWidth 100), centered at x=220.
    assert_eq!(
        node_by_label(&bound, &out, "mw-loose-capped").rect,
        rect(220.0, 40.0, 60.0, 20.0)
    );
    // Unbounded parent capped to Loose(40): mono text wraps within 40pt across multiple lines.
    let mw_unbounded = node_by_label(&bound, &out, "mw-unbounded-capped");
    assert!(mw_unbounded.rect.width() <= pt(40.0));
    assert!(mw_unbounded.rect.height() >= pt(24.0));

    // (e) Aspect ratios:
    // explicit width 160, aspect 2.0 -> 160x80.
    assert_eq!(
        node_by_label(&bound, &out, "aspect-from-width").rect,
        rect(0.0, 0.0, 160.0, 80.0)
    );
    // explicit height 50, aspect 2.0 -> derived width 100 > maxWidth 80 (emits +20.0pt horizontal OVERFLOW).
    assert_eq!(
        node_by_label(&bound, &out, "aspect-from-height").rect,
        rect(0.0, 80.0, 100.0, 50.0)
    );
    // Inscribed inside 200x120 (width-limited: 200/2 = 100 <= 120), centered vertically -> y offset +10.
    assert_eq!(
        node_by_label(&bound, &out, "aspect-inscribed-wide").rect,
        rect(0.0, 140.0, 200.0, 100.0)
    );
    // Inscribed inside 200x60 (height-limited: 60*2 = 120 <= 200), right-aligned -> x offset +80.
    assert_eq!(
        node_by_label(&bound, &out, "aspect-inscribed-tall").rect,
        rect(80.0, 250.0, 120.0, 60.0)
    );
    // One axis bounded (width=120, height=Unbounded) -> 120x40.
    assert_eq!(
        node_by_label(&bound, &out, "aspect-derived-h-from-bound").rect,
        rect(0.0, 310.0, 120.0, 40.0)
    );
    // One axis bounded (width=Unbounded, height=40) -> 100x40.
    assert_eq!(
        node_by_label(&bound, &out, "aspect-derived-w-from-bound").rect,
        rect(0.0, 350.0, 100.0, 40.0)
    );
    // Both axes unbounded -> UNBOUNDED_SIZE and recovers by shrink-wrapping child 30x15.
    assert_eq!(
        node_by_label(&bound, &out, "aspect-unbounded-both").rect,
        rect(100.0, 350.0, 30.0, 15.0)
    );

    // Exact diagnostics check across all 3 pages.
    let messages: Vec<(Option<&str>, DiagnosticCode, &str)> = out
        .diagnostics
        .iter()
        .map(|d| (d.label.as_deref(), d.code, d.message.as_str()))
        .collect();
    assert_eq!(
        messages,
        vec![
            (
                Some("insets-overflow-box"),
                DiagnosticCode::Overflow,
                "horizontal overflow by +8.0pt"
            ),
            (
                Some("insets-overflow-box"),
                DiagnosticCode::Overflow,
                "vertical overflow by +5.0pt"
            ),
            (
                Some("aspect-from-height"),
                DiagnosticCode::Overflow,
                "horizontal overflow by +20.0pt"
            ),
            (
                Some("aspect-unbounded-both"),
                DiagnosticCode::UnboundedSize,
                "unbounded both axis on box: aspect requires at least one bounded axis"
            ),
        ]
    );
}

// ---------------------------------------------------------------------------
// Scenario 4: stack & row auto/flex, gap, justify, Core Law 4 stretch
// ---------------------------------------------------------------------------

#[test]
fn scenario_4_stack_and_row_auto_flex_gap_justify_and_core_law_4_stretch() {
    let fonts = default_latin_fonts();

    let doc = base_doc(
        400.0,
        300.0,
        json!([
            {
                "type": "page",
                "id": "p-flex-and-stretch",
                "root": {
                    "type": "stack",
                    "label": "main-stack",
                    "gap": 10.0,
                    "align": "stretch",
                    "children": [
                        {
                            "size": { "type": "auto" },
                            "node": {
                                "type": "box",
                                "label": "auto-header",
                                "height": 40.0
                            }
                        },
                        {
                            "size": { "type": "flex", "weight": 1.0 },
                            "node": {
                                "type": "row",
                                "label": "flex-row",
                                "gap": 10.0,
                                "valign": "stretch",
                                "children": [
                                    {
                                        "size": { "type": "auto" },
                                        "node": {
                                            "type": "box",
                                            "label": "row-auto",
                                            "width": 50.0
                                        }
                                    },
                                    {
                                        "size": { "type": "flex", "weight": 1.0 },
                                        "node": {
                                            "type": "box",
                                            "label": "row-flex-1"
                                        }
                                    },
                                    {
                                        "size": { "type": "flex", "weight": 2.0 },
                                        "node": {
                                            "type": "box",
                                            "label": "row-flex-2",
                                            "height": 30.0
                                        }
                                    }
                                ]
                            }
                        },
                        {
                            "size": { "type": "flex", "weight": 2.0 },
                            "node": {
                                "type": "box",
                                "label": "explicit-in-stretch",
                                "width": 120.0
                            }
                        }
                    ]
                }
            },
            {
                "type": "page",
                "id": "p-justify",
                "root": {
                    "type": "stack",
                    "align": "stretch",
                    "children": [
                        {
                            "node": {
                                "type": "row",
                                "label": "row-center",
                                "justify": "center",
                                "gap": 10.0,
                                "children": [
                                    { "node": { "type": "box", "label": "rc-0", "width": 50.0, "height": 20.0 } },
                                    { "node": { "type": "box", "label": "rc-1", "width": 50.0, "height": 20.0 } }
                                ]
                            }
                        },
                        {
                            "node": {
                                "type": "row",
                                "label": "row-end",
                                "justify": "end",
                                "children": [
                                    { "node": { "type": "box", "label": "re-0", "width": 80.0, "height": 20.0 } }
                                ]
                            }
                        },
                        {
                            "node": {
                                "type": "row",
                                "label": "row-sb-0",
                                "justify": "space-between",
                                "children": []
                            }
                        },
                        {
                            "node": {
                                "type": "row",
                                "label": "row-sb-1",
                                "justify": "space-between",
                                "children": [
                                    { "node": { "type": "box", "label": "sb1-0", "width": 60.0, "height": 20.0 } }
                                ]
                            }
                        },
                        {
                            "node": {
                                "type": "row",
                                "label": "row-sb-3",
                                "justify": "space-between",
                                "gap": 10.0,
                                "children": [
                                    { "node": { "type": "box", "label": "sb3-0", "width": 40.0, "height": 20.0 } },
                                    { "node": { "type": "box", "label": "sb3-1", "width": 60.0, "height": 20.0 } },
                                    { "node": { "type": "box", "label": "sb3-2", "width": 40.0, "height": 20.0 } }
                                ]
                            }
                        },
                        {
                            "node": {
                                "type": "box",
                                "width": 200.0,
                                "height": 40.0,
                                "child": {
                                    "type": "row",
                                    "label": "loose-justify-end",
                                    "justify": "end",
                                    "children": [
                                        { "node": { "type": "box", "label": "lje-0", "width": 50.0, "height": 20.0 } }
                                    ]
                                }
                            }
                        },
                        {
                            "node": {
                                "type": "box",
                                "width": 200.0,
                                "height": 40.0,
                                "child": {
                                    "type": "row",
                                    "label": "loose-justify-start",
                                    "justify": "start",
                                    "children": [
                                        { "node": { "type": "box", "label": "ljs-0", "width": 50.0, "height": 20.0 } }
                                    ]
                                }
                            }
                        }
                    ]
                }
            },
            {
                "type": "page",
                "id": "p-row-overflow-and-explicit-ov",
                "size": { "width": 100.0, "height": 200.0 },
                "root": {
                    "type": "stack",
                    "align": "stretch",
                    "children": [
                        {
                            "node": {
                                "type": "row",
                                "label": "row-auto-text-ov",
                                "children": [
                                    {
                                        "node": {
                                            "type": "text",
                                            "label": "unwrapped-auto-text",
                                            "textStyle": "mono",
                                            "runs": [{ "type": "text", "text": "01234567890123456789" }]
                                        }
                                    }
                                ]
                            }
                        },
                        {
                            "node": {
                                "type": "box",
                                "label": "explicit-wider-than-stretch",
                                "width": 140.0,
                                "height": 20.0
                            }
                        }
                    ]
                }
            }
        ]),
    );

    let (bound, out) = layout_value(&doc, &fonts);

    // Page 1: height 300, auto=40, total_gap=20 -> remaining=240 -> flex(1)=80, flex(2)=160.
    assert_eq!(
        node_by_label(&bound, &out, "auto-header").rect,
        rect(0.0, 0.0, 400.0, 40.0)
    );
    // flex-row: y=50, h=80, width=400, auto=50, total_gap=20 -> remaining=330 -> flex(1)=110, flex(2)=220.
    assert_eq!(
        node_by_label(&bound, &out, "flex-row").rect,
        rect(0.0, 50.0, 400.0, 80.0)
    );
    assert_eq!(
        node_by_label(&bound, &out, "row-auto").rect,
        rect(0.0, 50.0, 50.0, 80.0)
    );
    assert_eq!(
        node_by_label(&bound, &out, "row-flex-1").rect,
        rect(60.0, 50.0, 110.0, 80.0)
    );
    // Core Law 4: explicit height 30 inside 80pt stretched row stays 30pt tall!
    assert_eq!(
        node_by_label(&bound, &out, "row-flex-2").rect,
        rect(180.0, 50.0, 220.0, 30.0)
    );
    // Core Law 4: explicit width 120 inside 400pt stretched stack stays 120pt wide, fills flex height 160pt.
    assert_eq!(
        node_by_label(&bound, &out, "explicit-in-stretch").rect,
        rect(0.0, 140.0, 120.0, 160.0)
    );

    // Page 2: justify checks across 400pt width.
    // Center: 2x50 + 10 = 110 -> start = (400-110)/2 = 145.
    assert_eq!(
        node_by_label(&bound, &out, "rc-0").rect,
        rect(145.0, 0.0, 50.0, 20.0)
    );
    assert_eq!(
        node_by_label(&bound, &out, "rc-1").rect,
        rect(205.0, 0.0, 50.0, 20.0)
    );
    // End: 80 -> start = 320.
    assert_eq!(
        node_by_label(&bound, &out, "re-0").rect,
        rect(320.0, 20.0, 80.0, 20.0)
    );
    // SpaceBetween 0 children: 400x0, zero panic/division.
    assert_eq!(
        node_by_label(&bound, &out, "row-sb-0").rect,
        rect(0.0, 40.0, 400.0, 0.0)
    );
    // SpaceBetween 1 child: anchored at x=0.
    assert_eq!(
        node_by_label(&bound, &out, "sb1-0").rect,
        rect(0.0, 40.0, 60.0, 20.0)
    );
    // SpaceBetween 3 children: 40 + 60 + 40 = 140, total_gap = 20 -> free = 240 -> extra_gap = 120 -> step = 130.
    // x0=0..40, x1=170..230, x2=360..400.
    assert_eq!(
        node_by_label(&bound, &out, "sb3-0").rect,
        rect(0.0, 60.0, 40.0, 20.0)
    );
    assert_eq!(
        node_by_label(&bound, &out, "sb3-1").rect,
        rect(170.0, 60.0, 60.0, 20.0)
    );
    assert_eq!(
        node_by_label(&bound, &out, "sb3-2").rect,
        rect(360.0, 60.0, 40.0, 20.0)
    );
    // Loose(200) expands when justify != start, shrink-wraps when justify == start.
    assert_eq!(
        node_by_label(&bound, &out, "loose-justify-end").rect,
        rect(0.0, 80.0, 200.0, 20.0)
    );
    assert_eq!(
        node_by_label(&bound, &out, "lje-0").rect,
        rect(150.0, 80.0, 50.0, 20.0)
    );
    assert_eq!(
        node_by_label(&bound, &out, "loose-justify-start").rect,
        rect(0.0, 120.0, 50.0, 20.0)
    );

    // Page 3: row auto text (20 mono chars @ 6pt = 120pt) stays unwrapped on 1 line,
    // overflowing 100pt row by +20.0pt; explicit 140pt box keeps width 140 and overflows by +40.0pt.
    let unwrapped_text = node_by_label(&bound, &out, "unwrapped-auto-text");
    assert_eq!(unwrapped_text.rect, rect(0.0, 0.0, 120.0, 12.0));
    assert_eq!(unwrapped_text.content_size, size(120.0, 12.0));
    let row_ov = node_by_label(&bound, &out, "row-auto-text-ov");
    assert_eq!(row_ov.rect, rect(0.0, 0.0, 100.0, 12.0));
    assert_eq!(row_ov.content_size, size(120.0, 12.0));

    let explicit_ov = node_by_label(&bound, &out, "explicit-wider-than-stretch");
    assert_eq!(explicit_ov.rect, rect(0.0, 12.0, 140.0, 20.0));
    assert_eq!(explicit_ov.content_size, size(140.0, 20.0));

    let diags: Vec<(Option<&str>, DiagnosticCode, &str)> = out
        .diagnostics
        .iter()
        .map(|d| (d.label.as_deref(), d.code, d.message.as_str()))
        .collect();
    assert_eq!(
        diags,
        vec![
            (
                Some("row-auto-text-ov"),
                DiagnosticCode::Overflow,
                "horizontal overflow by +20.0pt"
            ),
            (
                Some("explicit-wider-than-stretch"),
                DiagnosticCode::Overflow,
                "horizontal overflow by +40.0pt"
            ),
        ]
    );
}

// ---------------------------------------------------------------------------
// Scenario 5: Single-pass auto-row valign: stretch & auto-width stack align: stretch
// ---------------------------------------------------------------------------

#[test]
fn scenario_5_single_pass_auto_cross_stretch_in_row_and_stack() {
    let fonts = default_latin_fonts();

    let doc = base_doc(
        500.0,
        400.0,
        json!([
            {
                "type": "page",
                "id": "p-auto-row",
                "root": {
                    "type": "stack",
                    "align": "stretch",
                    "children": [
                        {
                            "node": {
                                "type": "row",
                                "label": "auto-stretch-row",
                                "valign": "stretch",
                                "children": [
                                    {
                                        "node": {
                                            "type": "box",
                                            "label": "tall-sibling",
                                            "width": 50.0,
                                            "height": 100.0
                                        }
                                    },
                                    {
                                        "node": {
                                            "type": "box",
                                            "label": "center-card",
                                            "width": 80.0,
                                            "padding": { "top": 5.0, "right": 5.0, "bottom": 5.0, "left": 5.0 },
                                            "valign": "center",
                                            "child": {
                                                "type": "box",
                                                "label": "center-card-child",
                                                "width": 20.0,
                                                "height": 10.0
                                            }
                                        }
                                    },
                                    {
                                        "node": {
                                            "type": "box",
                                            "label": "end-card",
                                            "width": 80.0,
                                            "padding": { "top": 5.0, "right": 5.0, "bottom": 5.0, "left": 5.0 },
                                            "valign": "end",
                                            "child": {
                                                "type": "box",
                                                "label": "end-card-child",
                                                "width": 20.0,
                                                "height": 10.0
                                            }
                                        }
                                    },
                                    {
                                        "node": {
                                            "type": "box",
                                            "label": "explicit-height-card",
                                            "width": 40.0,
                                            "height": 20.0
                                        }
                                    },
                                    {
                                        "node": {
                                            "type": "rule",
                                            "label": "stretched-vrule",
                                            "direction": "vertical",
                                            "weight": 2.0,
                                            "color": "border"
                                        }
                                    },
                                    {
                                        "node": {
                                            "type": "box",
                                            "label": "card-with-internal-flex",
                                            "width": 60.0,
                                            "child": {
                                                "type": "stack",
                                                "label": "internal-vflex-stack",
                                                "children": [
                                                    {
                                                        "size": { "type": "flex", "weight": 1.0 },
                                                        "node": {
                                                            "type": "box",
                                                            "label": "internal-flex-child",
                                                            "height": 12.0
                                                        }
                                                    }
                                                ]
                                            }
                                        }
                                    }
                                ]
                            }
                        },
                        {
                            "node": {
                                "type": "box",
                                "label": "loose-row-wrapper",
                                "width": 200.0,
                                "height": 200.0,
                                "valign": "start",
                                "child": {
                                    "type": "row",
                                    "label": "loose-auto-stretch-row",
                                    "valign": "stretch",
                                    "children": [
                                        {
                                            "node": {
                                                "type": "box",
                                                "label": "loose-tall",
                                                "width": 40.0,
                                                "height": 60.0
                                            }
                                        },
                                        {
                                            "node": {
                                                "type": "rule",
                                                "label": "loose-vrule",
                                                "direction": "vertical",
                                                "weight": 1.0,
                                                "color": "border"
                                            }
                                        }
                                    ]
                                }
                            }
                        }
                    ]
                }
            },
            {
                "type": "page",
                "id": "p-auto-stack",
                "root": {
                    "type": "row",
                    "valign": "stretch",
                    "children": [
                        {
                            "node": {
                                "type": "stack",
                                "label": "auto-width-stretch-stack",
                                "align": "stretch",
                                "children": [
                                    {
                                        "node": {
                                            "type": "box",
                                            "label": "wide-sibling",
                                            "width": 200.0,
                                            "height": 20.0
                                        }
                                    },
                                    {
                                        "node": {
                                            "type": "box",
                                            "label": "stack-center-card",
                                            "height": 30.0,
                                            "padding": { "top": 0.0, "right": 10.0, "bottom": 0.0, "left": 10.0 },
                                            "align": "center",
                                            "child": {
                                                "type": "box",
                                                "label": "stack-center-child",
                                                "width": 40.0,
                                                "height": 10.0
                                            }
                                        }
                                    },
                                    {
                                        "node": {
                                            "type": "box",
                                            "label": "stack-maxw-card",
                                            "maxWidth": 120.0,
                                            "height": 30.0,
                                            "padding": { "top": 0.0, "right": 10.0, "bottom": 0.0, "left": 10.0 },
                                            "align": "end",
                                            "child": {
                                                "type": "box",
                                                "label": "stack-maxw-child",
                                                "width": 40.0,
                                                "height": 10.0
                                            }
                                        }
                                    },
                                    {
                                        "node": {
                                            "type": "box",
                                            "label": "stack-explicit-w",
                                            "width": 60.0,
                                            "height": 15.0
                                        }
                                    },
                                    {
                                        "node": {
                                            "type": "rule",
                                            "label": "stretched-hrule",
                                            "direction": "horizontal",
                                            "weight": 1.5,
                                            "color": "border"
                                        }
                                    }
                                ]
                            }
                        }
                    ]
                }
            }
        ]),
    );

    let (bound, out) = layout_value(&doc, &fonts);

    // Page 1: auto-height row stretches unsized boxes + vertical rule to 100pt in one pass.
    assert_eq!(
        node_by_label(&bound, &out, "auto-stretch-row").rect,
        rect(0.0, 0.0, 500.0, 100.0)
    );
    let center_card = node_by_label(&bound, &out, "center-card");
    assert_eq!(center_card.rect, rect(50.0, 0.0, 80.0, 100.0));
    assert_eq!(inner_rect_of(center_card), rect(55.0, 5.0, 70.0, 90.0));
    // Centered vertically in 90pt inner_h: y = 5 + (90 - 10)/2 = 45.
    assert_eq!(
        node_by_label(&bound, &out, "center-card-child").rect,
        rect(55.0, 45.0, 20.0, 10.0)
    );

    let end_card = node_by_label(&bound, &out, "end-card");
    assert_eq!(end_card.rect, rect(130.0, 0.0, 80.0, 100.0));
    assert_eq!(inner_rect_of(end_card), rect(135.0, 5.0, 70.0, 90.0));
    // End-aligned vertically in 90pt inner_h: y = 5 + (90 - 10) = 85.
    assert_eq!(
        node_by_label(&bound, &out, "end-card-child").rect,
        rect(135.0, 85.0, 20.0, 10.0)
    );

    // Explicit-height card stays 20pt tall.
    assert_eq!(
        node_by_label(&bound, &out, "explicit-height-card").rect,
        rect(210.0, 0.0, 40.0, 20.0)
    );
    // Vertical rule stretches to 100pt with zero UNBOUNDED_SIZE.
    assert_eq!(
        node_by_label(&bound, &out, "stretched-vrule").rect,
        rect(250.0, 0.0, 2.0, 100.0)
    );
    // Outer card with internal vertical flex still stretches to 100pt, while internal flex emits UNBOUNDED_SIZE.
    assert_eq!(
        node_by_label(&bound, &out, "card-with-internal-flex").rect,
        rect(252.0, 0.0, 60.0, 100.0)
    );

    // Loose(200)-cross auto-stretch row: vertical rule matches sibling (60pt), NOT 200pt!
    assert_eq!(
        node_by_label(&bound, &out, "loose-auto-stretch-row").rect,
        rect(0.0, 100.0, 41.0, 60.0)
    );
    assert_eq!(
        node_by_label(&bound, &out, "loose-vrule").rect,
        rect(40.0, 100.0, 1.0, 60.0)
    );

    // Page 2: symmetric auto-width stack(align: stretch).
    assert_eq!(
        node_by_label(&bound, &out, "auto-width-stretch-stack").rect,
        rect(0.0, 0.0, 200.0, 400.0)
    );
    let stack_center = node_by_label(&bound, &out, "stack-center-card");
    assert_eq!(stack_center.rect, rect(0.0, 20.0, 200.0, 30.0));
    assert_eq!(inner_rect_of(stack_center), rect(10.0, 20.0, 180.0, 30.0));
    // Child width 40 centered inside 180: x = 10 + (180 - 40)/2 = 80.
    assert_eq!(
        node_by_label(&bound, &out, "stack-center-child").rect,
        rect(80.0, 20.0, 40.0, 10.0)
    );
    // maxWidth 120 caps stretch from 200 to 120; child end-aligned inside 100: x = 10 + 60 = 70.
    let stack_maxw = node_by_label(&bound, &out, "stack-maxw-card");
    assert_eq!(stack_maxw.rect, rect(0.0, 50.0, 120.0, 30.0));
    assert_eq!(inner_rect_of(stack_maxw), rect(10.0, 50.0, 100.0, 30.0));
    assert_eq!(
        node_by_label(&bound, &out, "stack-maxw-child").rect,
        rect(70.0, 50.0, 40.0, 10.0)
    );
    // Explicit width stays 60pt.
    assert_eq!(
        node_by_label(&bound, &out, "stack-explicit-w").rect,
        rect(0.0, 80.0, 60.0, 15.0)
    );
    // Horizontal rule stretches to 200pt with zero UNBOUNDED_SIZE.
    assert_eq!(
        node_by_label(&bound, &out, "stretched-hrule").rect,
        rect(0.0, 95.0, 200.0, 1.5)
    );

    // Strictly ONE diagnostic: internal-vflex-stack UNBOUNDED_SIZE!
    assert_eq!(out.diagnostics.len(), 1);
    let d = &out.diagnostics[0];
    assert_eq!(d.code, DiagnosticCode::UnboundedSize);
    assert_eq!(d.severity, Severity::Error);
    assert_eq!(d.label.as_deref(), Some("internal-vflex-stack"));
    assert_eq!(
        d.message,
        "unbounded vertical axis on stack: flex children require a bounded main axis"
    );
}

// ---------------------------------------------------------------------------
// Scenario 6: rule boundedness and sizing
// ---------------------------------------------------------------------------

#[test]
fn scenario_6_rule_boundedness_and_sizing() {
    let fonts = default_latin_fonts();

    let doc = base_doc(
        300.0,
        200.0,
        json!([
            {
                "type": "page",
                "id": "p-rules",
                "root": {
                    "type": "stack",
                    "align": "stretch",
                    "children": [
                        {
                            "node": {
                                "type": "rule",
                                "label": "tight-hrule",
                                "direction": "horizontal",
                                "weight": 2.0,
                                "color": "border"
                            }
                        },
                        {
                            "node": {
                                "type": "box",
                                "width": 150.0,
                                "height": 10.0,
                                "align": "start",
                                "valign": "center",
                                "child": {
                                    "type": "rule",
                                    "label": "loose-hrule",
                                    "direction": "horizontal",
                                    "weight": 1.5,
                                    "color": "border"
                                }
                            }
                        },
                        {
                            "node": {
                                "type": "box",
                                "width": 100.0,
                                "height": 40.0,
                                "align": "center",
                                "valign": "start",
                                "child": {
                                    "type": "rule",
                                    "label": "loose-vrule",
                                    "direction": "vertical",
                                    "weight": 3.0,
                                    "color": "border"
                                }
                            }
                        },
                        {
                            "node": {
                                "type": "box",
                                "width": 80.0,
                                "height": 2.0,
                                "child": {
                                    "type": "rule",
                                    "label": "thick-hrule-ov",
                                    "direction": "horizontal",
                                    "weight": 5.0,
                                    "color": "border"
                                }
                            }
                        },
                        {
                            "node": {
                                "type": "box",
                                "width": 2.0,
                                "height": 20.0,
                                "child": {
                                    "type": "rule",
                                    "label": "thick-vrule-ov",
                                    "direction": "vertical",
                                    "weight": 6.0,
                                    "color": "border"
                                }
                            }
                        },
                        {
                            "node": {
                                "type": "row",
                                "valign": "start",
                                "children": [
                                    {
                                        "node": {
                                            "type": "rule",
                                            "label": "unbounded-hrule",
                                            "direction": "horizontal",
                                            "weight": 1.0,
                                            "color": "border"
                                        }
                                    },
                                    {
                                        "node": {
                                            "type": "rule",
                                            "label": "unbounded-vrule",
                                            "direction": "vertical",
                                            "weight": 1.0,
                                            "color": "border"
                                        }
                                    }
                                ]
                            }
                        }
                    ]
                }
            }
        ]),
    );

    let (bound, out) = layout_value(&doc, &fonts);

    assert_eq!(
        node_by_label(&bound, &out, "tight-hrule").rect,
        rect(0.0, 0.0, 300.0, 2.0)
    );
    // Loose 150x10, valign: center -> y = 2 + (10 - 1.5)/2 = 6.25.
    assert_rect_approx(
        node_by_label(&bound, &out, "loose-hrule").rect,
        rect(0.0, 6.25, 150.0, 1.5),
    );
    // Loose 100x40, align: center -> x = (100 - 3)/2 = 48.5.
    assert_rect_approx(
        node_by_label(&bound, &out, "loose-vrule").rect,
        rect(48.5, 12.0, 3.0, 40.0),
    );
    // Cross-axis weight > max: resolves to (slot, weight) and emits OVERFLOW.
    assert_eq!(
        node_by_label(&bound, &out, "thick-hrule-ov").rect,
        rect(0.0, 52.0, 80.0, 5.0)
    );
    assert_eq!(
        node_by_label(&bound, &out, "thick-vrule-ov").rect,
        rect(0.0, 54.0, 6.0, 20.0)
    );
    // Unbounded rules resolve to 0pt on main axis and emit UNBOUNDED_SIZE.
    assert_eq!(
        node_by_label(&bound, &out, "unbounded-hrule").rect,
        rect(0.0, 74.0, 0.0, 1.0)
    );
    assert_eq!(
        node_by_label(&bound, &out, "unbounded-vrule").rect,
        rect(0.0, 74.0, 1.0, 0.0)
    );

    let diags: Vec<(Option<&str>, DiagnosticCode, &str)> = out
        .diagnostics
        .iter()
        .map(|d| (d.label.as_deref(), d.code, d.message.as_str()))
        .collect();
    assert_eq!(
        diags,
        vec![
            (
                Some("thick-hrule-ov"),
                DiagnosticCode::Overflow,
                "vertical overflow by +3.0pt"
            ),
            (
                Some("thick-vrule-ov"),
                DiagnosticCode::Overflow,
                "horizontal overflow by +4.0pt"
            ),
            (
                Some("unbounded-hrule"),
                DiagnosticCode::UnboundedSize,
                "unbounded horizontal axis on rule: rule requires a bounded main axis"
            ),
            (
                Some("unbounded-vrule"),
                DiagnosticCode::UnboundedSize,
                "unbounded vertical axis on rule: rule requires a bounded main axis"
            ),
        ]
    );
}

// ---------------------------------------------------------------------------
// Scenario 7: Single-point OVERFLOW, UNBOUNDED_SIZE, MISSING_GLYPH & sorting
// ---------------------------------------------------------------------------

#[test]
fn scenario_7_single_point_overflow_unbounded_recovery_missing_glyph_and_sorting() {
    let fonts = default_latin_fonts();

    let doc = base_doc(
        300.0,
        200.0,
        json!([
            {
                "type": "page",
                "id": "p-diags-2",
                "root": {
                    "type": "stack",
                    "align": "start",
                    "children": [
                        {
                            "node": {
                                "type": "box",
                                "label": "text-ov-box-plural",
                                "width": 200.0,
                                "height": 40.0,
                                "child": {
                                    "type": "text",
                                    "label": "text-ov-plural",
                                    "textStyle": "body",
                                    "runs": [{ "type": "text", "text": "L1\nL2\nL3\nL4\nL5" }]
                                }
                            }
                        },
                        {
                            "node": {
                                "type": "box",
                                "label": "text-ov-box-singular",
                                "width": 200.0,
                                "height": 20.0,
                                "child": {
                                    "type": "text",
                                    "label": "text-ov-singular",
                                    "textStyle": "body",
                                    "runs": [{ "type": "text", "text": "L1\nL2" }]
                                }
                            }
                        },
                        {
                            "node": {
                                "type": "box",
                                "label": "stack-ov-wrapper",
                                "width": 100.0,
                                "height": 50.0,
                                "child": {
                                    "type": "stack",
                                    "label": "overflowing-stack",
                                    "gap": 10.0,
                                    "children": [
                                        { "node": { "type": "box", "height": 30.0 } },
                                        { "node": { "type": "box", "height": 30.0 } }
                                    ]
                                }
                            }
                        },
                        {
                            "node": {
                                "type": "box",
                                "label": "row-ov-wrapper",
                                "width": 60.0,
                                "height": 20.0,
                                "child": {
                                    "type": "row",
                                    "label": "overflowing-row",
                                    "gap": 5.0,
                                    "children": [
                                        { "node": { "type": "box", "width": 40.0, "height": 10.0 } },
                                        { "node": { "type": "box", "width": 40.0, "height": 10.0 } }
                                    ]
                                }
                            }
                        }
                    ]
                }
            },
            {
                "type": "page",
                "id": "p-recovery-and-glyphs",
                "root": {
                    "type": "stack",
                    "align": "start",
                    "children": [
                        {
                            "node": {
                                "type": "stack",
                                "label": "unbounded-stack-both",
                                "justify": "space-between",
                                "children": [
                                    {
                                        "size": { "type": "flex", "weight": 1.0 },
                                        "node": {
                                            "type": "text",
                                            "label": "missing-single-in-recovery",
                                            "textStyle": "body",
                                            "runs": [{ "type": "text", "text": "Hi 世世" }]
                                        }
                                    }
                                ]
                            }
                        },
                        {
                            "node": {
                                "type": "row",
                                "children": [
                                    {
                                        "node": {
                                            "type": "row",
                                            "label": "unbounded-row-justify",
                                            "justify": "center",
                                            "children": [
                                                {
                                                    "node": {
                                                        "type": "text",
                                                        "label": "missing-two-dedup",
                                                        "textStyle": "body",
                                                        "runs": [{ "type": "text", "text": "世界世!" }]
                                                    }
                                                }
                                            ]
                                        }
                                    }
                                ]
                            }
                        },
                        {
                            "node": {
                                "type": "text",
                                "label": "missing-ten-unique",
                                "textStyle": "body",
                                "runs": [{
                                    "type": "text",
                                    "text": "一二三四五六七八九十一"
                                }]
                            }
                        }
                    ]
                }
            }
        ]),
    );

    let (bound, out) = layout_value(&doc, &fonts);

    // Every single NodeId in 0..doc.node_count() is populated even after UNBOUNDED_SIZE recovery.
    assert_eq!(out.layout.node_count(), bound.node_count());
    assert!(out.layout.node_count() > 10);

    // Text overflow rect vs content_size check.
    let text_ov_plural = node_by_label(&bound, &out, "text-ov-plural");
    assert_eq!(text_ov_plural.rect.height(), pt(40.0));
    assert_eq!(text_ov_plural.content_size.height(), pt(70.0));

    // Overflowing stack & row clamp rect to parent max while preserving unclipped content_size.
    let ov_stack = node_by_label(&bound, &out, "overflowing-stack");
    assert_eq!(ov_stack.rect.height(), pt(50.0));
    assert_eq!(ov_stack.content_size.height(), pt(70.0));
    let ov_row = node_by_label(&bound, &out, "overflowing-row");
    assert_eq!(ov_row.rect.width(), pt(60.0));
    assert_eq!(ov_row.content_size.width(), pt(85.0));

    // Zero duplicate ancestor OVERFLOWs on wrappers!
    for wrapper in [
        "text-ov-box-plural",
        "text-ov-box-singular",
        "stack-ov-wrapper",
        "row-ov-wrapper",
    ] {
        assert!(
            out.diagnostics
                .iter()
                .all(|d| d.label.as_deref() != Some(wrapper)),
            "unexpected duplicate diagnostic on wrapper {wrapper}"
        );
    }

    // Verify every diagnostic field (1-based page, page_id, node_id, 0-based ast_path, label, severity, message).
    for d in &out.diagnostics {
        assert_eq!(d.severity, Severity::Error);
        assert!(d.page.is_some());
        assert!(d.page_id.is_some());
        assert!(d.node_id.is_some());
        assert!(d.ast_path.is_some());
    }

    let summary: Vec<(u32, &str, &str, &str, DiagnosticCode, &str)> = out
        .diagnostics
        .iter()
        .map(|d| {
            (
                d.page.unwrap().get(),
                d.page_id.as_deref().unwrap(),
                d.ast_path.as_deref().unwrap(),
                d.label.as_deref().unwrap(),
                d.code,
                d.message.as_str(),
            )
        })
        .collect();

    assert_eq!(
        summary,
        vec![
            (
                1,
                "p-diags-2",
                "pages[0].root.children[0].node.child",
                "text-ov-plural",
                DiagnosticCode::Overflow,
                "vertical overflow by +30.0pt (~3 lines)"
            ),
            (
                1,
                "p-diags-2",
                "pages[0].root.children[1].node.child",
                "text-ov-singular",
                DiagnosticCode::Overflow,
                "vertical overflow by +8.0pt (~1 line)"
            ),
            (
                1,
                "p-diags-2",
                "pages[0].root.children[2].node.child",
                "overflowing-stack",
                DiagnosticCode::Overflow,
                "vertical overflow by +20.0pt"
            ),
            (
                1,
                "p-diags-2",
                "pages[0].root.children[3].node.child",
                "overflowing-row",
                DiagnosticCode::Overflow,
                "horizontal overflow by +25.0pt"
            ),
            (
                2,
                "p-recovery-and-glyphs",
                "pages[1].root.children[0].node",
                "unbounded-stack-both",
                DiagnosticCode::UnboundedSize,
                "unbounded vertical axis on stack: flex children and non-start justify require a bounded main axis"
            ),
            (
                2,
                "p-recovery-and-glyphs",
                "pages[1].root.children[0].node.children[0].node",
                "missing-single-in-recovery",
                DiagnosticCode::MissingGlyph,
                "missing glyph U+4E16"
            ),
            (
                2,
                "p-recovery-and-glyphs",
                "pages[1].root.children[1].node.children[0].node",
                "unbounded-row-justify",
                DiagnosticCode::UnboundedSize,
                "unbounded horizontal axis on row: non-start justify requires a bounded main axis"
            ),
            (
                2,
                "p-recovery-and-glyphs",
                "pages[1].root.children[1].node.children[0].node.children[0].node",
                "missing-two-dedup",
                DiagnosticCode::MissingGlyph,
                "missing glyphs: U+4E16, U+754C"
            ),
            (
                2,
                "p-recovery-and-glyphs",
                "pages[1].root.children[2].node",
                "missing-ten-unique",
                DiagnosticCode::MissingGlyph,
                "missing 10 unique glyphs: U+4E00, U+4E8C, U+4E09, U+56DB, U+4E94, U+516D, U+4E03, U+516B (+2 more)"
            ),
        ]
    );
}

#[test]
fn overflow_anchoring_flex_zero_budget_text_alignment_and_horizontal_text_overflow() {
    let fonts = default_latin_fonts();

    let doc = base_doc(
        200.0,
        240.0,
        json!([
            {
                "type": "page",
                "id": "p-edge",
                "root": {
                    "type": "stack",
                    "align": "center",
                    "children": [
                        {
                            "node": {
                                "type": "box",
                                "label": "centered-ov-child",
                                "width": 240.0,
                                "height": 20.0
                            }
                        },
                        {
                            "node": {
                                "type": "box",
                                "label": "aspect-h-ov-parent",
                                "width": 200.0,
                                "height": 40.0,
                                "align": "end",
                                "child": {
                                    "type": "box",
                                    "label": "aspect-h-ov-child",
                                    "width": 160.0,
                                    "aspect": 2.0
                                }
                            }
                        },
                        {
                            "node": {
                                "type": "row",
                                "label": "row-auto-starves-flex",
                                "gap": 10.0,
                                "children": [
                                    {
                                        "size": { "type": "auto" },
                                        "node": {
                                            "type": "box",
                                            "label": "starve-auto",
                                            "width": 220.0,
                                            "height": 20.0
                                        }
                                    },
                                    {
                                        "size": { "type": "flex", "weight": 1.0 },
                                        "node": {
                                            "type": "box",
                                            "label": "starved-flex"
                                        }
                                    }
                                ]
                            }
                        },
                        {
                            "node": {
                                "type": "box",
                                "label": "narrow-text-wrap",
                                "width": 30.0,
                                "height": 40.0,
                                "child": {
                                    "type": "text",
                                    "label": "horiz-text-ov",
                                    "textStyle": "mono",
                                    "runs": [{ "type": "text", "text": "ABCDEFGHIJ" }]
                                }
                            }
                        }
                    ]
                }
            },
            {
                "type": "page",
                "id": "p-text-align-integration",
                "root": {
                    "type": "stack",
                    "align": "end",
                    "children": [
                        {
                            "node": {
                                "type": "text",
                                "label": "loose-end-text",
                                "textStyle": "mono",
                                "align": "end",
                                "runs": [{ "type": "text", "text": "Hi\nLonger" }]
                            }
                        },
                        {
                            "node": {
                                "type": "box",
                                "width": 200.0,
                                "align": "stretch",
                                "child": {
                                    "type": "text",
                                    "label": "tight-center-text",
                                    "textStyle": "mono",
                                    "align": "center",
                                    "runs": [{ "type": "text", "text": "Hi\nLonger" }]
                                }
                            }
                        }
                    ]
                }
            }
        ]),
    );

    let (bound, out) = layout_value(&doc, &fonts);

    // Overflowing child in stack(align: center) anchors at x=0 (not -20).
    assert_eq!(
        node_by_label(&bound, &out, "centered-ov-child").rect,
        rect(0.0, 0.0, 240.0, 20.0)
    );
    // width=160, aspect=2.0 -> height=80 > parent 40 (+40.0pt vertical OVERFLOW); aligned at end x=40.
    assert_eq!(
        node_by_label(&bound, &out, "aspect-h-ov-child").rect,
        rect(40.0, 20.0, 160.0, 80.0)
    );
    // Row auto (220) + gap (10) = 230 > 200 (+30.0pt horizontal OVERFLOW); flex slot receives 0pt.
    assert_eq!(
        node_by_label(&bound, &out, "row-auto-starves-flex").rect,
        rect(0.0, 60.0, 200.0, 20.0)
    );
    assert_eq!(
        node_by_label(&bound, &out, "starved-flex").rect,
        rect(230.0, 60.0, 0.0, 0.0)
    );
    // Horizontal text overflow (10 mono chars = 60pt > 30pt -> +30.0pt, NO line hint).
    let horiz_text = node_by_label(&bound, &out, "horiz-text-ov");
    assert_eq!(horiz_text.rect.width(), pt(30.0));
    assert_eq!(horiz_text.content_size.width(), pt(60.0));

    // Page 2: Loose(200) end-aligned text shrink-wraps to 36pt (6 chars * 6pt) positioned at x=164;
    // line 0 ("Hi", 12pt) has offset_x = 24pt (36 - 12), line 1 ("Longer", 36pt) has offset_x = 0pt!
    let loose_end = node_by_label(&bound, &out, "loose-end-text");
    assert_eq!(loose_end.rect, rect(164.0, 0.0, 36.0, 24.0));
    let LaidOutNodeKind::Text(loose_shaped) = &loose_end.kind else {
        panic!("expected Text node");
    };
    assert_eq!(loose_shaped.lines[0].offset_x, pt(24.0));
    assert_eq!(loose_shaped.lines[1].offset_x, Pt::ZERO);

    // Tight(200) center-aligned text fills 200pt width; line 0 (12pt) at 94pt, line 1 (36pt) at 82pt.
    let tight_center = node_by_label(&bound, &out, "tight-center-text");
    assert_eq!(tight_center.rect, rect(0.0, 24.0, 200.0, 24.0));
    let LaidOutNodeKind::Text(tight_shaped) = &tight_center.kind else {
        panic!("expected Text node");
    };
    assert_eq!(tight_shaped.lines[0].offset_x, pt(94.0));
    assert_eq!(tight_shaped.lines[1].offset_x, pt(82.0));

    let diags: Vec<(Option<&str>, DiagnosticCode, &str)> = out
        .diagnostics
        .iter()
        .map(|d| (d.label.as_deref(), d.code, d.message.as_str()))
        .collect();
    assert_eq!(
        diags,
        vec![
            (
                Some("centered-ov-child"),
                DiagnosticCode::Overflow,
                "horizontal overflow by +40.0pt"
            ),
            (
                Some("aspect-h-ov-child"),
                DiagnosticCode::Overflow,
                "vertical overflow by +40.0pt"
            ),
            (
                Some("row-auto-starves-flex"),
                DiagnosticCode::Overflow,
                "horizontal overflow by +30.0pt"
            ),
            (
                Some("horiz-text-ov"),
                DiagnosticCode::Overflow,
                "horizontal overflow by +30.0pt"
            ),
        ]
    );
}

#[test]
fn extreme_f32_overflow_saturates_without_dropping_diagnostics() {
    let fonts = default_latin_fonts();
    let max_pt = Pt::non_negative("max", f32::MAX).unwrap();

    let doc = base_doc(
        100.0,
        100.0,
        json!([
            {
                "type": "page",
                "id": "p-extreme-stack",
                "root": {
                    "type": "stack",
                    "label": "huge-stack",
                    "children": [
                        { "node": { "type": "box", "height": 2.0e38 } },
                        { "node": { "type": "box", "height": 2.0e38 } }
                    ]
                }
            },
            {
                "type": "page",
                "id": "p-extreme-flex-stack",
                "root": {
                    "type": "stack",
                    "label": "huge-flex-stack",
                    "children": [
                        { "size": { "type": "auto" }, "node": { "type": "box", "height": 2.0e38 } },
                        { "size": { "type": "auto" }, "node": { "type": "box", "height": 2.0e38 } },
                        { "size": { "type": "flex", "weight": 1.0 }, "node": { "type": "box", "label": "starved-huge-flex" } }
                    ]
                }
            },
            {
                "type": "page",
                "id": "p-extreme-aspect",
                "root": {
                    "type": "box",
                    "label": "huge-aspect-box",
                    "width": 100.0,
                    "aspect": 1.0e-37
                }
            },
            {
                "type": "page",
                "id": "p-extreme-insets",
                "size": { "width": 3.0e38, "height": 100.0 },
                "root": {
                    "type": "box",
                    "label": "huge-insets-box",
                    "width": 3.0e38,
                    "height": 50.0,
                    "padding": { "top": 0.0, "right": 2.0e38, "bottom": 0.0, "left": 2.0e38 }
                }
            },
            {
                "type": "page",
                "id": "p-extreme-insets-max",
                "size": { "width": f32::MAX, "height": 100.0 },
                "root": {
                    "type": "box",
                    "label": "max-width-insets-box",
                    "width": f32::MAX,
                    "height": 50.0,
                    "padding": { "top": 0.0, "right": f32::MAX, "bottom": 0.0, "left": f32::MAX }
                }
            },
            {
                "type": "page",
                "id": "p-extreme-unbounded-sum",
                "root": {
                    "type": "stack",
                    "children": [
                        {
                            "node": {
                                "type": "stack",
                                "label": "unbounded-huge-inner",
                                "children": [
                                    { "node": { "type": "box", "height": 2.0e38 } },
                                    { "node": { "type": "box", "height": 2.0e38 } }
                                ]
                            }
                        }
                    ]
                }
            }
        ]),
    );

    let (bound, out) = layout_value(&doc, &fonts);

    // Extreme aspect saturates height to f32::MAX (never collapses to 0pt).
    let aspect_box = node_by_label(&bound, &out, "huge-aspect-box");
    assert_eq!(aspect_box.rect.width(), pt(100.0));
    assert_eq!(aspect_box.rect.height(), max_pt);

    // Extreme padding sum (4e38 > 3e38 and 2*f32::MAX > f32::MAX) clamps inner width to 0pt.
    let insets_box = node_by_label(&bound, &out, "huge-insets-box");
    assert_eq!(inner_rect_of(insets_box).width(), Pt::ZERO);
    let max_insets_box = node_by_label(&bound, &out, "max-width-insets-box");
    assert_eq!(inner_rect_of(max_insets_box).width(), Pt::ZERO);

    // Unbounded inner stack saturates to f32::MAX (never collapses to 0pt).
    let unbounded_inner = node_by_label(&bound, &out, "unbounded-huge-inner");
    assert_eq!(unbounded_inner.rect.height(), max_pt);
    assert_eq!(unbounded_inner.content_size.height(), max_pt);

    // All 5 bounded overflow sources + the parent of unbounded-huge-inner emit OVERFLOW.
    let ov_labels: Vec<(Option<&str>, DiagnosticCode)> = out
        .diagnostics
        .iter()
        .map(|d| (d.label.as_deref(), d.code))
        .collect();
    assert_eq!(
        ov_labels,
        vec![
            (Some("huge-stack"), DiagnosticCode::Overflow),
            (Some("huge-flex-stack"), DiagnosticCode::Overflow),
            (Some("huge-aspect-box"), DiagnosticCode::Overflow),
            (Some("huge-insets-box"), DiagnosticCode::Overflow),
            (Some("max-width-insets-box"), DiagnosticCode::Overflow),
            (None, DiagnosticCode::Overflow),
        ]
    );
    for d in &out.diagnostics {
        assert_eq!(d.severity, Severity::Error);
    }
}
