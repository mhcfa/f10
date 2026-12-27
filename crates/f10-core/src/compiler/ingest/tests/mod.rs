//! Exhaustive Pass 1 ingest & validator test suite covering Scenarios 1–9.

use std::num::NonZeroU32;

use serde_json::{Value, json};

use crate::compiler::ingest::validate::{next_node_id, test_allocate_at_u32_max};
use crate::compiler::ingest::{
    ValidatedAutoGridItem, ValidatedBoxStroke, ValidatedBoxStrokeSides, ValidatedColumnTrack,
    ValidatedEdges, ValidatedFill, ValidatedGradientPoint, ValidatedGradientStop,
    ValidatedGridItems, ValidatedInline, ValidatedLayerItem, ValidatedLinkTarget,
    ValidatedListItem, ValidatedListMarker, ValidatedNode, ValidatedPinnedGridItem,
    ValidatedRowTrack, ValidatedSlotSize, ValidatedStrokeSide, ingest_json, validate_document,
};
use crate::error::{ErrorCode, F10Error, NestedInlineKind};
use crate::geometry::{Pt, Size};
use crate::id::NodeId;
use crate::spec::{
    Align, BoxSpec, ColorId, ColorSpec, Direction, DocumentSpec, EdgesSpec, FillSpec, FontRoleId,
    GradientPointSpec, GradientStopSpec, GridColumnTrackSpec, GridItemSpec, GridRowTrackSpec,
    GridSpec, Justify, LayerItemSpec, LayerSpec, ListItemSpec, ListMarkerSpec, ListSpec, NodeSpec,
    PageEntrySpec, PageId, Rgba, StrokeStyle, TextAlign, TextStyleId, ThemeId,
};

fn base_doc() -> Value {
    json!({
        "defaultPageSize": { "width": 792.0, "height": 612.0 },
        "themes": {
            "light": {
                "colors": {
                    "bg": "#ffffff",
                    "ink": "#111827",
                    "accent": "#2563ebff",
                    "lightOnly": "#e5e7eb"
                },
                "fonts": {
                    "sans": ["Instrument Sans"],
                    "mono": ["JetBrains Mono"]
                },
                "textStyles": {
                    "body": {
                        "fontRole": "sans",
                        "size": 10.0,
                        "weight": 400,
                        "leading": 14.0,
                        "color": "ink"
                    },
                    "lightTitle": {
                        "fontRole": "sans",
                        "size": 18.0,
                        "weight": 700,
                        "leading": 22.0,
                        "color": "lightOnly"
                    }
                },
                "tableStyles": {}
            },
            "dark": {
                "colors": {
                    "bg": "#0f172a",
                    "ink": "#f8fafc",
                    "darkOnly": "#38bdf8"
                },
                "fonts": {
                    "sans": ["Instrument Sans"],
                    "mono": ["JetBrains Mono"]
                },
                "textStyles": {
                    "body": {
                        "fontRole": "sans",
                        "size": 10.0,
                        "weight": 400,
                        "leading": 14.0,
                        "color": "ink"
                    },
                    "darkTitle": {
                        "fontRole": "sans",
                        "size": 18.0,
                        "weight": 700,
                        "leading": 22.0,
                        "color": "darkOnly"
                    }
                },
                "tableStyles": {}
            }
        },
        "defaultTheme": "light",
        "pages": [
            {
                "type": "page",
                "id": "p1",
                "root": {
                    "type": "text",
                    "textStyle": "body",
                    "runs": [{ "type": "text", "text": "ok" }]
                }
            }
        ]
    })
}

fn ingest_value(value: &Value) -> Result<crate::compiler::ingest::ValidatedDocument, F10Error> {
    let raw = serde_json::to_string(value).unwrap();
    ingest_json(&raw)
}

fn pt(value: f32) -> Pt {
    Pt::new("test", value).unwrap()
}

// -----------------------------------------------------------------------------
// Scenario 1: Canonical multi-page document ingest & NodeId arena indexing
// -----------------------------------------------------------------------------

#[test]
fn scenario_1_canonical_multipage_ingest_is_deterministic_and_preorder_indexed() {
    let dark_card_runs = json!([
        { "type": "text", "text": "Line 1\nLine\u{00A0}2\u{2060}中文" },
        { "type": "strong", "runs": [{ "type": "text", "text": "bold" }] },
        { "type": "emph", "runs": [{ "type": "text", "text": "em" }] },
        { "type": "sup", "runs": [{ "type": "text", "text": "1" }] },
        {
            "type": "link",
            "href": "https://example.com/report",
            "runs": [{ "type": "text", "text": "report" }]
        },
        {
            "type": "span",
            "style": {
                "fontRole": "mono",
                "size": 9.0,
                "weight": 500,
                "italic": true,
                "letterSpacing": -0.25,
                "color": "#ff00aa",
                "tnum": true
            },
            "runs": [{ "type": "text", "text": "42.0" }]
        },
        { "type": "pageNumber" },
        { "type": "totalPages" },
        { "type": "pageRef", "targetId": "exhibits" }
    ]);

    let dark_card = json!({
        "type": "box",
        "width": 300.0,
        "padding": { "top": -0.0, "right": 8.0, "bottom": 4.0, "left": 8.0 },
        "fill": {
            "type": "linearGradient",
            "start": { "x": -0.0, "y": 0.0 },
            "end": { "x": 1.0, "y": 1.0 },
            "stops": [
                { "offset": -0.0, "color": "darkOnly" },
                { "offset": 0.5, "color": "#11223380" },
                { "offset": 0.5, "color": "#aabbcc" },
                { "offset": 1.0, "color": "ink" }
            ]
        },
        "stroke": {
            "top": { "weight": 1.0, "color": "#AABBCC", "style": "solid" },
            "right": { "weight": 1.0, "color": "#aabbccff" },
            "bottom": { "weight": 1.0, "color": "#aAbBcC", "style": "solid" },
            "left": { "weight": 1.0, "color": "#aabbccFF" }
        },
        "radius": 6.0,
        "clip": true,
        "opacity": -0.0,
        "align": "center",
        "valign": "end",
        "theme": "dark",
        "label": "dark-card",
        "child": {
            "type": "text",
            "textStyle": "body",
            "color": "darkOnly",
            "align": "center",
            "label": "hero-text",
            "runs": dark_card_runs
        }
    });

    let bottom_row = json!({
        "type": "row",
        "gap": 4.0,
        "valign": "stretch",
        "justify": "end",
        "children": [
            {
                "size": { "type": "auto" },
                "node": {
                    "type": "box",
                    "stroke": {
                        "left": { "weight": 1.0, "color": "lightOnly", "style": "dotted" }
                    },
                    "radius": -0.0,
                    "child": {
                        "type": "rule",
                        "direction": "vertical",
                        "weight": 0.5,
                        "color": "#111827",
                        "style": "dashed",
                        "label": "divider"
                    }
                }
            },
            {
                "node": {
                    "type": "box",
                    "stroke": {},
                    "radius": 8.0
                }
            }
        ]
    });

    let input = json!({
        "metadata": {
            "title": "FY26 Financial Review",
            "author": "Research Desk",
            "subject": "Quarterly Summary",
            "keywords": ["finance", "fy26"]
        },
        "defaultPageSize": { "width": 792.0, "height": 612.0 },
        "themes": {
            "light": {
                "colors": {
                    "bg": "#ffffff",
                    "ink": "#111827",
                    "accent": "#2563EBff",
                    "lightOnly": "#e5e7eb"
                },
                "fonts": {
                    "sans": ["Instrument Sans"],
                    "mono": ["JetBrains Mono"]
                },
                "textStyles": {
                    "body": {
                        "fontRole": "sans",
                        "size": 10.0,
                        "weight": 400,
                        "italic": false,
                        "leading": 14.0,
                        "letterSpacing": -0.0,
                        "color": "ink",
                        "strongWeight": 700,
                        "strongColor": "#000000",
                        "linkColor": "accent",
                        "linkUnderline": true,
                        "tnum": true
                    }
                },
                "tableStyles": {}
            },
            "dark": {
                "colors": {
                    "bg": "#0f172a",
                    "ink": "#f8fafc",
                    "darkOnly": "#38bdf8"
                },
                "fonts": {
                    "sans": ["Instrument Sans"],
                    "mono": ["JetBrains Mono"]
                },
                "textStyles": {
                    "body": {
                        "fontRole": "sans",
                        "size": 10.0,
                        "weight": 400,
                        "leading": 14.0,
                        "color": "ink"
                    }
                },
                "tableStyles": {}
            }
        },
        "defaultTheme": "light",
        "pages": [
            {
                "type": "page",
                "id": "intro",
                "fill": { "type": "solid", "color": "bg" },
                "root": {
                    "type": "stack",
                    "gap": -0.0,
                    "align": "stretch",
                    "justify": "space-between",
                    "label": "page0-stack",
                    "children": [
                        { "node": dark_card },
                        { "size": { "type": "flex", "weight": 2.0 }, "node": bottom_row }
                    ]
                }
            },
            {
                "type": "page",
                "id": "exhibits",
                "size": { "width": 540.0, "height": 675.0 },
                "pageNumber": "A-1",
                "theme": "dark",
                "root": {
                    "type": "text",
                    "textStyle": "body",
                    "runs": [
                        { "type": "text", "text": "Back to " },
                        { "type": "pageRef", "targetId": "intro" }
                    ]
                }
            },
            {
                "type": "page"
            }
        ]
    });

    let raw = serde_json::to_string(&input).unwrap();
    let doc_a = ingest_json(&raw).unwrap();
    let doc_b = ingest_json(&raw).unwrap();
    assert_eq!(doc_a, doc_b);

    // Metadata and page sizes.
    assert_eq!(
        doc_a.metadata.title.as_deref(),
        Some("FY26 Financial Review")
    );
    assert_eq!(doc_a.metadata.author.as_deref(), Some("Research Desk"));
    assert_eq!(doc_a.metadata.subject.as_deref(), Some("Quarterly Summary"));
    assert_eq!(doc_a.metadata.keywords, vec!["finance", "fy26"]);
    assert_eq!(
        doc_a.default_page_size,
        Size::new(pt(792.0), pt(612.0)).unwrap()
    );
    assert_eq!(
        doc_a.default_theme,
        ThemeId::new_unchecked("light".to_owned())
    );

    // Pages: 0 inherits size/theme, 1 overrides size/pageNumber/theme, 2 is blank.
    assert_eq!(doc_a.pages.len(), 3);
    assert_eq!(
        doc_a.pages[0].id,
        Some(PageId::new_unchecked("intro".to_owned()))
    );
    assert_eq!(doc_a.pages[0].size, doc_a.default_page_size);
    assert_eq!(
        doc_a.pages[0].fill,
        Some(ValidatedFill::Solid(ColorSpec::Token(
            ColorId::new_unchecked("bg".to_owned())
        )))
    );
    assert_eq!(
        doc_a.pages[0].active_theme,
        ThemeId::new_unchecked("light".to_owned())
    );
    assert_eq!(doc_a.pages[0].root, Some(NodeId::new(0)));

    assert_eq!(
        doc_a.pages[1].id,
        Some(PageId::new_unchecked("exhibits".to_owned()))
    );
    assert_eq!(
        doc_a.pages[1].size,
        Size::new(pt(540.0), pt(675.0)).unwrap()
    );
    assert_eq!(doc_a.pages[1].page_number.as_deref(), Some("A-1"));
    assert_eq!(
        doc_a.pages[1].active_theme,
        ThemeId::new_unchecked("dark".to_owned())
    );
    assert_eq!(doc_a.pages[1].root, Some(NodeId::new(7)));

    assert_eq!(doc_a.pages[2].id, None);
    assert_eq!(doc_a.pages[2].size, doc_a.default_page_size);
    assert_eq!(
        doc_a.pages[2].active_theme,
        ThemeId::new_unchecked("light".to_owned())
    );
    assert_eq!(doc_a.pages[2].root, None);

    // PageId lookup table.
    assert_eq!(doc_a.page_index_by_id.get("intro"), Some(&0));
    assert_eq!(doc_a.page_index_by_id.get("exhibits"), Some(&1));

    // Dense pre-order NodeId(0..8) arena.
    assert_eq!(doc_a.node_count(), 8);
    assert_eq!(doc_a.nodes().len(), 8);
    assert!(doc_a.node(NodeId::new(8)).is_none());

    let expected_meta = [
        (
            0_u32,
            0_usize,
            "pages[0].root",
            Some("page0-stack"),
            "light",
        ),
        (
            1,
            0,
            "pages[0].root.children[0].node",
            Some("dark-card"),
            "dark",
        ),
        (
            2,
            0,
            "pages[0].root.children[0].node.child",
            Some("hero-text"),
            "dark",
        ),
        (3, 0, "pages[0].root.children[1].node", None, "light"),
        (
            4,
            0,
            "pages[0].root.children[1].node.children[0].node",
            None,
            "light",
        ),
        (
            5,
            0,
            "pages[0].root.children[1].node.children[0].node.child",
            Some("divider"),
            "light",
        ),
        (
            6,
            0,
            "pages[0].root.children[1].node.children[1].node",
            None,
            "light",
        ),
        (7, 1, "pages[1].root", None, "dark"),
    ];

    for (raw_id, expected_page, expected_path, expected_label, expected_theme) in expected_meta {
        let id = NodeId::new(raw_id);
        let node = doc_a.node(id).unwrap();
        assert_eq!(node.id, id);
        assert_eq!(node.page_index, expected_page);
        assert_eq!(node.ast_path, expected_path);
        assert_eq!(node.label.as_deref(), expected_label);
        assert_eq!(node.active_theme.as_str(), expected_theme);
    }

    // Verify normalized -0.0 -> +0.0 on theme textStyle, stack, box, gradient.
    let light_body = &doc_a.themes["light"].text_styles["body"];
    assert_eq!(light_body.letter_spacing.get().to_bits(), 0.0_f32.to_bits());
    assert_eq!(
        light_body.strong_color,
        Some(ColorSpec::Literal(Rgba {
            r: 0,
            g: 0,
            b: 0,
            a: 255
        }))
    );
    assert_eq!(
        light_body.link_color,
        Some(ColorSpec::Token(ColorId::new_unchecked(
            "accent".to_owned()
        )))
    );

    let ValidatedNode::Stack(root_stack) = &doc_a.node(NodeId::new(0)).unwrap().kind else {
        panic!("expected stack at node 0");
    };
    assert_eq!(root_stack.gap.get().to_bits(), 0.0_f32.to_bits());
    assert_eq!(root_stack.align, Align::Stretch);
    assert_eq!(root_stack.justify, Justify::SpaceBetween);
    assert_eq!(root_stack.children[0].size, ValidatedSlotSize::Auto);
    assert_eq!(root_stack.children[0].node, NodeId::new(1));
    assert_eq!(root_stack.children[1].size, ValidatedSlotSize::Flex(2.0));
    assert_eq!(root_stack.children[1].node, NodeId::new(3));

    // Verify dark-card box (node 1): uniform stroke, gradient, opacity -0.0 -> +0.0.
    let ValidatedNode::Box(dark_card) = &doc_a.node(NodeId::new(1)).unwrap().kind else {
        panic!("expected box at node 1");
    };
    assert_eq!(dark_card.width, Some(pt(300.0)));
    assert_eq!(
        dark_card.padding,
        ValidatedEdges {
            top: pt(0.0),
            right: pt(8.0),
            bottom: pt(4.0),
            left: pt(8.0),
        }
    );
    assert_eq!(dark_card.padding.top.get().to_bits(), 0.0_f32.to_bits());
    assert_eq!(dark_card.opacity.to_bits(), 0.0_f32.to_bits());
    assert!(dark_card.clip);
    assert_eq!(dark_card.align, Align::Center);
    assert_eq!(dark_card.valign, Align::End);
    assert_eq!(
        dark_card.theme,
        Some(ThemeId::new_unchecked("dark".to_owned()))
    );
    assert_eq!(
        dark_card.stroke,
        Some(ValidatedBoxStroke::Uniform(ValidatedStrokeSide {
            weight: pt(1.0),
            color: ColorSpec::Literal(Rgba {
                r: 0xAA,
                g: 0xBB,
                b: 0xCC,
                a: 0xFF,
            }),
            style: StrokeStyle::Solid,
        }))
    );
    let Some(ValidatedFill::LinearGradient { start, end, stops }) = &dark_card.fill else {
        panic!("expected linear gradient fill");
    };
    assert_eq!(start.x.to_bits(), 0.0_f32.to_bits());
    assert_eq!(*start, ValidatedGradientPoint { x: 0.0, y: 0.0 });
    assert_eq!(*end, ValidatedGradientPoint { x: 1.0, y: 1.0 });
    assert_eq!(stops.len(), 4);
    assert_eq!(stops[0].offset.to_bits(), 0.0_f32.to_bits());
    assert_eq!(
        stops[0],
        ValidatedGradientStop {
            offset: 0.0,
            color: ColorSpec::Token(ColorId::new_unchecked("darkOnly".to_owned())),
        }
    );
    assert_eq!(
        stops[1],
        ValidatedGradientStop {
            offset: 0.5,
            color: ColorSpec::Literal(Rgba {
                r: 0x11,
                g: 0x22,
                b: 0x33,
                a: 0x80,
            }),
        }
    );

    // Verify all 9 inline runs + forward pageRef resolution on node 2.
    let ValidatedNode::Text(hero_text) = &doc_a.node(NodeId::new(2)).unwrap().kind else {
        panic!("expected text at node 2");
    };
    assert_eq!(
        hero_text.text_style,
        TextStyleId::new_unchecked("body".to_owned())
    );
    assert_eq!(hero_text.align, TextAlign::Center);
    assert_eq!(hero_text.runs.len(), 9);
    assert_eq!(
        hero_text.runs[0],
        ValidatedInline::Text("Line 1\nLine\u{00A0}2\u{2060}中文".to_owned())
    );
    assert_eq!(hero_text.runs[6], ValidatedInline::PageNumber);
    assert_eq!(hero_text.runs[7], ValidatedInline::TotalPages);
    assert_eq!(
        hero_text.runs[8],
        ValidatedInline::PageRef {
            target_id: PageId::new_unchecked("exhibits".to_owned()),
            target_page_index: 1,
        }
    );
    if let ValidatedInline::Span { style, .. } = &hero_text.runs[5] {
        assert_eq!(
            style.font_role,
            Some(FontRoleId::new_unchecked("mono".to_owned()))
        );
        assert_eq!(style.size, Some(pt(9.0)));
        assert_eq!(style.weight, Some(500));
        assert_eq!(style.italic, Some(true));
        assert_eq!(style.letter_spacing, Some(pt(-0.25)));
        assert_eq!(
            style.color,
            Some(ColorSpec::Literal(Rgba {
                r: 0xFF,
                g: 0x00,
                b: 0xAA,
                a: 0xFF,
            }))
        );
        assert_eq!(style.tnum, Some(true));
    } else {
        panic!("expected span at run 5");
    }

    // Verify per-side stroke on node 4 and normalized empty stroke -> None on node 6.
    let ValidatedNode::Box(per_side_box) = &doc_a.node(NodeId::new(4)).unwrap().kind else {
        panic!("expected box at node 4");
    };
    assert_eq!(per_side_box.radius.get().to_bits(), 0.0_f32.to_bits());
    assert_eq!(
        per_side_box.stroke,
        Some(ValidatedBoxStroke::PerSide(ValidatedBoxStrokeSides {
            top: None,
            right: None,
            bottom: None,
            left: Some(ValidatedStrokeSide {
                weight: pt(1.0),
                color: ColorSpec::Token(ColorId::new_unchecked("lightOnly".to_owned())),
                style: StrokeStyle::Dotted,
            }),
        }))
    );

    let ValidatedNode::Rule(rule) = &doc_a.node(NodeId::new(5)).unwrap().kind else {
        panic!("expected rule at node 5");
    };
    assert_eq!(rule.direction, Direction::Vertical);
    assert_eq!(rule.weight, pt(0.5));
    assert_eq!(rule.style, StrokeStyle::Dashed);

    let ValidatedNode::Box(empty_stroke_box) = &doc_a.node(NodeId::new(6)).unwrap().kind else {
        panic!("expected box at node 6");
    };
    assert_eq!(empty_stroke_box.stroke, None);
    assert_eq!(empty_stroke_box.radius, pt(8.0));

    // Verify backward pageRef on page 1 (node 7).
    let ValidatedNode::Text(page1_text) = &doc_a.node(NodeId::new(7)).unwrap().kind else {
        panic!("expected text at node 7");
    };
    assert_eq!(
        page1_text.runs[1],
        ValidatedInline::PageRef {
            target_id: PageId::new_unchecked("intro".to_owned()),
            target_page_index: 0,
        }
    );
}

// -----------------------------------------------------------------------------
// Scenario 2: Strict JSON schema rejection (deny_unknown_fields & zero IR sugar)
// -----------------------------------------------------------------------------

#[test]
fn scenario_2_strict_json_schema_rejection_returns_invalid_json() {
    let invalid_payloads = [
        "{not valid json".to_owned(),
        // Unknown top-level field.
        serde_json::to_string(&{
            let mut d = base_doc();
            d["schemaVersion"] = json!(1);
            d
        })
        .unwrap(),
        // Extra field on zero-field tagged variant Auto {}.
        serde_json::to_string(&{
            let mut d = base_doc();
            d["pages"][0]["root"] = json!({
                "type": "stack",
                "children": [{
                    "size": { "type": "auto", "extra": 1 },
                    "node": { "type": "box" }
                }]
            });
            d
        })
        .unwrap(),
        // Extra field on zero-field tagged variant PageNumber {}.
        serde_json::to_string(&{
            let mut d = base_doc();
            d["pages"][0]["root"]["runs"] = json!([{ "type": "pageNumber", "extra": true }]);
            d
        })
        .unwrap(),
        // Extra field on zero-field tagged variant TotalPages {}.
        serde_json::to_string(&{
            let mut d = base_doc();
            d["pages"][0]["root"]["runs"] = json!([{ "type": "totalPages", "extra": true }]);
            d
        })
        .unwrap(),
        // Forbidden leading/align on Inline::Span.style.
        serde_json::to_string(&{
            let mut d = base_doc();
            d["pages"][0]["root"]["runs"] = json!([{
                "type": "span",
                "style": { "leading": 16.0 },
                "runs": [{ "type": "text", "text": "x" }]
            }]);
            d
        })
        .unwrap(),
        serde_json::to_string(&{
            let mut d = base_doc();
            d["pages"][0]["root"]["runs"] = json!([{
                "type": "span",
                "style": { "align": "center" },
                "runs": [{ "type": "text", "text": "x" }]
            }]);
            d
        })
        .unwrap(),
        // Shorthand IR sugar.
        serde_json::to_string(&{
            let mut d = base_doc();
            d["pages"][0]["root"] = json!({ "type": "box", "padding": 12 });
            d
        })
        .unwrap(),
        serde_json::to_string(&{
            let mut d = base_doc();
            d["defaultPageSize"] = json!("A4");
            d
        })
        .unwrap(),
        serde_json::to_string(&{
            let mut d = base_doc();
            d["pages"][0]["fill"] = json!("#ffffff");
            d
        })
        .unwrap(),
        serde_json::to_string(&{
            let mut d = base_doc();
            d["pages"][0]["root"] = json!({
                "type": "stack",
                "children": [{ "size": "auto", "node": { "type": "box" } }]
            });
            d
        })
        .unwrap(),
        // Missing required fields.
        serde_json::to_string(&{
            let mut d = base_doc();
            d["themes"]["light"]["textStyles"]["body"]
                .as_object_mut()
                .unwrap()
                .remove("leading");
            d
        })
        .unwrap(),
        serde_json::to_string(&{
            let mut d = base_doc();
            d["pages"][0]["root"] = json!({ "type": "rule", "weight": 1.0, "color": "ink" });
            d
        })
        .unwrap(),
        serde_json::to_string(&{
            let mut d = base_doc();
            d["pages"][0]["root"] = json!({ "type": "stack" });
            d
        })
        .unwrap(),
        serde_json::to_string(&{
            let mut d = base_doc();
            d["pages"] = json!([{}]);
            d
        })
        .unwrap(),
    ];

    for payload in invalid_payloads {
        let err = ingest_json(&payload).unwrap_err();
        assert_eq!(err.code(), ErrorCode::InvalidJson, "payload: {payload}");
        assert_eq!(err.ast_path(), None);
    }
}

// -----------------------------------------------------------------------------
// Scenario 3: Document & page structural invariants
// -----------------------------------------------------------------------------

#[test]
fn scenario_3_document_and_page_structural_invariants() {
    // Empty pages.
    let mut empty = base_doc();
    empty["pages"] = json!([]);
    let err = ingest_value(&empty).unwrap_err();
    assert_eq!(err.code(), ErrorCode::EmptyDocument);
    assert_eq!(err.ast_path(), Some("pages"));

    // Duplicate Page.id points at the duplicate entry.
    let mut dup = base_doc();
    dup["pages"] = json!([
        { "type": "page", "id": "cover" },
        { "type": "page", "id": "cover" }
    ]);
    let err = ingest_value(&dup).unwrap_err();
    assert_eq!(err.code(), ErrorCode::DuplicatePageId);
    assert_eq!(err.ast_path(), Some("pages[1].id"));
    assert!(matches!(
        err,
        F10Error::DuplicatePageId { ref page_id, .. } if page_id == "cover"
    ));

    // Invalid Page.id (empty, contains '#', contains ASCII or Unicode whitespace).
    for bad_id in ["", "sec#1", "#anchor", "sec 1", "sec\u{00A0}1"] {
        let mut d = base_doc();
        d["pages"][0]["id"] = json!(bad_id);
        let err = ingest_value(&d).unwrap_err();
        assert_eq!(
            err.code(),
            ErrorCode::InvalidIdentifier,
            "expected InvalidIdentifier for page id {bad_id:?}"
        );
        assert_eq!(err.ast_path(), Some("pages[0].id"));
    }

    // Invalid Page.pageNumber (empty or whitespace-only).
    for bad_pn in ["", "   ", "\u{00A0}"] {
        let mut d = base_doc();
        d["pages"][0]["pageNumber"] = json!(bad_pn);
        let err = ingest_value(&d).unwrap_err();
        assert_eq!(err.code(), ErrorCode::InvalidIdentifier);
        assert_eq!(err.ast_path(), Some("pages[0].pageNumber"));
    }

    // Empty / whitespace-only Node.label, font family, and registry keys.
    let mut bad_label = base_doc();
    bad_label["pages"][0]["root"]["label"] = json!("   ");
    let err = ingest_value(&bad_label).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidIdentifier);
    assert_eq!(err.ast_path(), Some("pages[0].root.label"));

    let mut bad_family = base_doc();
    bad_family["themes"]["light"]["fonts"]["sans"] = json!(["  "]);
    let err = ingest_value(&bad_family).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidIdentifier);
    assert_eq!(err.ast_path(), Some("themes[\"light\"].fonts[\"sans\"][0]"));
}

// -----------------------------------------------------------------------------
// Scenario 4: Control-character hygiene
// -----------------------------------------------------------------------------

#[test]
fn scenario_4_control_character_hygiene_enforced_before_format_rules() {
    let cases: Vec<(Value, &str, u32)> = vec![
        (
            {
                let mut d = base_doc();
                d["metadata"] = json!({ "title": "Bad\nTitle" });
                d
            },
            "metadata.title",
            0x000A,
        ),
        (
            {
                let mut d = base_doc();
                d["metadata"] = json!({ "author": "A\rB" });
                d
            },
            "metadata.author",
            0x000D,
        ),
        (
            {
                let mut d = base_doc();
                d["metadata"] = json!({ "subject": "S\t1" });
                d
            },
            "metadata.subject",
            0x0009,
        ),
        (
            {
                let mut d = base_doc();
                d["metadata"] = json!({ "keywords": ["ok", "bad\u{0000}"] });
                d
            },
            "metadata.keywords[1]",
            0x0000,
        ),
        (
            {
                let mut d = base_doc();
                let light = d["themes"]["light"].clone();
                d["themes"]["bad\x7fkey"] = light;
                d
            },
            "themes[\"bad\\u007fkey\"]",
            0x007F,
        ),
        (
            {
                let mut d = base_doc();
                d["themes"]["light"]["colors"]["bad\u{0085}col"] = json!("#ffffff");
                d
            },
            "themes[\"light\"].colors[\"bad\\u0085col\"]",
            0x0085,
        ),
        (
            {
                let mut d = base_doc();
                d["themes"]["light"]["colors"]["ink"] = json!("#11\n2233");
                d
            },
            "themes[\"light\"].colors[\"ink\"]",
            0x000A,
        ),
        (
            {
                let mut d = base_doc();
                d["themes"]["light"]["fonts"]["bad\trole"] = json!(["Instrument Sans"]);
                d
            },
            "themes[\"light\"].fonts[\"bad\\trole\"]",
            0x0009,
        ),
        (
            {
                let mut d = base_doc();
                d["themes"]["light"]["fonts"]["sans"] = json!(["Instrument\rSans"]);
                d
            },
            "themes[\"light\"].fonts[\"sans\"][0]",
            0x000D,
        ),
        (
            {
                let mut d = base_doc();
                let body = d["themes"]["light"]["textStyles"]["body"].clone();
                d["themes"]["light"]["textStyles"]["bad\nstyle"] = body;
                d
            },
            "themes[\"light\"].textStyles[\"bad\\nstyle\"]",
            0x000A,
        ),
        (
            {
                let mut d = base_doc();
                d["pages"][0]["id"] = json!("p1\nnext");
                d
            },
            "pages[0].id",
            0x000A,
        ),
        (
            {
                let mut d = base_doc();
                d["pages"][0]["pageNumber"] = json!("1\t");
                d
            },
            "pages[0].pageNumber",
            0x0009,
        ),
        (
            {
                let mut d = base_doc();
                d["pages"][0]["root"]["label"] = json!("hdr\u{0085}");
                d
            },
            "pages[0].root.label",
            0x0085,
        ),
        (
            {
                let mut d = base_doc();
                d["pages"][0]["root"]["runs"] = json!([{
                    "type": "link",
                    "href": "https://example.com/\tfoo",
                    "runs": [{ "type": "text", "text": "x" }]
                }]);
                d
            },
            "pages[0].root.runs[0].href",
            0x0009,
        ),
        (
            {
                let mut d = base_doc();
                d["pages"][0]["root"]["runs"] = json!([{
                    "type": "pageRef",
                    "targetId": "p1\x7f"
                }]);
                d
            },
            "pages[0].root.runs[0].targetId",
            0x007F,
        ),
    ];

    for (doc, expected_path, expected_cp) in cases {
        let err = ingest_value(&doc).unwrap_err();
        assert_eq!(
            err.code(),
            ErrorCode::ControlCharacter,
            "expected ControlCharacter for {expected_path}, got {err:?}"
        );
        assert_eq!(err.ast_path(), Some(expected_path));
        assert!(matches!(
            err,
            F10Error::ControlCharacter { code_point, .. } if code_point == expected_cp
        ));
    }

    // Inline::Text rejects \r, \t, \0, \x7f, C1 controls U+0080..=U+009F.
    for (bad_char, expected_cp) in [
        ('\r', 0x000D_u32),
        ('\t', 0x0009),
        ('\0', 0x0000),
        ('\x7f', 0x007F),
        ('\u{0080}', 0x0080),
        ('\u{009F}', 0x009F),
    ] {
        let mut d = base_doc();
        d["pages"][0]["root"]["runs"] =
            json!([{ "type": "text", "text": format!("a{bad_char}b") }]);
        let err = ingest_value(&d).unwrap_err();
        assert_eq!(err.code(), ErrorCode::ControlCharacter);
        assert_eq!(err.ast_path(), Some("pages[0].root.runs[0].text"));
        assert!(matches!(
            err,
            F10Error::ControlCharacter { code_point, .. } if code_point == expected_cp
        ));
    }

    // Inline::Text accepts \n, NBSP, Word Joiner, and CJK.
    let mut ok = base_doc();
    ok["pages"][0]["root"]["runs"] =
        json!([{ "type": "text", "text": "Line 1\nLine\u{00A0}2\u{2060}日本語・中文" }]);
    assert!(ingest_value(&ok).is_ok());
}

// -----------------------------------------------------------------------------
// Scenario 5: Disjoint Color / ColorSpec & LinearGradient validation
// -----------------------------------------------------------------------------

#[test]
fn scenario_5_color_hex_parsing_disjoint_tokens_and_gradients() {
    // Valid 6- and 8-digit mixed-case hex parse to exact Rgba.
    let mut valid = base_doc();
    valid["themes"]["light"]["colors"]["hex6"] = json!("#aB12cD");
    valid["themes"]["light"]["colors"]["hex8"] = json!("#012345eF");
    let doc = ingest_value(&valid).unwrap();
    assert_eq!(
        doc.themes["light"].colors["hex6"],
        Rgba {
            r: 0xAB,
            g: 0x12,
            b: 0xCD,
            a: 0xFF
        }
    );
    assert_eq!(
        doc.themes["light"].colors["hex8"],
        Rgba {
            r: 0x01,
            g: 0x23,
            b: 0x45,
            a: 0xEF
        }
    );

    // ColorId key starting with '#' -> InvalidIdentifier.
    let mut hash_key = base_doc();
    hash_key["themes"]["light"]["colors"]["#primary"] = json!("#112233");
    let err = ingest_value(&hash_key).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidIdentifier);
    assert_eq!(
        err.ast_path(),
        Some("themes[\"light\"].colors[\"#primary\"]")
    );

    // Malformed hex and token alias in Theme.colors -> InvalidColor.
    for bad_hex in [
        "#fff",
        "#ffff",
        "#12345",
        "#1234567",
        "#123456789",
        "#GGGGGG",
        "#",
        "ink",
        "",
    ] {
        let mut d = base_doc();
        d["themes"]["light"]["colors"]["bad"] = json!(bad_hex);
        let err = ingest_value(&d).unwrap_err();
        assert_eq!(
            err.code(),
            ErrorCode::InvalidColor,
            "expected InvalidColor for Theme.colors value {bad_hex:?}"
        );
        assert_eq!(err.ast_path(), Some("themes[\"light\"].colors[\"bad\"]"));
    }

    // Malformed hex in ColorSpec field -> InvalidColor.
    for bad_hex in ["#fff", "#ffff", "#12345", "#GGGGGG", "#"] {
        let mut d = base_doc();
        d["pages"][0]["fill"] = json!({ "type": "solid", "color": bad_hex });
        let err = ingest_value(&d).unwrap_err();
        assert_eq!(err.code(), ErrorCode::InvalidColor);
        assert_eq!(err.ast_path(), Some("pages[0].fill.color"));
    }

    // Empty / whitespace-only ColorSpec token -> InvalidIdentifier (distinct from UnknownColorToken).
    for blank_token in ["", "   "] {
        let mut d = base_doc();
        d["pages"][0]["fill"] = json!({ "type": "solid", "color": blank_token });
        let err = ingest_value(&d).unwrap_err();
        assert_eq!(err.code(), ErrorCode::InvalidIdentifier);
        assert_eq!(err.ast_path(), Some("pages[0].fill.color"));
    }

    // Invalid LinearGradient cases.
    let bad_gradients: Vec<(Value, &str)> = vec![
        (
            json!({
                "type": "linearGradient",
                "start": { "x": 0.0, "y": 0.0 },
                "end": { "x": 1.0, "y": 0.0 },
                "stops": []
            }),
            "pages[0].fill.stops",
        ),
        (
            json!({
                "type": "linearGradient",
                "start": { "x": 0.0, "y": 0.0 },
                "end": { "x": 1.0, "y": 0.0 },
                "stops": [{ "offset": 0.0, "color": "bg" }]
            }),
            "pages[0].fill.stops",
        ),
        (
            json!({
                "type": "linearGradient",
                "start": { "x": -0.1, "y": 0.0 },
                "end": { "x": 1.0, "y": 0.0 },
                "stops": [
                    { "offset": 0.0, "color": "bg" },
                    { "offset": 1.0, "color": "ink" }
                ]
            }),
            "pages[0].fill.start.x",
        ),
        (
            json!({
                "type": "linearGradient",
                "start": { "x": 0.0, "y": 0.0 },
                "end": { "x": 1.0, "y": 1.01 },
                "stops": [
                    { "offset": 0.0, "color": "bg" },
                    { "offset": 1.0, "color": "ink" }
                ]
            }),
            "pages[0].fill.end.y",
        ),
        (
            json!({
                "type": "linearGradient",
                "start": { "x": 0.0, "y": 0.0 },
                "end": { "x": 1.0, "y": 0.0 },
                "stops": [
                    { "offset": -0.01, "color": "bg" },
                    { "offset": 1.0, "color": "ink" }
                ]
            }),
            "pages[0].fill.stops[0].offset",
        ),
        (
            json!({
                "type": "linearGradient",
                "start": { "x": 0.0, "y": 0.0 },
                "end": { "x": 1.0, "y": 0.0 },
                "stops": [
                    { "offset": 0.0, "color": "bg" },
                    { "offset": 1.01, "color": "ink" }
                ]
            }),
            "pages[0].fill.stops[1].offset",
        ),
        (
            json!({
                "type": "linearGradient",
                "start": { "x": 0.0, "y": 0.0 },
                "end": { "x": 1.0, "y": 0.0 },
                "stops": [
                    { "offset": 0.6, "color": "bg" },
                    { "offset": 0.4, "color": "ink" }
                ]
            }),
            "pages[0].fill.stops[1].offset",
        ),
        (
            json!({
                "type": "linearGradient",
                "start": { "x": 0.5, "y": 0.5 },
                "end": { "x": 0.5, "y": 0.5 },
                "stops": [
                    { "offset": 0.0, "color": "bg" },
                    { "offset": 1.0, "color": "ink" }
                ]
            }),
            "pages[0].fill",
        ),
    ];

    for (fill, expected_path) in bad_gradients {
        let mut d = base_doc();
        d["pages"][0]["fill"] = fill;
        let err = ingest_value(&d).unwrap_err();
        assert_eq!(err.code(), ErrorCode::InvalidValue);
        assert_eq!(err.ast_path(), Some(expected_path));
    }
}

// -----------------------------------------------------------------------------
// Scenario 6: Numeric bounds, INVALID_BOX_SIZING, and INVALID_BOX_STROKE
// -----------------------------------------------------------------------------

#[test]
fn scenario_6_numeric_bounds_box_sizing_and_box_stroke_invariants() {
    let invalid_value_cases: Vec<(Value, &str)> = vec![
        // Negative >= 0 geometry.
        (
            {
                let mut d = base_doc();
                d["pages"][0]["root"] = json!({ "type": "box", "width": -1.0 });
                d
            },
            "pages[0].root.width",
        ),
        (
            {
                let mut d = base_doc();
                d["pages"][0]["root"] = json!({ "type": "box", "height": -0.5 });
                d
            },
            "pages[0].root.height",
        ),
        (
            {
                let mut d = base_doc();
                d["pages"][0]["root"] = json!({ "type": "box", "maxWidth": -2.0 });
                d
            },
            "pages[0].root.maxWidth",
        ),
        (
            {
                let mut d = base_doc();
                d["pages"][0]["root"] = json!({
                    "type": "box",
                    "padding": { "top": 0.0, "right": -1.0, "bottom": 0.0, "left": 0.0 }
                });
                d
            },
            "pages[0].root.padding.right",
        ),
        (
            {
                let mut d = base_doc();
                d["pages"][0]["root"] = json!({ "type": "box", "radius": -0.1 });
                d
            },
            "pages[0].root.radius",
        ),
        (
            {
                let mut d = base_doc();
                d["pages"][0]["root"] = json!({ "type": "stack", "gap": -1.0, "children": [] });
                d
            },
            "pages[0].root.gap",
        ),
        (
            {
                let mut d = base_doc();
                d["pages"][0]["root"] = json!({ "type": "row", "gap": -1.0, "children": [] });
                d
            },
            "pages[0].root.gap",
        ),
        // Non-positive (> 0) fields.
        (
            {
                let mut d = base_doc();
                d["defaultPageSize"]["width"] = json!(0.0);
                d
            },
            "defaultPageSize.width",
        ),
        (
            {
                let mut d = base_doc();
                d["pages"][0]["size"] = json!({ "width": 100.0, "height": -5.0 });
                d
            },
            "pages[0].size.height",
        ),
        (
            {
                let mut d = base_doc();
                d["pages"][0]["root"] = json!({ "type": "box", "aspect": 0.0 });
                d
            },
            "pages[0].root.aspect",
        ),
        (
            {
                let mut d = base_doc();
                d["pages"][0]["root"] = json!({
                    "type": "stack",
                    "children": [{
                        "size": { "type": "flex", "weight": 0.0 },
                        "node": { "type": "box" }
                    }]
                });
                d
            },
            "pages[0].root.children[0].size.weight",
        ),
        (
            {
                let mut d = base_doc();
                d["pages"][0]["root"] = json!({
                    "type": "box",
                    "stroke": { "top": { "weight": 0.0, "color": "ink" } }
                });
                d
            },
            "pages[0].root.stroke.top.weight",
        ),
        (
            {
                let mut d = base_doc();
                d["pages"][0]["root"] = json!({
                    "type": "rule",
                    "direction": "horizontal",
                    "weight": -0.5,
                    "color": "ink"
                });
                d
            },
            "pages[0].root.weight",
        ),
        (
            {
                let mut d = base_doc();
                d["themes"]["light"]["textStyles"]["body"]["size"] = json!(0.0);
                d
            },
            "themes[\"light\"].textStyles[\"body\"].size",
        ),
        (
            {
                let mut d = base_doc();
                d["themes"]["light"]["textStyles"]["body"]["leading"] = json!(-1.0);
                d
            },
            "themes[\"light\"].textStyles[\"body\"].leading",
        ),
        (
            {
                let mut d = base_doc();
                d["pages"][0]["root"]["runs"] = json!([{
                    "type": "span",
                    "style": { "size": 0.0 },
                    "runs": [{ "type": "text", "text": "x" }]
                }]);
                d
            },
            "pages[0].root.runs[0].style.size",
        ),
        // Out-of-range opacity.
        (
            {
                let mut d = base_doc();
                d["pages"][0]["root"] = json!({ "type": "box", "opacity": -0.01 });
                d
            },
            "pages[0].root.opacity",
        ),
        (
            {
                let mut d = base_doc();
                d["pages"][0]["root"] = json!({ "type": "box", "opacity": 1.01 });
                d
            },
            "pages[0].root.opacity",
        ),
        // Out-of-range font weights.
        (
            {
                let mut d = base_doc();
                d["themes"]["light"]["textStyles"]["body"]["weight"] = json!(0);
                d
            },
            "themes[\"light\"].textStyles[\"body\"].weight",
        ),
        (
            {
                let mut d = base_doc();
                d["themes"]["light"]["textStyles"]["body"]["weight"] = json!(1001);
                d
            },
            "themes[\"light\"].textStyles[\"body\"].weight",
        ),
        (
            {
                let mut d = base_doc();
                d["themes"]["light"]["textStyles"]["body"]["strongWeight"] = json!(0);
                d
            },
            "themes[\"light\"].textStyles[\"body\"].strongWeight",
        ),
        (
            {
                let mut d = base_doc();
                d["themes"]["light"]["textStyles"]["body"]["strongWeight"] = json!(1001);
                d
            },
            "themes[\"light\"].textStyles[\"body\"].strongWeight",
        ),
        (
            {
                let mut d = base_doc();
                d["pages"][0]["root"]["runs"] = json!([{
                    "type": "span",
                    "style": { "weight": 1001 },
                    "runs": [{ "type": "text", "text": "x" }]
                }]);
                d
            },
            "pages[0].root.runs[0].style.weight",
        ),
        // Empty font stack.
        (
            {
                let mut d = base_doc();
                d["themes"]["light"]["fonts"]["sans"] = json!([]);
                d
            },
            "themes[\"light\"].fonts[\"sans\"]",
        ),
    ];

    for (doc, expected_path) in invalid_value_cases {
        let err = ingest_value(&doc).unwrap_err();
        assert_eq!(
            err.code(),
            ErrorCode::InvalidValue,
            "expected InvalidValue at {expected_path}, got {err:?}"
        );
        assert_eq!(err.ast_path(), Some(expected_path));
    }

    // Negative finite letterSpacing succeeds on both TextStyle and SpanStyle.
    let mut neg_ls = base_doc();
    neg_ls["themes"]["light"]["textStyles"]["body"]["letterSpacing"] = json!(-0.75);
    neg_ls["pages"][0]["root"]["runs"] = json!([{
        "type": "span",
        "style": { "letterSpacing": -1.25 },
        "runs": [{ "type": "text", "text": "tight" }]
    }]);
    let validated = ingest_value(&neg_ls).unwrap();
    assert_eq!(
        validated.themes["light"].text_styles["body"].letter_spacing,
        pt(-0.75)
    );

    // Non-finite f32 (NaN / INFINITY / NEG_INFINITY) via validate_document.
    let base_spec: DocumentSpec = serde_json::from_value(base_doc()).unwrap();
    for bad_f32 in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        let mut s = base_spec.clone();
        s.default_page_size.width = bad_f32;
        let err = validate_document(&s).unwrap_err();
        assert_eq!(err.code(), ErrorCode::InvalidValue);
        assert_eq!(err.ast_path(), Some("defaultPageSize.width"));

        let mut s = base_spec.clone();
        s.themes
            .get_mut("light")
            .unwrap()
            .text_styles
            .get_mut("body")
            .unwrap()
            .letter_spacing = bad_f32;
        let err = validate_document(&s).unwrap_err();
        assert_eq!(err.code(), ErrorCode::InvalidValue);
        assert_eq!(
            err.ast_path(),
            Some("themes[\"light\"].textStyles[\"body\"].letterSpacing")
        );

        let mut s = base_spec.clone();
        let PageEntrySpec::Page(page) = &mut s.pages[0];
        page.root = Some(NodeSpec::Box(BoxSpec {
            id: None,
            width: None,
            height: None,
            max_width: None,
            aspect: Some(bad_f32),
            padding: None,
            fill: None,
            stroke: None,
            radius: 0.0,
            clip: false,
            opacity: 1.0,
            align: Align::Start,
            valign: Align::Start,
            theme: None,
            label: None,
            anchor: None,
            child: None,
        }));
        let err = validate_document(&s).unwrap_err();
        assert_eq!(err.code(), ErrorCode::InvalidValue);
        assert_eq!(err.ast_path(), Some("pages[0].root.aspect"));

        let mut s = base_spec.clone();
        let PageEntrySpec::Page(page) = &mut s.pages[0];
        page.root = Some(NodeSpec::Box(BoxSpec {
            id: None,
            width: None,
            height: None,
            max_width: None,
            aspect: None,
            padding: Some(EdgesSpec {
                top: 0.0,
                right: 0.0,
                bottom: bad_f32,
                left: 0.0,
            }),
            fill: None,
            stroke: None,
            radius: 0.0,
            clip: false,
            opacity: 1.0,
            align: Align::Start,
            valign: Align::Start,
            theme: None,
            label: None,
            anchor: None,
            child: None,
        }));
        let err = validate_document(&s).unwrap_err();
        assert_eq!(err.code(), ErrorCode::InvalidValue);
        assert_eq!(err.ast_path(), Some("pages[0].root.padding.bottom"));

        let mut s = base_spec.clone();
        let PageEntrySpec::Page(page) = &mut s.pages[0];
        page.root = Some(NodeSpec::Box(BoxSpec {
            id: None,
            width: None,
            height: None,
            max_width: None,
            aspect: None,
            padding: None,
            fill: None,
            stroke: None,
            radius: 0.0,
            clip: false,
            opacity: bad_f32,
            align: Align::Start,
            valign: Align::Start,
            theme: None,
            label: None,
            anchor: None,
            child: None,
        }));
        let err = validate_document(&s).unwrap_err();
        assert_eq!(err.code(), ErrorCode::InvalidValue);
        assert_eq!(err.ast_path(), Some("pages[0].root.opacity"));

        let mut s = base_spec.clone();
        let PageEntrySpec::Page(page) = &mut s.pages[0];
        page.fill = Some(FillSpec::LinearGradient {
            start: GradientPointSpec { x: 0.0, y: bad_f32 },
            end: GradientPointSpec { x: 1.0, y: 1.0 },
            stops: vec![
                GradientStopSpec {
                    offset: 0.0,
                    color: "bg".to_owned(),
                },
                GradientStopSpec {
                    offset: 1.0,
                    color: "ink".to_owned(),
                },
            ],
        });
        let err = validate_document(&s).unwrap_err();
        assert_eq!(err.code(), ErrorCode::InvalidValue);
        assert_eq!(err.ast_path(), Some("pages[0].fill.start.y"));
    }

    // Forbidden box sizing combinations -> InvalidBoxSizing.
    for bad_box in [
        json!({ "type": "box", "width": 100.0, "maxWidth": 200.0 }),
        json!({ "type": "box", "width": 100.0, "height": 50.0, "aspect": 2.0 }),
    ] {
        let mut d = base_doc();
        d["pages"][0]["root"] = bad_box;
        let err = ingest_value(&d).unwrap_err();
        assert_eq!(err.code(), ErrorCode::InvalidBoxSizing);
        assert_eq!(err.ast_path(), Some("pages[0].root"));
    }

    // Valid box sizing combinations including maxWidth + height + aspect.
    for ok_box in [
        json!({ "type": "box", "maxWidth": 200.0, "height": 100.0, "aspect": 1.5 }),
        json!({ "type": "box", "width": 200.0, "aspect": 1.5 }),
        json!({ "type": "box", "height": 100.0, "aspect": 1.5 }),
    ] {
        let mut d = base_doc();
        d["pages"][0]["root"] = ok_box;
        assert!(ingest_value(&d).is_ok());
    }

    // Per-side stroke (1–3 sides or mismatched 4 sides) + radius > 0 -> InvalidBoxStroke.
    let bad_strokes = [
        json!({ "top": { "weight": 1.0, "color": "ink" } }),
        json!({
            "top": { "weight": 1.0, "color": "ink" },
            "bottom": { "weight": 1.0, "color": "ink" }
        }),
        json!({
            "top": { "weight": 1.0, "color": "ink" },
            "right": { "weight": 1.0, "color": "ink" },
            "bottom": { "weight": 1.0, "color": "ink" }
        }),
        // Mismatched weight.
        json!({
            "top": { "weight": 2.0, "color": "ink" },
            "right": { "weight": 1.0, "color": "ink" },
            "bottom": { "weight": 1.0, "color": "ink" },
            "left": { "weight": 1.0, "color": "ink" }
        }),
        // Mismatched color.
        json!({
            "top": { "weight": 1.0, "color": "ink" },
            "right": { "weight": 1.0, "color": "accent" },
            "bottom": { "weight": 1.0, "color": "ink" },
            "left": { "weight": 1.0, "color": "ink" }
        }),
        // Mismatched style.
        json!({
            "top": { "weight": 1.0, "color": "ink", "style": "dashed" },
            "right": { "weight": 1.0, "color": "ink", "style": "solid" },
            "bottom": { "weight": 1.0, "color": "ink", "style": "solid" },
            "left": { "weight": 1.0, "color": "ink", "style": "solid" }
        }),
        // Token vs equivalent-RGBA literal is distinct in Pass 1 (PerSide).
        json!({
            "top": { "weight": 1.0, "color": "ink" },
            "right": { "weight": 1.0, "color": "#111827" },
            "bottom": { "weight": 1.0, "color": "ink" },
            "left": { "weight": 1.0, "color": "ink" }
        }),
    ];
    for stroke in bad_strokes {
        let mut d = base_doc();
        d["pages"][0]["root"] = json!({
            "type": "box",
            "radius": 4.0,
            "stroke": stroke
        });
        let err = ingest_value(&d).unwrap_err();
        assert_eq!(err.code(), ErrorCode::InvalidBoxStroke);
        assert_eq!(err.ast_path(), Some("pages[0].root"));
    }

    // Uniform 4-side stroke + radius > 0 and empty stroke {} + radius > 0 both succeed.
    let mut uniform_ok = base_doc();
    uniform_ok["pages"][0]["root"] = json!({
        "type": "box",
        "radius": 4.0,
        "stroke": {
            "top": { "weight": 1.0, "color": "ink", "style": "dashed" },
            "right": { "weight": 1.0, "color": "ink", "style": "dashed" },
            "bottom": { "weight": 1.0, "color": "ink", "style": "dashed" },
            "left": { "weight": 1.0, "color": "ink", "style": "dashed" }
        }
    });
    let doc = ingest_value(&uniform_ok).unwrap();
    let ValidatedNode::Box(b) = &doc.node(NodeId::new(0)).unwrap().kind else {
        panic!("expected box");
    };
    assert!(matches!(b.stroke, Some(ValidatedBoxStroke::Uniform(_))));

    let mut empty_ok = base_doc();
    empty_ok["pages"][0]["root"] = json!({
        "type": "box",
        "radius": 4.0,
        "stroke": {}
    });
    let doc = ingest_value(&empty_ok).unwrap();
    let ValidatedNode::Box(b) = &doc.node(NodeId::new(0)).unwrap().kind else {
        panic!("expected box");
    };
    assert_eq!(b.stroke, None);
}

// -----------------------------------------------------------------------------
// Scenario 7: Lexical theme scoping & token ref validation
// -----------------------------------------------------------------------------

#[test]
fn scenario_7_lexical_theme_scoping_and_eager_unused_theme_validation() {
    // Unknown defaultTheme (including empty themes map), Page.theme, box.theme -> UnknownTheme.
    let mut empty_themes = base_doc();
    empty_themes["themes"] = json!({});
    let err = ingest_value(&empty_themes).unwrap_err();
    assert_eq!(err.code(), ErrorCode::UnknownTheme);
    assert_eq!(err.ast_path(), Some("defaultTheme"));

    let mut bad_default = base_doc();
    bad_default["defaultTheme"] = json!("missing");
    let err = ingest_value(&bad_default).unwrap_err();
    assert_eq!(err.code(), ErrorCode::UnknownTheme);
    assert_eq!(err.ast_path(), Some("defaultTheme"));

    let mut bad_page_theme = base_doc();
    bad_page_theme["pages"][0]["theme"] = json!("missing");
    let err = ingest_value(&bad_page_theme).unwrap_err();
    assert_eq!(err.code(), ErrorCode::UnknownTheme);
    assert_eq!(err.ast_path(), Some("pages[0].theme"));

    let mut bad_box_theme = base_doc();
    bad_box_theme["pages"][0]["root"] = json!({ "type": "box", "theme": "missing" });
    let err = ingest_value(&bad_box_theme).unwrap_err();
    assert_eq!(err.code(), ErrorCode::UnknownTheme);
    assert_eq!(err.ast_path(), Some("pages[0].root.theme"));

    // Unknown fontRole in TextStyle and SpanStyle -> UnknownFontRole.
    let mut bad_style_role = base_doc();
    bad_style_role["themes"]["light"]["textStyles"]["body"]["fontRole"] = json!("serif");
    let err = ingest_value(&bad_style_role).unwrap_err();
    assert_eq!(err.code(), ErrorCode::UnknownFontRole);
    assert_eq!(
        err.ast_path(),
        Some("themes[\"light\"].textStyles[\"body\"].fontRole")
    );
    assert!(matches!(
        err,
        F10Error::UnknownFontRole { ref theme, ref role, .. } if theme == "light" && role == "serif"
    ));

    let mut bad_span_role = base_doc();
    bad_span_role["pages"][0]["root"]["runs"] = json!([{
        "type": "span",
        "style": { "fontRole": "serif" },
        "runs": [{ "type": "text", "text": "x" }]
    }]);
    let err = ingest_value(&bad_span_role).unwrap_err();
    assert_eq!(err.code(), ErrorCode::UnknownFontRole);
    assert_eq!(err.ast_path(), Some("pages[0].root.runs[0].style.fontRole"));

    // Unknown textStyle -> UnknownTextStyle.
    let mut bad_text_style = base_doc();
    bad_text_style["pages"][0]["root"]["textStyle"] = json!("darkTitle");
    let err = ingest_value(&bad_text_style).unwrap_err();
    assert_eq!(err.code(), ErrorCode::UnknownTextStyle);
    assert_eq!(err.ast_path(), Some("pages[0].root.textStyle"));
    assert!(matches!(
        err,
        F10Error::UnknownTextStyle { ref theme, ref style, .. }
            if theme == "light" && style == "darkTitle"
    ));

    // Span textStyle validation: unknown, empty/control char, and scoped theme resolution.
    let mut bad_span_style = base_doc();
    bad_span_style["pages"][0]["root"]["runs"] = json!([{
        "type": "span",
        "style": { "textStyle": "darkTitle" },
        "runs": [{ "type": "text", "text": "x" }]
    }]);
    let err = ingest_value(&bad_span_style).unwrap_err();
    assert_eq!(err.code(), ErrorCode::UnknownTextStyle);
    assert_eq!(
        err.ast_path(),
        Some("pages[0].root.runs[0].style.textStyle")
    );
    assert!(matches!(
        err,
        F10Error::UnknownTextStyle { ref theme, ref style, .. }
            if theme == "light" && style == "darkTitle"
    ));

    let mut ctrl_span_style = base_doc();
    ctrl_span_style["pages"][0]["root"]["runs"] = json!([{
        "type": "span",
        "style": { "textStyle": "bad\nstyle" },
        "runs": [{ "type": "text", "text": "x" }]
    }]);
    let err = ingest_value(&ctrl_span_style).unwrap_err();
    assert_eq!(err.code(), ErrorCode::ControlCharacter);
    assert_eq!(
        err.ast_path(),
        Some("pages[0].root.runs[0].style.textStyle")
    );

    let mut empty_span_style = base_doc();
    empty_span_style["pages"][0]["root"]["runs"] = json!([{
        "type": "span",
        "style": { "textStyle": "   " },
        "runs": [{ "type": "text", "text": "x" }]
    }]);
    let err = ingest_value(&empty_span_style).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidIdentifier);
    assert_eq!(
        err.ast_path(),
        Some("pages[0].root.runs[0].style.textStyle")
    );

    let mut scoped_span_style = base_doc();
    scoped_span_style["pages"][0]["root"] = json!({
        "type": "box",
        "theme": "dark",
        "child": {
            "type": "text",
            "textStyle": "body",
            "runs": [{
                "type": "span",
                "style": { "textStyle": "darkTitle", "color": "darkOnly" },
                "runs": [{ "type": "text", "text": "ok" }]
            }]
        }
    });
    assert!(ingest_value(&scoped_span_style).is_ok());

    // Unknown color token across text, textStyle optional colors, rule, stroke, gradient, span.
    let unknown_color_cases: Vec<(Value, &str)> = vec![
        (
            {
                let mut d = base_doc();
                d["pages"][0]["root"]["color"] = json!("darkOnly");
                d
            },
            "pages[0].root.color",
        ),
        (
            {
                let mut d = base_doc();
                d["themes"]["light"]["textStyles"]["body"]["strongColor"] = json!("darkOnly");
                d
            },
            "themes[\"light\"].textStyles[\"body\"].strongColor",
        ),
        (
            {
                let mut d = base_doc();
                d["themes"]["light"]["textStyles"]["body"]["linkColor"] = json!("darkOnly");
                d
            },
            "themes[\"light\"].textStyles[\"body\"].linkColor",
        ),
        (
            {
                let mut d = base_doc();
                d["pages"][0]["root"] = json!({
                    "type": "rule",
                    "direction": "horizontal",
                    "weight": 1.0,
                    "color": "darkOnly"
                });
                d
            },
            "pages[0].root.color",
        ),
        (
            {
                let mut d = base_doc();
                d["pages"][0]["root"] = json!({
                    "type": "box",
                    "stroke": { "bottom": { "weight": 1.0, "color": "darkOnly" } }
                });
                d
            },
            "pages[0].root.stroke.bottom.color",
        ),
        (
            {
                let mut d = base_doc();
                d["pages"][0]["fill"] = json!({
                    "type": "linearGradient",
                    "start": { "x": 0.0, "y": 0.0 },
                    "end": { "x": 1.0, "y": 0.0 },
                    "stops": [
                        { "offset": 0.0, "color": "bg" },
                        { "offset": 1.0, "color": "darkOnly" }
                    ]
                });
                d
            },
            "pages[0].fill.stops[1].color",
        ),
        (
            {
                let mut d = base_doc();
                d["pages"][0]["root"]["runs"] = json!([{
                    "type": "span",
                    "style": { "color": "darkOnly" },
                    "runs": [{ "type": "text", "text": "x" }]
                }]);
                d
            },
            "pages[0].root.runs[0].style.color",
        ),
    ];
    for (doc, expected_path) in unknown_color_cases {
        let err = ingest_value(&doc).unwrap_err();
        assert_eq!(err.code(), ErrorCode::UnknownColorToken);
        assert_eq!(err.ast_path(), Some(expected_path));
        assert!(matches!(
            err,
            F10Error::UnknownColorToken { ref theme, ref token, .. }
                if theme == "light" && token == "darkOnly"
        ));
    }

    // Unused broken theme is rejected eagerly even when defaultTheme and all pages use "light".
    let mut broken_unused = base_doc();
    broken_unused["themes"]["unused"] = json!({
        "colors": { "ink": "#111827" },
        "fonts": { "sans": ["Instrument Sans"] },
        "textStyles": {
            "bad": {
                "fontRole": "missingRole",
                "size": 10.0,
                "weight": 400,
                "leading": 14.0,
                "color": "ink"
            }
        },
        "tableStyles": {}
    });
    let err = ingest_value(&broken_unused).unwrap_err();
    assert_eq!(err.code(), ErrorCode::UnknownFontRole);
    assert_eq!(
        err.ast_path(),
        Some("themes[\"unused\"].textStyles[\"bad\"].fontRole")
    );

    // box.theme activates BEFORE box.fill and box.stroke, and restores to parent theme for siblings.
    let mut scoped = base_doc();
    scoped["pages"][0]["root"] = json!({
        "type": "stack",
        "children": [
            {
                "node": {
                    "type": "box",
                    "theme": "dark",
                    "fill": { "type": "solid", "color": "darkOnly" },
                    "stroke": { "top": { "weight": 1.0, "color": "darkOnly" } },
                    "child": {
                        "type": "text",
                        "textStyle": "darkTitle",
                        "color": "darkOnly",
                        "runs": [{ "type": "text", "text": "in dark" }]
                    }
                }
            },
            {
                "node": {
                    "type": "text",
                    "textStyle": "lightTitle",
                    "color": "lightOnly",
                    "runs": [{ "type": "text", "text": "back in light" }]
                }
            }
        ]
    });
    let doc = ingest_value(&scoped).unwrap();
    assert_eq!(
        doc.node(NodeId::new(0)).unwrap().active_theme.as_str(),
        "light"
    );
    assert_eq!(
        doc.node(NodeId::new(1)).unwrap().active_theme.as_str(),
        "dark"
    );
    assert_eq!(
        doc.node(NodeId::new(2)).unwrap().active_theme.as_str(),
        "dark"
    );
    assert_eq!(
        doc.node(NodeId::new(3)).unwrap().active_theme.as_str(),
        "light"
    );

    // Confirm box.fill cannot use parent's light-only token after switching box.theme to "dark".
    let mut leak = base_doc();
    leak["pages"][0]["root"] = json!({
        "type": "box",
        "theme": "dark",
        "fill": { "type": "solid", "color": "lightOnly" }
    });
    let err = ingest_value(&leak).unwrap_err();
    assert_eq!(err.code(), ErrorCode::UnknownColorToken);
    assert_eq!(err.ast_path(), Some("pages[0].root.fill.color"));
    assert!(matches!(
        err,
        F10Error::UnknownColorToken { ref theme, ref token, .. }
            if theme == "dark" && token == "lightOnly"
    ));

    // Confirm Page.theme activates BEFORE Page.fill.
    let mut page_scoped = base_doc();
    page_scoped["pages"][0]["theme"] = json!("dark");
    page_scoped["pages"][0]["fill"] = json!({ "type": "solid", "color": "darkOnly" });
    assert!(ingest_value(&page_scoped).is_ok());

    page_scoped["pages"][0]["fill"] = json!({ "type": "solid", "color": "lightOnly" });
    let err = ingest_value(&page_scoped).unwrap_err();
    assert_eq!(err.code(), ErrorCode::UnknownColorToken);
    assert_eq!(err.ast_path(), Some("pages[0].fill.color"));
    assert!(matches!(
        err,
        F10Error::UnknownColorToken { ref theme, .. } if theme == "dark"
    ));
}

// -----------------------------------------------------------------------------
// Scenario 8: Inline nesting, external URL links & pageRef targets
// -----------------------------------------------------------------------------

#[test]
fn scenario_8_inline_nesting_external_urls_and_page_refs() {
    // Direct and indirect nested link -> NestedInline { kind: Link }.
    let nested_links = [
        (
            json!([{
                "type": "link",
                "href": "https://a.com",
                "runs": [{
                    "type": "link",
                    "href": "https://b.com",
                    "runs": [{ "type": "text", "text": "x" }]
                }]
            }]),
            "pages[0].root.runs[0].runs[0]",
        ),
        (
            json!([{
                "type": "link",
                "href": "https://a.com",
                "runs": [{
                    "type": "strong",
                    "runs": [{
                        "type": "span",
                        "style": { "italic": true },
                        "runs": [{
                            "type": "link",
                            "href": "https://b.com",
                            "runs": [{ "type": "text", "text": "x" }]
                        }]
                    }]
                }]
            }]),
            "pages[0].root.runs[0].runs[0].runs[0].runs[0]",
        ),
    ];
    for (runs, expected_path) in nested_links {
        let mut d = base_doc();
        d["pages"][0]["root"]["runs"] = runs;
        let err = ingest_value(&d).unwrap_err();
        assert_eq!(err.code(), ErrorCode::NestedInline);
        assert_eq!(err.ast_path(), Some(expected_path));
        assert!(matches!(
            err,
            F10Error::NestedInline {
                kind: NestedInlineKind::Link,
                ..
            }
        ));
    }

    // Direct and indirect nested sup -> NestedInline { kind: Sup }.
    let nested_sups = [
        (
            json!([{
                "type": "sup",
                "runs": [{
                    "type": "sup",
                    "runs": [{ "type": "text", "text": "2" }]
                }]
            }]),
            "pages[0].root.runs[0].runs[0]",
        ),
        (
            json!([{
                "type": "sup",
                "runs": [{
                    "type": "emph",
                    "runs": [{
                        "type": "sup",
                        "runs": [{ "type": "text", "text": "2" }]
                    }]
                }]
            }]),
            "pages[0].root.runs[0].runs[0].runs[0]",
        ),
    ];
    for (runs, expected_path) in nested_sups {
        let mut d = base_doc();
        d["pages"][0]["root"]["runs"] = runs;
        let err = ingest_value(&d).unwrap_err();
        assert_eq!(err.code(), ErrorCode::NestedInline);
        assert_eq!(err.ast_path(), Some(expected_path));
        assert!(matches!(
            err,
            F10Error::NestedInline {
                kind: NestedInlineKind::Sup,
                ..
            }
        ));
    }

    // Cross-nesting: sup inside link AND link inside sup both succeed.
    let mut cross = base_doc();
    cross["pages"][0]["root"]["runs"] = json!([
        {
            "type": "link",
            "href": "https://example.com",
            "runs": [{ "type": "sup", "runs": [{ "type": "text", "text": "1" }] }]
        },
        {
            "type": "sup",
            "runs": [{
                "type": "link",
                "href": "https://example.com",
                "runs": [{ "type": "text", "text": "2" }]
            }]
        }
    ]);
    assert!(ingest_value(&cross).is_ok());

    // Valid external URLs succeed.
    for valid_url in [
        "http://example.com",
        "https://example.com/a/b?x=1&y=2#top",
        "HTTPS://EXAMPLE.COM:443/path",
        "HTTP://localhost:8080",
        "http://[::1]:8080/health",
        "https://[2001:db8::1]/report",
        "mailto:ir@acme.com",
        "MAILTO:ir+deck@sub.acme.co.uk?subject=Q4%20Review",
        "mailto:admin@localhost",
    ] {
        let mut d = base_doc();
        d["pages"][0]["root"]["runs"] = json!([{
            "type": "link",
            "href": valid_url,
            "runs": [{ "type": "text", "text": "link" }]
        }]);
        assert!(
            ingest_value(&d).is_ok(),
            "expected valid URL to succeed: {valid_url}"
        );
    }

    // Disallowed / malformed URLs fail with InvalidLinkUrl.
    for bad_url in [
        "",
        "javascript:alert(1)",
        "file:///etc/passwd",
        "ftp://example.com/file.pdf",
        "/relative/path",
        "#",
        "#a#b",
        "#a b",
        "#a\u{00A0}b",
        "https://",
        "https:///path",
        "https://?query=1",
        "https://#frag",
        "https://example.com/has space",
        "https://example.com:65536",
        "https://example.com:+80",
        "https://example.com:",
        "https://:80",
        "https://[::1",
        "https://[not-ipv6]",
        "https://[::1]trailing",
        "https://[::1]:65536",
        "https://foo]bar",
        "https://example..com",
        "https://.example.com",
        "https://user@example.com",
        "https://foo\\bar",
        "https://foo<bar>",
        "https://foo\"bar",
        "https://foo|bar",
        "mailto:",
        "mailto:no-at-sign",
        "mailto:@acme.com",
        "mailto:user@",
        "mailto:a@b@c.com",
        "mailto:user@.acme.com",
        "mailto:user@acme.com.",
        "mailto:user@acme..com",
        "mailto:user@acme.com/path",
        "mailto:user@host\\bad",
        "mailto:user@host:80",
        "mailto:user@foo<bar>",
        "mailto:user@acme.com#frag",
        "mailto:#@example.com",
        "mailto:foo#bar@example.com",
    ] {
        let mut d = base_doc();
        d["pages"][0]["root"]["runs"] = json!([{
            "type": "link",
            "href": bad_url,
            "runs": [{ "type": "text", "text": "link" }]
        }]);
        let err = ingest_value(&d).unwrap_err();
        assert_eq!(
            err.code(),
            ErrorCode::InvalidLinkUrl,
            "expected InvalidLinkUrl for {bad_url:?}, got {err:?}"
        );
        assert_eq!(err.ast_path(), Some("pages[0].root.runs[0].href"));
    }

    // Missing pageRef -> UnknownPageRef.
    let mut bad_ref = base_doc();
    bad_ref["pages"][0]["root"]["runs"] = json!([{
        "type": "pageRef",
        "targetId": "does-not-exist"
    }]);
    let err = ingest_value(&bad_ref).unwrap_err();
    assert_eq!(err.code(), ErrorCode::UnknownPageRef);
    assert_eq!(err.ast_path(), Some("pages[0].root.runs[0].targetId"));
    assert!(matches!(
        err,
        F10Error::UnknownPageRef { ref target_id, .. } if target_id == "does-not-exist"
    ));

    // Forward & backward pageRefs across 2 pages.
    let mut refs = base_doc();
    refs["pages"] = json!([
        {
            "type": "page",
            "id": "first",
            "root": {
                "type": "text",
                "textStyle": "body",
                "runs": [{ "type": "pageRef", "targetId": "second" }]
            }
        },
        {
            "type": "page",
            "id": "second",
            "root": {
                "type": "text",
                "textStyle": "body",
                "runs": [{ "type": "pageRef", "targetId": "first" }]
            }
        }
    ]);
    let doc = ingest_value(&refs).unwrap();
    let ValidatedNode::Text(t0) = &doc.node(NodeId::new(0)).unwrap().kind else {
        panic!("expected text");
    };
    let ValidatedNode::Text(t1) = &doc.node(NodeId::new(1)).unwrap().kind else {
        panic!("expected text");
    };
    assert_eq!(
        t0.runs[0],
        ValidatedInline::PageRef {
            target_id: PageId::new_unchecked("second".to_owned()),
            target_page_index: 1,
        }
    );
    assert_eq!(
        t1.runs[0],
        ValidatedInline::PageRef {
            target_id: PageId::new_unchecked("first".to_owned()),
            target_page_index: 0,
        }
    );
}

// -----------------------------------------------------------------------------
// Scenario 9: NodeId u32 capacity guard
// -----------------------------------------------------------------------------

#[test]
fn scenario_9_node_id_capacity_guard_enforces_u32_limit() {
    assert_eq!(
        next_node_id(u32::MAX as usize).unwrap(),
        NodeId::new(u32::MAX)
    );

    let (at_max, past_max) = test_allocate_at_u32_max();
    assert_eq!(at_max.unwrap(), NodeId::new(u32::MAX));
    let err = past_max.unwrap_err();
    assert_eq!(err.code(), ErrorCode::NodeCapacityExceeded);
    assert_eq!(err.ast_path(), None);
    assert!(matches!(err, F10Error::NodeCapacityExceeded));

    #[cfg(target_pointer_width = "64")]
    {
        let err = next_node_id((u32::MAX as usize) + 1).unwrap_err();
        assert_eq!(err.code(), ErrorCode::NodeCapacityExceeded);
        assert_eq!(err.ast_path(), None);
        assert!(matches!(err, F10Error::NodeCapacityExceeded));
    }
}

// -----------------------------------------------------------------------------
// S07 Scenario 2: Grid Pass 1 validation, pre-order NodeIds & theme scoping
// -----------------------------------------------------------------------------

#[test]
fn s07_grid_pass1_rejects_structural_and_numeric_violations_with_exact_paths() {
    let cases: Vec<(Value, ErrorCode, &str)> = vec![
        // Empty columns -> InvalidGrid
        (
            json!({
                "type": "grid",
                "columns": [],
                "children": []
            }),
            ErrorCode::InvalidGrid,
            "pages[0].root.columns",
        ),
        // Explicit empty rows -> InvalidGrid
        (
            json!({
                "type": "grid",
                "columns": [{ "type": "fr", "weight": 1.0 }],
                "rows": [],
                "children": []
            }),
            ErrorCode::InvalidGrid,
            "pages[0].root.rows",
        ),
        // Negative column pt -> InvalidValue
        (
            json!({
                "type": "grid",
                "columns": [{ "type": "pt", "value": -1.0 }],
                "children": []
            }),
            ErrorCode::InvalidValue,
            "pages[0].root.columns[0].value",
        ),
        // Zero / negative column fr -> InvalidValue
        (
            json!({
                "type": "grid",
                "columns": [{ "type": "pt", "value": 10.0 }, { "type": "fr", "weight": 0.0 }],
                "children": []
            }),
            ErrorCode::InvalidValue,
            "pages[0].root.columns[1].weight",
        ),
        (
            json!({
                "type": "grid",
                "columns": [{ "type": "fr", "weight": -2.0 }],
                "children": []
            }),
            ErrorCode::InvalidValue,
            "pages[0].root.columns[0].weight",
        ),
        // Negative row pt / non-positive row fr -> InvalidValue
        (
            json!({
                "type": "grid",
                "columns": [{ "type": "fr", "weight": 1.0 }],
                "rows": [{ "type": "auto" }, { "type": "pt", "value": -0.5 }],
                "children": []
            }),
            ErrorCode::InvalidValue,
            "pages[0].root.rows[1].value",
        ),
        (
            json!({
                "type": "grid",
                "columns": [{ "type": "fr", "weight": 1.0 }],
                "rows": [{ "type": "fr", "weight": 0.0 }],
                "children": []
            }),
            ErrorCode::InvalidValue,
            "pages[0].root.rows[0].weight",
        ),
        // Negative colGap / rowGap -> InvalidValue
        (
            json!({
                "type": "grid",
                "columns": [{ "type": "fr", "weight": 1.0 }],
                "colGap": -4.0,
                "children": []
            }),
            ErrorCode::InvalidValue,
            "pages[0].root.colGap",
        ),
        (
            json!({
                "type": "grid",
                "columns": [{ "type": "fr", "weight": 1.0 }],
                "rowGap": -1.0,
                "children": []
            }),
            ErrorCode::InvalidValue,
            "pages[0].root.rowGap",
        ),
        // Control char / blank label -> ControlCharacter / InvalidIdentifier
        (
            json!({
                "type": "grid",
                "columns": [{ "type": "fr", "weight": 1.0 }],
                "label": "bad\nlabel",
                "children": []
            }),
            ErrorCode::ControlCharacter,
            "pages[0].root.label",
        ),
        (
            json!({
                "type": "grid",
                "columns": [{ "type": "fr", "weight": 1.0 }],
                "label": "   ",
                "children": []
            }),
            ErrorCode::InvalidIdentifier,
            "pages[0].root.label",
        ),
        // Partial pin: col without row and row without col -> InvalidGrid
        (
            json!({
                "type": "grid",
                "columns": [{ "type": "fr", "weight": 1.0 }],
                "children": [
                    { "col": 0, "node": { "type": "box" } }
                ]
            }),
            ErrorCode::InvalidGrid,
            "pages[0].root.children[0]",
        ),
        (
            json!({
                "type": "grid",
                "columns": [{ "type": "fr", "weight": 1.0 }],
                "children": [
                    { "row": 0, "node": { "type": "box" } }
                ]
            }),
            ErrorCode::InvalidGrid,
            "pages[0].root.children[0]",
        ),
        // Mixed pinned then auto -> InvalidGrid at first mismatch
        (
            json!({
                "type": "grid",
                "columns": [{ "type": "fr", "weight": 1.0 }],
                "children": [
                    { "col": 0, "row": 0, "node": { "type": "box" } },
                    { "node": { "type": "box" } }
                ]
            }),
            ErrorCode::InvalidGrid,
            "pages[0].root.children[1]",
        ),
        // Mixed auto then pinned -> InvalidGrid at first mismatch
        (
            json!({
                "type": "grid",
                "columns": [{ "type": "fr", "weight": 1.0 }],
                "children": [
                    { "node": { "type": "box" } },
                    { "col": 0, "row": 1, "node": { "type": "box" } }
                ]
            }),
            ErrorCode::InvalidGrid,
            "pages[0].root.children[1]",
        ),
        // Zero colSpan / rowSpan -> InvalidValue
        (
            json!({
                "type": "grid",
                "columns": [{ "type": "fr", "weight": 1.0 }],
                "children": [
                    { "colSpan": 0, "node": { "type": "box" } }
                ]
            }),
            ErrorCode::InvalidValue,
            "pages[0].root.children[0].colSpan",
        ),
        (
            json!({
                "type": "grid",
                "columns": [{ "type": "fr", "weight": 1.0 }],
                "children": [
                    { "rowSpan": 0, "node": { "type": "box" } }
                ]
            }),
            ErrorCode::InvalidValue,
            "pages[0].root.children[0].rowSpan",
        ),
        // rowSpan > 1 in all-auto mode -> InvalidGrid
        (
            json!({
                "type": "grid",
                "columns": [{ "type": "fr", "weight": 1.0 }],
                "rows": [{ "type": "pt", "value": 20.0 }, { "type": "pt", "value": 20.0 }],
                "children": [
                    { "rowSpan": 2, "node": { "type": "box" } }
                ]
            }),
            ErrorCode::InvalidGrid,
            "pages[0].root.children[0].rowSpan",
        ),
        // Pinned rowSpan > 1 with omitted rows (implicit auto) -> InvalidGrid
        (
            json!({
                "type": "grid",
                "columns": [{ "type": "fr", "weight": 1.0 }],
                "children": [
                    { "col": 0, "row": 0, "rowSpan": 2, "node": { "type": "box" } }
                ]
            }),
            ErrorCode::InvalidGrid,
            "pages[0].root.children[0].rowSpan",
        ),
        // Pinned rowSpan > 1 crossing an explicit auto row -> InvalidGrid
        (
            json!({
                "type": "grid",
                "columns": [{ "type": "fr", "weight": 1.0 }],
                "rows": [
                    { "type": "pt", "value": 20.0 },
                    { "type": "auto" },
                    { "type": "fr", "weight": 1.0 }
                ],
                "children": [
                    { "col": 0, "row": 0, "rowSpan": 2, "node": { "type": "box" } }
                ]
            }),
            ErrorCode::InvalidGrid,
            "pages[0].root.children[0].rowSpan",
        ),
        // Pinned rowSpan > 1 partially OOB but touching an in-bounds auto row -> InvalidGrid
        (
            json!({
                "type": "grid",
                "columns": [{ "type": "fr", "weight": 1.0 }],
                "rows": [
                    { "type": "pt", "value": 20.0 },
                    { "type": "auto" }
                ],
                "children": [
                    { "col": 0, "row": 1, "rowSpan": 3, "node": { "type": "box" } }
                ]
            }),
            ErrorCode::InvalidGrid,
            "pages[0].root.children[0].rowSpan",
        ),
    ];

    for (grid_json, expected_code, expected_path) in cases {
        let mut doc = base_doc();
        doc["pages"][0]["root"] = grid_json.clone();
        let err = ingest_value(&doc).unwrap_err();
        assert_eq!(err.code(), expected_code, "grid: {grid_json}");
        assert_eq!(err.ast_path(), Some(expected_path), "grid: {grid_json}");
    }

    // Non-finite values tested via direct DocumentSpec construction (JSON cannot represent NaN/Inf).
    let base_spec: DocumentSpec = serde_json::from_value(base_doc()).unwrap();
    let non_finite_cases: Vec<(GridSpec, &str)> = vec![
        (
            GridSpec {
                id: None,
                columns: vec![GridColumnTrackSpec::Pt { value: f32::NAN }],
                rows: None,
                col_gap: 0.0,
                row_gap: 0.0,
                align: Align::Start,
                valign: Align::Start,
                label: None,
                children: vec![],
            },
            "pages[0].root.columns[0].value",
        ),
        (
            GridSpec {
                id: None,
                columns: vec![GridColumnTrackSpec::Fr {
                    weight: f32::INFINITY,
                }],
                rows: None,
                col_gap: 0.0,
                row_gap: 0.0,
                align: Align::Start,
                valign: Align::Start,
                label: None,
                children: vec![],
            },
            "pages[0].root.columns[0].weight",
        ),
        (
            GridSpec {
                id: None,
                columns: vec![GridColumnTrackSpec::Pt { value: 10.0 }],
                rows: Some(vec![GridRowTrackSpec::Pt {
                    value: f32::NEG_INFINITY,
                }]),
                col_gap: 0.0,
                row_gap: 0.0,
                align: Align::Start,
                valign: Align::Start,
                label: None,
                children: vec![],
            },
            "pages[0].root.rows[0].value",
        ),
        (
            GridSpec {
                id: None,
                columns: vec![GridColumnTrackSpec::Pt { value: 10.0 }],
                rows: Some(vec![GridRowTrackSpec::Fr { weight: f32::NAN }]),
                col_gap: 0.0,
                row_gap: 0.0,
                align: Align::Start,
                valign: Align::Start,
                label: None,
                children: vec![],
            },
            "pages[0].root.rows[0].weight",
        ),
        (
            GridSpec {
                id: None,
                columns: vec![GridColumnTrackSpec::Pt { value: 10.0 }],
                rows: None,
                col_gap: f32::INFINITY,
                row_gap: 0.0,
                align: Align::Start,
                valign: Align::Start,
                label: None,
                children: vec![],
            },
            "pages[0].root.colGap",
        ),
        (
            GridSpec {
                id: None,
                columns: vec![GridColumnTrackSpec::Pt { value: 10.0 }],
                rows: None,
                col_gap: 0.0,
                row_gap: f32::NAN,
                align: Align::Start,
                valign: Align::Start,
                label: None,
                children: vec![],
            },
            "pages[0].root.rowGap",
        ),
    ];
    for (grid_spec, expected_path) in non_finite_cases {
        let mut spec = base_spec.clone();
        let PageEntrySpec::Page(page) = &mut spec.pages[0];
        page.root = Some(NodeSpec::Grid(grid_spec));
        let err = validate_document(&spec).unwrap_err();
        assert_eq!(err.code(), ErrorCode::InvalidValue);
        assert_eq!(err.ast_path(), Some(expected_path));
    }

    // Pinned rowSpan > 1 starting at or past rows.len() does NOT cross an in-bounds auto row;
    // Pass 1 accepts (Pass 3 will emit GRID_OUT_OF_BOUNDS), and u32::MAX + span does not overflow.
    let mut oob_past_auto = base_spec;
    {
        let PageEntrySpec::Page(page) = &mut oob_past_auto.pages[0];
        page.root = Some(NodeSpec::Grid(GridSpec {
            id: None,
            columns: vec![GridColumnTrackSpec::Fr { weight: 1.0 }],
            rows: Some(vec![GridRowTrackSpec::Auto {}]),
            col_gap: 0.0,
            row_gap: 0.0,
            align: Align::Start,
            valign: Align::Start,
            label: None,
            children: vec![GridItemSpec {
                col: Some(0),
                row: Some(u32::MAX),
                col_span: 1,
                row_span: 2,
                node: NodeSpec::Box(BoxSpec {
                    id: None,
                    width: None,
                    height: None,
                    max_width: None,
                    aspect: None,
                    padding: None,
                    fill: None,
                    stroke: None,
                    radius: 0.0,
                    clip: false,
                    opacity: 1.0,
                    align: Align::Start,
                    valign: Align::Start,
                    theme: None,
                    label: None,
                    anchor: None,
                    child: None,
                }),
            }],
        }));
    }
    assert!(validate_document(&oob_past_auto).is_ok());
}

#[test]
fn s07_grid_pass1_lowers_pinned_auto_empty_preserves_preorder_and_theme_inheritance() {
    let mut doc = base_doc();
    doc["pages"][0]["root"] = json!({
        "type": "box",
        "theme": "dark",
        "label": "dark-wrapper",
        "child": {
            "type": "grid",
            "label": "main-grid",
            "columns": [
                { "type": "pt", "value": -0.0 },
                { "type": "fr", "weight": 2.0 }
            ],
            "rows": [
                { "type": "pt", "value": 24.0 },
                { "type": "fr", "weight": 1.0 },
                { "type": "auto" }
            ],
            "colGap": -0.0,
            "rowGap": 8.0,
            "align": "stretch",
            "valign": "center",
            "children": [
                {
                    "col": 0,
                    "row": 0,
                    "colSpan": 1,
                    "rowSpan": 2,
                    "node": {
                        "type": "box",
                        "fill": { "type": "solid", "color": "darkOnly" },
                        "child": {
                            "type": "text",
                            "textStyle": "darkTitle",
                            "runs": [{ "type": "text", "text": "A" }]
                        }
                    }
                },
                {
                    "col": 1,
                    "row": 2,
                    "node": {
                        "type": "grid",
                        "label": "empty-nested-grid",
                        "columns": [{ "type": "pt", "value": 40.0 }],
                        "children": []
                    }
                }
            ]
        }
    });

    let validated = ingest_value(&doc).unwrap();
    // Pre-order NodeIds: 0=dark-wrapper, 1=main-grid, 2=child0 box, 3=child0 text, 4=empty-nested-grid
    assert_eq!(validated.node_count(), 5);
    assert_eq!(
        validated.node(NodeId::new(0)).unwrap().ast_path,
        "pages[0].root"
    );
    assert_eq!(
        validated.node(NodeId::new(1)).unwrap().ast_path,
        "pages[0].root.child"
    );
    assert_eq!(
        validated.node(NodeId::new(2)).unwrap().ast_path,
        "pages[0].root.child.children[0].node"
    );
    assert_eq!(
        validated.node(NodeId::new(3)).unwrap().ast_path,
        "pages[0].root.child.children[0].node.child"
    );
    assert_eq!(
        validated.node(NodeId::new(4)).unwrap().ast_path,
        "pages[0].root.child.children[1].node"
    );
    for id in 0..5 {
        assert_eq!(
            validated.node(NodeId::new(id)).unwrap().active_theme,
            ThemeId::new_unchecked("dark".to_owned())
        );
    }

    let ValidatedNode::Grid(main_grid) = &validated.node(NodeId::new(1)).unwrap().kind else {
        panic!("expected main grid at node 1");
    };
    assert_eq!(
        main_grid.columns,
        vec![
            ValidatedColumnTrack::Pt(Pt::ZERO),
            ValidatedColumnTrack::Fr(2.0),
        ]
    );
    assert_eq!(
        main_grid.rows,
        Some(vec![
            ValidatedRowTrack::Pt(pt(24.0)),
            ValidatedRowTrack::Fr(1.0),
            ValidatedRowTrack::Auto,
        ])
    );
    assert_eq!(main_grid.col_gap.get().to_bits(), 0.0_f32.to_bits());
    assert_eq!(main_grid.row_gap, pt(8.0));
    assert_eq!(main_grid.align, Align::Stretch);
    assert_eq!(main_grid.valign, Align::Center);
    assert_eq!(
        main_grid.items,
        ValidatedGridItems::Pinned(vec![
            ValidatedPinnedGridItem {
                col: 0,
                row: 0,
                col_span: NonZeroU32::new(1).unwrap(),
                row_span: NonZeroU32::new(2).unwrap(),
                node: NodeId::new(2),
            },
            ValidatedPinnedGridItem {
                col: 1,
                row: 2,
                col_span: NonZeroU32::new(1).unwrap(),
                row_span: NonZeroU32::new(1).unwrap(),
                node: NodeId::new(4),
            },
        ])
    );

    let ValidatedNode::Grid(nested_grid) = &validated.node(NodeId::new(4)).unwrap().kind else {
        panic!("expected nested grid at node 4");
    };
    assert_eq!(nested_grid.rows, None);
    assert_eq!(nested_grid.items, ValidatedGridItems::Auto(vec![]));

    // Auto-placed grid with colSpan > 1 lowers cleanly to ValidatedGridItems::Auto.
    let mut auto_doc = base_doc();
    auto_doc["pages"][0]["root"] = json!({
        "type": "grid",
        "columns": [
            { "type": "fr", "weight": 1.0 },
            { "type": "fr", "weight": 1.0 }
        ],
        "children": [
            { "colSpan": 2, "node": { "type": "box" } },
            { "node": { "type": "box" } }
        ]
    });
    let validated_auto = ingest_value(&auto_doc).unwrap();
    let ValidatedNode::Grid(auto_grid) = &validated_auto.node(NodeId::new(0)).unwrap().kind else {
        panic!("expected auto grid at node 0");
    };
    assert_eq!(
        auto_grid.items,
        ValidatedGridItems::Auto(vec![
            ValidatedAutoGridItem {
                col_span: NonZeroU32::new(2).unwrap(),
                node: NodeId::new(1),
            },
            ValidatedAutoGridItem {
                col_span: NonZeroU32::new(1).unwrap(),
                node: NodeId::new(2),
            },
        ])
    );
}

#[test]
fn s08_layer_pass1_lowers_preorder_paths_theme_inheritance_and_rejects_bad_insets_or_label() {
    let mut doc = base_doc();
    doc["pages"][0]["root"] = json!({
        "type": "box",
        "theme": "dark",
        "child": {
            "type": "layer",
            "label": "cover-layer",
            "children": [
                {
                    "node": {
                        "type": "box",
                        "fill": { "type": "solid", "color": "darkOnly" }
                    }
                },
                {
                    "align": "end",
                    "valign": "center",
                    "inset": { "top": -0.0, "right": 12.0, "bottom": 4.0, "left": 8.0 },
                    "node": {
                        "type": "box",
                        "theme": "light",
                        "fill": { "type": "solid", "color": "lightOnly" },
                        "child": {
                            "type": "layer",
                            "children": []
                        }
                    }
                }
            ]
        }
    });

    let validated = ingest_value(&doc).unwrap();
    // Pre-order NodeIds: 0=outer box(dark), 1=layer(dark), 2=child0 box(dark), 3=child1 box(light), 4=nested empty layer(light).
    assert_eq!(validated.node_count(), 5);
    assert_eq!(
        validated.node(NodeId::new(0)).unwrap().ast_path,
        "pages[0].root"
    );
    assert_eq!(
        validated.node(NodeId::new(1)).unwrap().ast_path,
        "pages[0].root.child"
    );
    assert_eq!(
        validated.node(NodeId::new(1)).unwrap().label.as_deref(),
        Some("cover-layer")
    );
    assert_eq!(
        validated.node(NodeId::new(2)).unwrap().ast_path,
        "pages[0].root.child.children[0].node"
    );
    assert_eq!(
        validated.node(NodeId::new(3)).unwrap().ast_path,
        "pages[0].root.child.children[1].node"
    );
    assert_eq!(
        validated.node(NodeId::new(4)).unwrap().ast_path,
        "pages[0].root.child.children[1].node.child"
    );

    assert_eq!(
        validated
            .node(NodeId::new(0))
            .unwrap()
            .active_theme
            .as_str(),
        "dark"
    );
    assert_eq!(
        validated
            .node(NodeId::new(1))
            .unwrap()
            .active_theme
            .as_str(),
        "dark"
    );
    assert_eq!(
        validated
            .node(NodeId::new(2))
            .unwrap()
            .active_theme
            .as_str(),
        "dark"
    );
    assert_eq!(
        validated
            .node(NodeId::new(3))
            .unwrap()
            .active_theme
            .as_str(),
        "light"
    );
    assert_eq!(
        validated
            .node(NodeId::new(4))
            .unwrap()
            .active_theme
            .as_str(),
        "light"
    );

    let ValidatedNode::Layer(main_layer) = &validated.node(NodeId::new(1)).unwrap().kind else {
        panic!("expected layer at node 1");
    };
    assert_eq!(
        main_layer.children,
        vec![
            ValidatedLayerItem {
                align: Align::Start,
                valign: Align::Start,
                inset: ValidatedEdges::ZERO,
                node: NodeId::new(2),
            },
            ValidatedLayerItem {
                align: Align::End,
                valign: Align::Center,
                inset: ValidatedEdges {
                    top: Pt::ZERO,
                    right: pt(12.0),
                    bottom: pt(4.0),
                    left: pt(8.0),
                },
                node: NodeId::new(3),
            },
        ]
    );
    // `-0.0` normalizes to positive `0.0`.
    assert_eq!(
        main_layer.children[1].inset.top.get().to_bits(),
        0.0_f32.to_bits()
    );

    let ValidatedNode::Layer(empty_layer) = &validated.node(NodeId::new(4)).unwrap().kind else {
        panic!("expected empty layer at node 4");
    };
    assert!(empty_layer.children.is_empty());

    // Negative inset rejected with exact AST path.
    let mut neg_inset = base_doc();
    neg_inset["pages"][0]["root"] = json!({
        "type": "layer",
        "children": [{
            "inset": { "top": 0.0, "right": -1.0, "bottom": 0.0, "left": 0.0 },
            "node": { "type": "box" }
        }]
    });
    let err = ingest_value(&neg_inset).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidValue);
    assert_eq!(
        err.ast_path(),
        Some("pages[0].root.children[0].inset.right")
    );

    // Non-finite inset rejected at validate_document boundary.
    let mut parsed_spec: DocumentSpec = serde_json::from_value(base_doc()).unwrap();
    let PageEntrySpec::Page(page0) = &mut parsed_spec.pages[0];
    page0.root = Some(NodeSpec::Layer(LayerSpec {
        id: None,
        label: None,
        children: vec![LayerItemSpec {
            align: Align::Start,
            valign: Align::Start,
            inset: Some(EdgesSpec {
                top: 0.0,
                right: 0.0,
                bottom: f32::NAN,
                left: 0.0,
            }),
            node: NodeSpec::Box(BoxSpec {
                id: None,
                width: None,
                height: None,
                max_width: None,
                aspect: None,
                padding: None,
                fill: None,
                stroke: None,
                radius: 0.0,
                clip: false,
                opacity: 1.0,
                align: Align::Start,
                valign: Align::Start,
                theme: None,
                label: None,
                anchor: None,
                child: None,
            }),
        }],
    }));
    let err = validate_document(&parsed_spec).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidValue);
    assert_eq!(
        err.ast_path(),
        Some("pages[0].root.children[0].inset.bottom")
    );

    // Invalid layer label (blank and control char).
    let mut bad_label = base_doc();
    bad_label["pages"][0]["root"] = json!({
        "type": "layer",
        "label": "   ",
        "children": []
    });
    let err = ingest_value(&bad_label).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidIdentifier);
    assert_eq!(err.ast_path(), Some("pages[0].root.label"));

    let mut ctrl_label = base_doc();
    ctrl_label["pages"][0]["root"] = json!({
        "type": "layer",
        "label": "hero\nlayer",
        "children": []
    });
    let err = ingest_value(&ctrl_label).unwrap_err();
    assert_eq!(err.code(), ErrorCode::ControlCharacter);
    assert_eq!(err.ast_path(), Some("pages[0].root.label"));
}

#[test]
fn s08_bookmark_and_internal_page_anchor_link_pass1_validation() {
    // Valid bookmarks (including Unicode and verbatim whitespace) + forward/backward/self #targetId links.
    let mut doc = base_doc();
    doc["pages"] = json!([
        {
            "type": "page",
            "id": "cover",
            "bookmark": "  Cover — 封面  ",
            "root": {
                "type": "text",
                "textStyle": "body",
                "runs": [
                    {
                        "type": "link",
                        "href": "#summary",
                        "runs": [
                            { "type": "text", "text": "Forward p." },
                            { "type": "pageRef", "targetId": "summary" }
                        ]
                    },
                    {
                        "type": "link",
                        "href": "#cover",
                        "runs": [{ "type": "text", "text": "Self" }]
                    }
                ]
            }
        },
        {
            "type": "page",
            "id": "summary",
            "bookmark": "Executive Summary",
            "root": {
                "type": "text",
                "textStyle": "body",
                "runs": [
                    {
                        "type": "link",
                        "href": "#cover",
                        "runs": [{ "type": "text", "text": "Back" }]
                    },
                    {
                        "type": "link",
                        "href": "https://example.com",
                        "runs": [{ "type": "text", "text": "Ext" }]
                    }
                ]
            }
        },
        {
            "type": "page",
            "id": "appendix"
        }
    ]);

    let validated = ingest_value(&doc).unwrap();
    assert_eq!(
        validated.pages[0].bookmark.as_deref(),
        Some("  Cover — 封面  ")
    );
    assert_eq!(
        validated.pages[1].bookmark.as_deref(),
        Some("Executive Summary")
    );
    assert_eq!(validated.pages[2].bookmark, None);

    let ValidatedNode::Text(cover_text) = &validated.node(NodeId::new(0)).unwrap().kind else {
        panic!("expected text on page 0");
    };
    assert_eq!(
        cover_text.runs,
        vec![
            ValidatedInline::Link {
                target: ValidatedLinkTarget::InternalPage {
                    target_id: PageId::new_unchecked("summary".to_owned()),
                    target_page_index: 1,
                },
                runs: vec![
                    ValidatedInline::Text("Forward p.".to_owned()),
                    ValidatedInline::PageRef {
                        target_id: PageId::new_unchecked("summary".to_owned()),
                        target_page_index: 1,
                    },
                ],
            },
            ValidatedInline::Link {
                target: ValidatedLinkTarget::InternalPage {
                    target_id: PageId::new_unchecked("cover".to_owned()),
                    target_page_index: 0,
                },
                runs: vec![ValidatedInline::Text("Self".to_owned())],
            },
        ]
    );

    let ValidatedNode::Text(summary_text) = &validated.node(NodeId::new(1)).unwrap().kind else {
        panic!("expected text on page 1");
    };
    assert_eq!(
        summary_text.runs,
        vec![
            ValidatedInline::Link {
                target: ValidatedLinkTarget::InternalPage {
                    target_id: PageId::new_unchecked("cover".to_owned()),
                    target_page_index: 0,
                },
                runs: vec![ValidatedInline::Text("Back".to_owned())],
            },
            ValidatedInline::Link {
                target: ValidatedLinkTarget::External("https://example.com".to_owned()),
                runs: vec![ValidatedInline::Text("Ext".to_owned())],
            },
        ]
    );

    // Control chars in Page.bookmark fail with ControlCharacter BEFORE blank-string check.
    for ctrl_bookmark in ["\n", "\t", "Section\n1", "Sec\r1", "Sec\0"] {
        let mut d = base_doc();
        d["pages"][0]["bookmark"] = json!(ctrl_bookmark);
        let err = ingest_value(&d).unwrap_err();
        assert_eq!(
            err.code(),
            ErrorCode::ControlCharacter,
            "expected ControlCharacter for bookmark {ctrl_bookmark:?}, got {err:?}"
        );
        assert_eq!(err.ast_path(), Some("pages[0].bookmark"));
    }

    // Empty / whitespace-only Page.bookmark fails with InvalidValue at pages[i].bookmark.
    for blank_bookmark in ["", "   ", "\u{00A0}"] {
        let mut d = base_doc();
        d["pages"][0]["bookmark"] = json!(blank_bookmark);
        let err = ingest_value(&d).unwrap_err();
        assert_eq!(
            err.code(),
            ErrorCode::InvalidValue,
            "expected InvalidValue for bookmark {blank_bookmark:?}, got {err:?}"
        );
        assert_eq!(err.ast_path(), Some("pages[0].bookmark"));
    }

    // Control chars in `#...` href fail with ControlCharacter before format checks.
    for ctrl_href in ["#\n", "#\t", "#sec\n1", "#sec\0"] {
        let mut d = base_doc();
        d["pages"][0]["root"]["runs"] = json!([{
            "type": "link",
            "href": ctrl_href,
            "runs": [{ "type": "text", "text": "bad" }]
        }]);
        let err = ingest_value(&d).unwrap_err();
        assert_eq!(
            err.code(),
            ErrorCode::ControlCharacter,
            "expected ControlCharacter for href {ctrl_href:?}, got {err:?}"
        );
        assert_eq!(err.ast_path(), Some("pages[0].root.runs[0].href"));
    }

    // Malformed `#...` hrefs fail with InvalidLinkUrl at ...href.
    for bad_anchor in ["#", "#a#b", "#a b", "#a\u{00A0}b"] {
        let mut d = base_doc();
        d["pages"][0]["root"]["runs"] = json!([{
            "type": "link",
            "href": bad_anchor,
            "runs": [{ "type": "text", "text": "bad" }]
        }]);
        let err = ingest_value(&d).unwrap_err();
        assert_eq!(
            err.code(),
            ErrorCode::InvalidLinkUrl,
            "expected InvalidLinkUrl for href {bad_anchor:?}, got {err:?}"
        );
        assert_eq!(err.ast_path(), Some("pages[0].root.runs[0].href"));
    }

    // Syntactically valid `#targetId` missing from document fails with UnknownPageRef (target_id without '#').
    for missing_target in ["does-not-exist", "anchor"] {
        let mut d = base_doc();
        d["pages"][0]["root"]["runs"] = json!([{
            "type": "link",
            "href": format!("#{missing_target}"),
            "runs": [{ "type": "text", "text": "missing" }]
        }]);
        let err = ingest_value(&d).unwrap_err();
        assert_eq!(err.code(), ErrorCode::UnknownPageRef);
        assert_eq!(err.ast_path(), Some("pages[0].root.runs[0].href"));
        assert!(matches!(
            err,
            F10Error::UnknownPageRef { ref target_id, .. } if target_id == missing_target
        ));
    }

    // Nested `#targetId` link inside external or internal link fails with NestedInline(Link).
    for (outer, inner) in [
        ("https://example.com", "#p1"),
        ("#p1", "#p1"),
        ("#p1", "https://example.com"),
    ] {
        let mut d = base_doc();
        d["pages"][0]["id"] = json!("p1");
        d["pages"][0]["root"]["runs"] = json!([{
            "type": "link",
            "href": outer,
            "runs": [{
                "type": "link",
                "href": inner,
                "runs": [{ "type": "text", "text": "nested" }]
            }]
        }]);
        let err = ingest_value(&d).unwrap_err();
        assert_eq!(err.code(), ErrorCode::NestedInline);
        assert_eq!(err.ast_path(), Some("pages[0].root.runs[0].runs[0]"));
        assert!(matches!(
            err,
            F10Error::NestedInline {
                kind: NestedInlineKind::Link,
                ..
            }
        ));
    }
}

#[test]
fn s09_list_pass1_validation_single_node_id_and_nested_inlines() {
    // Valid lists covering all 4 markers, empty items, nested children, -0.0 normalization,
    // custom number start/suffix (including empty suffix ""), scoped box.theme, and rich inlines.
    let mut doc = base_doc();
    doc["pages"] = json!([
        {
            "type": "page",
            "id": "p1",
            "root": {
                "type": "stack",
                "children": [
                    {
                        "node": {
                            "type": "list",
                            "textStyle": "body",
                            "color": "ink",
                            "marker": { "type": "disc", "size": 4.0 },
                            "markerColor": "#2563eb",
                            "markerTextStyle": "lightTitle",
                            "indent": -0.0,
                            "subIndent": -0.0,
                            "itemGap": -0.0,
                            "label": "bullet-list",
                            "items": [
                                {
                                    "runs": [
                                        { "type": "text", "text": "Top " },
                                        {
                                            "type": "link",
                                            "href": "#p2",
                                            "runs": [{ "type": "text", "text": "jump" }]
                                        }
                                    ],
                                    "children": [
                                        {
                                            "runs": [
                                                { "type": "strong", "runs": [{ "type": "text", "text": "Sub " }] },
                                                { "type": "pageRef", "targetId": "p2" }
                                            ],
                                            "children": [
                                                { "runs": [{ "type": "text", "text": "Leaf" }] }
                                            ]
                                        }
                                    ]
                                }
                            ]
                        }
                    },
                    {
                        "node": {
                            "type": "list",
                            "textStyle": "body",
                            "marker": { "type": "square", "size": 3.0 },
                            "indent": 10.0,
                            "subIndent": 12.0,
                            "items": []
                        }
                    },
                    {
                        "node": {
                            "type": "list",
                            "textStyle": "body",
                            "marker": { "type": "dash", "width": 6.0, "thickness": 1.25 },
                            "indent": 12.0,
                            "subIndent": 14.0,
                            "items": [{ "runs": [] }]
                        }
                    },
                    {
                        "node": {
                            "type": "box",
                            "theme": "dark",
                            "child": {
                                "type": "list",
                                "textStyle": "darkTitle",
                                "marker": { "type": "number", "start": 5, "suffix": "" },
                                "markerColor": "darkOnly",
                                "indent": 16.0,
                                "subIndent": 18.0,
                                "itemGap": 3.0,
                                "items": [
                                    { "runs": [{ "type": "text", "text": "Dark numbered" }] }
                                ]
                            }
                        }
                    }
                ]
            }
        },
        {
            "type": "page",
            "id": "p2"
        }
    ]);

    let validated = ingest_value(&doc).unwrap();
    // NodeIds: 0=stack, 1=disc list (single NodeId despite 3 nested items!),
    //          2=square list, 3=dash list, 4=dark box, 5=number list.
    assert_eq!(validated.node_count(), 6);

    let disc_node = validated.node(NodeId::new(1)).unwrap();
    assert_eq!(disc_node.ast_path, "pages[0].root.children[0].node");
    assert_eq!(disc_node.label.as_deref(), Some("bullet-list"));
    assert_eq!(disc_node.active_theme.as_str(), "light");
    let ValidatedNode::List(disc_list) = &disc_node.kind else {
        panic!("expected ValidatedNode::List at node 1");
    };
    assert_eq!(disc_list.text_style.as_str(), "body");
    assert_eq!(
        disc_list.color,
        Some(ColorSpec::Token(ColorId::new_unchecked("ink".to_owned())))
    );
    assert_eq!(
        disc_list.marker,
        ValidatedListMarker::Disc {
            size: Pt::positive("size", 4.0).unwrap()
        }
    );
    assert_eq!(
        disc_list.marker_color,
        Some(ColorSpec::Literal(Rgba {
            r: 0x25,
            g: 0x63,
            b: 0xeb,
            a: 0xff,
        }))
    );
    assert_eq!(
        disc_list.marker_text_style,
        Some(TextStyleId::new_unchecked("lightTitle".to_owned()))
    );
    // -0.0 normalized to +0.0.
    assert_eq!(disc_list.indent.get().to_bits(), 0.0_f32.to_bits());
    assert_eq!(disc_list.sub_indent.get().to_bits(), 0.0_f32.to_bits());
    assert_eq!(disc_list.item_gap.get().to_bits(), 0.0_f32.to_bits());
    assert_eq!(
        disc_list.items,
        vec![ValidatedListItem {
            runs: vec![
                ValidatedInline::Text("Top ".to_owned()),
                ValidatedInline::Link {
                    target: ValidatedLinkTarget::InternalPage {
                        target_id: PageId::new_unchecked("p2".to_owned()),
                        target_page_index: 1,
                    },
                    runs: vec![ValidatedInline::Text("jump".to_owned())],
                },
            ],
            children: vec![ValidatedListItem {
                runs: vec![
                    ValidatedInline::Strong(vec![ValidatedInline::Text("Sub ".to_owned())]),
                    ValidatedInline::PageRef {
                        target_id: PageId::new_unchecked("p2".to_owned()),
                        target_page_index: 1,
                    },
                ],
                children: vec![ValidatedListItem {
                    runs: vec![ValidatedInline::Text("Leaf".to_owned())],
                    children: Vec::new(),
                }],
            }],
        }]
    );

    let ValidatedNode::List(square_list) = &validated.node(NodeId::new(2)).unwrap().kind else {
        panic!("expected square list at node 2");
    };
    assert_eq!(
        square_list.marker,
        ValidatedListMarker::Square {
            size: Pt::positive("size", 3.0).unwrap()
        }
    );
    assert!(square_list.items.is_empty());

    let ValidatedNode::List(dash_list) = &validated.node(NodeId::new(3)).unwrap().kind else {
        panic!("expected dash list at node 3");
    };
    assert_eq!(
        dash_list.marker,
        ValidatedListMarker::Dash {
            width: Pt::positive("width", 6.0).unwrap(),
            thickness: Pt::positive("thickness", 1.25).unwrap(),
        }
    );

    let num_node = validated.node(NodeId::new(5)).unwrap();
    assert_eq!(num_node.active_theme.as_str(), "dark");
    let ValidatedNode::List(num_list) = &num_node.kind else {
        panic!("expected number list at node 5");
    };
    assert_eq!(
        num_list.marker,
        ValidatedListMarker::Number {
            start: NonZeroU32::new(5).unwrap(),
            suffix: String::new(),
        }
    );
    assert_eq!(
        num_list.item_gap,
        Pt::non_negative("item_gap", 3.0).unwrap()
    );

    // Invalid numeric bounds via JSON -> InvalidValue at exact AST paths.
    let invalid_json_cases: Vec<(Value, &str)> = vec![
        (
            json!({
                "type": "list",
                "textStyle": "body",
                "marker": { "type": "disc", "size": 0.0 },
                "indent": 12.0,
                "subIndent": 16.0,
                "items": []
            }),
            "pages[0].root.marker.size",
        ),
        (
            json!({
                "type": "list",
                "textStyle": "body",
                "marker": { "type": "disc", "size": -1.0 },
                "indent": 12.0,
                "subIndent": 16.0,
                "items": []
            }),
            "pages[0].root.marker.size",
        ),
        (
            json!({
                "type": "list",
                "textStyle": "body",
                "marker": { "type": "square", "size": 0.0 },
                "indent": 12.0,
                "subIndent": 16.0,
                "items": []
            }),
            "pages[0].root.marker.size",
        ),
        (
            json!({
                "type": "list",
                "textStyle": "body",
                "marker": { "type": "dash", "width": 0.0, "thickness": 1.0 },
                "indent": 12.0,
                "subIndent": 16.0,
                "items": []
            }),
            "pages[0].root.marker.width",
        ),
        (
            json!({
                "type": "list",
                "textStyle": "body",
                "marker": { "type": "dash", "width": 6.0, "thickness": -0.5 },
                "indent": 12.0,
                "subIndent": 16.0,
                "items": []
            }),
            "pages[0].root.marker.thickness",
        ),
        (
            json!({
                "type": "list",
                "textStyle": "body",
                "marker": { "type": "number", "start": 0 },
                "indent": 12.0,
                "subIndent": 16.0,
                "items": []
            }),
            "pages[0].root.marker.start",
        ),
        (
            json!({
                "type": "list",
                "textStyle": "body",
                "marker": { "type": "disc", "size": 4.0 },
                "indent": -1.0,
                "subIndent": 16.0,
                "items": []
            }),
            "pages[0].root.indent",
        ),
        (
            json!({
                "type": "list",
                "textStyle": "body",
                "marker": { "type": "disc", "size": 4.0 },
                "indent": 12.0,
                "subIndent": -0.5,
                "items": []
            }),
            "pages[0].root.subIndent",
        ),
        (
            json!({
                "type": "list",
                "textStyle": "body",
                "marker": { "type": "disc", "size": 4.0 },
                "indent": 12.0,
                "subIndent": 16.0,
                "itemGap": -2.0,
                "items": []
            }),
            "pages[0].root.itemGap",
        ),
    ];
    for (root_node, expected_path) in invalid_json_cases {
        let mut d = base_doc();
        d["pages"][0]["root"] = root_node;
        let err = ingest_value(&d).unwrap_err();
        assert_eq!(err.code(), ErrorCode::InvalidValue);
        assert_eq!(err.ast_path(), Some(expected_path));
    }

    // Non-finite f32 (NaN / Infinity) on marker and list geometry via validate_document.
    let make_base_list = || ListSpec {
        id: None,
        text_style: "body".to_owned(),
        color: None,
        marker: ListMarkerSpec::Disc { size: 4.0 },
        marker_color: None,
        marker_text_style: None,
        indent: 12.0,
        sub_indent: 16.0,
        item_gap: 0.0,
        label: None,
        items: vec![ListItemSpec {
            runs: Vec::new(),
            children: Vec::new(),
        }],
    };
    let non_finite_cases: Vec<(ListSpec, &str)> = vec![
        (
            {
                let mut l = make_base_list();
                l.marker = ListMarkerSpec::Disc { size: f32::NAN };
                l
            },
            "pages[0].root.marker.size",
        ),
        (
            {
                let mut l = make_base_list();
                l.marker = ListMarkerSpec::Dash {
                    width: f32::INFINITY,
                    thickness: 1.0,
                };
                l
            },
            "pages[0].root.marker.width",
        ),
        (
            {
                let mut l = make_base_list();
                l.indent = f32::INFINITY;
                l
            },
            "pages[0].root.indent",
        ),
        (
            {
                let mut l = make_base_list();
                l.sub_indent = f32::NAN;
                l
            },
            "pages[0].root.subIndent",
        ),
        (
            {
                let mut l = make_base_list();
                l.item_gap = f32::NEG_INFINITY;
                l
            },
            "pages[0].root.itemGap",
        ),
    ];
    for (bad_list, expected_path) in non_finite_cases {
        let mut parsed_spec: DocumentSpec = serde_json::from_value(base_doc()).unwrap();
        let PageEntrySpec::Page(page0) = &mut parsed_spec.pages[0];
        page0.root = Some(NodeSpec::List(bad_list));
        let err = validate_document(&parsed_spec).unwrap_err();
        assert_eq!(err.code(), ErrorCode::InvalidValue);
        assert_eq!(err.ast_path(), Some(expected_path));
    }

    // Control characters in label and marker.suffix (including \n, \t, \0).
    for ctrl in ["\n", "\t", "bad\0val", "a\nb"] {
        let mut d_label = base_doc();
        d_label["pages"][0]["root"] = json!({
            "type": "list",
            "textStyle": "body",
            "marker": { "type": "disc", "size": 4.0 },
            "indent": 12.0,
            "subIndent": 16.0,
            "label": ctrl,
            "items": []
        });
        let err = ingest_value(&d_label).unwrap_err();
        assert_eq!(err.code(), ErrorCode::ControlCharacter);
        assert_eq!(err.ast_path(), Some("pages[0].root.label"));

        let mut d_suffix = base_doc();
        d_suffix["pages"][0]["root"] = json!({
            "type": "list",
            "textStyle": "body",
            "marker": { "type": "number", "suffix": ctrl },
            "indent": 12.0,
            "subIndent": 16.0,
            "items": []
        });
        let err = ingest_value(&d_suffix).unwrap_err();
        assert_eq!(err.code(), ErrorCode::ControlCharacter);
        assert_eq!(err.ast_path(), Some("pages[0].root.marker.suffix"));
    }

    // Blank label -> InvalidIdentifier.
    let mut blank_label = base_doc();
    blank_label["pages"][0]["root"] = json!({
        "type": "list",
        "textStyle": "body",
        "marker": { "type": "disc", "size": 4.0 },
        "indent": 12.0,
        "subIndent": 16.0,
        "label": "   ",
        "items": []
    });
    let err = ingest_value(&blank_label).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidIdentifier);
    assert_eq!(err.ast_path(), Some("pages[0].root.label"));

    // Unknown textStyle, unknown markerTextStyle (eagerly validated even for disc!),
    // unknown color, unknown markerColor, and invalid hex color.
    let theme_error_cases: Vec<(Value, ErrorCode, &str)> = vec![
        (
            json!({
                "type": "list",
                "textStyle": "missingStyle",
                "marker": { "type": "disc", "size": 4.0 },
                "indent": 12.0,
                "subIndent": 16.0,
                "items": []
            }),
            ErrorCode::UnknownTextStyle,
            "pages[0].root.textStyle",
        ),
        (
            json!({
                "type": "list",
                "textStyle": "body",
                "marker": { "type": "disc", "size": 4.0 },
                "markerTextStyle": "darkTitle",
                "indent": 12.0,
                "subIndent": 16.0,
                "items": []
            }),
            ErrorCode::UnknownTextStyle,
            "pages[0].root.markerTextStyle",
        ),
        (
            json!({
                "type": "list",
                "textStyle": "body",
                "marker": { "type": "number" },
                "markerTextStyle": "missingMarkerStyle",
                "indent": 12.0,
                "subIndent": 16.0,
                "items": []
            }),
            ErrorCode::UnknownTextStyle,
            "pages[0].root.markerTextStyle",
        ),
        (
            json!({
                "type": "list",
                "textStyle": "body",
                "color": "darkOnly",
                "marker": { "type": "disc", "size": 4.0 },
                "indent": 12.0,
                "subIndent": 16.0,
                "items": []
            }),
            ErrorCode::UnknownColorToken,
            "pages[0].root.color",
        ),
        (
            json!({
                "type": "list",
                "textStyle": "body",
                "marker": { "type": "disc", "size": 4.0 },
                "markerColor": "missingColor",
                "indent": 12.0,
                "subIndent": 16.0,
                "items": []
            }),
            ErrorCode::UnknownColorToken,
            "pages[0].root.markerColor",
        ),
        (
            json!({
                "type": "list",
                "textStyle": "body",
                "marker": { "type": "disc", "size": 4.0 },
                "markerColor": "#fff",
                "indent": 12.0,
                "subIndent": 16.0,
                "items": []
            }),
            ErrorCode::InvalidColor,
            "pages[0].root.markerColor",
        ),
    ];
    for (root_node, expected_code, expected_path) in theme_error_cases {
        let mut d = base_doc();
        d["pages"][0]["root"] = root_node;
        let err = ingest_value(&d).unwrap_err();
        assert_eq!(err.code(), expected_code);
        assert_eq!(err.ast_path(), Some(expected_path));
    }

    // Nested items[i].children[j].runs[k] enforce NestedInline, InvalidLinkUrl, UnknownPageRef, ControlCharacter.
    let nested_inline_cases: Vec<(Value, ErrorCode, &str)> = vec![
        (
            json!([{
                "type": "link",
                "href": "https://example.com",
                "runs": [{
                    "type": "link",
                    "href": "https://nested.example.com",
                    "runs": [{ "type": "text", "text": "bad" }]
                }]
            }]),
            ErrorCode::NestedInline,
            "pages[0].root.items[0].children[1].runs[0].runs[0]",
        ),
        (
            json!([{
                "type": "sup",
                "runs": [{
                    "type": "sup",
                    "runs": [{ "type": "text", "text": "2" }]
                }]
            }]),
            ErrorCode::NestedInline,
            "pages[0].root.items[0].children[1].runs[0].runs[0]",
        ),
        (
            json!([{
                "type": "link",
                "href": "javascript:alert(1)",
                "runs": [{ "type": "text", "text": "xss" }]
            }]),
            ErrorCode::InvalidLinkUrl,
            "pages[0].root.items[0].children[1].runs[0].href",
        ),
        (
            json!([{
                "type": "link",
                "href": "#nonexistent",
                "runs": [{ "type": "text", "text": "broken anchor" }]
            }]),
            ErrorCode::UnknownPageRef,
            "pages[0].root.items[0].children[1].runs[0].href",
        ),
        (
            json!([{
                "type": "pageRef",
                "targetId": "nonexistent"
            }]),
            ErrorCode::UnknownPageRef,
            "pages[0].root.items[0].children[1].runs[0].targetId",
        ),
        (
            json!([{
                "type": "text",
                "text": "tab\tforbidden"
            }]),
            ErrorCode::ControlCharacter,
            "pages[0].root.items[0].children[1].runs[0].text",
        ),
    ];
    for (bad_runs, expected_code, expected_path) in nested_inline_cases {
        let mut d = base_doc();
        d["pages"][0]["root"] = json!({
            "type": "list",
            "textStyle": "body",
            "marker": { "type": "disc", "size": 4.0 },
            "indent": 12.0,
            "subIndent": 16.0,
            "items": [{
                "runs": [{ "type": "text", "text": "Parent" }],
                "children": [
                    { "runs": [{ "type": "text", "text": "Child 0 ok" }] },
                    { "runs": bad_runs }
                ]
            }]
        });
        let err = ingest_value(&d).unwrap_err();
        assert_eq!(err.code(), expected_code);
        assert_eq!(err.ast_path(), Some(expected_path));
    }

    // Unknown field through ingest_json fails with InvalidJson.
    let bad_json = r##"{
        "defaultPageSize": { "width": 500, "height": 500 },
        "themes": {
            "light": {
                "colors": { "ink": "#111827" },
                "fonts": { "sans": ["Instrument Sans"] },
                "textStyles": {
                    "body": { "fontRole": "sans", "size": 10, "weight": 400, "leading": 14, "color": "ink" }
                },
                "tableStyles": {}
            }
        },
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "root": {
                "type": "list",
                "textStyle": "body",
                "marker": { "type": "disc", "size": 4 },
                "indent": 12,
                "subIndent": 16,
                "items": [],
                "unknownField": true
            }
        }]
    }"##;
    let err = ingest_json(bad_json).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidJson);
}

#[test]
fn s10_scenario_1_image_pass1_validation_defaults_and_error_precedence() {
    let mut doc = base_doc();
    doc["pages"][0]["root"] = json!({
        "type": "stack",
        "children": [
            { "node": { "type": "image", "key": "hero" } },
            { "node": { "type": "image", "key": "assets/photo 1", "fit": "cover", "label": "cover-img" } },
            { "node": { "type": "image", "key": "logo.bin", "fit": "fill" } }
        ]
    });
    let validated = ingest_value(&doc).unwrap();
    assert_eq!(validated.node_count(), 4);

    let ValidatedNode::Image(img0) = &validated.node(NodeId::new(1)).unwrap().kind else {
        panic!("expected ValidatedNode::Image at node 1");
    };
    assert_eq!(img0.key.as_str(), "hero");
    assert_eq!(img0.fit, crate::spec::ImageFit::Contain);
    assert_eq!(validated.node(NodeId::new(1)).unwrap().label, None);

    let ValidatedNode::Image(img1) = &validated.node(NodeId::new(2)).unwrap().kind else {
        panic!("expected ValidatedNode::Image at node 2");
    };
    assert_eq!(img1.key.as_str(), "assets/photo 1");
    assert_eq!(img1.fit, crate::spec::ImageFit::Cover);
    assert_eq!(
        validated.node(NodeId::new(2)).unwrap().label.as_deref(),
        Some("cover-img")
    );

    let ValidatedNode::Image(img2) = &validated.node(NodeId::new(3)).unwrap().kind else {
        panic!("expected ValidatedNode::Image at node 3");
    };
    assert_eq!(img2.key.as_str(), "logo.bin");
    assert_eq!(img2.fit, crate::spec::ImageFit::Fill);

    // Control characters in `key` fail with ControlCharacter BEFORE empty/whitespace-only rejection.
    for bad_key in ["\n", "\t", " \x07 ", "hero\nline", "bad\0key"] {
        let mut d = base_doc();
        d["pages"][0]["root"] = json!({ "type": "image", "key": bad_key });
        let err = ingest_value(&d).unwrap_err();
        assert_eq!(
            err.code(),
            ErrorCode::ControlCharacter,
            "expected ControlCharacter for key {bad_key:?}"
        );
        assert_eq!(err.ast_path(), Some("pages[0].root.key"));
    }

    // Empty / whitespace-only `key` fails with InvalidIdentifier at `...key`.
    for blank_key in ["", "   "] {
        let mut d = base_doc();
        d["pages"][0]["root"] = json!({ "type": "image", "key": blank_key });
        let err = ingest_value(&d).unwrap_err();
        assert_eq!(err.code(), ErrorCode::InvalidIdentifier);
        assert_eq!(err.ast_path(), Some("pages[0].root.key"));
    }

    // Label control-char & whitespace-only hygiene.
    let mut ctrl_label = base_doc();
    ctrl_label["pages"][0]["root"] = json!({ "type": "image", "key": "hero", "label": "bad\n" });
    let err = ingest_value(&ctrl_label).unwrap_err();
    assert_eq!(err.code(), ErrorCode::ControlCharacter);
    assert_eq!(err.ast_path(), Some("pages[0].root.label"));

    let mut blank_label = base_doc();
    blank_label["pages"][0]["root"] = json!({ "type": "image", "key": "hero", "label": "   " });
    let err = ingest_value(&blank_label).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidIdentifier);
    assert_eq!(err.ast_path(), Some("pages[0].root.label"));

    // Unknown extra field fails with InvalidJson.
    let bad_json = r##"{
        "defaultPageSize": { "width": 500, "height": 500 },
        "themes": {
            "light": {
                "colors": { "ink": "#111827" },
                "fonts": { "sans": ["Instrument Sans"] },
                "textStyles": {
                    "body": { "fontRole": "sans", "size": 10, "weight": 400, "leading": 14, "color": "ink" }
                },
                "tableStyles": {}
            }
        },
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "root": { "type": "image", "key": "hero", "extra": 123 }
        }]
    }"##;
    let err = ingest_json(bad_json).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidJson);
}

#[test]
fn s12_scenario_1_table_styles_and_table_node_pass1_validation() {
    let mut doc = base_doc();
    doc["themes"]["light"]["tableStyles"] = json!({
        "lightFin": {
            "cellPadding": { "top": 4.0, "right": 6.0, "bottom": 4.0, "left": 6.0 },
            "textStyle": "body",
            "baseFill": { "type": "solid", "color": "lightOnly" },
            "bottomRule": { "type": "double", "weight": 0.5, "gap": 1.0, "color": "ink" }
        },
        "secondary": {
            "cellPadding": { "top": 2.0, "right": 4.0, "bottom": 2.0, "left": 4.0 },
            "textStyle": "lightTitle"
        }
    });
    doc["themes"]["dark"]["tableStyles"] = json!({
        "darkFin": {
            "cellPadding": { "top": 4.0, "right": 6.0, "bottom": 4.0, "left": 6.0 },
            "textStyle": "darkTitle",
            "headerFill": { "type": "solid", "color": "darkOnly" }
        }
    });
    doc["themes"]["unused"] = json!({
        "colors": { "ink": "#000000" },
        "fonts": { "sans": ["Instrument Sans"] },
        "textStyles": {
            "body": {
                "fontRole": "sans",
                "size": 10.0,
                "weight": 400,
                "leading": 14.0,
                "color": "ink"
            }
        },
        "tableStyles": {
            "unusedOk": {
                "cellPadding": { "top": 2.0, "right": 2.0, "bottom": 2.0, "left": 2.0 },
                "textStyle": "body"
            }
        }
    });
    doc["pages"] = json!([
        {
            "type": "page",
            "id": "p1",
            "root": {
                "type": "stack",
                "children": [
                    {
                        "node": {
                            "type": "table",
                            "tableStyle": "lightFin",
                            "label": "light-table",
                            "columns": [{ "width": { "type": "auto" } }],
                            "rows": [{
                                "cells": [{
                                    "runs": [{ "type": "pageRef", "targetId": "p2" }]
                                }]
                            }]
                        }
                    },
                    {
                        "node": {
                            "type": "box",
                            "theme": "dark",
                            "child": {
                                "type": "table",
                                "tableStyle": "darkFin",
                                "label": "dark-table",
                                "columns": [{ "width": { "type": "fr", "weight": 1.0 } }],
                                "headers": [{
                                    "cells": [{
                                        "runs": [{
                                            "type": "link",
                                            "href": "#p2",
                                            "runs": [{ "type": "text", "text": "Jump" }]
                                        }]
                                    }]
                                }]
                            }
                        }
                    },
                    {
                        "node": {
                            "type": "table",
                            "tableStyle": "secondary",
                            "columns": [{ "width": { "type": "pt", "value": 60.0 } }],
                            "rows": [{ "cells": [{ "runs": [{ "type": "text", "text": "Back to light" }] }] }]
                        }
                    }
                ]
            }
        },
        {
            "type": "page",
            "id": "p2",
            "pageNumber": "A-1"
        }
    ]);

    let validated = ingest_value(&doc).unwrap();
    // Pre-order NodeIds: 0=stack, 1=light-table, 2=dark-box, 3=dark-table, 4=sibling-light-table.
    assert_eq!(validated.node_count(), 5);
    assert_eq!(
        validated.themes["light"]
            .table_styles
            .keys()
            .map(|k| k.as_str())
            .collect::<Vec<_>>(),
        vec!["lightFin", "secondary"]
    );
    assert!(
        validated.themes["unused"]
            .table_styles
            .contains_key("unusedOk")
    );

    let n1 = validated.node(NodeId::new(1)).unwrap();
    assert_eq!(n1.ast_path, "pages[0].root.children[0].node");
    assert_eq!(n1.label.as_deref(), Some("light-table"));
    assert_eq!(n1.active_theme.as_str(), "light");
    assert!(matches!(n1.kind, ValidatedNode::Table(ref t) if t.table_style.as_str() == "lightFin"));

    let n3 = validated.node(NodeId::new(3)).unwrap();
    assert_eq!(n3.ast_path, "pages[0].root.children[1].node.child");
    assert_eq!(n3.label.as_deref(), Some("dark-table"));
    assert_eq!(n3.active_theme.as_str(), "dark");
    assert!(matches!(n3.kind, ValidatedNode::Table(ref t) if t.table_style.as_str() == "darkFin"));

    let n4 = validated.node(NodeId::new(4)).unwrap();
    assert_eq!(n4.ast_path, "pages[0].root.children[2].node");
    assert_eq!(n4.active_theme.as_str(), "light");
    assert!(
        matches!(n4.kind, ValidatedNode::Table(ref t) if t.table_style.as_str() == "secondary")
    );

    // Omitted `tableStyles` in any theme fails with InvalidJson.
    let mut missing_reg = doc.clone();
    missing_reg["themes"]["unused"]
        .as_object_mut()
        .unwrap()
        .remove("tableStyles");
    let err = ingest_value(&missing_reg).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidJson);
    assert_eq!(err.ast_path(), None);

    // Bad `tableStyles` keys: control character fails with ControlCharacter before InvalidIdentifier.
    let mut ctrl_key = doc.clone();
    let sample_style = ctrl_key["themes"]["light"]["tableStyles"]["lightFin"].clone();
    ctrl_key["themes"]["light"]["tableStyles"]["bad\nstyle"] = sample_style.clone();
    let err = ingest_value(&ctrl_key).unwrap_err();
    assert_eq!(err.code(), ErrorCode::ControlCharacter);
    assert_eq!(
        err.ast_path(),
        Some("themes[\"light\"].tableStyles[\"bad\\nstyle\"]")
    );

    let mut blank_key = doc.clone();
    blank_key["themes"]["light"]["tableStyles"]["   "] = sample_style;
    let err = ingest_value(&blank_key).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidIdentifier);
    assert_eq!(
        err.ast_path(),
        Some("themes[\"light\"].tableStyles[\"   \"]")
    );

    // Eager validation of unused theme's broken tableStyle fails fast with exact ast_path.
    let mut broken_unused_style = doc.clone();
    broken_unused_style["themes"]["unused"]["tableStyles"]["broken"] = json!({
        "cellPadding": { "top": 2.0, "right": 2.0, "bottom": 2.0, "left": 2.0 },
        "textStyle": "nonexistent"
    });
    let err = ingest_value(&broken_unused_style).unwrap_err();
    assert_eq!(err.code(), ErrorCode::UnknownTextStyle);
    assert_eq!(
        err.ast_path(),
        Some("themes[\"unused\"].tableStyles[\"broken\"].textStyle")
    );

    // Scoped UnknownTableStyle: dark box referencing light-only style fails against theme "dark".
    let mut wrong_scope = doc.clone();
    wrong_scope["pages"][0]["root"]["children"][1]["node"]["child"]["tableStyle"] =
        json!("lightFin");
    let err = ingest_value(&wrong_scope).unwrap_err();
    assert!(matches!(
        err,
        F10Error::UnknownTableStyle {
            ref ast_path,
            ref theme,
            ref style,
        } if ast_path == "pages[0].root.children[1].node.child.tableStyle"
            && theme == "dark"
            && style == "lightFin"
    ));

    // InvalidTable (colSpan sum mismatch) at exact nested ast_path.
    let mut bad_span = doc.clone();
    bad_span["pages"][0]["root"]["children"][0]["node"]["rows"][0]["cells"] = json!([
        { "colSpan": 2, "runs": [] }
    ]);
    let err = ingest_value(&bad_span).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidTable);
    assert_eq!(
        err.ast_path(),
        Some("pages[0].root.children[0].node.rows[0].cells")
    );

    // TableFillConflict at exact nested ast_path, row, and col.
    let mut fill_conflict = doc;
    fill_conflict["pages"][0]["root"]["children"][0]["node"]["columns"] = json!([
        { "width": { "type": "auto" } },
        { "width": { "type": "auto" }, "fill": { "type": "solid", "color": "lightOnly" } }
    ]);
    fill_conflict["pages"][0]["root"]["children"][0]["node"]["rows"] = json!([
        {
            "fill": { "type": "solid", "color": "bg" },
            "cells": [
                { "runs": [] },
                { "runs": [] }
            ]
        }
    ]);
    let err = ingest_value(&fill_conflict).unwrap_err();
    assert!(matches!(
        err,
        F10Error::TableFillConflict {
            ref ast_path,
            row: 0,
            col: 1,
        } if ast_path == "pages[0].root.children[0].node.rows[0].cells[1]"
    ));
}

#[test]
fn metadata_blank_fields_normalize_to_absent_while_preserving_non_blank_and_checking_controls() {
    // Empty and whitespace-only metadata fields normalize to None / empty keywords.
    for (title, author, subject, keywords) in [
        ("", "", "", json!(["", ""])),
        ("   ", "  ", "\u{00A0}", json!(["   ", "\u{00A0}", ""])),
    ] {
        let mut d = base_doc();
        d["metadata"] = json!({
            "title": title,
            "author": author,
            "subject": subject,
            "keywords": keywords,
        });
        let validated = ingest_value(&d).unwrap();
        assert_eq!(validated.metadata.title, None);
        assert_eq!(validated.metadata.author, None);
        assert_eq!(validated.metadata.subject, None);
        assert!(validated.metadata.keywords.is_empty());
    }

    // Non-blank strings with leading/trailing spaces are preserved verbatim (no core text transforms).
    let mut padded = base_doc();
    padded["metadata"] = json!({
        "title": "  FY26 Review  ",
        "author": " Research Desk ",
        "subject": "  Summary ",
        "keywords": ["  finance ", "   ", "", "\u{00A0}", "fy26  "],
    });
    let validated = ingest_value(&padded).unwrap();
    assert_eq!(validated.metadata.title.as_deref(), Some("  FY26 Review  "));
    assert_eq!(
        validated.metadata.author.as_deref(),
        Some(" Research Desk ")
    );
    assert_eq!(validated.metadata.subject.as_deref(), Some("  Summary "));
    assert_eq!(validated.metadata.keywords, vec!["  finance ", "fy26  "]);

    // Control characters inside otherwise blank strings are still rejected before normalization.
    let control_cases: Vec<(Value, &str, u32)> = vec![
        (json!({ "title": "\t" }), "metadata.title", 0x0009),
        (json!({ "title": " \n " }), "metadata.title", 0x000A),
        (json!({ "author": " \x07 " }), "metadata.author", 0x0007),
        (json!({ "subject": "\r" }), "metadata.subject", 0x000D),
        (
            json!({ "keywords": ["   ", " \t "] }),
            "metadata.keywords[1]",
            0x0009,
        ),
        (
            json!({ "keywords": [" \x07 "] }),
            "metadata.keywords[0]",
            0x0007,
        ),
    ];
    for (meta, expected_path, expected_cp) in control_cases {
        let mut d = base_doc();
        d["metadata"] = meta;
        let err = ingest_value(&d).unwrap_err();
        assert_eq!(err.code(), ErrorCode::ControlCharacter);
        assert_eq!(err.ast_path(), Some(expected_path));
        assert!(
            matches!(err, F10Error::ControlCharacter { code_point, .. } if code_point == expected_cp),
            "expected U+{expected_cp:04X}, got {err:?}"
        );
    }
}

#[test]
fn rule_arrowheads_ingest_and_reject_invalid_json() {
    use crate::spec::ArrowHead;

    let mut doc = base_doc();
    doc["pages"][0]["root"] = json!({
        "type": "stack",
        "children": [
            { "node": { "type": "rule", "direction": "horizontal", "weight": 1.5, "color": "ink" } },
            { "node": { "type": "rule", "direction": "horizontal", "weight": 1.5, "color": "ink", "startArrow": "none", "endArrow": "none" } },
            { "node": { "type": "rule", "direction": "horizontal", "weight": 1.5, "color": "ink", "startArrow": "triangle" } },
            { "node": { "type": "rule", "direction": "vertical", "weight": 2.0, "color": "ink", "endArrow": "triangle" } },
            { "node": { "type": "rule", "direction": "horizontal", "weight": 3.0, "color": "ink", "startArrow": "triangle", "endArrow": "triangle" } }
        ]
    });

    let validated = ingest_json(&serde_json::to_string(&doc).unwrap()).unwrap();
    let expected = [
        (NodeId::new(1), ArrowHead::None, ArrowHead::None),
        (NodeId::new(2), ArrowHead::None, ArrowHead::None),
        (NodeId::new(3), ArrowHead::Triangle, ArrowHead::None),
        (NodeId::new(4), ArrowHead::None, ArrowHead::Triangle),
        (NodeId::new(5), ArrowHead::Triangle, ArrowHead::Triangle),
    ];
    for (id, expected_start, expected_end) in expected {
        let ValidatedNode::Rule(rule) = &validated.node(id).unwrap().kind else {
            panic!("expected ValidatedNode::Rule at {id:?}");
        };
        assert_eq!(rule.start_arrow, expected_start);
        assert_eq!(rule.end_arrow, expected_end);
    }

    // Invalid enum values and unknown keys fail fast with F10Error::InvalidJson.
    for bad_rule in [
        json!({ "type": "rule", "direction": "horizontal", "weight": 1.5, "color": "ink", "endArrow": "stealth" }),
        json!({ "type": "rule", "direction": "horizontal", "weight": 1.5, "color": "ink", "startArrow": "open" }),
        json!({ "type": "rule", "direction": "horizontal", "weight": 1.5, "color": "ink", "end_arrow": "triangle" }),
        json!({ "type": "rule", "direction": "horizontal", "weight": 1.5, "color": "ink", "arrow": "triangle" }),
    ] {
        let mut bad_doc = base_doc();
        bad_doc["pages"][0]["root"] = bad_rule.clone();
        let err = ingest_json(&serde_json::to_string(&bad_doc).unwrap()).unwrap_err();
        assert_eq!(
            err.code(),
            ErrorCode::InvalidJson,
            "expected InvalidJson for {bad_rule}, got {err:?}"
        );
        assert!(matches!(err, F10Error::InvalidJson { .. }));
    }
}

#[test]
fn scenario_2_diagram_pass1_scoped_anchor_route_port_and_label_validation() {
    let make_diagram_doc = |root: Value| -> Value {
        let mut doc = base_doc();
        doc["pages"][0]["root"] = root;
        doc
    };

    let two_box_row = |a_anchor: &str, b_anchor: &str| -> Value {
        json!({
            "type": "row",
            "children": [
                { "node": { "type": "box", "anchor": a_anchor, "width": 50.0, "height": 30.0 } },
                { "node": { "type": "box", "anchor": b_anchor, "width": 50.0, "height": 30.0 } }
            ]
        })
    };

    // 1. Duplicate anchor in same diagram scope -> DUPLICATE_ANCHOR at second box.anchor.
    let dup = make_diagram_doc(json!({
        "type": "diagram",
        "child": two_box_row("dup", "dup"),
        "connectors": []
    }));
    let err = ingest_value(&dup).unwrap_err();
    assert_eq!(err.code(), ErrorCode::DuplicateAnchor);
    assert_eq!(
        err.ast_path(),
        Some("pages[0].root.child.children[1].node.anchor")
    );

    // 2. Unknown from/to anchor -> UNKNOWN_ANCHOR at exact port anchor path.
    let unknown_from = make_diagram_doc(json!({
        "type": "diagram",
        "child": two_box_row("a", "b"),
        "connectors": [{
            "type": "edge",
            "from": { "anchor": "missing", "side": "right" },
            "to": { "anchor": "b", "side": "left" },
            "stroke": { "weight": 1.0, "color": "ink" }
        }]
    }));
    let err = ingest_value(&unknown_from).unwrap_err();
    assert_eq!(err.code(), ErrorCode::UnknownAnchor);
    assert_eq!(
        err.ast_path(),
        Some("pages[0].root.connectors[0].from.anchor")
    );

    let unknown_to = make_diagram_doc(json!({
        "type": "diagram",
        "child": two_box_row("a", "b"),
        "connectors": [{
            "type": "edge",
            "from": { "anchor": "a", "side": "right" },
            "to": { "anchor": "ghost", "side": "left" },
            "stroke": { "weight": 1.0, "color": "ink" }
        }]
    }));
    let err = ingest_value(&unknown_to).unwrap_err();
    assert_eq!(err.code(), ErrorCode::UnknownAnchor);
    assert_eq!(
        err.ast_path(),
        Some("pages[0].root.connectors[0].to.anchor")
    );

    // 3. Invalid anchor syntax on BoxSpec.anchor AND on PortSpec.anchor (checked BEFORE UNKNOWN_ANCHOR).
    for (bad_anchor, expected_code) in [
        ("", ErrorCode::InvalidIdentifier),
        ("a b", ErrorCode::InvalidIdentifier),
        ("a#b", ErrorCode::InvalidIdentifier),
        ("a\nb", ErrorCode::ControlCharacter),
        ("a\x07b", ErrorCode::ControlCharacter),
    ] {
        // Standalone box outside diagram.
        let standalone_bad = make_diagram_doc(json!({
            "type": "box",
            "anchor": bad_anchor,
            "width": 50.0,
            "height": 30.0
        }));
        let err = ingest_value(&standalone_bad).unwrap_err();
        assert_eq!(err.code(), expected_code, "box anchor {bad_anchor:?}");
        assert_eq!(err.ast_path(), Some("pages[0].root.anchor"));

        // PortSpec.anchor must check syntax before UNKNOWN_ANCHOR lookup.
        let port_bad = make_diagram_doc(json!({
            "type": "diagram",
            "child": two_box_row("a", "b"),
            "connectors": [{
                "type": "edge",
                "from": { "anchor": bad_anchor, "side": "right" },
                "to": { "anchor": "b", "side": "left" },
                "stroke": { "weight": 1.0, "color": "ink" }
            }]
        }));
        let err = ingest_value(&port_bad).unwrap_err();
        assert_eq!(err.code(), expected_code, "port anchor {bad_anchor:?}");
        assert_eq!(
            err.ast_path(),
            Some("pages[0].root.connectors[0].from.anchor")
        );
    }

    // 4. Identical from/to port (including omitted `at` vs explicit `0.5`) -> INVALID_DIAGRAM.
    for (from_port, to_port) in [
        (
            json!({ "anchor": "a", "side": "right" }),
            json!({ "anchor": "a", "side": "right", "at": 0.5 }),
        ),
        (
            json!({ "anchor": "a", "side": "top", "at": 0.25 }),
            json!({ "anchor": "a", "side": "top", "at": 0.25 }),
        ),
    ] {
        let same_port = make_diagram_doc(json!({
            "type": "diagram",
            "child": two_box_row("a", "b"),
            "connectors": [{
                "type": "edge",
                "from": from_port,
                "to": to_port,
                "stroke": { "weight": 1.0, "color": "ink" }
            }]
        }));
        let err = ingest_value(&same_port).unwrap_err();
        assert_eq!(err.code(), ErrorCode::InvalidDiagram);
        assert_eq!(err.ast_path(), Some("pages[0].root.connectors[0]"));
    }

    // 5. `box.anchor` and nested `diagram` forbidden inside connector label subtrees.
    let anchor_in_label = make_diagram_doc(json!({
        "type": "diagram",
        "child": two_box_row("a", "b"),
        "connectors": [{
            "type": "edge",
            "from": { "anchor": "a", "side": "right" },
            "to": { "anchor": "b", "side": "left" },
            "stroke": { "weight": 1.0, "color": "ink" },
            "labels": [{
                "node": { "type": "box", "anchor": "illegal" }
            }]
        }]
    }));
    let err = ingest_value(&anchor_in_label).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidDiagram);
    assert_eq!(
        err.ast_path(),
        Some("pages[0].root.connectors[0].labels[0].node.anchor")
    );

    let diagram_in_label = make_diagram_doc(json!({
        "type": "diagram",
        "child": two_box_row("a", "b"),
        "connectors": [{
            "type": "edge",
            "from": { "anchor": "a", "side": "right" },
            "to": { "anchor": "b", "side": "left" },
            "stroke": { "weight": 1.0, "color": "ink" },
            "labels": [{
                "node": {
                    "type": "box",
                    "child": {
                        "type": "diagram",
                        "child": { "type": "box" },
                        "connectors": []
                    }
                }
            }]
        }]
    }));
    let err = ingest_value(&diagram_in_label).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidDiagram);
    assert_eq!(
        err.ast_path(),
        Some("pages[0].root.connectors[0].labels[0].node.child")
    );

    // 6. Port `at` and label `at` outside 0..=1 -> INVALID_VALUE.
    for bad_at in [-0.01_f32, 1.01_f32] {
        let bad_port_at = make_diagram_doc(json!({
            "type": "diagram",
            "child": two_box_row("a", "b"),
            "connectors": [{
                "type": "edge",
                "from": { "anchor": "a", "side": "right", "at": bad_at },
                "to": { "anchor": "b", "side": "left" },
                "stroke": { "weight": 1.0, "color": "ink" }
            }]
        }));
        let err = ingest_value(&bad_port_at).unwrap_err();
        assert_eq!(err.code(), ErrorCode::InvalidValue);
        assert_eq!(err.ast_path(), Some("pages[0].root.connectors[0].from.at"));

        let bad_label_at = make_diagram_doc(json!({
            "type": "diagram",
            "child": two_box_row("a", "b"),
            "connectors": [{
                "type": "edge",
                "from": { "anchor": "a", "side": "right" },
                "to": { "anchor": "b", "side": "left" },
                "stroke": { "weight": 1.0, "color": "ink" },
                "labels": [{
                    "node": { "type": "box" },
                    "at": bad_at
                }]
            }]
        }));
        let err = ingest_value(&bad_label_at).unwrap_err();
        assert_eq!(err.code(), ErrorCode::InvalidValue);
        assert_eq!(
            err.ast_path(),
            Some("pages[0].root.connectors[0].labels[0].at")
        );
    }

    // 7. Corridor mismatched sides -> INVALID_DIAGRAM; clearance <= 0 -> INVALID_VALUE.
    let bad_corridor_sides = make_diagram_doc(json!({
        "type": "diagram",
        "child": two_box_row("a", "b"),
        "connectors": [{
            "type": "edge",
            "from": { "anchor": "a", "side": "top" },
            "to": { "anchor": "b", "side": "bottom" },
            "route": { "type": "corridor", "clearance": 12.0 },
            "stroke": { "weight": 1.0, "color": "ink" }
        }]
    }));
    let err = ingest_value(&bad_corridor_sides).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidDiagram);
    assert_eq!(err.ast_path(), Some("pages[0].root.connectors[0].route"));

    for bad_clearance in [0.0_f32, -4.0_f32] {
        let bad_clearance_doc = make_diagram_doc(json!({
            "type": "diagram",
            "child": two_box_row("a", "b"),
            "connectors": [{
                "type": "edge",
                "from": { "anchor": "a", "side": "top" },
                "to": { "anchor": "b", "side": "top" },
                "route": { "type": "corridor", "clearance": bad_clearance },
                "stroke": { "weight": 1.0, "color": "ink" }
            }]
        }));
        let err = ingest_value(&bad_clearance_doc).unwrap_err();
        assert_eq!(err.code(), ErrorCode::InvalidValue);
        assert_eq!(
            err.ast_path(),
            Some("pages[0].root.connectors[0].route.clearance")
        );
    }

    // 8. Elbow same sides -> INVALID_DIAGRAM; explicit bend on perpendicular -> INVALID_DIAGRAM;
    //    invalid ratio / negative offset -> INVALID_VALUE.
    let elbow_same_side = make_diagram_doc(json!({
        "type": "diagram",
        "child": two_box_row("a", "b"),
        "connectors": [{
            "type": "edge",
            "from": { "anchor": "a", "side": "top" },
            "to": { "anchor": "b", "side": "top" },
            "route": { "type": "elbow" },
            "stroke": { "weight": 1.0, "color": "ink" }
        }]
    }));
    let err = ingest_value(&elbow_same_side).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidDiagram);
    assert_eq!(err.ast_path(), Some("pages[0].root.connectors[0].route"));

    let elbow_perp_bend = make_diagram_doc(json!({
        "type": "diagram",
        "child": two_box_row("a", "b"),
        "connectors": [{
            "type": "edge",
            "from": { "anchor": "a", "side": "right" },
            "to": { "anchor": "b", "side": "top" },
            "route": { "type": "elbow", "bend": { "type": "ratio", "value": 0.5 } },
            "stroke": { "weight": 1.0, "color": "ink" }
        }]
    }));
    let err = ingest_value(&elbow_perp_bend).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidDiagram);
    assert_eq!(
        err.ast_path(),
        Some("pages[0].root.connectors[0].route.bend")
    );

    let elbow_bad_ratio = make_diagram_doc(json!({
        "type": "diagram",
        "child": two_box_row("a", "b"),
        "connectors": [{
            "type": "edge",
            "from": { "anchor": "a", "side": "right" },
            "to": { "anchor": "b", "side": "left" },
            "route": { "type": "elbow", "bend": { "type": "ratio", "value": 1.5 } },
            "stroke": { "weight": 1.0, "color": "ink" }
        }]
    }));
    let err = ingest_value(&elbow_bad_ratio).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidValue);
    assert_eq!(
        err.ast_path(),
        Some("pages[0].root.connectors[0].route.bend.value")
    );

    let elbow_neg_offset = make_diagram_doc(json!({
        "type": "diagram",
        "child": two_box_row("a", "b"),
        "connectors": [{
            "type": "edge",
            "from": { "anchor": "a", "side": "right" },
            "to": { "anchor": "b", "side": "left" },
            "route": { "type": "elbow", "bend": { "type": "offset", "value": -1.0 } },
            "stroke": { "weight": 1.0, "color": "ink" }
        }]
    }));
    let err = ingest_value(&elbow_neg_offset).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidValue);
    assert_eq!(
        err.ast_path(),
        Some("pages[0].root.connectors[0].route.bend.value")
    );

    // 9. `label.segment >= logical_segment_count` -> INVALID_DIAGRAM at `{label_path}.segment`.
    for (route, to_side, invalid_segment) in [
        (json!({ "type": "straight" }), "left", 1_u32),
        (json!({ "type": "elbow" }), "top", 2_u32),
        (json!({ "type": "elbow" }), "left", 3_u32),
        (
            json!({ "type": "corridor", "clearance": 10.0 }),
            "right",
            3_u32,
        ),
    ] {
        let bad_seg = make_diagram_doc(json!({
            "type": "diagram",
            "child": two_box_row("a", "b"),
            "connectors": [{
                "type": "edge",
                "from": { "anchor": "a", "side": "right" },
                "to": { "anchor": "b", "side": to_side },
                "route": route,
                "stroke": { "weight": 1.0, "color": "ink" },
                "labels": [{
                    "node": { "type": "box" },
                    "segment": invalid_segment
                }]
            }]
        }));
        let err = ingest_value(&bad_seg).unwrap_err();
        assert_eq!(err.code(), ErrorCode::InvalidDiagram);
        assert_eq!(
            err.ast_path(),
            Some("pages[0].root.connectors[0].labels[0].segment")
        );
    }

    // 10. Edge stroke validation (weight <= 0 -> INVALID_VALUE, unknown color token -> UNKNOWN_COLOR_TOKEN).
    let bad_stroke_weight = make_diagram_doc(json!({
        "type": "diagram",
        "child": two_box_row("a", "b"),
        "connectors": [{
            "type": "edge",
            "from": { "anchor": "a", "side": "right" },
            "to": { "anchor": "b", "side": "left" },
            "stroke": { "weight": 0.0, "color": "ink" }
        }]
    }));
    let err = ingest_value(&bad_stroke_weight).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidValue);
    assert_eq!(
        err.ast_path(),
        Some("pages[0].root.connectors[0].stroke.weight")
    );

    let bad_stroke_color = make_diagram_doc(json!({
        "type": "diagram",
        "child": two_box_row("a", "b"),
        "connectors": [{
            "type": "edge",
            "from": { "anchor": "a", "side": "right" },
            "to": { "anchor": "b", "side": "left" },
            "stroke": { "weight": 1.0, "color": "nonexistent" }
        }]
    }));
    let err = ingest_value(&bad_stroke_color).unwrap_err();
    assert_eq!(err.code(), ErrorCode::UnknownColorToken);
    assert_eq!(
        err.ast_path(),
        Some("pages[0].root.connectors[0].stroke.color")
    );
}

#[test]
fn scenario_3_lexical_nested_diagram_scopes_and_unscoped_box_anchor() {
    use crate::compiler::ingest::ValidatedConnector;

    // Outer diagram contains an anchored box `shared` wrapping an inner diagram that reuses `shared`
    // and defines `inner-only`, plus a standalone anchored box outside any diagram.
    let mut doc = base_doc();
    doc["pages"][0]["root"] = json!({
        "type": "stack",
        "children": [
            { "node": { "type": "box", "anchor": "standalone-card", "width": 80.0, "height": 20.0 } },
            {
                "node": {
                    "type": "diagram",
                    "child": {
                        "type": "row",
                        "children": [
                            { "node": { "type": "box", "anchor": "outer-left", "width": 40.0, "height": 40.0 } },
                            {
                                "node": {
                                    "type": "box",
                                    "anchor": "shared",
                                    "child": {
                                        "type": "diagram",
                                        "child": {
                                            "type": "row",
                                            "children": [
                                                { "node": { "type": "box", "anchor": "shared", "width": 30.0, "height": 20.0 } },
                                                { "node": { "type": "box", "anchor": "inner-only", "width": 30.0, "height": 20.0 } }
                                            ]
                                        },
                                        "connectors": [{
                                            "type": "edge",
                                            "from": { "anchor": "shared", "side": "right" },
                                            "to": { "anchor": "inner-only", "side": "left" },
                                            "stroke": { "weight": 1.0, "color": "ink" }
                                        }]
                                    }
                                }
                            }
                        ]
                    },
                    "connectors": [{
                        "type": "edge",
                        "from": { "anchor": "outer-left", "side": "right" },
                        "to": { "anchor": "shared", "side": "left" },
                        "stroke": { "weight": 1.0, "color": "ink" }
                    }]
                }
            }
        ]
    });

    let validated = ingest_value(&doc).unwrap();
    let find_node = |path: &str| -> NodeId {
        validated
            .nodes()
            .iter()
            .find(|n| n.ast_path == path)
            .unwrap_or_else(|| panic!("missing node at {path}"))
            .id
    };

    let standalone_id = find_node("pages[0].root.children[0].node");
    let ValidatedNode::Box(standalone_box) = &validated.node(standalone_id).unwrap().kind else {
        panic!("expected Box");
    };
    assert_eq!(
        standalone_box.anchor.as_ref().map(|a| a.as_str()),
        Some("standalone-card")
    );

    let outer_diag_id = find_node("pages[0].root.children[1].node");
    let outer_left_id = find_node("pages[0].root.children[1].node.child.children[0].node");
    let outer_shared_box_id = find_node("pages[0].root.children[1].node.child.children[1].node");
    let inner_diag_id = find_node("pages[0].root.children[1].node.child.children[1].node.child");
    let inner_shared_box_id = find_node(
        "pages[0].root.children[1].node.child.children[1].node.child.child.children[0].node",
    );
    let inner_only_box_id = find_node(
        "pages[0].root.children[1].node.child.children[1].node.child.child.children[1].node",
    );

    let ValidatedNode::Diagram(outer_diag) = &validated.node(outer_diag_id).unwrap().kind else {
        panic!("expected outer Diagram");
    };
    let ValidatedConnector::Edge(outer_edge) = &outer_diag.connectors[0] else {
        panic!("expected outer Edge");
    };
    assert_eq!(outer_edge.from.target_node, outer_left_id);
    assert_eq!(outer_edge.to.target_node, outer_shared_box_id);

    let ValidatedNode::Diagram(inner_diag) = &validated.node(inner_diag_id).unwrap().kind else {
        panic!("expected inner Diagram");
    };
    let ValidatedConnector::Edge(inner_edge) = &inner_diag.connectors[0] else {
        panic!("expected inner Edge");
    };
    assert_eq!(inner_edge.from.target_node, inner_shared_box_id);
    assert_eq!(inner_edge.to.target_node, inner_only_box_id);

    // Inner anchors must NOT leak into outer diagram's scope.
    let mut leak = doc.clone();
    leak["pages"][0]["root"]["children"][1]["node"]["connectors"][0]["to"]["anchor"] =
        json!("inner-only");
    let err = ingest_value(&leak).unwrap_err();
    assert_eq!(err.code(), ErrorCode::UnknownAnchor);
    assert_eq!(
        err.ast_path(),
        Some("pages[0].root.children[1].node.connectors[0].to.anchor")
    );
}

#[test]
fn bus_scenario_2_and_3_pass1_validation_distinct_at_and_node_id_order() {
    use crate::compiler::ingest::{ValidatedConnector, ValidatedElbowBend};

    let make_doc = |connectors: Value| -> Value {
        let mut doc = base_doc();
        doc["pages"][0]["root"] = json!({
            "type": "diagram",
            "child": {
                "type": "row",
                "children": [
                    { "node": { "type": "box", "anchor": "hub", "width": 60.0, "height": 30.0 } },
                    { "node": { "type": "box", "anchor": "b1", "width": 60.0, "height": 30.0 } },
                    { "node": { "type": "box", "anchor": "b2", "width": 60.0, "height": 30.0 } }
                ]
            },
            "connectors": connectors
        });
        doc
    };

    // 1. Empty branches -> INVALID_DIAGRAM at connectors[0].branches.
    let err = ingest_value(&make_doc(json!([{
        "type": "bus",
        "from": { "anchor": "hub", "side": "bottom" },
        "branches": [],
        "stroke": { "weight": 1.0, "color": "ink" }
    }])))
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidDiagram);
    assert_eq!(err.ast_path(), Some("pages[0].root.connectors[0].branches"));

    // 2. Unknown from anchor -> UNKNOWN_ANCHOR at connectors[0].from.anchor.
    let err = ingest_value(&make_doc(json!([{
        "type": "bus",
        "from": { "anchor": "ghost", "side": "bottom" },
        "branches": [{ "to": { "anchor": "b1", "side": "top" } }],
        "stroke": { "weight": 1.0, "color": "ink" }
    }])))
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::UnknownAnchor);
    assert_eq!(
        err.ast_path(),
        Some("pages[0].root.connectors[0].from.anchor")
    );

    // 3. Unknown branch anchor -> UNKNOWN_ANCHOR at connectors[0].branches[1].to.anchor.
    let err = ingest_value(&make_doc(json!([{
        "type": "bus",
        "from": { "anchor": "hub", "side": "bottom" },
        "branches": [
            { "to": { "anchor": "b1", "side": "top" } },
            { "to": { "anchor": "missing", "side": "top" } }
        ],
        "stroke": { "weight": 1.0, "color": "ink" }
    }])))
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::UnknownAnchor);
    assert_eq!(
        err.ast_path(),
        Some("pages[0].root.connectors[0].branches[1].to.anchor")
    );

    // 4. Non-opposite branch side (same or perpendicular) -> INVALID_DIAGRAM at branches[j].to.side.
    for (from_side, bad_to_side) in [
        ("bottom", "bottom"),
        ("bottom", "left"),
        ("top", "right"),
        ("right", "top"),
        ("left", "left"),
    ] {
        let err = ingest_value(&make_doc(json!([{
            "type": "bus",
            "from": { "anchor": "hub", "side": from_side },
            "branches": [{ "to": { "anchor": "b1", "side": bad_to_side } }],
            "stroke": { "weight": 1.0, "color": "ink" }
        }])))
        .unwrap_err();
        assert_eq!(err.code(), ErrorCode::InvalidDiagram);
        assert_eq!(
            err.ast_path(),
            Some("pages[0].root.connectors[0].branches[0].to.side")
        );
    }

    // 5. Duplicate branch ports (implicit None vs explicit 0.5, explicit duplicate, -0.0 vs 0.0).
    for dup_branches in [
        json!([
            { "to": { "anchor": "b1", "side": "top" } },
            { "to": { "anchor": "b1", "side": "top", "at": 0.5 } }
        ]),
        json!([
            { "to": { "anchor": "b1", "side": "top", "at": 0.25 } },
            { "to": { "anchor": "b1", "side": "top", "at": 0.25 } }
        ]),
        json!([
            { "to": { "anchor": "b1", "side": "top", "at": -0.0 } },
            { "to": { "anchor": "b1", "side": "top", "at": 0.0 } }
        ]),
    ] {
        let err = ingest_value(&make_doc(json!([{
            "type": "bus",
            "from": { "anchor": "hub", "side": "bottom" },
            "branches": dup_branches,
            "stroke": { "weight": 1.0, "color": "ink" }
        }])))
        .unwrap_err();
        assert_eq!(err.code(), ErrorCode::InvalidDiagram);
        assert_eq!(
            err.ast_path(),
            Some("pages[0].root.connectors[0].branches[1].to")
        );
    }

    // 6. Out-of-range bend -> INVALID_VALUE at connectors[0].bend.value.
    for bad_bend in [
        json!({ "type": "ratio", "value": -0.01 }),
        json!({ "type": "ratio", "value": 1.01 }),
        json!({ "type": "offset", "value": -1.0 }),
    ] {
        let err = ingest_value(&make_doc(json!([{
            "type": "bus",
            "from": { "anchor": "hub", "side": "bottom" },
            "branches": [{ "to": { "anchor": "b1", "side": "top" } }],
            "bend": bad_bend,
            "stroke": { "weight": 1.0, "color": "ink" }
        }])))
        .unwrap_err();
        assert_eq!(err.code(), ErrorCode::InvalidValue);
        assert_eq!(
            err.ast_path(),
            Some("pages[0].root.connectors[0].bend.value")
        );
    }

    // 7. label.segment >= 1 on trunk or branch -> INVALID_DIAGRAM.
    let err = ingest_value(&make_doc(json!([{
        "type": "bus",
        "from": { "anchor": "hub", "side": "bottom" },
        "branches": [{ "to": { "anchor": "b1", "side": "top" } }],
        "stroke": { "weight": 1.0, "color": "ink" },
        "labels": [{ "segment": 1, "node": { "type": "box", "width": 10.0, "height": 10.0 } }]
    }])))
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidDiagram);
    assert_eq!(
        err.ast_path(),
        Some("pages[0].root.connectors[0].labels[0].segment")
    );

    let err = ingest_value(&make_doc(json!([{
        "type": "bus",
        "from": { "anchor": "hub", "side": "bottom" },
        "branches": [{
            "to": { "anchor": "b1", "side": "top" },
            "labels": [{ "segment": 1, "node": { "type": "box", "width": 10.0, "height": 10.0 } }]
        }],
        "stroke": { "weight": 1.0, "color": "ink" }
    }])))
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidDiagram);
    assert_eq!(
        err.ast_path(),
        Some("pages[0].root.connectors[0].branches[0].labels[0].segment")
    );

    // 8. box.anchor or nested diagram forbidden inside trunk and branch labels.
    let err = ingest_value(&make_doc(json!([{
        "type": "bus",
        "from": { "anchor": "hub", "side": "bottom" },
        "branches": [{ "to": { "anchor": "b1", "side": "top" } }],
        "stroke": { "weight": 1.0, "color": "ink" },
        "labels": [{ "node": { "type": "box", "anchor": "bad-lbl", "width": 10.0, "height": 10.0 } }]
    }])))
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidDiagram);
    assert_eq!(
        err.ast_path(),
        Some("pages[0].root.connectors[0].labels[0].node.anchor")
    );

    let err = ingest_value(&make_doc(json!([{
        "type": "bus",
        "from": { "anchor": "hub", "side": "bottom" },
        "branches": [{
            "to": { "anchor": "b1", "side": "top" },
            "labels": [{ "node": { "type": "box", "anchor": "bad-br", "width": 10.0, "height": 10.0 } }]
        }],
        "stroke": { "weight": 1.0, "color": "ink" }
    }])))
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidDiagram);
    assert_eq!(
        err.ast_path(),
        Some("pages[0].root.connectors[0].branches[0].labels[0].node.anchor")
    );

    let err = ingest_value(&make_doc(json!([{
        "type": "bus",
        "from": { "anchor": "hub", "side": "bottom" },
        "branches": [{ "to": { "anchor": "b1", "side": "top" } }],
        "stroke": { "weight": 1.0, "color": "ink" },
        "labels": [{ "node": { "type": "diagram", "child": { "type": "box" }, "connectors": [] } }]
    }])))
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidDiagram);
    assert_eq!(
        err.ast_path(),
        Some("pages[0].root.connectors[0].labels[0].node")
    );

    let err = ingest_value(&make_doc(json!([{
        "type": "bus",
        "from": { "anchor": "hub", "side": "bottom" },
        "branches": [{
            "to": { "anchor": "b1", "side": "top" },
            "labels": [{ "node": { "type": "diagram", "child": { "type": "box" }, "connectors": [] } }]
        }],
        "stroke": { "weight": 1.0, "color": "ink" }
    }])))
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidDiagram);
    assert_eq!(
        err.ast_path(),
        Some("pages[0].root.connectors[0].branches[0].labels[0].node")
    );

    // Scenario 3: distinct `at` ports on one anchor allowed + deterministic NodeId order (trunk -> branch[0] -> branch[1]).
    let valid = ingest_value(&make_doc(json!([{
        "type": "bus",
        "from": { "anchor": "hub", "side": "bottom" },
        "branches": [
            {
                "to": { "anchor": "b1", "side": "top", "at": 0.25 },
                "labels": [{ "segment": 0, "node": { "type": "box", "label": "br0-lbl", "width": 10.0, "height": 10.0 } }]
            },
            {
                "to": { "anchor": "b1", "side": "top", "at": 0.75 },
                "labels": [{ "node": { "type": "box", "label": "br1-lbl", "width": 10.0, "height": 10.0 } }]
            }
        ],
        "stroke": { "weight": 1.0, "color": "ink" },
        "labels": [{ "segment": 0, "node": { "type": "box", "label": "trunk-lbl", "width": 10.0, "height": 10.0 } }]
    }])))
    .unwrap();

    let diag_node = valid
        .nodes()
        .iter()
        .find(|n| n.ast_path == "pages[0].root")
        .unwrap();
    let ValidatedNode::Diagram(diag) = &diag_node.kind else {
        panic!("expected ValidatedNode::Diagram");
    };
    let ValidatedConnector::Bus(bus) = &diag.connectors[0] else {
        panic!("expected ValidatedConnector::Bus");
    };
    assert_eq!(bus.bend, ValidatedElbowBend::Ratio(0.5));
    assert_eq!(bus.branches.len(), 2);
    assert_eq!(
        bus.branches[0].to.target_node,
        bus.branches[1].to.target_node
    );
    assert_eq!(bus.branches[0].to.at, Some(0.25));
    assert_eq!(bus.branches[1].to.at, Some(0.75));
    let trunk_id = bus.labels[0].node;
    let br0_id = bus.branches[0].labels[0].node;
    let br1_id = bus.branches[1].labels[0].node;
    assert!(trunk_id < br0_id && br0_id < br1_id);
}

#[test]
fn element_id_validates_syntax_per_page_uniqueness_and_preorder_indexing() {
    let mut doc = base_doc();
    doc["themes"]["light"]["tableStyles"]["basic"] = json!({
        "cellPadding": { "top": 2.0, "right": 4.0, "bottom": 2.0, "left": 4.0 },
        "textStyle": "body"
    });
    doc["themes"]["light"]["chart"] = json!({
        "fontRole": "sans",
        "series": ["accent", "#10b981"],
        "actualColor": "accent",
        "forecastColor": "#93c5fd",
        "positiveColor": "#166534",
        "negativeColor": "#991b1b",
        "mutedBarColor": "#a1a1a1",
        "axisColor": "ink",
        "gridColor": "#e5e7eb",
        "labelColor": "ink",
        "mutedLabelColor": "#475569",
        "forecastZoneFill": "#f1f5f9b4",
        "legendCardFill": "#ffffffeb",
        "legendCardBorder": "#cbd5e1",
        "calloutFill": "#ffffff",
        "referenceLineColor": "#64748b",
        "markerHaloColor": "#ffffff",
        "compactThresholds": { "narrowWidth": 300.0, "shortHeight": 190.0 },
        "minPlotSize": { "width": 80.0, "height": 50.0 },
        "typography": {
            "regular": { "tickSize": 8.5, "axisLabelSize": 9.0, "valueSize": 8.5, "legendSize": 8.5 },
            "compact": { "tickSize": 7.0, "axisLabelSize": 7.5, "valueSize": 7.0, "legendSize": 7.0 }
        }
    });

    // All 12 node kinds with distinct `id` on page 0 (including inside a connector label),
    // and reusing the same `id` on page 1 (distinct namespace from `Page.id` and `box.anchor`).
    doc["pages"] = json!([
        {
            "type": "page",
            "id": "shared-name",
            "root": {
                "type": "stack",
                "id": "shared-name",
                "children": [
                    {
                        "node": {
                            "type": "box",
                            "id": "n-box",
                            "anchor": "shared-name",
                            "child": {
                                "type": "row",
                                "id": "n-row",
                                "children": [
                                    {
                                        "node": {
                                            "type": "text",
                                            "id": "n-text",
                                            "textStyle": "body",
                                            "runs": [{ "type": "text", "text": "Hi" }]
                                        }
                                    },
                                    {
                                        "node": {
                                            "type": "rule",
                                            "id": "n-rule",
                                            "direction": "horizontal",
                                            "weight": 1.0,
                                            "color": "ink"
                                        }
                                    }
                                ]
                            }
                        }
                    },
                    {
                        "node": {
                            "type": "grid",
                            "id": "n-grid",
                            "columns": [{ "type": "fr", "weight": 1.0 }],
                            "children": [
                                {
                                    "node": {
                                        "type": "layer",
                                        "id": "n-layer",
                                        "children": [
                                            {
                                                "node": {
                                                    "type": "image",
                                                    "id": "n-image",
                                                    "key": "logo"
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
                            "type": "list",
                            "id": "n-list",
                            "textStyle": "body",
                            "marker": { "type": "disc", "size": 3.0 },
                            "indent": 10.0,
                            "subIndent": 12.0,
                            "items": [{ "runs": [{ "type": "text", "text": "One" }] }]
                        }
                    },
                    {
                        "node": {
                            "type": "table",
                            "id": "n-table",
                            "tableStyle": "basic",
                            "columns": [{ "width": { "type": "auto" } }],
                            "rows": [{ "cells": [{ "runs": [{ "type": "text", "text": "A" }] }] }]
                        }
                    },
                    {
                        "node": {
                            "type": "chart",
                            "id": "n-chart",
                            "spec": {
                                "type": "timelineBars",
                                "categories": ["Q1"],
                                "values": [10.0]
                            }
                        }
                    },
                    {
                        "node": {
                            "type": "diagram",
                            "id": "n-diagram",
                            "child": {
                                "type": "row",
                                "children": [
                                    { "node": { "type": "box", "id": "n-anchor-a", "anchor": "a", "width": 20.0, "height": 20.0 } },
                                    { "node": { "type": "box", "id": "n-anchor-b", "anchor": "b", "width": 20.0, "height": 20.0 } }
                                ]
                            },
                            "connectors": [
                                {
                                    "type": "edge",
                                    "from": { "anchor": "a", "side": "right" },
                                    "to": { "anchor": "b", "side": "left" },
                                    "stroke": { "weight": 1.0, "color": "ink" },
                                    "labels": [
                                        {
                                            "node": {
                                                "type": "text",
                                                "id": "n-conn-label",
                                                "textStyle": "body",
                                                "runs": [{ "type": "text", "text": "edge" }]
                                            }
                                        }
                                    ]
                                }
                            ]
                        }
                    }
                ]
            }
        },
        {
            "type": "page",
            "root": {
                "type": "text",
                "id": "shared-name",
                "textStyle": "body",
                "runs": [{ "type": "text", "text": "Page 2 reuses id" }]
            }
        }
    ]);

    let validated = ingest_value(&doc).unwrap();
    let page0_ids: Vec<&str> = validated.pages[0]
        .node_by_element_id
        .keys()
        .map(|k| k.as_str())
        .collect();
    assert_eq!(
        page0_ids,
        vec![
            "shared-name",
            "n-box",
            "n-row",
            "n-text",
            "n-rule",
            "n-grid",
            "n-layer",
            "n-image",
            "n-list",
            "n-table",
            "n-chart",
            "n-diagram",
            "n-anchor-a",
            "n-anchor-b",
            "n-conn-label",
        ]
    );
    // NodeIds in `node_by_element_id` must be strictly increasing (AST pre-order).
    let page0_node_ids: Vec<_> = validated.pages[0]
        .node_by_element_id
        .values()
        .copied()
        .collect();
    assert!(page0_node_ids.windows(2).all(|w| w[0] < w[1]));

    let page1_ids: Vec<&str> = validated.pages[1]
        .node_by_element_id
        .keys()
        .map(|k| k.as_str())
        .collect();
    assert_eq!(page1_ids, vec!["shared-name"]);

    // Invalid syntax cases: empty, whitespace, '#', control character.
    for (bad_id, expected_code, expected_substr) in [
        (
            "",
            ErrorCode::InvalidIdentifier,
            "node id must not be empty",
        ),
        (
            "bad id",
            ErrorCode::InvalidIdentifier,
            "node id must not contain whitespace",
        ),
        (
            "bad#id",
            ErrorCode::InvalidIdentifier,
            "node id must not contain '#'",
        ),
        ("bad\nid", ErrorCode::ControlCharacter, "U+000A"),
        ("bad\tid", ErrorCode::ControlCharacter, "U+0009"),
    ] {
        let mut bad_doc = base_doc();
        bad_doc["pages"] = json!([{
            "type": "page",
            "root": {
                "type": "box",
                "id": bad_id
            }
        }]);
        let err = ingest_value(&bad_doc).unwrap_err();
        assert_eq!(err.code(), expected_code, "bad_id={bad_id:?}");
        assert_eq!(err.ast_path(), Some("pages[0].root.id"));
        assert!(
            err.to_string().contains(expected_substr),
            "expected `{err}` to contain `{expected_substr}`"
        );
    }

    // Duplicate `id` on same page fails fast with DUPLICATE_NODE_ID at the duplicate's `.id` path.
    let mut dup_doc = base_doc();
    dup_doc["pages"] = json!([{
        "type": "page",
        "root": {
            "type": "stack",
            "children": [
                { "node": { "type": "box", "id": "dup" } },
                { "node": { "type": "box", "id": "dup" } }
            ]
        }
    }]);
    let err = ingest_value(&dup_doc).unwrap_err();
    assert_eq!(err.code(), ErrorCode::DuplicateNodeId);
    assert_eq!(err.ast_path(), Some("pages[0].root.children[1].node.id"));
    assert!(err.to_string().contains("dup"));

    // Duplicate `id` between diagram body and connector label also fails fast.
    let mut dup_diag = base_doc();
    dup_diag["pages"] = json!([{
        "type": "page",
        "root": {
            "type": "diagram",
            "child": {
                "type": "row",
                "children": [
                    { "node": { "type": "box", "id": "clash", "anchor": "a", "width": 20.0, "height": 20.0 } },
                    { "node": { "type": "box", "anchor": "b", "width": 20.0, "height": 20.0 } }
                ]
            },
            "connectors": [{
                "type": "edge",
                "from": { "anchor": "a", "side": "right" },
                "to": { "anchor": "b", "side": "left" },
                "stroke": { "weight": 1.0, "color": "ink" },
                "labels": [{
                    "node": {
                        "type": "text",
                        "id": "clash",
                        "textStyle": "body",
                        "runs": [{ "type": "text", "text": "edge" }]
                    }
                }]
            }]
        }
    }]);
    let err = ingest_value(&dup_diag).unwrap_err();
    assert_eq!(err.code(), ErrorCode::DuplicateNodeId);
    assert_eq!(
        err.ast_path(),
        Some("pages[0].root.connectors[0].labels[0].node.id")
    );
}

#[test]
fn inline_span_id_validation_scoping_and_errors() {
    // Valid span ids across text, diagram connector label, list item, table header/body cell,
    // nested named spans, reusing id across pages, and matching NodeSpec.id on the same page.
    let mut doc = base_doc();
    doc["themes"]["light"]["tableStyles"]["basic"] = json!({
        "cellPadding": { "top": 2.0, "right": 4.0, "bottom": 2.0, "left": 4.0 },
        "textStyle": "body"
    });
    doc["pages"] = json!([
        {
            "type": "page",
            "id": "p1",
            "root": {
                "type": "stack",
                "id": "shared-name",
                "children": [
                    {
                        "node": {
                            "type": "text",
                            "textStyle": "body",
                            "runs": [
                                {
                                    "type": "span",
                                    "id": "shared-name",
                                    "runs": [
                                        { "type": "text", "text": "Outer " },
                                        {
                                            "type": "span",
                                            "id": "nested-span",
                                            "style": { "weight": 700 },
                                            "runs": [{ "type": "text", "text": "Inner" }]
                                        }
                                    ]
                                }
                            ]
                        }
                    },
                    {
                        "node": {
                            "type": "list",
                            "textStyle": "body",
                            "marker": { "type": "disc", "size": 4.0 },
                            "indent": 12.0,
                            "subIndent": 12.0,
                            "items": [{
                                "runs": [{
                                    "type": "span",
                                    "id": "list-span",
                                    "runs": [{ "type": "text", "text": "Bullet" }]
                                }]
                            }]
                        }
                    },
                    {
                        "node": {
                            "type": "table",
                            "tableStyle": "basic",
                            "columns": [{ "width": { "type": "pt", "value": 80.0 } }],
                            "headers": [{
                                "cells": [{
                                    "runs": [{
                                        "type": "span",
                                        "id": "hdr-span",
                                        "runs": [{ "type": "text", "text": "H" }]
                                    }]
                                }]
                            }],
                            "rows": [{
                                "cells": [{
                                    "runs": [{
                                        "type": "span",
                                        "id": "cell-span",
                                        "runs": [{ "type": "text", "text": "C" }]
                                    }]
                                }]
                            }]
                        }
                    },
                    {
                        "node": {
                            "type": "diagram",
                            "child": {
                                "type": "row",
                                "children": [
                                    { "node": { "type": "box", "anchor": "a", "width": 20.0, "height": 20.0 } },
                                    { "node": { "type": "box", "anchor": "b", "width": 20.0, "height": 20.0 } }
                                ]
                            },
                            "connectors": [{
                                "type": "edge",
                                "from": { "anchor": "a", "side": "right" },
                                "to": { "anchor": "b", "side": "left" },
                                "route": { "type": "straight" },
                                "stroke": { "weight": 1.0, "color": "ink" },
                                "labels": [{
                                    "node": {
                                        "type": "text",
                                        "textStyle": "body",
                                        "runs": [{
                                            "type": "span",
                                            "id": "conn-lbl-span",
                                            "runs": [{ "type": "text", "text": "flow" }]
                                        }]
                                    }
                                }]
                            }]
                        }
                    }
                ]
            }
        },
        {
            "type": "page",
            "id": "p2",
            "root": {
                "type": "text",
                "textStyle": "body",
                "runs": [{
                    "type": "span",
                    "id": "shared-name",
                    "runs": [{ "type": "text", "text": "Reused on page 2" }]
                }]
            }
        }
    ]);
    ingest_value(&doc).unwrap();

    // Invalid syntax: empty, contains '#', contains whitespace -> InvalidIdentifier.
    for bad_id in ["", "bad#id", "bad id", "tab\tid"] {
        let mut bad = base_doc();
        bad["pages"] = json!([{
            "type": "page",
            "root": {
                "type": "text",
                "textStyle": "body",
                "runs": [{
                    "type": "span",
                    "id": bad_id,
                    "runs": [{ "type": "text", "text": "x" }]
                }]
            }
        }]);
        let err = ingest_value(&bad).unwrap_err();
        let expected_code = if bad_id.contains('\t') {
            ErrorCode::ControlCharacter
        } else {
            ErrorCode::InvalidIdentifier
        };
        assert_eq!(err.code(), expected_code, "bad_id={bad_id:?}");
        assert_eq!(err.ast_path(), Some("pages[0].root.runs[0].id"));
    }

    // Duplicate span id on the same page (across text and table cell) -> DuplicateSpanId.
    let mut dup = base_doc();
    dup["themes"]["light"]["tableStyles"]["basic"] = json!({
        "cellPadding": { "top": 2.0, "right": 4.0, "bottom": 2.0, "left": 4.0 },
        "textStyle": "body"
    });
    dup["pages"] = json!([{
        "type": "page",
        "root": {
            "type": "stack",
            "children": [
                {
                    "node": {
                        "type": "text",
                        "textStyle": "body",
                        "runs": [{
                            "type": "span",
                            "id": "dup-span",
                            "runs": [{ "type": "text", "text": "A" }]
                        }]
                    }
                },
                {
                    "node": {
                        "type": "table",
                        "tableStyle": "basic",
                        "columns": [{ "width": { "type": "pt", "value": 80.0 } }],
                        "rows": [{
                            "cells": [{
                                "runs": [{
                                    "type": "span",
                                    "id": "dup-span",
                                    "runs": [{ "type": "text", "text": "B" }]
                                }]
                            }]
                        }]
                    }
                }
            ]
        }
    }]);
    let err = ingest_value(&dup).unwrap_err();
    assert_eq!(err.code(), ErrorCode::DuplicateSpanId);
    assert_eq!(
        err.ast_path(),
        Some("pages[0].root.children[1].node.rows[0].cells[0].runs[0].id")
    );
    assert!(err.to_string().contains("dup-span"));
    assert!(err.to_string().contains("page 1"));
}

mod charts;
