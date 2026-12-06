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
                    "mono": ["IBM Plex Mono"]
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
                    "mono": ["IBM Plex Mono"]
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
            child: None,
        }));
        let err = validate_document(&s).unwrap_err();
        assert_eq!(err.code(), ErrorCode::InvalidValue);
        assert_eq!(err.ast_path(), Some("pages[0].root.aspect"));

        let mut s = base_spec.clone();
        let PageEntrySpec::Page(page) = &mut s.pages[0];
        page.root = Some(NodeSpec::Box(BoxSpec {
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
            child: None,
        }));
        let err = validate_document(&s).unwrap_err();
        assert_eq!(err.code(), ErrorCode::InvalidValue);
        assert_eq!(err.ast_path(), Some("pages[0].root.padding.bottom"));

        let mut s = base_spec.clone();
        let PageEntrySpec::Page(page) = &mut s.pages[0];
        page.root = Some(NodeSpec::Box(BoxSpec {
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

fn sample_chart_theme_json() -> Value {
    json!({
        "fontRole": "sans",
        "series": ["accent", "#10b981"],
        "actualColor": "accent",
        "forecastColor": "#93c5fd",
        "positiveColor": "#166534",
        "negativeColor": "#991b1b",
        "mutedBarColor": "#a1a1a1",
        "axisColor": "ink",
        "gridColor": "lightOnly",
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
    })
}

fn chart_doc_base() -> Value {
    let mut doc = base_doc();
    doc["themes"]["light"]["chart"] = sample_chart_theme_json();
    // `dark` deliberately omits `chart` initially so we can test scoped MISSING_CHART_THEME.
    doc["themes"]["unused"] = json!({
        "colors": { "ink": "#111827", "accent": "#2563eb", "lightOnly": "#e5e7eb" },
        "fonts": { "sans": ["Instrument Sans"] },
        "textStyles": {},
        "tableStyles": {},
        "chart": sample_chart_theme_json()
    });
    doc["pages"][0]["root"] = json!({
        "type": "chart",
        "label": "rev-chart",
        "spec": {
            "type": "timelineBars",
            "categories": ["FY22", "FY23", "FY24E"],
            "values": [100.0, -0.0, 150.0],
            "forecastStart": 2,
            "actualColor": "accent",
            "forecastColor": "#93c5fdcc",
            "actualLabel": "Actual",
            "forecastLabel": "Forecast",
            "axisLabel": "Revenue ($M)",
            "valueFmt": "${:.0f}M",
            "yLim": { "min": 0.0, "max": 200.0 },
            "legendLoc": "upperLeft",
            "legendNcol": 2
        }
    });
    doc
}

#[test]
fn s20_scenario_2_pass1_chart_and_chart_theme_fail_fast_validation_and_exact_paths() {
    // Baseline succeeds and normalizes `-0.0` to `+0.0`.
    let base = chart_doc_base();
    let validated = ingest_value(&base).unwrap();
    let root = validated.node(NodeId::new(0)).unwrap();
    assert_eq!(root.ast_path, "pages[0].root");
    assert_eq!(root.label.as_deref(), Some("rev-chart"));
    let ValidatedNode::Chart(ref chart) = root.kind else {
        panic!("expected ValidatedNode::Chart");
    };
    let crate::compiler::ingest::chart::ValidatedChartSpec::TimelineBars(ref tb) = chart.spec
    else {
        panic!("expected ValidatedChartSpec::TimelineBars");
    };
    assert_eq!(tb.values[1], 0.0);
    assert!(
        tb.values[1].is_sign_positive(),
        "-0.0 must normalize to +0.0"
    );

    // (a) `chart` node under a theme omitting `chart` -> MISSING_CHART_THEME at exact ast_path.
    let mut no_chart_root = base.clone();
    no_chart_root["themes"]["light"]
        .as_object_mut()
        .unwrap()
        .remove("chart");
    let err = ingest_value(&no_chart_root).unwrap_err();
    assert_eq!(err.code(), ErrorCode::MissingChartTheme);
    assert_eq!(err.ast_path(), Some("pages[0].root"));
    assert!(matches!(
        err,
        F10Error::MissingChartTheme { ref theme, .. } if theme == "light"
    ));

    // Scoped `box({ theme: "dark" })` where `dark` omits `chart` fails at child ast_path.
    let mut scoped_missing = base.clone();
    scoped_missing["pages"][0]["root"] = json!({
        "type": "box",
        "theme": "dark",
        "child": base["pages"][0]["root"].clone()
    });
    let err = ingest_value(&scoped_missing).unwrap_err();
    assert_eq!(err.code(), ErrorCode::MissingChartTheme);
    assert_eq!(err.ast_path(), Some("pages[0].root.child"));
    assert!(matches!(
        err,
        F10Error::MissingChartTheme { ref theme, .. } if theme == "dark"
    ));

    // (b) Eager validation of unused theme's `chart`: bad fontRole, empty series, non-positive minPlotSize/compactThresholds/typography, unknown color token.
    let mut bad_font_role = base.clone();
    bad_font_role["themes"]["unused"]["chart"]["fontRole"] = json!("missingRole");
    let err = ingest_value(&bad_font_role).unwrap_err();
    assert_eq!(err.code(), ErrorCode::UnknownFontRole);
    assert_eq!(err.ast_path(), Some("themes[\"unused\"].chart.fontRole"));

    let mut empty_series = base.clone();
    empty_series["themes"]["unused"]["chart"]["series"] = json!([]);
    let err = ingest_value(&empty_series).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidValue);
    assert_eq!(err.ast_path(), Some("themes[\"unused\"].chart.series"));

    let mut bad_min_plot = base.clone();
    bad_min_plot["themes"]["unused"]["chart"]["minPlotSize"]["width"] = json!(0.0);
    let err = ingest_value(&bad_min_plot).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidValue);
    assert_eq!(
        err.ast_path(),
        Some("themes[\"unused\"].chart.minPlotSize.width")
    );

    let mut bad_compact = base.clone();
    bad_compact["themes"]["unused"]["chart"]["compactThresholds"]["shortHeight"] = json!(-1.0);
    let err = ingest_value(&bad_compact).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidValue);
    assert_eq!(
        err.ast_path(),
        Some("themes[\"unused\"].chart.compactThresholds.shortHeight")
    );

    let mut bad_typo = base.clone();
    bad_typo["themes"]["unused"]["chart"]["typography"]["compact"]["valueSize"] = json!(0.0);
    let err = ingest_value(&bad_typo).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidValue);
    assert_eq!(
        err.ast_path(),
        Some("themes[\"unused\"].chart.typography.compact.valueSize")
    );

    let mut bad_color_tok = base.clone();
    bad_color_tok["themes"]["unused"]["chart"]["gridColor"] = json!("nopeToken");
    let err = ingest_value(&bad_color_tok).unwrap_err();
    assert_eq!(err.code(), ErrorCode::UnknownColorToken);
    assert_eq!(err.ast_path(), Some("themes[\"unused\"].chart.gridColor"));

    // (c) `timelineBars` structural/numeric/format errors -> INVALID_CHART with exact 0-based ast_path.
    let mut empty_cats = base.clone();
    empty_cats["pages"][0]["root"]["spec"]["categories"] = json!([]);
    let err = ingest_value(&empty_cats).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.categories"));

    let mut len_mismatch = base.clone();
    len_mismatch["pages"][0]["root"]["spec"]["values"] = json!([100.0, 200.0]);
    let err = ingest_value(&len_mismatch).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.values"));

    let mut bad_forecast = base.clone();
    bad_forecast["pages"][0]["root"]["spec"]["forecastStart"] = json!(3);
    let err = ingest_value(&bad_forecast).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.forecastStart"));

    let mut bad_ylim = base.clone();
    bad_ylim["pages"][0]["root"]["spec"]["yLim"] = json!({ "min": 100.0, "max": 100.0 });
    let err = ingest_value(&bad_ylim).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.yLim"));

    let mut overflow_ylim = base.clone();
    overflow_ylim["pages"][0]["root"]["spec"]["yLim"] = json!({ "min": -1e308, "max": 1e308 });
    let err = ingest_value(&overflow_ylim).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.yLim"));

    // Auto-domain (`yLim` omitted): zero-to-value span overflow and `showValues: true` headroom overflow.
    let mut overflow_auto_span = base.clone();
    overflow_auto_span["pages"][0]["root"]["spec"]
        .as_object_mut()
        .unwrap()
        .remove("yLim");
    overflow_auto_span["pages"][0]["root"]["spec"]
        .as_object_mut()
        .unwrap()
        .remove("forecastStart");
    overflow_auto_span["pages"][0]["root"]["spec"]["categories"] = json!(["A", "B"]);
    overflow_auto_span["pages"][0]["root"]["spec"]["values"] = json!([-1e308, 1e308]);
    overflow_auto_span["pages"][0]["root"]["spec"]["showValues"] = json!(false);
    let err = ingest_value(&overflow_auto_span).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.values"));

    let mut overflow_headroom = base.clone();
    overflow_headroom["pages"][0]["root"]["spec"]
        .as_object_mut()
        .unwrap()
        .remove("yLim");
    overflow_headroom["pages"][0]["root"]["spec"]
        .as_object_mut()
        .unwrap()
        .remove("forecastStart");
    overflow_headroom["pages"][0]["root"]["spec"]["categories"] = json!(["A"]);
    overflow_headroom["pages"][0]["root"]["spec"]["values"] = json!([1.7e308]);
    overflow_headroom["pages"][0]["root"]["spec"]["showValues"] = json!(true);
    let err = ingest_value(&overflow_headroom).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.values"));

    let mut bad_fmt = base.clone();
    bad_fmt["pages"][0]["root"]["spec"]["valueFmt"] = json!("{:.2q}");
    let err = ingest_value(&bad_fmt).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.valueFmt"));

    let mut pct_overflow = base.clone();
    pct_overflow["pages"][0]["root"]["spec"]["valueFmt"] = json!("{:.1%}");
    pct_overflow["pages"][0]["root"]["spec"]["values"] = json!([1.0, 1e308, 2.0]);
    let err = ingest_value(&pct_overflow).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.values[1]"));

    let mut unknown_actual_color = base.clone();
    unknown_actual_color["pages"][0]["root"]["spec"]["actualColor"] = json!("darkOnly");
    let err = ingest_value(&unknown_actual_color).unwrap_err();
    assert_eq!(err.code(), ErrorCode::UnknownColorToken);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.actualColor"));

    // (d) Control chars (before format/blank), blank strings, `legendNcol: 0`, and non-finite `values`/`yLim`.
    let mut ctrl_cat = base.clone();
    ctrl_cat["pages"][0]["root"]["spec"]["categories"][1] = json!("FY\n23");
    let err = ingest_value(&ctrl_cat).unwrap_err();
    assert_eq!(err.code(), ErrorCode::ControlCharacter);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.categories[1]"));

    let mut ctrl_axis = base.clone();
    ctrl_axis["pages"][0]["root"]["spec"]["axisLabel"] = json!("Rev\t($M)");
    let err = ingest_value(&ctrl_axis).unwrap_err();
    assert_eq!(err.code(), ErrorCode::ControlCharacter);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.axisLabel"));

    let mut ctrl_fmt = base.clone();
    ctrl_fmt["pages"][0]["root"]["spec"]["valueFmt"] = json!("{:.0f}\x07");
    let err = ingest_value(&ctrl_fmt).unwrap_err();
    assert_eq!(err.code(), ErrorCode::ControlCharacter);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.valueFmt"));

    let mut blank_cat = base.clone();
    blank_cat["pages"][0]["root"]["spec"]["categories"][0] = json!("   ");
    let err = ingest_value(&blank_cat).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidValue);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.categories[0]"));

    let mut blank_actual_label = base.clone();
    blank_actual_label["pages"][0]["root"]["spec"]["actualLabel"] = json!(" ");
    let err = ingest_value(&blank_actual_label).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidValue);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.actualLabel"));

    let mut zero_ncol = base.clone();
    zero_ncol["pages"][0]["root"]["spec"]["legendNcol"] = json!(0);
    let err = ingest_value(&zero_ncol).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidValue);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.legendNcol"));

    // Non-finite values and yLim via programmatic `validate_document`.
    let mut doc_nan: DocumentSpec = serde_json::from_value(base.clone()).unwrap();
    if let PageEntrySpec::Page(page) = &mut doc_nan.pages[0]
        && let Some(NodeSpec::Chart(chart)) = &mut page.root
    {
        let crate::spec::ChartSpec::TimelineBars(tb) = &mut chart.spec else {
            panic!("expected ChartSpec::TimelineBars");
        };
        tb.values[2] = f64::NAN;
    }
    let err = validate_document(&doc_nan).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidValue);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.values[2]"));

    let mut doc_inf_lim: DocumentSpec = serde_json::from_value(base).unwrap();
    if let PageEntrySpec::Page(page) = &mut doc_inf_lim.pages[0]
        && let Some(NodeSpec::Chart(chart)) = &mut page.root
    {
        let crate::spec::ChartSpec::TimelineBars(tb) = &mut chart.spec else {
            panic!("expected ChartSpec::TimelineBars");
        };
        tb.y_lim = Some(crate::spec::AxisLimitsSpec {
            min: 0.0,
            max: f64::INFINITY,
        });
    }
    let err = validate_document(&doc_inf_lim).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidValue);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.yLim.max"));
}

fn multi_scenario_doc_base() -> Value {
    let mut doc = chart_doc_base();
    doc["pages"][0]["root"] = json!({
        "type": "chart",
        "label": "scenarios",
        "spec": {
            "type": "multiScenarioLines",
            "categories": ["FY23", "FY24", "FY25E", "FY26E"],
            "series": [
                {
                    "name": "Historical",
                    "values": [95.0, -0.0, null, null],
                    "color": "ink",
                    "lineStyle": "solid",
                    "marker": "circle"
                },
                {
                    "name": "Bull",
                    "values": [null, 100.0, 125.0, 150.0],
                    "color": "#10b981",
                    "lineStyle": "dashed",
                    "marker": "auto"
                },
                {
                    "name": "Bear",
                    "values": [null, 100.0, 90.0, 80.0],
                    "marker": "none"
                }
            ],
            "forecastStart": 2,
            "axisLabel": "Revenue ($M)",
            "valueFmt": "${:.0f}M",
            "domainMode": "autoFit",
            "endLabels": "nameAndValue",
            "legendLoc": "none",
            "legendNcol": 2,
            "marks": [
                {
                    "type": "referenceLine",
                    "value": -0.0,
                    "label": "Baseline",
                    "color": "accent",
                    "lineStyle": "dashed"
                },
                {
                    "type": "callout",
                    "categoryIndex": 2,
                    "value": -0.0,
                    "text": "Inflection",
                    "color": "#ef4444"
                }
            ]
        }
    });
    doc
}

#[test]
fn s21_scenario_1_pass1_multi_scenario_lines_and_marks_validation_and_exact_paths() {
    use crate::compiler::ingest::chart::{ValidatedChartMark, ValidatedChartSpec};

    // 1. Valid multiScenarioLines + marks normalizes `-0.0 -> +0.0` everywhere.
    let base = multi_scenario_doc_base();
    let validated = ingest_value(&base).unwrap();
    let root = validated.node(NodeId::new(0)).unwrap();
    let ValidatedNode::Chart(ref chart) = root.kind else {
        panic!("expected ValidatedNode::Chart");
    };
    let ValidatedChartSpec::MultiScenarioLines(ref msl) = chart.spec else {
        panic!("expected ValidatedChartSpec::MultiScenarioLines");
    };
    assert_eq!(msl.series[0].values[1], Some(0.0));
    assert!(msl.series[0].values[1].unwrap().is_sign_positive());
    let ValidatedChartMark::ReferenceLine(ref rl) = msl.marks[0] else {
        panic!("expected ReferenceLine mark");
    };
    assert_eq!(rl.value, 0.0);
    assert!(rl.value.is_sign_positive());
    let ValidatedChartMark::Callout(ref co) = msl.marks[1] else {
        panic!("expected Callout mark");
    };
    assert_eq!(co.value, 0.0);
    assert!(co.value.is_sign_positive());

    // Valid timelineBars with marks also lowers cleanly and normalizes `-0.0`.
    let mut tb_with_marks = chart_doc_base();
    tb_with_marks["pages"][0]["root"]["spec"]["marks"] = json!([
        { "type": "referenceLine", "value": -0.0, "label": "Zero" },
        { "type": "callout", "categoryIndex": 1, "value": 100.0, "text": "Note" }
    ]);
    let tb_validated = ingest_value(&tb_with_marks).unwrap();
    let ValidatedNode::Chart(ref tb_chart) = tb_validated.node(NodeId::new(0)).unwrap().kind else {
        panic!("expected ValidatedNode::Chart");
    };
    let ValidatedChartSpec::TimelineBars(ref tb) = tb_chart.spec else {
        panic!("expected ValidatedChartSpec::TimelineBars");
    };
    assert_eq!(tb.marks.len(), 2);
    let ValidatedChartMark::ReferenceLine(ref tb_rl) = tb.marks[0] else {
        panic!("expected ReferenceLine");
    };
    assert!(tb_rl.value.is_sign_positive());

    // 2. Empty `categories` / `series`, mismatched `values.len()`, all-null series.
    let mut empty_cats = base.clone();
    empty_cats["pages"][0]["root"]["spec"]["categories"] = json!([]);
    let err = ingest_value(&empty_cats).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.categories"));

    let mut empty_series = base.clone();
    empty_series["pages"][0]["root"]["spec"]["series"] = json!([]);
    let err = ingest_value(&empty_series).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.series"));

    let mut len_mismatch = base.clone();
    len_mismatch["pages"][0]["root"]["spec"]["series"][1]["values"] = json!([100.0, 120.0]);
    let err = ingest_value(&len_mismatch).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.series[1].values"));

    let mut all_null = base.clone();
    all_null["pages"][0]["root"]["spec"]["series"][2]["values"] = json!([null, null, null, null]);
    let err = ingest_value(&all_null).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.series[2].values"));

    // 3. Out-of-range `forecastStart` and `callout.categoryIndex`.
    let mut bad_forecast = base.clone();
    bad_forecast["pages"][0]["root"]["spec"]["forecastStart"] = json!(4);
    let err = ingest_value(&bad_forecast).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.forecastStart"));

    let mut bad_callout_idx = base.clone();
    bad_callout_idx["pages"][0]["root"]["spec"]["marks"][1]["categoryIndex"] = json!(4);
    let err = ingest_value(&bad_callout_idx).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(
        err.ast_path(),
        Some("pages[0].root.spec.marks[1].categoryIndex")
    );

    let mut bad_tb_callout_idx = tb_with_marks.clone();
    bad_tb_callout_idx["pages"][0]["root"]["spec"]["marks"][1]["categoryIndex"] = json!(3);
    let err = ingest_value(&bad_tb_callout_idx).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(
        err.ast_path(),
        Some("pages[0].root.spec.marks[1].categoryIndex")
    );

    // 4. Control-char checks (before blank/format) and blank string rejections.
    let mut ctrl_series_name = base.clone();
    ctrl_series_name["pages"][0]["root"]["spec"]["series"][0]["name"] = json!("Hist\n24");
    let err = ingest_value(&ctrl_series_name).unwrap_err();
    assert_eq!(err.code(), ErrorCode::ControlCharacter);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.series[0].name"));

    let mut blank_series_name = base.clone();
    blank_series_name["pages"][0]["root"]["spec"]["series"][1]["name"] = json!("   ");
    let err = ingest_value(&blank_series_name).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidValue);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.series[1].name"));

    let mut ctrl_ref_label = base.clone();
    ctrl_ref_label["pages"][0]["root"]["spec"]["marks"][0]["label"] = json!("Target\t1");
    let err = ingest_value(&ctrl_ref_label).unwrap_err();
    assert_eq!(err.code(), ErrorCode::ControlCharacter);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.marks[0].label"));

    let mut blank_ref_label = base.clone();
    blank_ref_label["pages"][0]["root"]["spec"]["marks"][0]["label"] = json!(" ");
    let err = ingest_value(&blank_ref_label).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidValue);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.marks[0].label"));

    let mut ctrl_callout_text = base.clone();
    ctrl_callout_text["pages"][0]["root"]["spec"]["marks"][1]["text"] = json!("Peak\x07");
    let err = ingest_value(&ctrl_callout_text).unwrap_err();
    assert_eq!(err.code(), ErrorCode::ControlCharacter);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.marks[1].text"));

    let mut blank_callout_text = base.clone();
    blank_callout_text["pages"][0]["root"]["spec"]["marks"][1]["text"] = json!("  ");
    let err = ingest_value(&blank_callout_text).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidValue);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.marks[1].text"));

    // 5. Unknown color tokens on series & marks, and `legendNcol: 0`.
    let mut bad_series_color = base.clone();
    bad_series_color["pages"][0]["root"]["spec"]["series"][0]["color"] = json!("darkOnly");
    let err = ingest_value(&bad_series_color).unwrap_err();
    assert_eq!(err.code(), ErrorCode::UnknownColorToken);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.series[0].color"));

    let mut bad_ref_color = base.clone();
    bad_ref_color["pages"][0]["root"]["spec"]["marks"][0]["color"] = json!("missingToken");
    let err = ingest_value(&bad_ref_color).unwrap_err();
    assert_eq!(err.code(), ErrorCode::UnknownColorToken);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.marks[0].color"));

    let mut bad_callout_color = base.clone();
    bad_callout_color["pages"][0]["root"]["spec"]["marks"][1]["color"] = json!("missingToken");
    let err = ingest_value(&bad_callout_color).unwrap_err();
    assert_eq!(err.code(), ErrorCode::UnknownColorToken);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.marks[1].color"));

    let mut zero_ncol = base.clone();
    zero_ncol["pages"][0]["root"]["spec"]["legendNcol"] = json!(0);
    let err = ingest_value(&zero_ncol).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidValue);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.legendNcol"));

    // 6. Unformattable series value (`{:.1%}` on `1e308`), overflowing series domain, and overflowing mark domain.
    let mut pct_overflow_series = base.clone();
    pct_overflow_series["pages"][0]["root"]["spec"]["valueFmt"] = json!("{:.1%}");
    pct_overflow_series["pages"][0]["root"]["spec"]["series"][1]["values"][2] = json!(1e308);
    let err = ingest_value(&pct_overflow_series).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(
        err.ast_path(),
        Some("pages[0].root.spec.series[1].values[2]")
    );

    let mut overflow_series_domain = base.clone();
    overflow_series_domain["pages"][0]["root"]["spec"]["marks"] = json!([]);
    overflow_series_domain["pages"][0]["root"]["spec"]["series"][0]["values"] =
        json!([-1e308, 1e308, null, null]);
    let err = ingest_value(&overflow_series_domain).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.series"));

    let mut overflow_mark_domain = base.clone();
    overflow_mark_domain["pages"][0]["root"]["spec"]["marks"] = json!([
        { "type": "referenceLine", "value": -1e308 },
        { "type": "callout", "categoryIndex": 0, "value": 1e308, "text": "Huge" }
    ]);
    let err = ingest_value(&overflow_mark_domain).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.marks"));

    let mut overflow_tb_mark_domain = tb_with_marks;
    overflow_tb_mark_domain["pages"][0]["root"]["spec"]
        .as_object_mut()
        .unwrap()
        .remove("yLim");
    overflow_tb_mark_domain["pages"][0]["root"]["spec"]["marks"] = json!([
        { "type": "referenceLine", "value": -1e308 },
        { "type": "referenceLine", "value": 1e308 }
    ]);
    let err = ingest_value(&overflow_tb_mark_domain).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.marks"));

    // 7. Non-finite series and mark values via programmatic `validate_document`.
    let mut doc_nan_series: DocumentSpec = serde_json::from_value(base.clone()).unwrap();
    if let PageEntrySpec::Page(page) = &mut doc_nan_series.pages[0]
        && let Some(NodeSpec::Chart(chart)) = &mut page.root
    {
        let crate::spec::ChartSpec::MultiScenarioLines(msl) = &mut chart.spec else {
            panic!("expected MultiScenarioLines");
        };
        msl.series[1].values[3] = Some(f64::NAN);
    }
    let err = validate_document(&doc_nan_series).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidValue);
    assert_eq!(
        err.ast_path(),
        Some("pages[0].root.spec.series[1].values[3]")
    );

    let mut doc_inf_mark: DocumentSpec = serde_json::from_value(base).unwrap();
    if let PageEntrySpec::Page(page) = &mut doc_inf_mark.pages[0]
        && let Some(NodeSpec::Chart(chart)) = &mut page.root
    {
        let crate::spec::ChartSpec::MultiScenarioLines(msl) = &mut chart.spec else {
            panic!("expected MultiScenarioLines");
        };
        let crate::spec::ChartMarkSpec::Callout(co) = &mut msl.marks[1] else {
            panic!("expected Callout");
        };
        co.value = f64::INFINITY;
    }
    let err = validate_document(&doc_inf_mark).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidValue);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.marks[1].value"));
}

#[test]
fn s21_regression_pass1_auto_domain_parity_with_marks_resolving_degenerate_near_max_series() {
    use crate::charts::{ChartViewport, render_chart};
    use crate::compiler::bind::bind_document;
    use crate::fonts::FontSet;
    use crate::geometry::Pt;
    use crate::images::ImageAssets;
    use crate::text::TextShaper;
    use f10_fonts::DEFAULT_LATIN_FONTS;

    let mut fonts = FontSet::new();
    for bundled in DEFAULT_LATIN_FONTS {
        fonts.register(bundled.bytes).unwrap();
    }
    let shaper = TextShaper::new(&fonts);
    let images = ImageAssets::new();
    let vp =
        ChartViewport::new(Pt::new("w", 400.0).unwrap(), Pt::new("h", 240.0).unwrap()).unwrap();

    // 1. Constant near-max series `[1.65e308, 1.65e308]` alone is degenerate (+10% overflows f64::MAX),
    // but `referenceLine(1.5e308)` resolves the combined AutoFit domain `[1.5e308, 1.65e308]` cleanly!
    let mut near_max_plain = multi_scenario_doc_base();
    near_max_plain["pages"][0]["root"]["spec"] = json!({
        "type": "multiScenarioLines",
        "categories": ["Q1", "Q2"],
        "series": [{
            "name": "A",
            "values": [1.65e308, 1.65e308],
            "marker": "none"
        }],
        "domainMode": "autoFit",
        "endLabels": "name",
        "marks": [{ "type": "referenceLine", "value": 1.5e308 }]
    });
    let validated_plain = ingest_value(&near_max_plain)
        .expect("Pass 1 must accept constant near-max series resolved by mark extent");
    let bound_plain = bind_document(&validated_plain, &fonts, &images).unwrap();
    let crate::compiler::bind::BoundNode::Chart(ref chart_plain) =
        bound_plain.node(NodeId::new(0)).unwrap().kind
    else {
        panic!("expected BoundNode::Chart");
    };
    render_chart(&chart_plain.spec, vp, &chart_plain.theme, &shaper)
        .expect("Pass 3 must render the same near-max mark-resolved spec cleanly");

    // 2. Same with `{:.0%}`: `[1.65e306, 1.65e306]` alone would expand/snap above `f64::MAX / 100`,
    // whereas `referenceLine(1.5e306)` keeps combined domain & ticks formattable in `{:.0%}`.
    let mut near_max_pct = multi_scenario_doc_base();
    near_max_pct["pages"][0]["root"]["spec"] = json!({
        "type": "multiScenarioLines",
        "categories": ["Q1", "Q2"],
        "series": [{
            "name": "A",
            "values": [1.65e306, 1.65e306],
            "marker": "none"
        }],
        "valueFmt": "{:.0%}",
        "domainMode": "autoFit",
        "endLabels": "name",
        "marks": [{ "type": "referenceLine", "value": 1.5e306 }]
    });
    let validated_pct = ingest_value(&near_max_pct)
        .expect("Pass 1 must accept `{:.0%}` constant near-max series resolved by mark extent");
    let bound_pct = bind_document(&validated_pct, &fonts, &images).unwrap();
    let crate::compiler::bind::BoundNode::Chart(ref chart_pct) =
        bound_pct.node(NodeId::new(0)).unwrap().kind
    else {
        panic!("expected BoundNode::Chart");
    };
    render_chart(&chart_pct.spec, vp, &chart_pct.theme, &shaper)
        .expect("Pass 3 must render `{:.0%}` near-max mark-resolved spec cleanly");

    // 3. Error-path attribution parity:
    // - When series alone fails AND combined fails -> `...series`
    // - When series alone succeeds AND mark pushes combined domain into overflow -> `...marks`
    let mut both_fail_msl = near_max_plain.clone();
    both_fail_msl["pages"][0]["root"]["spec"]["series"][0]["values"] = json!([-1e308, 1e308]);
    both_fail_msl["pages"][0]["root"]["spec"]["marks"] =
        json!([{ "type": "referenceLine", "value": 0.0 }]);
    let err = ingest_value(&both_fail_msl).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.series"));

    let mut mark_causes_fail_msl = near_max_plain;
    mark_causes_fail_msl["pages"][0]["root"]["spec"]["series"][0]["values"] = json!([10.0, 20.0]);
    mark_causes_fail_msl["pages"][0]["root"]["spec"]["marks"] = json!([
        { "type": "referenceLine", "value": -1e308 },
        { "type": "referenceLine", "value": 1e308 }
    ]);
    let err = ingest_value(&mark_causes_fail_msl).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.marks"));

    // 4. Symmetric `timelineBars` attribution: values-caused overflow -> `...values`, mark-caused -> `...marks`.
    let mut tb_values_fail = chart_doc_base();
    tb_values_fail["pages"][0]["root"]["spec"]
        .as_object_mut()
        .unwrap()
        .remove("yLim");
    tb_values_fail["pages"][0]["root"]["spec"]["categories"] = json!(["A", "B"]);
    tb_values_fail["pages"][0]["root"]["spec"]["values"] = json!([-1e308, 1e308]);
    tb_values_fail["pages"][0]["root"]["spec"]["forecastStart"] = json!(1);
    tb_values_fail["pages"][0]["root"]["spec"]["showValues"] = json!(false);
    tb_values_fail["pages"][0]["root"]["spec"]["marks"] =
        json!([{ "type": "referenceLine", "value": 0.0 }]);
    let err = ingest_value(&tb_values_fail).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.values"));

    let mut tb_mark_fail = tb_values_fail;
    tb_mark_fail["pages"][0]["root"]["spec"]["values"] = json!([10.0, 20.0]);
    tb_mark_fail["pages"][0]["root"]["spec"]["marks"] = json!([
        { "type": "referenceLine", "value": -1e308 },
        { "type": "referenceLine", "value": 1e308 }
    ]);
    let err = ingest_value(&tb_mark_fail).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.marks"));
}

#[test]
fn stacked_timeline_bars_pass1_validation_and_exact_ast_paths() {
    use crate::compiler::ingest::chart::{ValidatedChartMark, ValidatedChartSpec};

    let mut base = chart_doc_base();
    base["pages"][0]["root"]["spec"] = json!({
        "type": "stackedTimelineBars",
        "categories": ["FY22", "FY23", "FY24E"],
        "series": [
            { "name": "Product", "values": [40.0, -0.0, 60.0], "color": "accent" },
            { "name": "Services", "values": [20.0, -10.0, 35.0], "color": "#10b981" },
            { "name": "Adj", "values": [-5.0, 0.0, -0.0] }
        ],
        "forecastStart": 2,
        "axisLabel": "Revenue ($M)",
        "valueFmt": "${:,.0f}M",
        "legendLoc": "top",
        "legendNcol": 3,
        "marks": [
            { "type": "referenceLine", "value": -0.0, "label": "Zero", "color": "ink" },
            { "type": "callout", "categoryIndex": 2, "value": 95.0, "text": "Target", "color": "#ef4444" }
        ]
    });

    // 1. Valid spec lowers cleanly, defaults `show_totals = true`, and normalizes `-0.0 -> +0.0`.
    let validated = ingest_value(&base).unwrap();
    let ValidatedNode::Chart(ref chart) = validated.node(NodeId::new(0)).unwrap().kind else {
        panic!("expected ValidatedNode::Chart");
    };
    let ValidatedChartSpec::StackedTimelineBars(ref stb) = chart.spec else {
        panic!("expected ValidatedChartSpec::StackedTimelineBars");
    };
    assert!(stb.show_totals);
    assert_eq!(stb.series[0].values[1], 0.0);
    assert!(stb.series[0].values[1].is_sign_positive());
    assert_eq!(stb.series[2].values[2], 0.0);
    assert!(stb.series[2].values[2].is_sign_positive());
    let ValidatedChartMark::ReferenceLine(ref rl) = stb.marks[0] else {
        panic!("expected ReferenceLine");
    };
    assert!(rl.value.is_sign_positive());

    // 2. Unknown field fails fast at JSON ingest.
    let mut unknown_field = base.clone();
    unknown_field["pages"][0]["root"]["spec"]["showValues"] = json!(true);
    let err = ingest_value(&unknown_field).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidJson);

    // 3. Empty/blank/control-char categories & series names, empty series, length mismatch.
    let mut empty_cats = base.clone();
    empty_cats["pages"][0]["root"]["spec"]["categories"] = json!([]);
    let err = ingest_value(&empty_cats).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.categories"));

    let mut blank_cat = base.clone();
    blank_cat["pages"][0]["root"]["spec"]["categories"][1] = json!("   ");
    let err = ingest_value(&blank_cat).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidValue);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.categories[1]"));

    let mut ctrl_cat = base.clone();
    ctrl_cat["pages"][0]["root"]["spec"]["categories"][0] = json!("FY\n22");
    let err = ingest_value(&ctrl_cat).unwrap_err();
    assert_eq!(err.code(), ErrorCode::ControlCharacter);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.categories[0]"));

    let mut empty_series = base.clone();
    empty_series["pages"][0]["root"]["spec"]["series"] = json!([]);
    let err = ingest_value(&empty_series).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.series"));

    let mut blank_name = base.clone();
    blank_name["pages"][0]["root"]["spec"]["series"][1]["name"] = json!("  ");
    let err = ingest_value(&blank_name).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidValue);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.series[1].name"));

    let mut ctrl_name = base.clone();
    ctrl_name["pages"][0]["root"]["spec"]["series"][0]["name"] = json!("Prod\tA");
    let err = ingest_value(&ctrl_name).unwrap_err();
    assert_eq!(err.code(), ErrorCode::ControlCharacter);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.series[0].name"));

    let mut len_mismatch = base.clone();
    len_mismatch["pages"][0]["root"]["spec"]["series"][1]["values"] = json!([10.0, 20.0]);
    let err = ingest_value(&len_mismatch).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.series[1].values"));

    // 4. Non-finite entry via programmatic `validate_document`.
    let mut doc_nan: DocumentSpec = serde_json::from_value(base.clone()).unwrap();
    if let PageEntrySpec::Page(page) = &mut doc_nan.pages[0]
        && let Some(NodeSpec::Chart(chart_node)) = &mut page.root
    {
        let crate::spec::ChartSpec::StackedTimelineBars(stb_mut) = &mut chart_node.spec else {
            panic!("expected StackedTimelineBars");
        };
        stb_mut.series[1].values[2] = f64::NAN;
    }
    let err = validate_document(&doc_nan).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidValue);
    assert_eq!(
        err.ast_path(),
        Some("pages[0].root.spec.series[1].values[2]")
    );

    // 5. Cumulative positive and negative f64 sum overflow -> exact `...series[s].values[i]`.
    let mut pos_overflow = base.clone();
    pos_overflow["pages"][0]["root"]["spec"]["valueFmt"] = json!("{:.0f}");
    pos_overflow["pages"][0]["root"]["spec"]["series"] = json!([
        { "name": "A", "values": [10.0, 1.0e308, 10.0] },
        { "name": "B", "values": [10.0, 1.0e308, 10.0] }
    ]);
    let err = ingest_value(&pos_overflow).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(
        err.ast_path(),
        Some("pages[0].root.spec.series[1].values[1]")
    );

    let mut neg_overflow = pos_overflow.clone();
    neg_overflow["pages"][0]["root"]["spec"]["series"] = json!([
        { "name": "A", "values": [-1.0e308, 0.0, 0.0] },
        { "name": "B", "values": [0.0, 0.0, 0.0] },
        { "name": "C", "values": [-1.0e308, 0.0, 0.0] }
    ]);
    let err = ingest_value(&neg_overflow).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(
        err.ast_path(),
        Some("pages[0].root.spec.series[2].values[0]")
    );

    // 6. `forecastStart`, `legendNcol`, `yLim`, `axisLabel`, and unknown color tokens.
    let mut bad_forecast = base.clone();
    bad_forecast["pages"][0]["root"]["spec"]["forecastStart"] = json!(3);
    let err = ingest_value(&bad_forecast).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.forecastStart"));

    let mut bad_ncol = base.clone();
    bad_ncol["pages"][0]["root"]["spec"]["legendNcol"] = json!(0);
    let err = ingest_value(&bad_ncol).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidValue);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.legendNcol"));

    let mut bad_ylim = base.clone();
    bad_ylim["pages"][0]["root"]["spec"]["yLim"] = json!({ "min": 50.0, "max": 50.0 });
    let err = ingest_value(&bad_ylim).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.yLim"));

    let mut huge_ylim = base.clone();
    huge_ylim["pages"][0]["root"]["spec"]["yLim"] = json!({ "min": -1.0e308, "max": 1.0e308 });
    let err = ingest_value(&huge_ylim).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.yLim"));

    let mut bad_color = base.clone();
    bad_color["pages"][0]["root"]["spec"]["series"][0]["color"] = json!("missingToken");
    let err = ingest_value(&bad_color).unwrap_err();
    assert_eq!(err.code(), ErrorCode::UnknownColorToken);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.series[0].color"));

    let mut blank_axis = base.clone();
    blank_axis["pages"][0]["root"]["spec"]["axisLabel"] = json!("  ");
    let err = ingest_value(&blank_axis).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidValue);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.axisLabel"));

    // 7. Invalid `valueFmt`, control char in `valueFmt`, and unconditional `net_totals[i]` check.
    let mut bad_fmt = base.clone();
    bad_fmt["pages"][0]["root"]["spec"]["valueFmt"] = json!("{:bad}");
    let err = ingest_value(&bad_fmt).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.valueFmt"));

    let mut ctrl_fmt = base.clone();
    ctrl_fmt["pages"][0]["root"]["spec"]["valueFmt"] = json!("{:.0f}\n");
    let err = ingest_value(&ctrl_fmt).unwrap_err();
    assert_eq!(err.code(), ErrorCode::ControlCharacter);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.valueFmt"));

    // Two individually formattable values whose net total exceeds `f64::MAX / 100.0` fail even with `showTotals: false` and explicit `yLim`.
    let mut bad_net_total = base.clone();
    bad_net_total["pages"][0]["root"]["spec"] = json!({
        "type": "stackedTimelineBars",
        "categories": ["Q1"],
        "series": [
            { "name": "A", "values": [1.0e306] },
            { "name": "B", "values": [1.0e306] }
        ],
        "valueFmt": "{:.0%}",
        "yLim": { "min": 0.0, "max": 1.0 },
        "showTotals": false
    });
    let err = ingest_value(&bad_net_total).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.series"));

    // Cancelling extreme positive & negative values yield `net_total == 0.0`, which passes under explicit `yLim`.
    let mut cancel_extremes = base.clone();
    cancel_extremes["pages"][0]["root"]["spec"] = json!({
        "type": "stackedTimelineBars",
        "categories": ["Q1"],
        "series": [
            { "name": "Pos", "values": [1.0e308] },
            { "name": "Neg", "values": [-1.0e308] }
        ],
        "valueFmt": "{:.0%}",
        "yLim": { "min": -1.0, "max": 1.0 },
        "showTotals": true
    });
    ingest_value(&cancel_extremes).expect("cancelling extremes with explicit yLim must pass");

    // 8. Two-step auto-domain overflow attribution: series+headroom -> `...series`, marks -> `...marks`.
    let mut series_domain_fail = base.clone();
    series_domain_fail["pages"][0]["root"]["spec"] = json!({
        "type": "stackedTimelineBars",
        "categories": ["Q1", "Q2"],
        "series": [
            { "name": "Pos", "values": [1.0e308, 0.0] },
            { "name": "Neg", "values": [0.0, -1.0e308] }
        ],
        "showTotals": false,
        "marks": [{ "type": "referenceLine", "value": 0.0 }]
    });
    let err = ingest_value(&series_domain_fail).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.series"));
    assert!(
        err.to_string().contains("`series`") && !err.to_string().contains("`values`"),
        "expected `series` field in error message, got: {err}"
    );

    // Headroom-only overflow (1.7e308 * 1.12 > f64::MAX) attributes to `...series` with field `series`.
    let mut headroom_fail = base.clone();
    headroom_fail["pages"][0]["root"]["spec"] = json!({
        "type": "stackedTimelineBars",
        "categories": ["Q1"],
        "series": [{ "name": "Pos", "values": [1.7e308] }],
        "showTotals": true
    });
    let err = ingest_value(&headroom_fail).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.series"));
    assert!(
        err.to_string().contains("`series`") && !err.to_string().contains("`values`"),
        "expected `series` field in headroom overflow message, got: {err}"
    );

    // Second-step `check_auto_domain_and_ticks` attribution when headroom passes (`showTotals: false`)
    // and marks are present, while nice-domain snapping of `1.7e308` overflows finite f64.
    let mut snap_overflow_with_mark = base.clone();
    snap_overflow_with_mark["pages"][0]["root"]["spec"] = json!({
        "type": "stackedTimelineBars",
        "categories": ["Q1"],
        "series": [{ "name": "Pos", "values": [1.7e308] }],
        "showTotals": false,
        "marks": [{ "type": "referenceLine", "value": 0.0 }]
    });
    let err = ingest_value(&snap_overflow_with_mark).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.series"));

    // Mark-caused auto-domain tick/span overflow attributes to `...marks`.
    let mut mark_domain_fail = base;
    mark_domain_fail["pages"][0]["root"]["spec"] = json!({
        "type": "stackedTimelineBars",
        "categories": ["Q1", "Q2"],
        "series": [{ "name": "A", "values": [10.0, 20.0] }],
        "marks": [
            { "type": "referenceLine", "value": -1.0e308 },
            { "type": "referenceLine", "value": 1.0e308 }
        ]
    });
    let err = ingest_value(&mark_domain_fail).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.marks"));
}

#[test]
fn grouped_bars_pass1_validation_and_exact_ast_paths() {
    use crate::compiler::ingest::chart::{ValidatedChartMark, ValidatedChartSpec};

    let mut base = chart_doc_base();
    base["pages"][0]["root"]["spec"] = json!({
        "type": "groupedBars",
        "categories": ["North", "South", "EMEA"],
        "series": [
            { "name": "FY23", "values": [40.0, -0.0, 60.0], "color": "accent" },
            { "name": "FY24", "values": [20.0, -10.0, -0.0], "color": "#10b981" }
        ],
        "axisLabel": "Revenue ($M)",
        "valueFmt": "${:,.0f}M",
        "legendLoc": "top",
        "legendNcol": 2,
        "marks": [
            { "type": "referenceLine", "value": -0.0, "label": "Zero", "color": "ink" },
            { "type": "callout", "categoryIndex": 2, "value": 60.0, "text": "Peak", "color": "#ef4444" }
        ]
    });

    // 1. Valid spec lowers cleanly, defaults `show_values = true`, and normalizes `-0.0 -> +0.0`.
    let validated = ingest_value(&base).unwrap();
    let ValidatedNode::Chart(ref chart) = validated.node(NodeId::new(0)).unwrap().kind else {
        panic!("expected ValidatedNode::Chart");
    };
    let ValidatedChartSpec::GroupedBars(ref gb) = chart.spec else {
        panic!("expected ValidatedChartSpec::GroupedBars");
    };
    assert!(gb.show_values);
    assert_eq!(gb.series[0].values[1], 0.0);
    assert!(gb.series[0].values[1].is_sign_positive());
    assert_eq!(gb.series[1].values[2], 0.0);
    assert!(gb.series[1].values[2].is_sign_positive());
    let ValidatedChartMark::ReferenceLine(ref rl) = gb.marks[0] else {
        panic!("expected ReferenceLine");
    };
    assert!(rl.value.is_sign_positive());

    // 2. Single-series (K == 1) passes.
    let mut k1 = base.clone();
    k1["pages"][0]["root"]["spec"] = json!({
        "type": "groupedBars",
        "categories": ["Q1"],
        "series": [{ "name": "Only", "values": [12.5] }]
    });
    assert!(ingest_value(&k1).is_ok());

    // 3. No cumulative stacking sum: two series holding 1e308 at same category with explicit yLim pass.
    let mut no_stack_sum = base.clone();
    no_stack_sum["pages"][0]["root"]["spec"] = json!({
        "type": "groupedBars",
        "categories": ["Q1"],
        "series": [
            { "name": "A", "values": [1.0e308] },
            { "name": "B", "values": [1.0e308] }
        ],
        "yLim": { "min": 0.0, "max": 1.5e308 }
    });
    assert!(ingest_value(&no_stack_sum).is_ok());

    // 4. Missing Theme.chart -> MISSING_CHART_THEME.
    let mut missing_theme = base.clone();
    missing_theme["themes"]["light"]
        .as_object_mut()
        .unwrap()
        .remove("chart");
    let err = ingest_value(&missing_theme).unwrap_err();
    assert_eq!(err.code(), ErrorCode::MissingChartTheme);
    assert_eq!(err.ast_path(), Some("pages[0].root"));

    // 5. Unknown fields (`forecastStart`, `showTotals`, `groups`) fail fast at JSON ingest.
    for unknown_key in ["forecastStart", "showTotals", "groups"] {
        let mut bad = base.clone();
        bad["pages"][0]["root"]["spec"][unknown_key] = json!(0);
        let err = ingest_value(&bad).unwrap_err();
        assert_eq!(err.code(), ErrorCode::InvalidJson);
    }

    // 6. Categories & series structural errors with exact astPaths.
    let mut empty_cats = base.clone();
    empty_cats["pages"][0]["root"]["spec"]["categories"] = json!([]);
    let err = ingest_value(&empty_cats).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.categories"));

    let mut blank_cat = base.clone();
    blank_cat["pages"][0]["root"]["spec"]["categories"][1] = json!("   ");
    let err = ingest_value(&blank_cat).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidValue);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.categories[1]"));

    let mut ctrl_cat = base.clone();
    ctrl_cat["pages"][0]["root"]["spec"]["categories"][0] = json!("No\nrth");
    let err = ingest_value(&ctrl_cat).unwrap_err();
    assert_eq!(err.code(), ErrorCode::ControlCharacter);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.categories[0]"));

    let mut empty_series = base.clone();
    empty_series["pages"][0]["root"]["spec"]["series"] = json!([]);
    let err = ingest_value(&empty_series).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.series"));

    let mut blank_name = base.clone();
    blank_name["pages"][0]["root"]["spec"]["series"][1]["name"] = json!("  ");
    let err = ingest_value(&blank_name).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidValue);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.series[1].name"));

    let mut ctrl_name = base.clone();
    ctrl_name["pages"][0]["root"]["spec"]["series"][0]["name"] = json!("FY\t23");
    let err = ingest_value(&ctrl_name).unwrap_err();
    assert_eq!(err.code(), ErrorCode::ControlCharacter);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.series[0].name"));

    let mut len_mismatch = base.clone();
    len_mismatch["pages"][0]["root"]["spec"]["series"][1]["values"] = json!([10.0, 20.0]);
    let err = ingest_value(&len_mismatch).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.series[1].values"));

    // 7. Non-finite entry via programmatic `validate_document`.
    let mut doc_nan: DocumentSpec = serde_json::from_value(base.clone()).unwrap();
    if let PageEntrySpec::Page(page) = &mut doc_nan.pages[0]
        && let Some(NodeSpec::Chart(chart_node)) = &mut page.root
    {
        let crate::spec::ChartSpec::GroupedBars(gb_mut) = &mut chart_node.spec else {
            panic!("expected GroupedBars");
        };
        gb_mut.series[1].values[2] = f64::NAN;
    }
    let err = validate_document(&doc_nan).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidValue);
    assert_eq!(
        err.ast_path(),
        Some("pages[0].root.spec.series[1].values[2]")
    );

    // 8. Unknown color token & malformed hex on series.color.
    let mut unknown_color = base.clone();
    unknown_color["pages"][0]["root"]["spec"]["series"][0]["color"] = json!("missingToken");
    let err = ingest_value(&unknown_color).unwrap_err();
    assert_eq!(err.code(), ErrorCode::UnknownColorToken);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.series[0].color"));

    let mut bad_hex = base.clone();
    bad_hex["pages"][0]["root"]["spec"]["series"][1]["color"] = json!("#zzzzzz");
    let err = ingest_value(&bad_hex).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidColor);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.series[1].color"));

    // 9. Blank/control-char axisLabel, invalid valueFmt, per-element valueFmt overflow.
    let mut blank_axis = base.clone();
    blank_axis["pages"][0]["root"]["spec"]["axisLabel"] = json!("   ");
    let err = ingest_value(&blank_axis).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidValue);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.axisLabel"));

    let mut ctrl_axis = base.clone();
    ctrl_axis["pages"][0]["root"]["spec"]["axisLabel"] = json!("Rev\n$M");
    let err = ingest_value(&ctrl_axis).unwrap_err();
    assert_eq!(err.code(), ErrorCode::ControlCharacter);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.axisLabel"));

    let mut bad_fmt = base.clone();
    bad_fmt["pages"][0]["root"]["spec"]["valueFmt"] = json!("{:bad}");
    let err = ingest_value(&bad_fmt).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.valueFmt"));

    let mut pct_overflow = base.clone();
    pct_overflow["pages"][0]["root"]["spec"] = json!({
        "type": "groupedBars",
        "categories": ["Q1", "Q2"],
        "series": [
            { "name": "A", "values": [1.0, 2.0] },
            { "name": "B", "values": [3.0, 1.0e307] }
        ],
        "valueFmt": "{:.0%}",
        "yLim": { "min": 0.0, "max": 100.0 }
    });
    let err = ingest_value(&pct_overflow).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(
        err.ast_path(),
        Some("pages[0].root.spec.series[1].values[1]")
    );

    // 10. yLim.min >= yLim.max, legendNcol == 0, out-of-range marks.
    let mut bad_ylim = base.clone();
    bad_ylim["pages"][0]["root"]["spec"]["yLim"] = json!({ "min": 50.0, "max": 50.0 });
    let err = ingest_value(&bad_ylim).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.yLim"));

    let mut zero_ncol = base.clone();
    zero_ncol["pages"][0]["root"]["spec"]["legendNcol"] = json!(0);
    let err = ingest_value(&zero_ncol).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidValue);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.legendNcol"));

    let mut oob_mark = base.clone();
    oob_mark["pages"][0]["root"]["spec"]["marks"] = json!([
        { "type": "callout", "categoryIndex": 3, "value": 10.0, "text": "OOB" }
    ]);
    let err = ingest_value(&oob_mark).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(
        err.ast_path(),
        Some("pages[0].root.spec.marks[0].categoryIndex")
    );

    // 11. Auto-domain span, headroom, nice-snap overflow -> `...series`; mark-caused -> `...marks`.
    let mut series_span_fail = base.clone();
    series_span_fail["pages"][0]["root"]["spec"] = json!({
        "type": "groupedBars",
        "categories": ["Q1", "Q2"],
        "series": [
            { "name": "Pos", "values": [1.0e308, 0.0] },
            { "name": "Neg", "values": [0.0, -1.0e308] }
        ],
        "showValues": false,
        "marks": [{ "type": "referenceLine", "value": 0.0 }]
    });
    let err = ingest_value(&series_span_fail).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.series"));
    assert!(err.to_string().contains("`series`"));

    let mut headroom_fail = base.clone();
    headroom_fail["pages"][0]["root"]["spec"] = json!({
        "type": "groupedBars",
        "categories": ["Q1"],
        "series": [{ "name": "Pos", "values": [1.7e308] }],
        "showValues": true
    });
    let err = ingest_value(&headroom_fail).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.series"));
    assert!(err.to_string().contains("`series`"));

    let mut snap_overflow_with_mark = base.clone();
    snap_overflow_with_mark["pages"][0]["root"]["spec"] = json!({
        "type": "groupedBars",
        "categories": ["Q1"],
        "series": [{ "name": "Pos", "values": [1.7e308] }],
        "showValues": false,
        "marks": [{ "type": "referenceLine", "value": 0.0 }]
    });
    let err = ingest_value(&snap_overflow_with_mark).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.series"));

    let mut mark_domain_fail = base;
    mark_domain_fail["pages"][0]["root"]["spec"] = json!({
        "type": "groupedBars",
        "categories": ["Q1", "Q2"],
        "series": [{ "name": "A", "values": [10.0, 20.0] }],
        "marks": [
            { "type": "referenceLine", "value": -1.0e308 },
            { "type": "referenceLine", "value": 1.0e308 }
        ]
    });
    let err = ingest_value(&mark_domain_fail).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.marks"));
}

#[test]
fn c02_scenario_1_and_7_theme_slots_and_variance_bridge_pass1_validation() {
    use crate::compiler::ingest::chart::ValidatedChartSpec;
    use crate::spec::BridgeStepKind;

    let base = chart_doc_base();

    // Scenario 1: unknown color tokens & invalid hex on positiveColor/negativeColor/mutedBarColor fail eagerly on unused theme.
    for slot in ["positiveColor", "negativeColor", "mutedBarColor"] {
        let mut unknown_tok = base.clone();
        unknown_tok["themes"]["unused"]["chart"][slot] = json!("missingToken");
        let err = ingest_value(&unknown_tok).unwrap_err();
        assert_eq!(err.code(), ErrorCode::UnknownColorToken);
        assert_eq!(
            err.ast_path(),
            Some(format!("themes[\"unused\"].chart.{slot}").as_str())
        );

        let mut bad_hex = base.clone();
        bad_hex["themes"]["unused"]["chart"][slot] = json!("#12345");
        let err = ingest_value(&bad_hex).unwrap_err();
        assert_eq!(err.code(), ErrorCode::InvalidColor);
        assert_eq!(
            err.ast_path(),
            Some(format!("themes[\"unused\"].chart.{slot}").as_str())
        );
    }

    // Valid varianceBridge baseline normalizes `-0.0` to `+0.0` and retains step kinds.
    let mut valid_doc = base.clone();
    valid_doc["pages"][0]["root"]["spec"] = json!({
        "type": "varianceBridge",
        "steps": [
            { "label": "FY25", "kind": "total", "value": 100.0 },
            { "label": "Flat", "kind": "delta", "value": -0.0 },
            { "label": "Vol", "kind": "delta", "value": 30.0 },
            { "label": "FY26", "kind": "total", "value": 130.0 }
        ],
        "totalColor": "accent",
        "positiveColor": "#166534",
        "negativeColor": "#991b1b",
        "totalLabel": "Totals",
        "positiveLabel": "Upside",
        "negativeLabel": "Downside",
        "axisLabel": "Revenue ($M)",
        "valueFmt": "${:,.0f}M",
        "legendLoc": "top",
        "legendNcol": 3,
        "marks": [
            { "type": "referenceLine", "value": 120.0, "label": "Target" },
            { "type": "callout", "categoryIndex": 3, "value": 130.0, "text": "Close" }
        ]
    });
    let validated = ingest_value(&valid_doc).unwrap();
    let ValidatedNode::Chart(ref chart) = validated.node(NodeId::new(0)).unwrap().kind else {
        panic!("expected ValidatedNode::Chart");
    };
    let ValidatedChartSpec::VarianceBridge(ref vb) = chart.spec else {
        panic!("expected ValidatedChartSpec::VarianceBridge");
    };
    assert_eq!(vb.steps.len(), 4);
    assert_eq!(vb.steps[0].kind, BridgeStepKind::Total);
    assert_eq!(vb.steps[1].kind, BridgeStepKind::Delta);
    assert_eq!(vb.steps[1].value, 0.0);
    assert!(vb.steps[1].value.is_sign_positive());
    assert!(vb.show_values);

    // 1. Empty `steps` -> InvalidChart at `...steps`.
    let mut empty = base.clone();
    empty["pages"][0]["root"]["spec"] = json!({ "type": "varianceBridge", "steps": [] });
    let err = ingest_value(&empty).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.steps"));

    // 2. Control character checked BEFORE blank on `steps[i].label`.
    let mut ctrl_label = base.clone();
    ctrl_label["pages"][0]["root"]["spec"] = json!({
        "type": "varianceBridge",
        "steps": [
            { "label": "FY25", "kind": "total", "value": 10.0 },
            { "label": "\t", "kind": "delta", "value": 5.0 }
        ]
    });
    let err = ingest_value(&ctrl_label).unwrap_err();
    assert_eq!(err.code(), ErrorCode::ControlCharacter);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.steps[1].label"));

    let mut blank_label = base.clone();
    blank_label["pages"][0]["root"]["spec"] = json!({
        "type": "varianceBridge",
        "steps": [{ "label": "   ", "kind": "total", "value": 10.0 }]
    });
    let err = ingest_value(&blank_label).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidValue);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.steps[0].label"));

    // 3. Non-finite `steps[i].value` via direct `DocumentSpec` ingest -> InvalidValue at `...steps[i].value`.
    let mut parsed_doc: crate::spec::DocumentSpec =
        serde_json::from_value(valid_doc.clone()).unwrap();
    let crate::spec::PageEntrySpec::Page(ref mut page0) = parsed_doc.pages[0];
    let Some(crate::spec::NodeSpec::Chart(ref mut chart_node)) = page0.root else {
        panic!("expected Chart node");
    };
    let crate::spec::ChartSpec::VarianceBridge(ref mut vb_mut) = chart_node.spec else {
        panic!("expected VarianceBridge");
    };
    vb_mut.steps[2].value = f64::NAN;
    let err = validate_document(&parsed_doc).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidValue);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.steps[2].value"));

    // 4. Cumulative `cursor + delta` f64 overflow -> InvalidChart at `...steps[1].value`.
    let mut overflow = base.clone();
    overflow["pages"][0]["root"]["spec"] = json!({
        "type": "varianceBridge",
        "steps": [
            { "label": "A", "kind": "total", "value": 1.0e308 },
            { "label": "B", "kind": "delta", "value": 1.0e308 }
        ]
    });
    let err = ingest_value(&overflow).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.steps[1].value"));

    // 5. Invalid `valueFmt` -> InvalidChart at `...valueFmt`; control char -> ControlCharacter.
    let mut bad_fmt = base.clone();
    bad_fmt["pages"][0]["root"]["spec"] = json!({
        "type": "varianceBridge",
        "steps": [{ "label": "A", "kind": "total", "value": 10.0 }],
        "valueFmt": "no-braces"
    });
    let err = ingest_value(&bad_fmt).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.valueFmt"));

    // 6. Eager `%` overflow even when `showValues: false` -> InvalidChart at `...steps[0].value`.
    let mut pct_overflow_delta = base.clone();
    pct_overflow_delta["pages"][0]["root"]["spec"] = json!({
        "type": "varianceBridge",
        "steps": [{ "label": "B", "kind": "delta", "value": 1.0e307 }],
        "valueFmt": "{:.0%}",
        "showValues": false
    });
    let err = ingest_value(&pct_overflow_delta).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.steps[0].value"));

    let mut pct_overflow_total = base.clone();
    pct_overflow_total["pages"][0]["root"]["spec"] = json!({
        "type": "varianceBridge",
        "steps": [{ "label": "A", "kind": "total", "value": 1.0e307 }],
        "valueFmt": "{:.0%}",
        "showValues": false
    });
    let err = ingest_value(&pct_overflow_total).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.steps[0].value"));

    // 7. Unknown color tokens on optional `totalColor` / `positiveColor` / `negativeColor`.
    for field in ["totalColor", "positiveColor", "negativeColor"] {
        let mut bad_color = base.clone();
        bad_color["pages"][0]["root"]["spec"] = json!({
            "type": "varianceBridge",
            "steps": [{ "label": "A", "kind": "total", "value": 10.0 }],
            field: "darkOnly"
        });
        let err = ingest_value(&bad_color).unwrap_err();
        assert_eq!(err.code(), ErrorCode::UnknownColorToken);
        assert_eq!(
            err.ast_path(),
            Some(format!("pages[0].root.spec.{field}").as_str())
        );
    }

    // 8. Eager blank/control-char checks on optional labels even when `legendLoc` is omitted.
    for field in ["totalLabel", "positiveLabel", "negativeLabel", "axisLabel"] {
        let mut blank = base.clone();
        blank["pages"][0]["root"]["spec"] = json!({
            "type": "varianceBridge",
            "steps": [{ "label": "A", "kind": "total", "value": 10.0 }],
            field: "   "
        });
        let err = ingest_value(&blank).unwrap_err();
        assert_eq!(err.code(), ErrorCode::InvalidValue);
        assert_eq!(
            err.ast_path(),
            Some(format!("pages[0].root.spec.{field}").as_str())
        );

        let mut ctrl = base.clone();
        ctrl["pages"][0]["root"]["spec"] = json!({
            "type": "varianceBridge",
            "steps": [{ "label": "A", "kind": "total", "value": 10.0 }],
            field: "Bad\nLine"
        });
        let err = ingest_value(&ctrl).unwrap_err();
        assert_eq!(err.code(), ErrorCode::ControlCharacter);
        assert_eq!(
            err.ast_path(),
            Some(format!("pages[0].root.spec.{field}").as_str())
        );
    }

    // 9. `callout.categoryIndex >= steps.len()` reports `` `steps` length `` (while `timelineBars` keeps `` `categories` length ``).
    let mut oob_callout = base.clone();
    oob_callout["pages"][0]["root"]["spec"] = json!({
        "type": "varianceBridge",
        "steps": [{ "label": "A", "kind": "total", "value": 10.0 }],
        "marks": [{ "type": "callout", "categoryIndex": 1, "value": 10.0, "text": "OOB" }]
    });
    let err = ingest_value(&oob_callout).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(
        err.ast_path(),
        Some("pages[0].root.spec.marks[0].categoryIndex")
    );
    assert!(
        err.to_string().contains("`steps` length (1)"),
        "expected `steps` length in error: {err}"
    );

    let mut tb_oob = base.clone();
    tb_oob["pages"][0]["root"]["spec"]["marks"] = json!([
        { "type": "callout", "categoryIndex": 3, "value": 10.0, "text": "OOB" }
    ]);
    let tb_err = ingest_value(&tb_oob).unwrap_err();
    assert!(
        tb_err.to_string().contains("`categories` length (3)"),
        "existing preset error text must remain `categories` length: {tb_err}"
    );

    // 10. `yLim.min >= yLim.max` and `legendNcol: 0`.
    let mut bad_ylim = base.clone();
    bad_ylim["pages"][0]["root"]["spec"] = json!({
        "type": "varianceBridge",
        "steps": [{ "label": "A", "kind": "total", "value": 10.0 }],
        "yLim": { "min": 20.0, "max": 20.0 }
    });
    let err = ingest_value(&bad_ylim).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.yLim"));

    let mut bad_ncol = base.clone();
    bad_ncol["pages"][0]["root"]["spec"] = json!({
        "type": "varianceBridge",
        "steps": [{ "label": "A", "kind": "total", "value": 10.0 }],
        "legendNcol": 0
    });
    let err = ingest_value(&bad_ncol).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidValue);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.legendNcol"));

    // 11. Auto-domain error attribution: step span/headroom -> `...steps`; mark-caused -> `...marks`.
    let mut step_span_fail = base.clone();
    step_span_fail["pages"][0]["root"]["spec"] = json!({
        "type": "varianceBridge",
        "steps": [
            { "label": "Hi", "kind": "total", "value": 1.0e308 },
            { "label": "Lo", "kind": "total", "value": -1.0e308 }
        ],
        "showValues": false,
        "marks": [{ "type": "referenceLine", "value": 0.0 }]
    });
    let err = ingest_value(&step_span_fail).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.steps"));

    let mut mark_domain_fail = base;
    mark_domain_fail["pages"][0]["root"]["spec"] = json!({
        "type": "varianceBridge",
        "steps": [
            { "label": "Start", "kind": "total", "value": 10.0 },
            { "label": "Delta", "kind": "delta", "value": 5.0 }
        ],
        "marks": [
            { "type": "referenceLine", "value": -1.0e308 },
            { "type": "referenceLine", "value": 1.0e308 }
        ]
    });
    let err = ingest_value(&mark_domain_fail).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.marks"));
}
