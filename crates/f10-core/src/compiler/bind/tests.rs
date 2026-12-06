//! Exhaustive Pass 2 bind & hydrate test suite covering Scenarios 1–6.

use std::num::NonZeroU32;

use f10_fonts::DEFAULT_LATIN_FONTS;
use serde_json::{Value, json};

use crate::compiler::bind::{
    BoundBoxStroke, BoundBoxStrokeSides, BoundDocument, BoundFill, BoundFontFamily, BoundFontStack,
    BoundGradientStop, BoundListMarker, BoundNode, BoundRunStyle, BoundStrokeSide, BoundTextRun,
    FontStackId, bind_document,
};
use crate::compiler::ingest::{
    ValidatedColumnTrack, ValidatedEdges, ValidatedGradientPoint, ValidatedGridItems,
    ValidatedLayerItem, ValidatedLinkTarget, ValidatedPinnedGridItem, ValidatedRowTrack,
    ValidatedSlotSize, ingest_json,
};
use crate::error::{ErrorCode, F10Error};
use crate::fonts::FontSet;
use crate::geometry::{Pt, Size};
use crate::id::NodeId;
use crate::images::ImageAssets;
use crate::spec::{Align, Direction, Justify, Rgba, StrokeStyle, TextAlign};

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

fn rgba(r: u8, g: u8, b: u8, a: u8) -> Rgba {
    Rgba { r, g, b, a }
}

fn bind_value(value: &Value, fonts: &FontSet) -> Result<BoundDocument, F10Error> {
    bind_value_with_images(value, fonts, &ImageAssets::new())
}

fn bind_value_with_images(
    value: &Value,
    fonts: &FontSet,
    images: &ImageAssets,
) -> Result<BoundDocument, F10Error> {
    let raw = serde_json::to_string(value).unwrap();
    let validated = ingest_json(&raw).unwrap();
    bind_document(&validated, fonts, images)
}

fn two_theme_base_doc(pages: Value) -> Value {
    json!({
        "metadata": {
            "title": "FY26 Report",
            "author": "Research",
            "subject": "Bind Test",
            "keywords": ["f10", "bind"]
        },
        "defaultPageSize": { "width": 792.0, "height": 612.0 },
        "themes": {
            "light": {
                "colors": {
                    "bg": "#ffffff",
                    "ink": "#111827",
                    "muted": "#6b7280",
                    "accent": "#2563eb",
                    "border": "#d1d5db",
                    "strong": "#000000",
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
                        "letterSpacing": 0.0,
                        "color": "ink",
                        "strongWeight": 600,
                        "strongColor": "strong",
                        "linkColor": "accent",
                        "linkUnderline": true,
                        "tnum": false
                    },
                    "bodyDefaultStrong": {
                        "fontRole": "sans",
                        "size": 10.0,
                        "weight": 400,
                        "italic": false,
                        "leading": 14.0,
                        "letterSpacing": 0.25,
                        "color": "ink",
                        "linkUnderline": false,
                        "tnum": true
                    },
                    "heavy": {
                        "fontRole": "sans",
                        "size": 16.0,
                        "weight": 800,
                        "italic": true,
                        "leading": 20.0,
                        "letterSpacing": -0.5,
                        "color": "ink",
                        "linkColor": "accent",
                        "linkUnderline": false,
                        "tnum": false
                    }
                },
                "tableStyles": {}
            },
            "dark": {
                "colors": {
                    "bg": "#0f172a",
                    "ink": "#f8fafc",
                    "accent": "#38bdf8",
                    "border": "#334155",
                    "darkOnly": "#22c55e"
                },
                "fonts": {
                    "sans": ["IBM Plex Mono", "Instrument Sans"],
                    "mono": ["IBM Plex Mono"]
                },
                "textStyles": {
                    "body": {
                        "fontRole": "sans",
                        "size": 11.0,
                        "weight": 500,
                        "italic": false,
                        "leading": 15.0,
                        "letterSpacing": 0.5,
                        "color": "ink",
                        "linkColor": "accent",
                        "linkUnderline": true,
                        "tnum": true
                    }
                },
                "tableStyles": {}
            }
        },
        "defaultTheme": "light",
        "pages": pages
    })
}

// -----------------------------------------------------------------------------
// Scenario 1: Static page tokens (pageNumber, totalPages, pageRef) & coalescing
// -----------------------------------------------------------------------------

#[test]
fn scenario_1_static_page_tokens_and_run_coalescing() {
    let fonts = default_latin_fonts();
    let doc = two_theme_base_doc(json!([
        {
            "type": "page",
            "id": "cover",
            "pageNumber": "i",
            "root": {
                "type": "text",
                "textStyle": "body",
                "runs": [
                    { "type": "text", "text": "Cover p." },
                    { "type": "pageNumber" },
                    { "type": "text", "text": " of " },
                    { "type": "totalPages" },
                    { "type": "text", "text": " (self:" },
                    { "type": "pageRef", "targetId": "cover" },
                    { "type": "text", "text": ", exec:" },
                    { "type": "pageRef", "targetId": "exec" },
                    { "type": "text", "text": ", app:" },
                    { "type": "pageRef", "targetId": "appendix" },
                    { "type": "text", "text": ")" }
                ]
            }
        },
        {
            "type": "page",
            "id": "exec",
            "root": {
                "type": "text",
                "textStyle": "body",
                "runs": [
                    { "type": "strong", "runs": [
                        { "type": "text", "text": "P" },
                        { "type": "pageNumber" },
                        { "type": "text", "text": "/" },
                        { "type": "totalPages" }
                    ]},
                    { "type": "emph", "runs": [
                        { "type": "text", "text": " ref " },
                        { "type": "pageRef", "targetId": "cover" }
                    ]},
                    { "type": "sup", "runs": [
                        { "type": "pageRef", "targetId": "appendix" }
                    ]},
                    { "type": "link", "href": "https://example.com/exec", "runs": [
                        { "type": "text", "text": "jump " },
                        { "type": "pageRef", "targetId": "exec" },
                        { "type": "text", "text": " of " },
                        { "type": "totalPages" }
                    ]},
                    { "type": "span", "style": { "fontRole": "mono", "tnum": true }, "runs": [
                        { "type": "text", "text": " [" },
                        { "type": "pageNumber" },
                        { "type": "text", "text": "\u{00A0}\u{2060}" },
                        { "type": "pageRef", "targetId": "appendix" },
                        { "type": "text", "text": "]\n" }
                    ]}
                ]
            }
        },
        {
            "type": "page",
            "id": "appendix",
            "pageNumber": "A-1",
            "root": {
                "type": "text",
                "textStyle": "body",
                "runs": [
                    { "type": "text", "text": "Back " },
                    { "type": "pageRef", "targetId": "cover" },
                    { "type": "text", "text": "," },
                    { "type": "pageRef", "targetId": "exec" },
                    { "type": "text", "text": "," },
                    { "type": "pageRef", "targetId": "appendix" },
                    { "type": "text", "text": " (" },
                    { "type": "pageNumber" },
                    { "type": "text", "text": "/" },
                    { "type": "totalPages" },
                    { "type": "text", "text": ")" }
                ]
            }
        }
    ]));

    let bound = bind_value(&doc, &fonts).unwrap();

    assert_eq!(bound.pages.len(), 3);
    assert_eq!(bound.pages[0].page_number, "i");
    assert_eq!(bound.pages[1].page_number, "2");
    assert_eq!(bound.pages[2].page_number, "A-1");
    assert_eq!(bound.page_index_by_id.get("cover"), Some(&0));
    assert_eq!(bound.page_index_by_id.get("exec"), Some(&1));
    assert_eq!(bound.page_index_by_id.get("appendix"), Some(&2));

    let light_theme = &bound.themes["light"];
    let sans_stack = light_theme.fonts["sans"];
    let mono_stack = light_theme.fonts["mono"];
    let base_body = BoundRunStyle {
        font_stack: sans_stack,
        size: pt(10.0),
        weight: 400,
        italic: false,
        letter_spacing: Pt::ZERO,
        color: rgba(0x11, 0x18, 0x27, 0xff),
        tnum: false,
        underline: false,
        superscript: false,
    };

    // Page 0: all top-level literal + token runs share base_style and coalesce into 1 run.
    let BoundNode::Text(cover_text) = &bound.node(NodeId::new(0)).unwrap().kind else {
        panic!("expected text on page 0");
    };
    assert_eq!(cover_text.base_style, base_body);
    assert_eq!(cover_text.leading, pt(14.0));
    assert!(cover_text.links.is_empty());
    assert_eq!(
        cover_text.runs,
        vec![BoundTextRun {
            text: "Cover p.i of 3 (self:i, exec:2, app:A-1)".to_owned(),
            style: base_body,
            link_index: None,
        }]
    );

    // Page 1: tokens inside strong, emph, sup, link, and span coalesce within each wrapper.
    let BoundNode::Text(exec_text) = &bound.node(NodeId::new(1)).unwrap().kind else {
        panic!("expected text on page 1");
    };
    assert_eq!(
        exec_text.links,
        vec![ValidatedLinkTarget::External(
            "https://example.com/exec".to_owned()
        )]
    );
    assert_eq!(
        exec_text.runs,
        vec![
            BoundTextRun {
                text: "P2/3".to_owned(),
                style: BoundRunStyle {
                    weight: 600,
                    color: rgba(0x00, 0x00, 0x00, 0xff),
                    ..base_body
                },
                link_index: None,
            },
            BoundTextRun {
                text: " ref i".to_owned(),
                style: BoundRunStyle {
                    italic: true,
                    ..base_body
                },
                link_index: None,
            },
            BoundTextRun {
                text: "A-1".to_owned(),
                style: BoundRunStyle {
                    superscript: true,
                    ..base_body
                },
                link_index: None,
            },
            BoundTextRun {
                text: "jump 2 of 3".to_owned(),
                style: BoundRunStyle {
                    color: rgba(0x25, 0x63, 0xeb, 0xff),
                    underline: true,
                    ..base_body
                },
                link_index: Some(0),
            },
            BoundTextRun {
                text: " [2\u{00A0}\u{2060}A-1]\n".to_owned(),
                style: BoundRunStyle {
                    font_stack: mono_stack,
                    tnum: true,
                    ..base_body
                },
                link_index: None,
            },
        ]
    );

    // Page 2: backward/self refs + pageNumber + totalPages coalesce into 1 run.
    let BoundNode::Text(app_text) = &bound.node(NodeId::new(2)).unwrap().kind else {
        panic!("expected text on page 2");
    };
    assert_eq!(
        app_text.runs,
        vec![BoundTextRun {
            text: "Back i,2,A-1 (A-1/3)".to_owned(),
            style: base_body,
            link_index: None,
        }]
    );
}

// -----------------------------------------------------------------------------
// Scenario 2: Bidirectional lexical theme scoping and concrete surface resolution
// -----------------------------------------------------------------------------

#[test]
fn scenario_2_bidirectional_lexical_theme_scoping_and_concrete_surfaces() {
    let fonts = default_latin_fonts();
    let reverted_light_box = json!({
        "type": "box",
        "theme": "light",
        "label": "reverted-light-box",
        "fill": {
            "type": "linearGradient",
            "start": { "x": 0.0, "y": 0.0 },
            "end": { "x": 1.0, "y": 1.0 },
            "stops": [
                { "offset": 0.0, "color": "lightOnly" },
                { "offset": 1.0, "color": "#12345680" }
            ]
        },
        "stroke": {
            "top": { "weight": 1.0, "color": "ink", "style": "solid" },
            "right": { "weight": 1.0, "color": "#111827", "style": "solid" },
            "bottom": { "weight": 1.0, "color": "ink", "style": "solid" },
            "left": { "weight": 1.0, "color": "ink", "style": "solid" }
        },
        "child": {
            "type": "row",
            "gap": 4.0,
            "children": [
                {
                    "size": { "type": "flex", "weight": 1.0 },
                    "node": {
                        "type": "text",
                        "textStyle": "body",
                        "color": "#abcdef",
                        "label": "light-literal-text",
                        "runs": [{ "type": "text", "text": "literal" }]
                    }
                },
                {
                    "node": {
                        "type": "rule",
                        "direction": "vertical",
                        "weight": 0.5,
                        "color": "accent",
                        "style": "dotted",
                        "label": "light-rule"
                    }
                }
            ]
        }
    });
    let dark_box = json!({
        "type": "box",
        "theme": "dark",
        "label": "dark-box",
        "width": 400.0,
        "padding": { "top": 4.0, "right": 6.0, "bottom": 4.0, "left": 6.0 },
        "fill": { "type": "solid", "color": "bg" },
        "stroke": {
            "top": { "weight": 1.0, "color": "border", "style": "solid" },
            "right": { "weight": 1.0, "color": "border", "style": "solid" },
            "bottom": { "weight": 1.0, "color": "border", "style": "solid" },
            "left": { "weight": 1.0, "color": "border", "style": "solid" }
        },
        "radius": 4.0,
        "clip": true,
        "opacity": 0.9,
        "align": "center",
        "valign": "end",
        "child": {
            "type": "stack",
            "children": [
                {
                    "node": {
                        "type": "text",
                        "textStyle": "body",
                        "label": "dark-text",
                        "runs": [{ "type": "text", "text": "dark" }]
                    }
                },
                {
                    "node": {
                        "type": "rule",
                        "direction": "horizontal",
                        "weight": 1.5,
                        "color": "darkOnly",
                        "style": "dashed",
                        "label": "dark-rule"
                    }
                },
                { "node": reverted_light_box }
            ]
        }
    });
    let doc = two_theme_base_doc(json!([
        {
            "type": "page",
            "id": "spread",
            "fill": { "type": "solid", "color": "bg" },
            "root": {
                "type": "stack",
                "gap": 8.0,
                "align": "stretch",
                "justify": "start",
                "label": "root-stack",
                "children": [
                    { "node": dark_box },
                    {
                        "node": {
                            "type": "box",
                            "theme": "dark",
                            "label": "dark-gradient-box",
                            "fill": {
                                "type": "linearGradient",
                                "start": { "x": 0.0, "y": 0.5 },
                                "end": { "x": 1.0, "y": 0.5 },
                                "stops": [
                                    { "offset": 0.0, "color": "bg" },
                                    { "offset": 1.0, "color": "darkOnly" }
                                ]
                            },
                            "stroke": {
                                "left": { "weight": 2.0, "color": "accent", "style": "dashed" }
                            }
                        }
                    },
                    {
                        "node": {
                            "type": "text",
                            "textStyle": "body",
                            "label": "trailing-light-sibling",
                            "runs": [{ "type": "text", "text": "still light" }]
                        }
                    }
                ]
            }
        },
        {
            "type": "page",
            "id": "dark-page",
            "theme": "dark",
            "fill": { "type": "solid", "color": "bg" },
            "root": {
                "type": "rule",
                "direction": "horizontal",
                "weight": 2.0,
                "color": "#ff00aa",
                "label": "dark-page-literal-rule"
            }
        }
    ]));

    let bound = bind_value(&doc, &fonts).unwrap();

    // Document shell metadata preserved.
    assert_eq!(bound.metadata.title.as_deref(), Some("FY26 Report"));
    assert_eq!(bound.metadata.author.as_deref(), Some("Research"));
    assert_eq!(bound.metadata.subject.as_deref(), Some("Bind Test"));
    assert_eq!(bound.metadata.keywords, vec!["f10", "bind"]);
    assert_eq!(
        bound.default_page_size,
        Size::new(pt(792.0), pt(612.0)).unwrap()
    );
    assert_eq!(bound.default_theme.as_str(), "light");

    // Pages resolve fill under their active theme.
    assert_eq!(bound.pages[0].active_theme.as_str(), "light");
    assert_eq!(
        bound.pages[0].fill,
        Some(BoundFill::Solid(rgba(0xff, 0xff, 0xff, 0xff)))
    );
    assert_eq!(bound.pages[1].active_theme.as_str(), "dark");
    assert_eq!(
        bound.pages[1].fill,
        Some(BoundFill::Solid(rgba(0x0f, 0x17, 0x2a, 0xff)))
    );

    // 1:1 pre-order NodeId arena preservation across all 12 nodes.
    // 0: root-stack (page 0, light)
    // 1: dark-box (page 0, dark)
    // 2: inner stack (page 0, dark)
    // 3: dark-text (page 0, dark)
    // 4: dark-rule (page 0, dark)
    // 5: reverted-light-box (page 0, light)
    // 6: inner row (page 0, light)
    // 7: light-literal-text (page 0, light)
    // 8: light-rule (page 0, light)
    // 9: dark-gradient-box (page 0, dark)
    // 10: trailing-light-sibling (page 0, light)
    // 11: dark-page-literal-rule (page 1, dark)
    assert_eq!(bound.node_count(), 12);
    assert!(bound.node(NodeId::new(12)).is_none());
    for (idx, node) in bound.nodes().iter().enumerate() {
        assert_eq!(node.id.as_usize(), idx);
        assert_eq!(bound.node(node.id), Some(node));
    }

    let expected_meta: Vec<(usize, &str, Option<&str>, &str)> = vec![
        (0, "pages[0].root", Some("root-stack"), "light"),
        (
            0,
            "pages[0].root.children[0].node",
            Some("dark-box"),
            "dark",
        ),
        (0, "pages[0].root.children[0].node.child", None, "dark"),
        (
            0,
            "pages[0].root.children[0].node.child.children[0].node",
            Some("dark-text"),
            "dark",
        ),
        (
            0,
            "pages[0].root.children[0].node.child.children[1].node",
            Some("dark-rule"),
            "dark",
        ),
        (
            0,
            "pages[0].root.children[0].node.child.children[2].node",
            Some("reverted-light-box"),
            "light",
        ),
        (
            0,
            "pages[0].root.children[0].node.child.children[2].node.child",
            None,
            "light",
        ),
        (
            0,
            "pages[0].root.children[0].node.child.children[2].node.child.children[0].node",
            Some("light-literal-text"),
            "light",
        ),
        (
            0,
            "pages[0].root.children[0].node.child.children[2].node.child.children[1].node",
            Some("light-rule"),
            "light",
        ),
        (
            0,
            "pages[0].root.children[1].node",
            Some("dark-gradient-box"),
            "dark",
        ),
        (
            0,
            "pages[0].root.children[2].node",
            Some("trailing-light-sibling"),
            "light",
        ),
        (1, "pages[1].root", Some("dark-page-literal-rule"), "dark"),
    ];
    for (idx, (page_idx, path, label, theme)) in expected_meta.into_iter().enumerate() {
        let node = &bound.nodes()[idx];
        assert_eq!(node.page_index, page_idx, "node {idx} page_index");
        assert_eq!(node.ast_path, path, "node {idx} ast_path");
        assert_eq!(node.label.as_deref(), label, "node {idx} label");
        assert_eq!(node.active_theme.as_str(), theme, "node {idx} active_theme");
    }

    // Node 0: root-stack preserved.
    let BoundNode::Stack(root_stack) = &bound.nodes()[0].kind else {
        panic!("expected stack at node 0");
    };
    assert_eq!(root_stack.gap, pt(8.0));
    assert_eq!(root_stack.align, Align::Stretch);
    assert_eq!(root_stack.justify, Justify::Start);
    assert_eq!(root_stack.children.len(), 3);
    assert_eq!(root_stack.children[0].node, NodeId::new(1));
    assert_eq!(root_stack.children[1].node, NodeId::new(9));
    assert_eq!(root_stack.children[2].node, NodeId::new(10));

    // Node 1: dark-box activated "dark" before fill & Uniform stroke.
    let BoundNode::Box(dark_box) = &bound.nodes()[1].kind else {
        panic!("expected box at node 1");
    };
    assert_eq!(dark_box.width, Some(pt(400.0)));
    assert_eq!(
        dark_box.padding,
        ValidatedEdges {
            top: pt(4.0),
            right: pt(6.0),
            bottom: pt(4.0),
            left: pt(6.0),
        }
    );
    assert_eq!(
        dark_box.fill,
        Some(BoundFill::Solid(rgba(0x0f, 0x17, 0x2a, 0xff)))
    );
    assert_eq!(
        dark_box.stroke,
        Some(BoundBoxStroke::Uniform(BoundStrokeSide {
            weight: pt(1.0),
            color: rgba(0x33, 0x41, 0x55, 0xff),
            style: StrokeStyle::Solid,
        }))
    );
    assert_eq!(dark_box.radius, pt(4.0));
    assert!(dark_box.clip);
    assert_eq!(dark_box.opacity, 0.9);
    assert_eq!(dark_box.align, Align::Center);
    assert_eq!(dark_box.valign, Align::End);
    assert_eq!(dark_box.child, Some(NodeId::new(2)));

    // Node 3: dark-text resolves under "dark" theme (font_stack, size, color).
    let dark_theme = &bound.themes["dark"];
    let light_theme = &bound.themes["light"];
    assert_ne!(dark_theme.fonts["sans"], light_theme.fonts["sans"]);
    let BoundNode::Text(dark_text) = &bound.nodes()[3].kind else {
        panic!("expected text at node 3");
    };
    assert_eq!(dark_text.base_style.font_stack, dark_theme.fonts["sans"]);
    assert_eq!(dark_text.base_style.size, pt(11.0));
    assert_eq!(dark_text.base_style.weight, 500);
    assert_eq!(dark_text.base_style.color, rgba(0xf8, 0xfa, 0xfc, 0xff));
    assert_eq!(dark_text.leading, pt(15.0));

    // Node 4: dark-rule resolves "darkOnly".
    let BoundNode::Rule(dark_rule) = &bound.nodes()[4].kind else {
        panic!("expected rule at node 4");
    };
    assert_eq!(dark_rule.direction, Direction::Horizontal);
    assert_eq!(dark_rule.weight, pt(1.5));
    assert_eq!(dark_rule.color, rgba(0x22, 0xc5, 0x5e, 0xff));
    assert_eq!(dark_rule.style, StrokeStyle::Dashed);

    // Node 5: reverted-light-box resolves LinearGradient (token + literal) and preserves PerSide
    // even though `ink` and `#111827` resolve to the same concrete Rgba.
    let BoundNode::Box(light_box) = &bound.nodes()[5].kind else {
        panic!("expected box at node 5");
    };
    assert_eq!(
        light_box.fill,
        Some(BoundFill::LinearGradient {
            start: ValidatedGradientPoint { x: 0.0, y: 0.0 },
            end: ValidatedGradientPoint { x: 1.0, y: 1.0 },
            stops: vec![
                BoundGradientStop {
                    offset: 0.0,
                    color: rgba(0xe5, 0xe7, 0xeb, 0xff),
                },
                BoundGradientStop {
                    offset: 1.0,
                    color: rgba(0x12, 0x34, 0x56, 0x80),
                },
            ],
        })
    );
    let ink_side = BoundStrokeSide {
        weight: pt(1.0),
        color: rgba(0x11, 0x18, 0x27, 0xff),
        style: StrokeStyle::Solid,
    };
    assert_eq!(
        light_box.stroke,
        Some(BoundBoxStroke::PerSide(BoundBoxStrokeSides {
            top: Some(ink_side),
            right: Some(ink_side),
            bottom: Some(ink_side),
            left: Some(ink_side),
        }))
    );

    // Node 6: row preserves flex slot.
    let BoundNode::Row(inner_row) = &bound.nodes()[6].kind else {
        panic!("expected row at node 6");
    };
    assert_eq!(inner_row.children[0].size, ValidatedSlotSize::Flex(1.0));
    assert_eq!(inner_row.children[1].size, ValidatedSlotSize::Auto);

    // Node 7: light-literal-text inherits light font_stack while keeping literal #abcdef color.
    let BoundNode::Text(light_literal_text) = &bound.nodes()[7].kind else {
        panic!("expected text at node 7");
    };
    assert_eq!(
        light_literal_text.base_style.font_stack,
        light_theme.fonts["sans"]
    );
    assert_eq!(
        light_literal_text.base_style.color,
        rgba(0xab, 0xcd, 0xef, 0xff)
    );

    // Node 8: light-rule resolves light "accent".
    let BoundNode::Rule(light_rule) = &bound.nodes()[8].kind else {
        panic!("expected rule at node 8");
    };
    assert_eq!(light_rule.direction, Direction::Vertical);
    assert_eq!(light_rule.color, rgba(0x25, 0x63, 0xeb, 0xff));
    assert_eq!(light_rule.style, StrokeStyle::Dotted);

    // Node 9: dark-gradient-box resolves dark LinearGradient tokens and partial PerSide stroke.
    let BoundNode::Box(dark_grad_box) = &bound.nodes()[9].kind else {
        panic!("expected box at node 9");
    };
    assert_eq!(
        dark_grad_box.fill,
        Some(BoundFill::LinearGradient {
            start: ValidatedGradientPoint { x: 0.0, y: 0.5 },
            end: ValidatedGradientPoint { x: 1.0, y: 0.5 },
            stops: vec![
                BoundGradientStop {
                    offset: 0.0,
                    color: rgba(0x0f, 0x17, 0x2a, 0xff),
                },
                BoundGradientStop {
                    offset: 1.0,
                    color: rgba(0x22, 0xc5, 0x5e, 0xff),
                },
            ],
        })
    );
    assert_eq!(
        dark_grad_box.stroke,
        Some(BoundBoxStroke::PerSide(BoundBoxStrokeSides {
            top: None,
            right: None,
            bottom: None,
            left: Some(BoundStrokeSide {
                weight: pt(2.0),
                color: rgba(0x38, 0xbd, 0xf8, 0xff),
                style: StrokeStyle::Dashed,
            }),
        }))
    );

    // Node 10: trailing-light-sibling stays in "light" theme.
    let BoundNode::Text(trailing_text) = &bound.nodes()[10].kind else {
        panic!("expected text at node 10");
    };
    assert_eq!(
        trailing_text.base_style.font_stack,
        light_theme.fonts["sans"]
    );
    assert_eq!(trailing_text.base_style.color, rgba(0x11, 0x18, 0x27, 0xff));
    assert_eq!(trailing_text.base_style.size, pt(10.0));

    // Node 11: dark page literal rule preserves literal #ff00aa.
    let BoundNode::Rule(dark_page_rule) = &bound.nodes()[11].kind else {
        panic!("expected rule at node 11");
    };
    assert_eq!(dark_page_rule.color, rgba(0xff, 0x00, 0xaa, 0xff));
}

// -----------------------------------------------------------------------------
// Scenario 3: Inline style cascading, link identity, and empty-run hygiene
// -----------------------------------------------------------------------------

#[test]
fn scenario_3_inline_cascading_link_identity_and_empty_run_hygiene() {
    let fonts = default_latin_fonts();
    let doc = two_theme_base_doc(json!([
        {
            "type": "page",
            "id": "p1",
            "root": {
                "type": "stack",
                "children": [
                    // Node 1: explicit strongWeight/strongColor, text.color override, link + strong,
                    // strong + link, adjacent links with identical href, empty link, full span axes.
                    {
                        "node": {
                            "type": "text",
                            "textStyle": "body",
                            "color": "muted",
                            "align": "center",
                            "runs": [
                                { "type": "text", "text": "" },
                                { "type": "text", "text": "base " },
                                { "type": "strong", "runs": [
                                    { "type": "text", "text": "strong" },
                                    { "type": "link", "href": "https://a.example", "runs": [
                                        { "type": "text", "text": "link-in-strong" }
                                    ]}
                                ]},
                                { "type": "link", "href": "https://empty.example", "runs": [
                                    { "type": "text", "text": "" },
                                    { "type": "strong", "runs": [{ "type": "text", "text": "" }] }
                                ]},
                                { "type": "link", "href": "https://same.example", "runs": [
                                    { "type": "text", "text": "first " },
                                    { "type": "strong", "runs": [{ "type": "text", "text": "bold" }] }
                                ]},
                                { "type": "link", "href": "https://same.example", "runs": [
                                    { "type": "text", "text": "" },
                                    { "type": "text", "text": "second" }
                                ]},
                                { "type": "emph", "runs": [
                                    { "type": "text", "text": "em " },
                                    { "type": "span", "style": {
                                        "fontRole": "mono",
                                        "size": 8.5,
                                        "weight": 500,
                                        "italic": false,
                                        "letterSpacing": -0.25,
                                        "color": "#ef4444",
                                        "tnum": true
                                    }, "runs": [
                                        { "type": "text", "text": "unitalic" }
                                    ]},
                                    { "type": "span", "style": { "color": "accent" }, "runs": [
                                        { "type": "text", "text": "token-color" }
                                    ]}
                                ]},
                                { "type": "sup", "runs": [{ "type": "text", "text": "1" }] }
                            ]
                        }
                    },
                    // Node 2: omitted strongWeight over base weight 400 (becomes 700),
                    // omitted strongWeight inside span(weight: 850) (stays 850),
                    // linkUnderline: false + omitted linkColor (inherits current color).
                    {
                        "node": {
                            "type": "text",
                            "textStyle": "bodyDefaultStrong",
                            "color": "accent",
                            "runs": [
                                { "type": "strong", "runs": [{ "type": "text", "text": "700" }] },
                                { "type": "span", "style": { "weight": 850, "tnum": false }, "runs": [
                                    { "type": "strong", "runs": [{ "type": "text", "text": "850" }] }
                                ]},
                                { "type": "link", "href": "https://no-underline.example", "runs": [
                                    { "type": "text", "text": "plain-link" }
                                ]}
                            ]
                        }
                    },
                    // Node 3: omitted strongWeight over base weight 800 (stays 800, does not drop to 700),
                    // italic base cleared by span(italic: false), empty span coalesces with adjacent text.
                    {
                        "node": {
                            "type": "text",
                            "textStyle": "heavy",
                            "runs": [
                                { "type": "strong", "runs": [{ "type": "text", "text": "still-800" }] },
                                { "type": "span", "style": {}, "runs": [{ "type": "text", "text": "-coalesced" }] },
                                { "type": "span", "style": { "italic": false }, "runs": [{ "type": "text", "text": "upright" }] }
                            ]
                        }
                    },
                    // Node 4: empty runs: [].
                    {
                        "node": {
                            "type": "text",
                            "textStyle": "body",
                            "runs": []
                        }
                    },
                    // Node 5: only empty text & empty wrappers.
                    {
                        "node": {
                            "type": "text",
                            "textStyle": "heavy",
                            "color": "#010203",
                            "runs": [
                                { "type": "text", "text": "" },
                                { "type": "link", "href": "https://unused.example", "runs": [] },
                                { "type": "strong", "runs": [{ "type": "text", "text": "" }] }
                            ]
                        }
                    }
                ]
            }
        }
    ]));

    let bound = bind_value(&doc, &fonts).unwrap();
    let light = &bound.themes["light"];
    let sans = light.fonts["sans"];
    let mono = light.fonts["mono"];

    // Node 1 assertions.
    let BoundNode::Text(t1) = &bound.node(NodeId::new(1)).unwrap().kind else {
        panic!("expected text at node 1");
    };
    let t1_base = BoundRunStyle {
        font_stack: sans,
        size: pt(10.0),
        weight: 400,
        italic: false,
        letter_spacing: Pt::ZERO,
        color: rgba(0x6b, 0x72, 0x80, 0xff), // muted override
        tnum: false,
        underline: false,
        superscript: false,
    };
    assert_eq!(t1.align, TextAlign::Center);
    assert_eq!(t1.base_style, t1_base);
    assert_eq!(t1.leading, pt(14.0));
    // Empty link omitted; 3 non-empty links allocated densely in order.
    assert_eq!(
        t1.links,
        vec![
            ValidatedLinkTarget::External("https://a.example".to_owned()),
            ValidatedLinkTarget::External("https://same.example".to_owned()),
            ValidatedLinkTarget::External("https://same.example".to_owned()),
        ]
    );
    assert_eq!(
        t1.runs,
        vec![
            BoundTextRun {
                text: "base ".to_owned(),
                style: t1_base,
                link_index: None,
            },
            BoundTextRun {
                text: "strong".to_owned(),
                style: BoundRunStyle {
                    weight: 600,
                    color: rgba(0x00, 0x00, 0x00, 0xff),
                    ..t1_base
                },
                link_index: None,
            },
            // Link inside strong: keeps weight 600, inner linkColor & linkUnderline win.
            BoundTextRun {
                text: "link-in-strong".to_owned(),
                style: BoundRunStyle {
                    weight: 600,
                    color: rgba(0x25, 0x63, 0xeb, 0xff),
                    underline: true,
                    ..t1_base
                },
                link_index: Some(0),
            },
            // First of two adjacent links with identical href.
            BoundTextRun {
                text: "first ".to_owned(),
                style: BoundRunStyle {
                    color: rgba(0x25, 0x63, 0xeb, 0xff),
                    underline: true,
                    ..t1_base
                },
                link_index: Some(1),
            },
            // Strong inside first link: shares link_index Some(1), inner strongWeight & strongColor win, keeps underline.
            BoundTextRun {
                text: "bold".to_owned(),
                style: BoundRunStyle {
                    weight: 600,
                    color: rgba(0x00, 0x00, 0x00, 0xff),
                    underline: true,
                    ..t1_base
                },
                link_index: Some(1),
            },
            // Second adjacent link with identical href: distinct link_index Some(2).
            BoundTextRun {
                text: "second".to_owned(),
                style: BoundRunStyle {
                    color: rgba(0x25, 0x63, 0xeb, 0xff),
                    underline: true,
                    ..t1_base
                },
                link_index: Some(2),
            },
            BoundTextRun {
                text: "em ".to_owned(),
                style: BoundRunStyle {
                    italic: true,
                    ..t1_base
                },
                link_index: None,
            },
            // Span inside emph overrides all 7 axes including italic: false.
            BoundTextRun {
                text: "unitalic".to_owned(),
                style: BoundRunStyle {
                    font_stack: mono,
                    size: pt(8.5),
                    weight: 500,
                    italic: false,
                    letter_spacing: pt(-0.25),
                    color: rgba(0xef, 0x44, 0x44, 0xff),
                    tnum: true,
                    underline: false,
                    superscript: false,
                },
                link_index: None,
            },
            // Span with token color inside emph inherits italic: true and resolves color token.
            BoundTextRun {
                text: "token-color".to_owned(),
                style: BoundRunStyle {
                    italic: true,
                    color: rgba(0x25, 0x63, 0xeb, 0xff),
                    ..t1_base
                },
                link_index: None,
            },
            // Sup preserves size and leading.
            BoundTextRun {
                text: "1".to_owned(),
                style: BoundRunStyle {
                    superscript: true,
                    ..t1_base
                },
                link_index: None,
            },
        ]
    );

    // Node 2 assertions: omitted strongWeight (400 -> 700, 850 -> 850), linkUnderline: false.
    let BoundNode::Text(t2) = &bound.node(NodeId::new(2)).unwrap().kind else {
        panic!("expected text at node 2");
    };
    let t2_base = BoundRunStyle {
        font_stack: sans,
        size: pt(10.0),
        weight: 400,
        italic: false,
        letter_spacing: pt(0.25),
        color: rgba(0x25, 0x63, 0xeb, 0xff),
        tnum: true,
        underline: false,
        superscript: false,
    };
    assert_eq!(t2.base_style, t2_base);
    assert_eq!(
        t2.links,
        vec![ValidatedLinkTarget::External(
            "https://no-underline.example".to_owned()
        )]
    );
    assert_eq!(
        t2.runs,
        vec![
            BoundTextRun {
                text: "700".to_owned(),
                style: BoundRunStyle {
                    weight: 700,
                    ..t2_base
                },
                link_index: None,
            },
            BoundTextRun {
                text: "850".to_owned(),
                style: BoundRunStyle {
                    weight: 850,
                    tnum: false,
                    ..t2_base
                },
                link_index: None,
            },
            BoundTextRun {
                text: "plain-link".to_owned(),
                style: BoundRunStyle {
                    underline: false,
                    ..t2_base
                },
                link_index: Some(0),
            },
        ]
    );

    // Node 3 assertions: base weight 800 stays 800 under strong, coalesces with empty span.
    let BoundNode::Text(t3) = &bound.node(NodeId::new(3)).unwrap().kind else {
        panic!("expected text at node 3");
    };
    let t3_base = BoundRunStyle {
        font_stack: sans,
        size: pt(16.0),
        weight: 800,
        italic: true,
        letter_spacing: pt(-0.5),
        color: rgba(0x11, 0x18, 0x27, 0xff),
        tnum: false,
        underline: false,
        superscript: false,
    };
    assert_eq!(t3.base_style, t3_base);
    assert_eq!(
        t3.runs,
        vec![
            BoundTextRun {
                text: "still-800-coalesced".to_owned(),
                style: t3_base,
                link_index: None,
            },
            BoundTextRun {
                text: "upright".to_owned(),
                style: BoundRunStyle {
                    italic: false,
                    ..t3_base
                },
                link_index: None,
            },
        ]
    );

    // Node 4 & Node 5: empty runs omitted while base_style and leading are preserved.
    let BoundNode::Text(t4) = &bound.node(NodeId::new(4)).unwrap().kind else {
        panic!("expected text at node 4");
    };
    assert!(t4.runs.is_empty());
    assert!(t4.links.is_empty());
    assert_eq!(t4.leading, pt(14.0));
    assert_eq!(t4.base_style.color, rgba(0x11, 0x18, 0x27, 0xff));

    let BoundNode::Text(t5) = &bound.node(NodeId::new(5)).unwrap().kind else {
        panic!("expected text at node 5");
    };
    assert!(t5.runs.is_empty());
    assert!(t5.links.is_empty());
    assert_eq!(t5.leading, pt(20.0));
    assert_eq!(t5.base_style.color, rgba(0x01, 0x02, 0x03, 0xff));
    assert_eq!(t5.base_style.weight, 800);
    assert!(t5.base_style.italic);
}

#[test]
fn scenario_3_adjacent_links_with_identical_style_and_href_do_not_coalesce() {
    let fonts = default_latin_fonts();
    let doc = two_theme_base_doc(json!([
        {
            "type": "page",
            "root": {
                "type": "text",
                "textStyle": "body",
                "runs": [
                    { "type": "link", "href": "https://example.com", "runs": [{ "type": "text", "text": "one" }] },
                    { "type": "link", "href": "https://example.com", "runs": [{ "type": "text", "text": "two" }] }
                ]
            }
        }
    ]));

    let bound = bind_value(&doc, &fonts).unwrap();
    let BoundNode::Text(text) = &bound.node(NodeId::new(0)).unwrap().kind else {
        panic!("expected text node");
    };
    assert_eq!(text.runs.len(), 2);
    assert_eq!(text.runs[0].text, "one");
    assert_eq!(text.runs[0].link_index, Some(0));
    assert_eq!(text.runs[1].text, "two");
    assert_eq!(text.runs[1].link_index, Some(1));
    assert_eq!(text.runs[0].style, text.runs[1].style);
    assert_eq!(
        text.links,
        vec![
            ValidatedLinkTarget::External("https://example.com".to_owned()),
            ValidatedLinkTarget::External("https://example.com".to_owned()),
        ]
    );
}

// -----------------------------------------------------------------------------
// Scenario 4: Hermetic font stack binding, case-folding, deterministic interning
// -----------------------------------------------------------------------------

#[test]
fn scenario_4_hermetic_font_stack_case_folding_and_deterministic_interning() {
    let fonts = default_latin_fonts();
    // Raw JSON preserves exact `IndexMap` key insertion order (`light` -> `dark`, `sans` -> `mixed`).
    let raw = r##"{
        "defaultPageSize": { "width": 792.0, "height": 612.0 },
        "themes": {
            "light": {
                "colors": { "ink": "#111827" },
                "fonts": {
                    "sans": ["instrument sans"],
                    "mixed": ["Instrument Sans", "ibm plex mono"]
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
            },
            "dark": {
                "colors": { "ink": "#f8fafc" },
                "fonts": {
                    "sans": ["INSTRUMENT SANS"],
                    "mixed": ["instrument sans", "IBM PLEX MONO"],
                    "reversed": ["IBM Plex Mono", "Instrument Sans"]
                },
                "textStyles": {
                    "body": {
                        "fontRole": "mixed",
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
                "root": {
                    "type": "text",
                    "textStyle": "body",
                    "runs": [{ "type": "text", "text": "hello" }]
                }
            }
        ]
    }"##;

    let validated = ingest_json(raw).unwrap();
    let images = ImageAssets::new();

    let bound_a = bind_document(&validated, &fonts, &images).unwrap();
    let bound_b = bind_document(&validated, &fonts, &images).unwrap();
    assert_eq!(bound_a, bound_b);

    let expected_sans_faces = fonts.family_faces("Instrument Sans").unwrap().to_vec();
    let expected_mono_faces = fonts.family_faces("IBM Plex Mono").unwrap().to_vec();
    assert_eq!(expected_sans_faces.len(), 6);
    assert_eq!(expected_mono_faces.len(), 2);

    // First-seen deterministic interning:
    // 0: ["Instrument Sans"] (shared by light.sans and dark.sans)
    // 1: ["Instrument Sans", "IBM Plex Mono"] (shared by light.mixed and dark.mixed)
    // 2: ["IBM Plex Mono", "Instrument Sans"] (dark.reversed)
    assert_eq!(bound_a.font_stacks().len(), 3);
    assert_eq!(bound_a.themes["light"].fonts["sans"], FontStackId::new(0));
    assert_eq!(bound_a.themes["dark"].fonts["sans"], FontStackId::new(0));
    assert_eq!(bound_a.themes["light"].fonts["mixed"], FontStackId::new(1));
    assert_eq!(bound_a.themes["dark"].fonts["mixed"], FontStackId::new(1));
    assert_eq!(
        bound_a.themes["dark"].fonts["reversed"],
        FontStackId::new(2)
    );
    assert_eq!(FontStackId::new(2).as_usize(), 2);
    assert_eq!(bound_a.font_stack(FontStackId::new(3)), None);

    assert_eq!(
        bound_a.font_stack(FontStackId::new(0)),
        Some(&BoundFontStack {
            families: vec![BoundFontFamily {
                canonical_name: "Instrument Sans".to_owned(),
                face_ids: expected_sans_faces.clone(),
            }],
        })
    );
    assert_eq!(
        bound_a.font_stack(FontStackId::new(1)),
        Some(&BoundFontStack {
            families: vec![
                BoundFontFamily {
                    canonical_name: "Instrument Sans".to_owned(),
                    face_ids: expected_sans_faces.clone(),
                },
                BoundFontFamily {
                    canonical_name: "IBM Plex Mono".to_owned(),
                    face_ids: expected_mono_faces.clone(),
                },
            ],
        })
    );
    assert_eq!(
        bound_a.font_stack(FontStackId::new(2)),
        Some(&BoundFontStack {
            families: vec![
                BoundFontFamily {
                    canonical_name: "IBM Plex Mono".to_owned(),
                    face_ids: expected_mono_faces,
                },
                BoundFontFamily {
                    canonical_name: "Instrument Sans".to_owned(),
                    face_ids: expected_sans_faces,
                },
            ],
        })
    );
}

// -----------------------------------------------------------------------------
// Scenario 5: Fail-fast UNKNOWN_FONT_FAMILY across referenced and unused themes
// -----------------------------------------------------------------------------

#[test]
fn scenario_5_fail_fast_unknown_font_family_and_deterministic_ordering() {
    let fonts = default_latin_fonts();
    let empty_fonts = FontSet::new();

    // (a) Unregistered family in primary slot [0] (including common OS font names: zero host fallback).
    let primary_missing = json!({
        "defaultPageSize": { "width": 792.0, "height": 612.0 },
        "themes": {
            "light": {
                "colors": { "ink": "#111827" },
                "fonts": { "sans": ["Arial", "Instrument Sans"] },
                "textStyles": {},
                "tableStyles": {}
            }
        },
        "defaultTheme": "light",
        "pages": [{ "type": "page" }]
    });
    let err = bind_value(&primary_missing, &fonts).unwrap_err();
    assert_eq!(err.code(), ErrorCode::UnknownFontFamily);
    assert_eq!(
        serde_json::to_string(&err.code()).unwrap(),
        "\"UNKNOWN_FONT_FAMILY\""
    );
    assert_eq!(err.ast_path(), Some("themes[\"light\"].fonts[\"sans\"][0]"));
    let F10Error::UnknownFontFamily {
        ast_path,
        theme,
        role,
        family,
    } = err
    else {
        panic!("expected UnknownFontFamily, got {err:?}");
    };
    assert_eq!(ast_path, "themes[\"light\"].fonts[\"sans\"][0]");
    assert_eq!(theme, "light");
    assert_eq!(role, "sans");
    assert_eq!(family, "Arial");

    // (b) Unregistered family in fallback slot [1].
    let fallback_missing = json!({
        "defaultPageSize": { "width": 792.0, "height": 612.0 },
        "themes": {
            "light": {
                "colors": { "ink": "#111827" },
                "fonts": { "sans": ["Instrument Sans", "Missing Fallback"] },
                "textStyles": {},
                "tableStyles": {}
            }
        },
        "defaultTheme": "light",
        "pages": [{ "type": "page" }]
    });
    let err = bind_value(&fallback_missing, &fonts).unwrap_err();
    assert_eq!(err.code(), ErrorCode::UnknownFontFamily);
    assert_eq!(err.ast_path(), Some("themes[\"light\"].fonts[\"sans\"][1]"));
    let F10Error::UnknownFontFamily {
        theme,
        role,
        family,
        ..
    } = err
    else {
        panic!("expected UnknownFontFamily, got {err:?}");
    };
    assert_eq!(theme, "light");
    assert_eq!(role, "sans");
    assert_eq!(family, "Missing Fallback");

    // (c) Unused theme with escapable characters (quotes and backslashes) in theme & role keys.
    let raw_theme_key = "brand\"quote\\slash";
    let raw_role_key = "mono\"role\\1";
    let unused_escaped = json!({
        "defaultPageSize": { "width": 792.0, "height": 612.0 },
        "themes": {
            "light": {
                "colors": { "ink": "#111827" },
                "fonts": { "sans": ["Instrument Sans"] },
                "textStyles": {},
                "tableStyles": {}
            },
            "brand\"quote\\slash": {
                "colors": { "ink": "#ffffff" },
                "fonts": {
                    "mono\"role\\1": ["Instrument Sans", "NoSuchFont"]
                },
                "textStyles": {},
                "tableStyles": {}
            }
        },
        "defaultTheme": "light",
        "pages": [{ "type": "page" }]
    });
    let err = bind_value(&unused_escaped, &fonts).unwrap_err();
    assert_eq!(err.code(), ErrorCode::UnknownFontFamily);
    let expected_escaped = "themes[\"brand\\\"quote\\\\slash\"].fonts[\"mono\\\"role\\\\1\"][1]";
    assert_eq!(err.ast_path(), Some(expected_escaped));
    let F10Error::UnknownFontFamily {
        ast_path,
        theme,
        role,
        family,
    } = err
    else {
        panic!("expected UnknownFontFamily, got {err:?}");
    };
    assert_eq!(ast_path, expected_escaped);
    assert_eq!(theme, raw_theme_key);
    assert_eq!(role, raw_role_key);
    assert_eq!(family, "NoSuchFont");

    // (d) Empty FontSet::new() rejects even bundled Latin families and OS fonts.
    for candidate in ["Instrument Sans", "DejaVu Sans", "Helvetica"] {
        let doc = json!({
            "defaultPageSize": { "width": 792.0, "height": 612.0 },
            "themes": {
                "light": {
                    "colors": {},
                    "fonts": { "sans": [candidate] },
                    "textStyles": {},
                    "tableStyles": {}
                }
            },
            "defaultTheme": "light",
            "pages": [{ "type": "page" }]
        });
        let err = bind_value(&doc, &empty_fonts).unwrap_err();
        assert_eq!(err.code(), ErrorCode::UnknownFontFamily);
        assert_eq!(err.ast_path(), Some("themes[\"light\"].fonts[\"sans\"][0]"));
        let F10Error::UnknownFontFamily { family, .. } = err else {
            panic!("expected UnknownFontFamily");
        };
        assert_eq!(family, candidate);
    }

    // (e) Deterministic first-failure ordering: IndexMap theme -> fontRole -> stack index.
    let multi_fail_json = r#"{
        "defaultPageSize": { "width": 792.0, "height": 612.0 },
        "themes": {
            "zeta": {
                "colors": {},
                "fonts": {
                    "roleB": ["Instrument Sans", "FirstMissing", "SecondMissing"],
                    "roleA": ["LaterRoleMissing"]
                },
                "textStyles": {},
                "tableStyles": {}
            },
            "alpha": {
                "colors": {},
                "fonts": {
                    "sans": ["LaterThemeMissing"]
                },
                "textStyles": {},
                "tableStyles": {}
            }
        },
        "defaultTheme": "alpha",
        "pages": [{ "type": "page" }]
    }"#;
    let validated = ingest_json(multi_fail_json).unwrap();
    let images = ImageAssets::new();
    let err1 = bind_document(&validated, &fonts, &images).unwrap_err();
    let err2 = bind_document(&validated, &fonts, &images).unwrap_err();
    assert_eq!(err1.to_string(), err2.to_string());
    assert_eq!(
        err1.ast_path(),
        Some("themes[\"zeta\"].fonts[\"roleB\"][1]")
    );
    let F10Error::UnknownFontFamily {
        theme,
        role,
        family,
        ..
    } = err1
    else {
        panic!("expected UnknownFontFamily");
    };
    assert_eq!(theme, "zeta");
    assert_eq!(role, "roleB");
    assert_eq!(family, "FirstMissing");
}

// -----------------------------------------------------------------------------
// Scenario 6: Minimal theme with empty fonts map against empty FontSet
// -----------------------------------------------------------------------------

#[test]
fn scenario_6_minimal_theme_with_empty_fonts_map_succeeds_on_empty_font_set() {
    let empty_fonts = FontSet::new();
    let doc = json!({
        "defaultPageSize": { "width": 612.0, "height": 792.0 },
        "themes": {
            "minimal": {
                "colors": {
                    "surface": "#f8fafc",
                    "border": "#cbd5e1",
                    "line": "#0f172a"
                },
                "fonts": {},
                "textStyles": {},
                "tableStyles": {}
            }
        },
        "defaultTheme": "minimal",
        "pages": [
            {
                "type": "page",
                "fill": { "type": "solid", "color": "surface" },
                "root": {
                    "type": "box",
                    "fill": { "type": "solid", "color": "surface" },
                    "stroke": {
                        "bottom": { "weight": 1.0, "color": "border", "style": "solid" }
                    },
                    "child": {
                        "type": "rule",
                        "direction": "horizontal",
                        "weight": 0.75,
                        "color": "line",
                        "style": "dotted"
                    }
                }
            }
        ]
    });

    let bound = bind_value(&doc, &empty_fonts).unwrap();

    assert!(bound.font_stacks().is_empty());
    assert_eq!(bound.font_stack(FontStackId::new(0)), None);
    assert_eq!(bound.pages.len(), 1);
    assert_eq!(bound.pages[0].page_number, "1");
    assert_eq!(
        bound.pages[0].fill,
        Some(BoundFill::Solid(rgba(0xf8, 0xfa, 0xfc, 0xff)))
    );

    let BoundNode::Box(box_node) = &bound.node(NodeId::new(0)).unwrap().kind else {
        panic!("expected box at node 0");
    };
    assert_eq!(
        box_node.fill,
        Some(BoundFill::Solid(rgba(0xf8, 0xfa, 0xfc, 0xff)))
    );
    assert_eq!(
        box_node.stroke,
        Some(BoundBoxStroke::PerSide(BoundBoxStrokeSides {
            top: None,
            right: None,
            bottom: Some(BoundStrokeSide {
                weight: pt(1.0),
                color: rgba(0xcb, 0xd5, 0xe1, 0xff),
                style: StrokeStyle::Solid,
            }),
            left: None,
        }))
    );

    let BoundNode::Rule(rule_node) = &bound.node(NodeId::new(1)).unwrap().kind else {
        panic!("expected rule at node 1");
    };
    assert_eq!(rule_node.direction, Direction::Horizontal);
    assert_eq!(rule_node.weight, pt(0.75));
    assert_eq!(rule_node.color, rgba(0x0f, 0x17, 0x2a, 0xff));
    assert_eq!(rule_node.style, StrokeStyle::Dotted);
}

// -----------------------------------------------------------------------------
// S07 Scenario 2 (Pass 2): Grid zero-duplication forwarding & lexical themes
// -----------------------------------------------------------------------------

#[test]
fn s07_grid_pass2_forwards_validated_grid_and_resolves_lexical_child_themes() {
    let fonts = default_latin_fonts();
    let doc = two_theme_base_doc(json!([
        {
            "type": "page",
            "id": "grid-page",
            "theme": "dark",
            "root": {
                "type": "grid",
                "label": "exhibit-grid",
                "columns": [
                    { "type": "pt", "value": 120.0 },
                    { "type": "fr", "weight": 1.0 }
                ],
                "rows": [
                    { "type": "auto" },
                    { "type": "fr", "weight": 1.0 }
                ],
                "colGap": 12.0,
                "rowGap": 8.0,
                "align": "stretch",
                "valign": "end",
                "children": [
                    {
                        "col": 0,
                        "row": 0,
                        "node": {
                            "type": "text",
                            "textStyle": "body",
                            "runs": [{ "type": "text", "text": "Dark cell" }]
                        }
                    },
                    {
                        "col": 1,
                        "row": 1,
                        "node": {
                            "type": "box",
                            "theme": "light",
                            "fill": { "type": "solid", "color": "lightOnly" },
                            "child": {
                                "type": "text",
                                "textStyle": "body",
                                "runs": [{ "type": "text", "text": "Light override" }]
                            }
                        }
                    }
                ]
            }
        }
    ]));

    let bound = bind_value(&doc, &fonts).unwrap();
    assert_eq!(bound.node_count(), 4);

    let grid_indexed = bound.node(NodeId::new(0)).unwrap();
    assert_eq!(grid_indexed.ast_path, "pages[0].root");
    assert_eq!(grid_indexed.label.as_deref(), Some("exhibit-grid"));
    assert_eq!(grid_indexed.active_theme.as_str(), "dark");
    let BoundNode::Grid(bound_grid) = &grid_indexed.kind else {
        panic!("expected BoundNode::Grid at node 0");
    };
    assert_eq!(
        bound_grid.columns,
        vec![
            ValidatedColumnTrack::Pt(pt(120.0)),
            ValidatedColumnTrack::Fr(1.0),
        ]
    );
    assert_eq!(
        bound_grid.rows,
        Some(vec![ValidatedRowTrack::Auto, ValidatedRowTrack::Fr(1.0)])
    );
    assert_eq!(bound_grid.col_gap, pt(12.0));
    assert_eq!(bound_grid.row_gap, pt(8.0));
    assert_eq!(bound_grid.align, Align::Stretch);
    assert_eq!(bound_grid.valign, Align::End);
    assert_eq!(
        bound_grid.items,
        ValidatedGridItems::Pinned(vec![
            ValidatedPinnedGridItem {
                col: 0,
                row: 0,
                col_span: NonZeroU32::new(1).unwrap(),
                row_span: NonZeroU32::new(1).unwrap(),
                node: NodeId::new(1),
            },
            ValidatedPinnedGridItem {
                col: 1,
                row: 1,
                col_span: NonZeroU32::new(1).unwrap(),
                row_span: NonZeroU32::new(1).unwrap(),
                node: NodeId::new(2),
            },
        ])
    );

    // Child 0 inherited dark theme (`ink` = #f8fafc, size = 11pt).
    let BoundNode::Text(dark_text) = &bound.node(NodeId::new(1)).unwrap().kind else {
        panic!("expected dark text at node 1");
    };
    assert_eq!(dark_text.base_style.color, rgba(0xf8, 0xfa, 0xfc, 0xff));
    assert_eq!(dark_text.base_style.size, pt(11.0));

    // Child 1 switched back to light theme (`lightOnly` = #e5e7eb, `ink` = #111827, size = 10pt).
    let BoundNode::Box(light_box) = &bound.node(NodeId::new(2)).unwrap().kind else {
        panic!("expected light box at node 2");
    };
    assert_eq!(
        light_box.fill,
        Some(BoundFill::Solid(rgba(0xe5, 0xe7, 0xeb, 0xff)))
    );
    let BoundNode::Text(light_text) = &bound.node(NodeId::new(3)).unwrap().kind else {
        panic!("expected light text at node 3");
    };
    assert_eq!(light_text.base_style.color, rgba(0x11, 0x18, 0x27, 0xff));
    assert_eq!(light_text.base_style.size, pt(10.0));
}

#[test]
fn s08_pass2_forwards_bookmarks_layer_themes_and_hydrates_internal_page_links() {
    let fonts = default_latin_fonts();
    let doc = two_theme_base_doc(json!([
        {
            "type": "page",
            "id": "cover",
            "pageNumber": "i",
            "bookmark": "  Cover — 概览  ",
            "theme": "dark",
            "root": {
                "type": "layer",
                "label": "cover-layer",
                "children": [
                    {
                        "align": "stretch",
                        "valign": "end",
                        "inset": { "top": 0.0, "right": 24.0, "bottom": 32.0, "left": 24.0 },
                        "node": {
                            "type": "text",
                            "textStyle": "body",
                            "runs": [
                                {
                                    "type": "link",
                                    "href": "#summary",
                                    "runs": [
                                        { "type": "text", "text": "Jump to p." },
                                        { "type": "pageRef", "targetId": "summary" }
                                    ]
                                },
                                {
                                    "type": "link",
                                    "href": "#summary",
                                    "runs": []
                                },
                                {
                                    "type": "link",
                                    "href": "#summary",
                                    "runs": [{ "type": "text", "text": "" }]
                                },
                                {
                                    "type": "link",
                                    "href": "#summary",
                                    "runs": [{ "type": "text", "text": "Again" }]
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
                        "align": "end",
                        "valign": "start",
                        "node": {
                            "type": "box",
                            "theme": "light",
                            "fill": { "type": "solid", "color": "lightOnly" },
                            "child": {
                                "type": "text",
                                "textStyle": "body",
                                "runs": [{ "type": "text", "text": "Badge" }]
                            }
                        }
                    }
                ]
            }
        },
        {
            "type": "page",
            "id": "summary",
            "pageNumber": "A-2",
            "bookmark": "Summary",
            "root": {
                "type": "text",
                "textStyle": "body",
                "runs": [
                    {
                        "type": "link",
                        "href": "#cover",
                        "runs": [{ "type": "text", "text": "Back to Cover" }]
                    },
                    {
                        "type": "link",
                        "href": "https://example.com/report",
                        "runs": [{ "type": "text", "text": "External" }]
                    }
                ]
            }
        },
        {
            "type": "page",
            "id": "unbookmarked"
        }
    ]));

    let bound = bind_value(&doc, &fonts).unwrap();

    // Bookmarks forward verbatim (WYSIWYG).
    assert_eq!(bound.pages[0].bookmark.as_deref(), Some("  Cover — 概览  "));
    assert_eq!(bound.pages[1].bookmark.as_deref(), Some("Summary"));
    assert_eq!(bound.pages[2].bookmark, None);

    // Layer node preserves items, insets, and scoped child theme overrides.
    let layer_indexed = bound.node(NodeId::new(0)).unwrap();
    assert_eq!(layer_indexed.ast_path, "pages[0].root");
    assert_eq!(layer_indexed.label.as_deref(), Some("cover-layer"));
    assert_eq!(layer_indexed.active_theme.as_str(), "dark");
    let BoundNode::Layer(bound_layer) = &layer_indexed.kind else {
        panic!("expected BoundNode::Layer at node 0");
    };
    assert_eq!(
        bound_layer.children,
        vec![
            ValidatedLayerItem {
                align: Align::Stretch,
                valign: Align::End,
                inset: ValidatedEdges {
                    top: Pt::ZERO,
                    right: pt(24.0),
                    bottom: pt(32.0),
                    left: pt(24.0),
                },
                node: NodeId::new(1),
            },
            ValidatedLayerItem {
                align: Align::End,
                valign: Align::Start,
                inset: ValidatedEdges::ZERO,
                node: NodeId::new(2),
            },
        ]
    );

    // Page 0 internal links: pageRef hydrated inside link, empty links omitted,
    // adjacent identical `#summary` links kept distinct, linkColor/linkUnderline applied.
    let BoundNode::Text(cover_text) = &bound.node(NodeId::new(1)).unwrap().kind else {
        panic!("expected text at node 1");
    };
    let dark_link_style = BoundRunStyle {
        color: rgba(0x38, 0xbd, 0xf8, 0xff), // dark theme accent (linkColor)
        underline: true,                     // dark theme body has linkUnderline: true
        ..cover_text.base_style
    };
    assert_eq!(
        cover_text.links,
        vec![
            ValidatedLinkTarget::InternalPage {
                target_id: crate::spec::PageId::new_unchecked("summary".to_owned()),
                target_page_index: 1,
            },
            ValidatedLinkTarget::InternalPage {
                target_id: crate::spec::PageId::new_unchecked("summary".to_owned()),
                target_page_index: 1,
            },
            ValidatedLinkTarget::InternalPage {
                target_id: crate::spec::PageId::new_unchecked("cover".to_owned()),
                target_page_index: 0,
            },
        ]
    );
    assert_eq!(
        cover_text.runs,
        vec![
            BoundTextRun {
                text: "Jump to p.A-2".to_owned(),
                style: dark_link_style,
                link_index: Some(0),
            },
            BoundTextRun {
                text: "Again".to_owned(),
                style: dark_link_style,
                link_index: Some(1),
            },
            BoundTextRun {
                text: "Self".to_owned(),
                style: dark_link_style,
                link_index: Some(2),
            },
        ]
    );

    // Child 1 inside dark layer overrode back to light theme.
    let BoundNode::Box(badge_box) = &bound.node(NodeId::new(2)).unwrap().kind else {
        panic!("expected box at node 2");
    };
    assert_eq!(
        badge_box.fill,
        Some(BoundFill::Solid(rgba(0xe5, 0xe7, 0xeb, 0xff)))
    );
    let BoundNode::Text(badge_text) = &bound.node(NodeId::new(3)).unwrap().kind else {
        panic!("expected text at node 3");
    };
    assert_eq!(badge_text.base_style.color, rgba(0x11, 0x18, 0x27, 0xff));

    // Page 1 (light theme): backward `#cover` link gets linkColor + linkUnderline: true alongside external link.
    let BoundNode::Text(summary_text) = &bound.node(NodeId::new(4)).unwrap().kind else {
        panic!("expected text at node 4");
    };
    let light_link_style = BoundRunStyle {
        color: rgba(0x25, 0x63, 0xeb, 0xff),
        underline: true,
        ..summary_text.base_style
    };
    assert_eq!(
        summary_text.links,
        vec![
            ValidatedLinkTarget::InternalPage {
                target_id: crate::spec::PageId::new_unchecked("cover".to_owned()),
                target_page_index: 0,
            },
            ValidatedLinkTarget::External("https://example.com/report".to_owned()),
        ]
    );
    assert_eq!(
        summary_text.runs,
        vec![
            BoundTextRun {
                text: "Back to Cover".to_owned(),
                style: light_link_style,
                link_index: Some(0),
            },
            BoundTextRun {
                text: "External".to_owned(),
                style: light_link_style,
                link_index: Some(1),
            },
        ]
    );
}

#[test]
fn s09_list_theme_scoping_marker_color_lattice_and_recursive_inline_binding() {
    let fonts = default_latin_fonts();
    // Lattice 1: markerColor wins over markerTextStyle.color, color, textStyle.color.
    let disc_list_node = json!({
        "type": "list",
        "textStyle": "body",
        "color": "muted",
        "marker": { "type": "disc", "size": 4.0 },
        "markerColor": "accent",
        "markerTextStyle": "markerBold",
        "indent": 12.0,
        "subIndent": 16.0,
        "itemGap": 3.0,
        "items": [
            {
                "runs": [
                    { "type": "text", "text": "Page " },
                    { "type": "pageNumber" },
                    { "type": "text", "text": "/" },
                    { "type": "totalPages" },
                    { "type": "text", "text": " -> " },
                    { "type": "pageRef", "targetId": "appendix" }
                ],
                "children": [
                    {
                        "runs": [
                            { "type": "strong", "runs": [{ "type": "text", "text": "B" }] },
                            { "type": "emph", "runs": [{ "type": "text", "text": "I" }] },
                            { "type": "sup", "runs": [{ "type": "text", "text": "1" }] },
                            {
                                "type": "span",
                                "style": { "fontRole": "mono", "color": "#ff0000", "tnum": true },
                                "runs": [{ "type": "text", "text": "42" }]
                            },
                            {
                                "type": "link",
                                "href": "https://example.com/empty",
                                "runs": []
                            },
                            {
                                "type": "link",
                                "href": "https://example.com/a",
                                "runs": [{ "type": "text", "text": "Ext" }]
                            },
                            {
                                "type": "link",
                                "href": "#appendix",
                                "runs": [{ "type": "text", "text": "Int" }]
                            }
                        ]
                    }
                ]
            }
        ]
    });
    // Lattice 2: markerColor omitted, markerTextStyle set -> markerTextStyle.color wins over list.color.
    // Also verifies Number inherits markerTextStyle font_stack, size, weight, tnum, leading.
    let number_list_node = json!({
        "type": "list",
        "textStyle": "body",
        "color": "muted",
        "marker": { "type": "number", "start": 2, "suffix": ")" },
        "markerTextStyle": "markerBold",
        "indent": 18.0,
        "subIndent": 16.0,
        "items": [
            {
                "runs": [
                    {
                        "type": "link",
                        "href": "https://example.com/item0",
                        "runs": [{ "type": "text", "text": "First" }]
                    }
                ],
                "children": [
                    {
                        "runs": [
                            {
                                "type": "link",
                                "href": "#cover",
                                "runs": [{ "type": "text", "text": "Back" }]
                            }
                        ]
                    }
                ]
            }
        ]
    });
    // Lattice 3: markerColor & markerTextStyle omitted -> list.color wins over textStyle.color.
    let square_list_node = json!({
        "type": "list",
        "textStyle": "body",
        "color": "muted",
        "marker": { "type": "square", "size": 3.5 },
        "indent": 10.0,
        "subIndent": 12.0,
        "items": [{ "runs": [{ "type": "text", "text": "Muted" }] }]
    });
    // Lattice 4: all optional overrides omitted -> textStyle.color.
    let dash_list_node = json!({
        "type": "list",
        "textStyle": "body",
        "marker": { "type": "dash", "width": 6.0, "thickness": 1.0 },
        "indent": 10.0,
        "subIndent": 12.0,
        "items": [{ "runs": [{ "type": "text", "text": "Default ink" }] }]
    });
    // Scoped box.theme switching to `dark` resolves dark textStyle, dark colors, and dark font_stack.
    let dark_box_node = json!({
        "type": "box",
        "theme": "dark",
        "child": {
            "type": "list",
            "textStyle": "body",
            "marker": { "type": "number" },
            "markerColor": "darkOnly",
            "indent": 16.0,
            "subIndent": 16.0,
            "items": [
                {
                    "runs": [
                        { "type": "text", "text": "Dark item " },
                        { "type": "pageRef", "targetId": "appendix" }
                    ]
                }
            ]
        }
    });

    let mut doc = two_theme_base_doc(json!([
        {
            "type": "page",
            "id": "cover",
            "pageNumber": "I",
            "root": {
                "type": "stack",
                "children": [
                    { "node": disc_list_node },
                    { "node": number_list_node },
                    { "node": square_list_node },
                    { "node": dash_list_node },
                    { "node": dark_box_node }
                ]
            }
        },
        {
            "type": "page",
            "id": "appendix",
            "pageNumber": "A-1"
        }
    ]));

    // Add a distinct `markerBold` text style to `light` theme to distinguish every lattice tier.
    doc["themes"]["light"]["textStyles"]["markerBold"] = json!({
        "fontRole": "mono",
        "size": 12.0,
        "weight": 700,
        "italic": true,
        "leading": 16.0,
        "letterSpacing": 0.5,
        "color": "strong",
        "tnum": true
    });

    let raw = serde_json::to_string(&doc).unwrap();
    let validated = ingest_json(&raw).unwrap();
    let bound = bind_document(&validated, &fonts, &ImageAssets::new()).unwrap();

    // Exact 1:1 NodeId preservation:
    // 0=stack, 1=disc list, 2=number list, 3=square list, 4=dash list, 5=dark box, 6=dark number list.
    assert_eq!(bound.node_count(), validated.node_count());
    assert_eq!(bound.node_count(), 7);
    for (v_node, b_node) in validated.nodes().iter().zip(bound.nodes().iter()) {
        assert_eq!(v_node.id, b_node.id);
        assert_eq!(v_node.ast_path, b_node.ast_path);
        assert_eq!(v_node.active_theme, b_node.active_theme);
    }

    let light_theme = &bound.themes["light"];
    let dark_theme = &bound.themes["dark"];
    let light_sans = light_theme.fonts["sans"];
    let light_mono = light_theme.fonts["mono"];
    let dark_sans = dark_theme.fonts["sans"];
    assert_ne!(light_sans, light_mono);
    assert_ne!(light_sans, dark_sans);

    // Node 1: Lattice 1 (markerColor = accent #2563eb beats markerTextStyle.color #000000).
    let BoundNode::List(list1) = &bound.node(NodeId::new(1)).unwrap().kind else {
        panic!("expected BoundNode::List at node 1");
    };
    assert_eq!(list1.text_style.as_str(), "body");
    assert_eq!(list1.leading, pt(14.0));
    assert_eq!(list1.base_style.font_stack, light_sans);
    assert_eq!(list1.base_style.color, rgba(0x6b, 0x72, 0x80, 0xff)); // muted
    assert_eq!(
        list1.marker,
        BoundListMarker::Disc {
            size: pt(4.0),
            color: rgba(0x25, 0x63, 0xeb, 0xff), // accent
        }
    );
    assert_eq!(list1.indent, pt(12.0));
    assert_eq!(list1.sub_indent, pt(16.0));
    assert_eq!(list1.item_gap, pt(3.0));
    // Item 0 coalesced static tokens: "Page I/2 -> A-1".
    assert_eq!(list1.items.len(), 1);
    assert!(list1.items[0].links.is_empty());
    assert_eq!(list1.items[0].runs.len(), 1);
    assert_eq!(list1.items[0].runs[0].text, "Page I/2 -> A-1");
    assert_eq!(list1.items[0].runs[0].style, list1.base_style);

    // Item 0 child 0: strong, emph, sup, span(mono, #ff0000, tnum), omitted empty link, external + internal links.
    let child0 = &list1.items[0].children[0];
    assert_eq!(
        child0.links,
        vec![
            ValidatedLinkTarget::External("https://example.com/a".to_owned()),
            ValidatedLinkTarget::InternalPage {
                target_id: crate::spec::PageId::new_unchecked("appendix".to_owned()),
                target_page_index: 1,
            },
        ]
    );
    assert_eq!(child0.runs.len(), 6);
    assert_eq!(child0.runs[0].text, "B");
    assert_eq!(child0.runs[0].style.weight, 600);
    assert_eq!(child0.runs[0].style.color, rgba(0x00, 0x00, 0x00, 0xff));
    assert_eq!(child0.runs[1].text, "I");
    assert!(child0.runs[1].style.italic);
    assert_eq!(child0.runs[2].text, "1");
    assert!(child0.runs[2].style.superscript);
    assert_eq!(child0.runs[3].text, "42");
    assert_eq!(child0.runs[3].style.font_stack, light_mono);
    assert_eq!(child0.runs[3].style.color, rgba(0xff, 0x00, 0x00, 0xff));
    assert!(child0.runs[3].style.tnum);
    assert_eq!(child0.runs[4].text, "Ext");
    assert_eq!(child0.runs[4].link_index, Some(0));
    assert!(child0.runs[4].style.underline);
    assert_eq!(child0.runs[4].style.color, rgba(0x25, 0x63, 0xeb, 0xff));
    assert_eq!(child0.runs[5].text, "Int");
    assert_eq!(child0.runs[5].link_index, Some(1));

    // Node 2: Lattice 2 (markerTextStyle = markerBold wins over list.color = muted) + independent per-item link tables.
    let BoundNode::List(list2) = &bound.node(NodeId::new(2)).unwrap().kind else {
        panic!("expected BoundNode::List at node 2");
    };
    assert_eq!(
        list2.marker,
        BoundListMarker::Number {
            start: NonZeroU32::new(2).unwrap(),
            suffix: ")".to_owned(),
            style: BoundRunStyle {
                font_stack: light_mono,
                size: pt(12.0),
                weight: 700,
                italic: true,
                letter_spacing: pt(0.5),
                color: rgba(0x00, 0x00, 0x00, 0xff), // markerBold.color = strong
                tnum: true,
                underline: false,
                superscript: false,
            },
            leading: pt(16.0),
        }
    );
    // Parent item and child item each start their own link_index at 0.
    assert_eq!(
        list2.items[0].links,
        vec![ValidatedLinkTarget::External(
            "https://example.com/item0".to_owned()
        )]
    );
    assert_eq!(list2.items[0].runs[0].link_index, Some(0));
    assert_eq!(
        list2.items[0].children[0].links,
        vec![ValidatedLinkTarget::InternalPage {
            target_id: crate::spec::PageId::new_unchecked("cover".to_owned()),
            target_page_index: 0,
        }]
    );
    assert_eq!(list2.items[0].children[0].runs[0].link_index, Some(0));

    // Node 3: Lattice 3 (list.color = muted wins over textStyle.color = ink).
    let BoundNode::List(list3) = &bound.node(NodeId::new(3)).unwrap().kind else {
        panic!("expected BoundNode::List at node 3");
    };
    assert_eq!(
        list3.marker,
        BoundListMarker::Square {
            size: pt(3.5),
            color: rgba(0x6b, 0x72, 0x80, 0xff),
        }
    );

    // Node 4: Lattice 4 (textStyle.color = ink).
    let BoundNode::List(list4) = &bound.node(NodeId::new(4)).unwrap().kind else {
        panic!("expected BoundNode::List at node 4");
    };
    assert_eq!(
        list4.marker,
        BoundListMarker::Dash {
            width: pt(6.0),
            thickness: pt(1.0),
            color: rgba(0x11, 0x18, 0x27, 0xff),
        }
    );

    // Node 6: Dark theme scoped list resolves dark `body` style, dark font_stack, and `darkOnly` marker color.
    let BoundNode::List(list6) = &bound.node(NodeId::new(6)).unwrap().kind else {
        panic!("expected BoundNode::List at node 6");
    };
    assert_eq!(list6.base_style.font_stack, dark_sans);
    assert_eq!(list6.base_style.size, pt(11.0));
    assert_eq!(list6.base_style.weight, 500);
    assert_eq!(list6.base_style.color, rgba(0xf8, 0xfa, 0xfc, 0xff));
    assert_eq!(list6.leading, pt(15.0));
    assert_eq!(
        list6.marker,
        BoundListMarker::Number {
            start: NonZeroU32::new(1).unwrap(),
            suffix: ".".to_owned(),
            style: BoundRunStyle {
                color: rgba(0x22, 0xc5, 0x5e, 0xff), // darkOnly
                ..list6.base_style
            },
            leading: pt(15.0),
        }
    );
    assert_eq!(list6.items[0].runs[0].text, "Dark item A-1");
}

#[test]
fn s10_scenarios_2_3_4_6_image_binding_fail_fast_dedup_determinism_exif_and_features() {
    use crate::compiler::bind::ImageAssetId;
    use crate::images::{DecodedImagePayload, ExifOrientation, ImageFormat};
    use crate::spec::ImageFit;
    use crate::test_support::image_fixtures::{
        TiffByteOrder, make_gif89a_bytes, make_jpeg, make_jpeg_with_app1_exif,
        make_jpeg_with_orientation, make_png_rgb, make_webp_rgb,
    };

    let fonts = default_latin_fonts();
    let img_doc = |key: &str| {
        two_theme_base_doc(json!([{
            "type": "page",
            "root": { "type": "image", "key": key }
        }]))
    };

    // Scenario 2: Missing key fails fast with UnknownImageAsset at `...key`.
    let missing_err =
        bind_value_with_images(&img_doc("missing"), &fonts, &ImageAssets::new()).unwrap_err();
    assert_eq!(missing_err.code(), ErrorCode::UnknownImageAsset);
    assert_eq!(missing_err.ast_path(), Some("pages[0].root.key"));

    // Scenario 2: Empty, unrecognized, GIF, truncated PNG, truncated JPEG, corrupt WebP fail fast.
    let valid_png = make_png_rgb(8, 8);
    let valid_jpeg = make_jpeg(4, 2);
    let valid_webp = make_webp_rgb(32, 32);
    let trunc_png = valid_png[..valid_png.len() - 16].to_vec();
    let trunc_webp_body = valid_webp[..valid_webp.len() - 4].to_vec();
    let invalid_cases: Vec<(&str, Vec<u8>)> = vec![
        ("empty", Vec::new()),
        ("garbage", b"not an image".to_vec()),
        ("gif", make_gif89a_bytes()),
        ("trunc_png", trunc_png.clone()),
        ("trunc_jpeg", valid_jpeg[..valid_jpeg.len() - 3].to_vec()),
        ("trunc_webp_header", valid_webp[..16].to_vec()),
        ("trunc_webp_body", trunc_webp_body.clone()),
    ];
    for (name, payload) in invalid_cases {
        let mut assets = ImageAssets::new();
        assets.insert(name, payload);
        let err = bind_value_with_images(&img_doc(name), &fonts, &assets).unwrap_err();
        assert_eq!(
            err.code(),
            ErrorCode::InvalidImageAsset,
            "expected InvalidImageAsset for {name}"
        );
        assert_eq!(err.ast_path(), Some("pages[0].root.key"));
    }

    // SVG handling under default (`svg` enabled) vs `--no-default-features` (`svg` disabled).
    let valid_svg = br#"<svg xmlns="http://www.w3.org/2000/svg" width="80" height="40"><rect width="80" height="40" fill="black"/></svg>"#.to_vec();
    let malformed_svg = b"<svg><broken".to_vec();
    #[cfg(feature = "svg")]
    {
        use crate::test_support::image_fixtures::encode_base64;

        let mut bad_svg_assets = ImageAssets::new();
        bad_svg_assets.insert("bad_svg", malformed_svg);
        let err = bind_value_with_images(&img_doc("bad_svg"), &fonts, &bad_svg_assets).unwrap_err();
        assert_eq!(err.code(), ErrorCode::InvalidImageAsset);
        assert_eq!(err.ast_path(), Some("pages[0].root.key"));

        let mut ok_svg_assets = ImageAssets::new();
        ok_svg_assets.insert("ok_svg", valid_svg);
        let bound = bind_value_with_images(&img_doc("ok_svg"), &fonts, &ok_svg_assets).unwrap();
        assert_eq!(bound.images().len(), 1);
        assert_eq!(bound.images()[0].format, ImageFormat::Svg);
        assert_eq!(
            (
                bound.images()[0].natural_width,
                bound.images()[0].natural_height
            ),
            (80.0, 40.0)
        );

        // Embedded data: URIs inside SVG: valid PNG succeeds; corrupt/unsupported/nested-corrupt fail fast in Pass 2.
        let svg_valid_data_png = format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="40"><image width="40" height="40" href="data:image/png;base64,{}"/></svg>"##,
            encode_base64(&valid_png)
        );
        let mut valid_embedded_assets = ImageAssets::new();
        valid_embedded_assets.insert("svg_data_png", svg_valid_data_png.into_bytes());
        assert!(
            bind_value_with_images(&img_doc("svg_data_png"), &fonts, &valid_embedded_assets)
                .is_ok()
        );

        let nested_bad_inner = format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="20" height="20"><image width="20" height="20" href="data:image/png;base64,{}"/></svg>"##,
            encode_base64(&trunc_png)
        );
        let embedded_bad_cases = [
            (
                "svg_trunc_png",
                format!(
                    r##"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="40"><image width="40" height="40" href="data:image/png;base64,{}"/></svg>"##,
                    encode_base64(&trunc_png)
                ),
            ),
            (
                "svg_gif",
                format!(
                    r##"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="40"><image width="40" height="40" href="data:image/gif;base64,{}"/></svg>"##,
                    encode_base64(&make_gif89a_bytes())
                ),
            ),
            (
                "svg_trunc_webp",
                format!(
                    r##"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="40"><image width="40" height="40" href="data:image/webp;base64,{}"/></svg>"##,
                    encode_base64(&trunc_webp_body)
                ),
            ),
            (
                "svg_nested_trunc_png",
                format!(
                    r##"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="40"><image width="40" height="40" href="data:image/svg+xml;base64,{}"/></svg>"##,
                    encode_base64(nested_bad_inner.as_bytes())
                ),
            ),
        ];
        for (name, svg_body) in embedded_bad_cases {
            let mut assets = ImageAssets::new();
            assets.insert(name, svg_body.into_bytes());
            let err = bind_value_with_images(&img_doc(name), &fonts, &assets).unwrap_err();
            assert_eq!(
                err.code(),
                ErrorCode::InvalidImageAsset,
                "expected InvalidImageAsset for embedded SVG case {name}"
            );
            assert_eq!(err.ast_path(), Some("pages[0].root.key"));
        }
    }
    #[cfg(not(feature = "svg"))]
    {
        let _ = malformed_svg;
        let mut svg_assets = ImageAssets::new();
        svg_assets.insert("svg_disabled", valid_svg);
        let err =
            bind_value_with_images(&img_doc("svg_disabled"), &fonts, &svg_assets).unwrap_err();
        assert_eq!(err.code(), ErrorCode::InvalidImageAsset);
        assert_eq!(err.ast_path(), Some("pages[0].root.key"));
        assert!(err.to_string().contains("disabled"));
    }

    // Fail-fast order: missing font family in theme fails BEFORE missing/corrupt image asset.
    let mut bad_font_and_img = img_doc("missing");
    bad_font_and_img["themes"]["light"]["fonts"]["sans"] = json!(["NoSuchFont"]);
    let err = bind_value_with_images(&bad_font_and_img, &fonts, &ImageAssets::new()).unwrap_err();
    assert_eq!(err.code(), ErrorCode::UnknownFontFamily);

    // Scenario 3: Unused corrupt entries ignored, repeated references intern once, and
    // insertion order never affects BoundDocument equality or ImageAssetId order.
    let multi_doc = two_theme_base_doc(json!([
        {
            "type": "page",
            "root": {
                "type": "stack",
                "children": [
                    { "node": { "type": "image", "key": "photo.not-ext", "fit": "cover" } },
                    { "node": { "type": "image", "key": "badge.jpg", "fit": "contain" } },
                    { "node": { "type": "image", "key": "photo.not-ext", "fit": "fill" } }
                ]
            }
        }
    ]));
    // Note: key "badge.jpg" carries PNG bytes to prove sniffing ignores key extension.
    let mut assets_a = ImageAssets::new();
    assets_a.insert("unused_corrupt", b"not-valid-anything".to_vec());
    assets_a.insert("photo.not-ext", make_webp_rgb(10, 5));
    assets_a.insert("badge.jpg", make_png_rgb(6, 4));

    let mut assets_b = ImageAssets::new();
    assets_b.insert("badge.jpg", make_png_rgb(6, 4));
    assets_b.insert("photo.not-ext", make_webp_rgb(10, 5));
    assets_b.insert("other_unused", make_gif89a_bytes());

    let bound_a = bind_value_with_images(&multi_doc, &fonts, &assets_a).unwrap();
    let bound_b = bind_value_with_images(&multi_doc, &fonts, &assets_b).unwrap();
    assert_eq!(bound_a, bound_b);
    assert_eq!(bound_a.images().len(), 2);
    assert_eq!(bound_a.images()[0].key.as_str(), "photo.not-ext");
    assert_eq!(bound_a.images()[0].format, ImageFormat::Webp);
    assert_eq!(bound_a.images()[1].key.as_str(), "badge.jpg");
    assert_eq!(bound_a.images()[1].format, ImageFormat::Png);

    let BoundNode::Image(first_ref) = &bound_a.node(NodeId::new(1)).unwrap().kind else {
        panic!("expected image node 1");
    };
    let BoundNode::Image(second_ref) = &bound_a.node(NodeId::new(2)).unwrap().kind else {
        panic!("expected image node 2");
    };
    let BoundNode::Image(repeat_ref) = &bound_a.node(NodeId::new(3)).unwrap().kind else {
        panic!("expected image node 3");
    };
    assert_eq!(first_ref.asset_id, ImageAssetId::new(0));
    assert_eq!(first_ref.fit, ImageFit::Cover);
    assert_eq!(second_ref.asset_id, ImageAssetId::new(1));
    assert_eq!(second_ref.fit, ImageFit::Contain);
    assert_eq!(repeat_ref.asset_id, ImageAssetId::new(0));
    assert_eq!(repeat_ref.fit, ImageFit::Fill);

    // Scenario 4: JPEG EXIF orientations 1..=8 (LE + BE) and malformed fallback in Pass 2.
    for endian in [TiffByteOrder::Little, TiffByteOrder::Big] {
        for ori in 1_u16..=8 {
            let mut assets = ImageAssets::new();
            assets.insert("jpg", make_jpeg_with_orientation(4, 2, endian, ori));
            let bound = bind_value_with_images(&img_doc("jpg"), &fonts, &assets).unwrap();
            let asset = bound.image(ImageAssetId::new(0)).unwrap();
            let (exp_w, exp_h) = if ori >= 5 { (2.0, 4.0) } else { (4.0, 2.0) };
            assert_eq!((asset.natural_width, asset.natural_height), (exp_w, exp_h));
            assert!(matches!(
                asset.payload,
                DecodedImagePayload::Raster { orientation, .. }
                    if orientation == ExifOrientation::from_tag(ori).unwrap()
            ));
        }
    }
    let mut bad_exif_assets = ImageAssets::new();
    bad_exif_assets.insert("jpg", make_jpeg_with_app1_exif(4, 2, b"corrupt-tiff"));
    let bound_fallback = bind_value_with_images(&img_doc("jpg"), &fonts, &bad_exif_assets).unwrap();
    let asset_fallback = bound_fallback.image(ImageAssetId::new(0)).unwrap();
    assert_eq!(
        (asset_fallback.natural_width, asset_fallback.natural_height),
        (4.0, 2.0)
    );
}

#[test]
fn s12_scenario_2_table_styles_binding_scoped_themes_static_tokens_and_lazy_links() {
    use crate::compiler::bind::table::{BoundTableBorder, BoundTableRowKind};
    use crate::spec::PageId;

    let fonts = default_latin_fonts();
    let mut doc = two_theme_base_doc(json!([
        {
            "type": "page",
            "id": "summary",
            "root": {
                "type": "stack",
                "children": [
                    {
                        "node": {
                            "type": "table",
                            "tableStyle": "lightFin",
                            "label": "summary-tbl",
                            "columns": [
                                { "width": { "type": "auto" } },
                                { "width": { "type": "fr", "weight": 1.0 }, "align": "end" }
                            ],
                            "headers": [{
                                "cells": [
                                    { "runs": [{ "type": "text", "text": "Metric" }] },
                                    { "runs": [{ "type": "text", "text": "Ref" }] }
                                ]
                            }],
                            "rows": [
                                {
                                    "cells": [
                                        {
                                            "runs": [
                                                { "type": "text", "text": "P" },
                                                { "type": "pageNumber" },
                                                { "type": "text", "text": "/" },
                                                { "type": "totalPages" },
                                                { "type": "link", "href": "https://empty.example", "runs": [] }
                                            ]
                                        },
                                        {
                                            "runs": [
                                                {
                                                    "type": "link",
                                                    "href": "https://example.com",
                                                    "runs": [{ "type": "text", "text": "Ext" }]
                                                },
                                                {
                                                    "type": "link",
                                                    "href": "#appendix",
                                                    "runs": [{ "type": "pageRef", "targetId": "appendix" }]
                                                }
                                            ]
                                        }
                                    ]
                                },
                                {
                                    "cells": [
                                        { "runs": [{ "type": "text", "text": "Striped" }] },
                                        { "runs": [{ "type": "text", "text": "200" }] }
                                    ]
                                },
                                {
                                    "kind": "section",
                                    "cells": [
                                        { "colSpan": 2, "runs": [{ "type": "text", "text": "Reset" }] }
                                    ]
                                },
                                {
                                    "cells": [
                                        { "runs": [{ "type": "text", "text": "UnstripedAgain" }] },
                                        { "runs": [{ "type": "text", "text": "300" }] }
                                    ]
                                },
                                {
                                    "kind": "total",
                                    "cells": [
                                        { "runs": [{ "type": "text", "text": "Total" }] },
                                        { "runs": [{ "type": "text", "text": "500" }] }
                                    ]
                                }
                            ]
                        }
                    },
                    {
                        "node": {
                            "type": "box",
                            "theme": "dark",
                            "child": {
                                "type": "table",
                                "tableStyle": "darkFin",
                                "label": "dark-tbl",
                                "columns": [{ "width": { "type": "auto" } }],
                                "rows": [{
                                    "cells": [{
                                        "runs": [
                                            { "type": "text", "text": "See " },
                                            {
                                                "type": "link",
                                                "href": "#appendix",
                                                "runs": [{ "type": "pageRef", "targetId": "appendix" }]
                                            }
                                        ]
                                    }]
                                }]
                            }
                        }
                    }
                ]
            }
        },
        {
            "type": "page",
            "id": "appendix",
            "pageNumber": "A-1",
            "theme": "dark",
            "root": {
                "type": "table",
                "tableStyle": "darkFin",
                "columns": [{ "width": { "type": "auto" } }],
                "rows": [{
                    "cells": [{
                        "runs": [
                            { "type": "text", "text": "App " },
                            { "type": "pageNumber" },
                            { "type": "text", "text": " <- " },
                            { "type": "pageRef", "targetId": "summary" }
                        ]
                    }]
                }]
            }
        }
    ]));

    doc["themes"]["light"]["tableStyles"] = json!({
        "lightFin": {
            "cellPadding": { "top": 4.0, "right": 6.0, "bottom": 4.0, "left": 6.0 },
            "headerPadding": { "top": 6.0, "right": 6.0, "bottom": 6.0, "left": 6.0 },
            "textStyle": "body",
            "headerTextStyle": "heavy",
            "totalTextStyle": "bodyDefaultStrong",
            "baseFill": { "type": "solid", "color": "bg" },
            "headerFill": { "type": "solid", "color": "accent" },
            "stripeFill": { "type": "solid", "color": "lightOnly" },
            "sectionFill": { "type": "solid", "color": "border" },
            "totalFill": { "type": "solid", "color": "muted" },
            "topRule": { "type": "solid", "weight": 1.0, "color": "ink" },
            "totalBottom": { "type": "double", "weight": 0.5, "gap": 1.25, "color": "ink" }
        },
        "unusedLight": {
            "cellPadding": { "top": 1.0, "right": 2.0, "bottom": 1.0, "left": 2.0 },
            "textStyle": "body"
        }
    });
    doc["themes"]["dark"]["tableStyles"] = json!({
        "darkFin": {
            "cellPadding": { "top": 5.0, "right": 8.0, "bottom": 5.0, "left": 8.0 },
            "textStyle": "body",
            "baseFill": { "type": "solid", "color": "bg" },
            "topRule": { "type": "dashed", "weight": 0.75, "color": "darkOnly" }
        }
    });

    let bound_a = bind_value(&doc, &fonts).unwrap();
    let bound_b = bind_value(&doc, &fonts).unwrap();
    assert_eq!(bound_a, bound_b);

    // Eager deterministic binding of `table_styles` including unused entries.
    assert_eq!(
        bound_a.themes["light"]
            .table_styles
            .keys()
            .map(|k| k.as_str())
            .collect::<Vec<_>>(),
        vec!["lightFin", "unusedLight"]
    );
    assert_eq!(
        bound_a.themes["dark"]
            .table_styles
            .keys()
            .map(|k| k.as_str())
            .collect::<Vec<_>>(),
        vec!["darkFin"]
    );

    // Light table (NodeId 1): fills, stripe parity reset on section, typography, borders, tokens & lazy links.
    let BoundNode::Table(light_tbl) = &bound_a.node(NodeId::new(1)).unwrap().kind else {
        panic!("expected BoundNode::Table at node 1");
    };
    assert_eq!(light_tbl.rows.len(), 6);
    assert_eq!(light_tbl.rows[0].kind, BoundTableRowKind::Header);
    assert_eq!(
        light_tbl.rows[0].cells[0].fill,
        Some(BoundFill::Solid(rgba(0x25, 0x63, 0xeb, 0xff)))
    );
    assert_eq!(
        light_tbl.borders.total_bottom,
        Some(BoundTableBorder::Double {
            weight: Pt::positive("w", 0.5).unwrap(),
            gap: Pt::non_negative("g", 1.25).unwrap(),
            color: rgba(0x11, 0x18, 0x27, 0xff),
        })
    );
    // Data row 0 (rows[1]): unstriped -> baseFill (#ffffff), empty link omitted, static page tokens coalesced.
    assert_eq!(
        light_tbl.rows[1].cells[0].fill,
        Some(BoundFill::Solid(rgba(0xff, 0xff, 0xff, 0xff)))
    );
    assert_eq!(light_tbl.rows[1].cells[0].runs.len(), 1);
    assert_eq!(light_tbl.rows[1].cells[0].runs[0].text, "P1/2");
    assert!(light_tbl.rows[1].cells[0].links.is_empty());
    // Data row 0 cell 1: distinct external + internal links with resolved pageRef "A-1".
    assert_eq!(light_tbl.rows[1].cells[1].runs.len(), 2);
    assert_eq!(light_tbl.rows[1].cells[1].runs[0].text, "Ext");
    assert_eq!(light_tbl.rows[1].cells[1].runs[0].link_index, Some(0));
    assert_eq!(light_tbl.rows[1].cells[1].runs[1].text, "A-1");
    assert_eq!(light_tbl.rows[1].cells[1].runs[1].link_index, Some(1));
    assert_eq!(
        light_tbl.rows[1].cells[1].links,
        vec![
            ValidatedLinkTarget::External("https://example.com".to_owned()),
            ValidatedLinkTarget::InternalPage {
                target_id: PageId::new_unchecked("appendix".to_owned()),
                target_page_index: 1,
            },
        ]
    );
    // Data row 1 (rows[2]): striped -> lightOnly (#e5e7eb).
    assert_eq!(
        light_tbl.rows[2].cells[0].fill,
        Some(BoundFill::Solid(rgba(0xe5, 0xe7, 0xeb, 0xff)))
    );
    // Section (rows[3]) resets parity -> data row after section (rows[4]) is unstriped (#ffffff).
    assert_eq!(
        light_tbl.rows[3].cells[0].fill,
        Some(BoundFill::Solid(rgba(0xd1, 0xd5, 0xdb, 0xff)))
    );
    assert_eq!(
        light_tbl.rows[4].cells[0].fill,
        Some(BoundFill::Solid(rgba(0xff, 0xff, 0xff, 0xff)))
    );
    // Total row (rows[5]) uses totalTextStyle ("bodyDefaultStrong", tnum: true) and totalFill.
    assert!(light_tbl.rows[5].cells[0].base_style.tnum);
    assert_eq!(
        light_tbl.rows[5].cells[0].fill,
        Some(BoundFill::Solid(rgba(0x6b, 0x72, 0x80, 0xff)))
    );

    // Scoped dark table inside box (NodeId 3): resolves dark theme colors, font stack, and internal link.
    let BoundNode::Table(dark_tbl) = &bound_a.node(NodeId::new(3)).unwrap().kind else {
        panic!("expected BoundNode::Table at node 3");
    };
    assert_eq!(
        dark_tbl.rows[0].cells[0].fill,
        Some(BoundFill::Solid(rgba(0x0f, 0x17, 0x2a, 0xff)))
    );
    assert_eq!(
        dark_tbl.rows[0].cells[0].base_style.color,
        rgba(0xf8, 0xfa, 0xfc, 0xff)
    );
    assert!(dark_tbl.rows[0].cells[0].base_style.tnum);
    assert_eq!(
        dark_tbl.borders.top_rule,
        Some(BoundTableBorder::Dashed {
            weight: Pt::positive("w", 0.75).unwrap(),
            color: rgba(0x22, 0xc5, 0x5e, 0xff),
        })
    );
    assert_eq!(dark_tbl.rows[0].cells[0].runs[1].text, "A-1");
    assert_eq!(dark_tbl.rows[0].cells[0].links.len(), 1);

    // Page 1 root table (NodeId 4): resolves pageNumber override "A-1" and backward pageRef "1".
    let BoundNode::Table(page1_tbl) = &bound_a.node(NodeId::new(4)).unwrap().kind else {
        panic!("expected BoundNode::Table at node 4");
    };
    assert_eq!(page1_tbl.rows[0].cells[0].runs[0].text, "App A-1 <- 1");
    assert!(page1_tbl.rows[0].cells[0].links.is_empty());
}

#[test]
fn s20_scenario_3_pass2_scoped_chart_theme_and_color_override_binding() {
    use crate::charts::ChartRenderSpec;
    use std::sync::Arc;

    let fonts = default_latin_fonts();
    let mut doc = two_theme_base_doc(json!([
        {
            "type": "page",
            "id": "charts",
            "root": {
                "type": "stack",
                "gap": 12.0,
                "children": [
                    {
                        "node": {
                            "type": "chart",
                            "label": "light-chart",
                            "spec": {
                                "type": "timelineBars",
                                "categories": ["FY23", "FY24E"],
                                "values": [100.0, 130.0],
                                "forecastStart": 1
                            }
                        }
                    },
                    {
                        "node": {
                            "type": "box",
                            "theme": "dark",
                            "child": {
                                "type": "chart",
                                "label": "dark-chart",
                                "spec": {
                                    "type": "timelineBars",
                                    "categories": ["FY23", "FY24E"],
                                    "values": [100.0, 130.0],
                                    "forecastStart": 1,
                                    "actualColor": "darkOnly",
                                    "forecastColor": "#38bdf8cc",
                                    "legendLoc": "upperLeft"
                                }
                            }
                        }
                    }
                ]
            }
        }
    ]));

    doc["themes"]["light"]["chart"] = json!({
        "fontRole": "sans",
        "series": ["accent", "#10b981"],
        "actualColor": "accent",
        "forecastColor": "#93c5fd",
        "positiveColor": "#166534",
        "negativeColor": "#991b1b",
        "mutedBarColor": "#a1a1a1",
        "axisColor": "border",
        "gridColor": "lightOnly",
        "labelColor": "ink",
        "mutedLabelColor": "muted",
        "forecastZoneFill": "#f1f5f9b4",
        "legendCardFill": "#ffffffeb",
        "legendCardBorder": "border",
        "calloutFill": "bg",
        "referenceLineColor": "muted",
        "markerHaloColor": "bg",
        "compactThresholds": { "narrowWidth": 300.0, "shortHeight": 190.0 },
        "minPlotSize": { "width": 80.0, "height": 50.0 },
        "typography": {
            "regular": { "tickSize": 8.5, "axisLabelSize": 9.0, "valueSize": 8.5, "legendSize": 8.5 },
            "compact": { "tickSize": 7.0, "axisLabelSize": 7.5, "valueSize": 7.0, "legendSize": 7.0 }
        }
    });
    doc["themes"]["dark"]["chart"] = json!({
        "fontRole": "mono",
        "series": ["darkOnly", "#fbbf24"],
        "actualColor": "ink",
        "forecastColor": "darkOnly",
        "positiveColor": "#4ade80",
        "negativeColor": "#f87171",
        "mutedBarColor": "#737373",
        "axisColor": "border",
        "gridColor": "border",
        "labelColor": "ink",
        "mutedLabelColor": "#94a3b8",
        "forecastZoneFill": "#1e293b99",
        "legendCardFill": "#0f172ae6",
        "legendCardBorder": "border",
        "calloutFill": "bg",
        "referenceLineColor": "#94a3b8",
        "markerHaloColor": "bg",
        "compactThresholds": { "narrowWidth": 280.0, "shortHeight": 170.0 },
        "minPlotSize": { "width": 70.0, "height": 45.0 },
        "typography": {
            "regular": { "tickSize": 8.0, "axisLabelSize": 8.5, "valueSize": 8.0, "legendSize": 8.0 },
            "compact": { "tickSize": 6.5, "axisLabelSize": 7.0, "valueSize": 6.5, "legendSize": 6.5 }
        }
    });

    let bound_a = bind_value(&doc, &fonts).unwrap();
    let bound_b = bind_value(&doc, &fonts).unwrap();
    assert_eq!(bound_a, bound_b);

    let light_theme_chart = bound_a.themes["light"]
        .chart
        .as_ref()
        .expect("light BoundTheme.chart");
    let dark_theme_chart = bound_a.themes["dark"]
        .chart
        .as_ref()
        .expect("dark BoundTheme.chart");

    // NodeIds: 0=stack, 1=light-chart, 2=dark-box, 3=dark-chart.
    let BoundNode::Chart(light_chart) = &bound_a.node(NodeId::new(1)).unwrap().kind else {
        panic!("expected BoundNode::Chart at node 1");
    };
    assert!(Arc::ptr_eq(&light_chart.theme, light_theme_chart));
    assert_eq!(
        light_chart.theme.font_families,
        vec!["Instrument Sans".to_owned()]
    );
    assert_eq!(light_chart.theme.actual_color, rgba(0x25, 0x63, 0xeb, 0xff));
    assert_eq!(light_chart.theme.label_color, rgba(0x11, 0x18, 0x27, 0xff));
    let ChartRenderSpec::TimelineBars(ref light_tb) = light_chart.spec else {
        panic!("expected ChartRenderSpec::TimelineBars");
    };
    assert_eq!(light_tb.actual_color, None);
    assert_eq!(light_tb.forecast_color, None);

    let BoundNode::Chart(dark_chart) = &bound_a.node(NodeId::new(3)).unwrap().kind else {
        panic!("expected BoundNode::Chart at node 3");
    };
    assert!(Arc::ptr_eq(&dark_chart.theme, dark_theme_chart));
    assert_eq!(
        dark_chart.theme.font_families,
        vec!["IBM Plex Mono".to_owned()]
    );
    assert_eq!(dark_chart.theme.label_color, rgba(0xf8, 0xfa, 0xfc, 0xff));
    assert_eq!(dark_chart.theme.callout_fill, rgba(0x0f, 0x17, 0x2a, 0xff));
    assert_eq!(dark_chart.theme.min_plot_size.width, pt(70.0));
    let ChartRenderSpec::TimelineBars(ref dark_tb) = dark_chart.spec else {
        panic!("expected ChartRenderSpec::TimelineBars");
    };
    // `actualColor: "darkOnly"` resolves against `dark.colors["darkOnly"]` (#22c55e in two_theme_base_doc),
    // `forecastColor: "#38bdf8cc"` resolves to concrete RGBA with alpha 0xcc.
    assert_eq!(dark_tb.actual_color, Some(rgba(0x22, 0xc5, 0x5e, 0xff)));
    assert_eq!(dark_tb.forecast_color, Some(rgba(0x38, 0xbd, 0xf8, 0xcc)));
    assert_eq!(
        dark_tb.legend_loc,
        Some(crate::spec::ChartLegendLoc::UpperLeft)
    );
}

#[test]
fn s21_scenario_2_pass2_scoped_multi_scenario_lines_and_marks_color_binding() {
    use crate::charts::{ChartMark, ChartRenderSpec};
    use std::sync::Arc;

    let fonts = default_latin_fonts();
    let mut doc = two_theme_base_doc(json!([
        {
            "type": "page",
            "id": "scenarios",
            "root": {
                "type": "stack",
                "gap": 12.0,
                "children": [
                    {
                        "node": {
                            "type": "chart",
                            "label": "light-lines",
                            "spec": {
                                "type": "multiScenarioLines",
                                "categories": ["FY23", "FY24", "FY25E"],
                                "series": [
                                    {
                                        "name": "Base",
                                        "values": [100.0, 110.0, 120.0],
                                        "color": "accent"
                                    },
                                    {
                                        "name": "Bear",
                                        "values": [100.0, 98.0, 95.0]
                                    }
                                ],
                                "marks": [
                                    {
                                        "type": "referenceLine",
                                        "value": 105.0,
                                        "label": "Target",
                                        "color": "lightOnly"
                                    },
                                    {
                                        "type": "callout",
                                        "categoryIndex": 2,
                                        "value": 120.0,
                                        "text": "Peak"
                                    }
                                ]
                            }
                        }
                    },
                    {
                        "node": {
                            "type": "box",
                            "theme": "dark",
                            "child": {
                                "type": "chart",
                                "label": "dark-lines",
                                "spec": {
                                    "type": "multiScenarioLines",
                                    "categories": ["FY23", "FY24", "FY25E"],
                                    "series": [
                                        {
                                            "name": "Bull",
                                            "values": [null, 110.0, 140.0],
                                            "color": "darkOnly",
                                            "lineStyle": "dashed",
                                            "marker": "diamond"
                                        }
                                    ],
                                    "marks": [
                                        {
                                            "type": "referenceLine",
                                            "value": 125.0
                                        },
                                        {
                                            "type": "callout",
                                            "categoryIndex": 2,
                                            "value": 140.0,
                                            "text": "Upside",
                                            "color": "#f59e0bcc"
                                        }
                                    ]
                                }
                            }
                        }
                    }
                ]
            }
        }
    ]));

    doc["themes"]["light"]["chart"] = json!({
        "fontRole": "sans",
        "series": ["accent", "#10b981"],
        "actualColor": "accent",
        "forecastColor": "#93c5fd",
        "positiveColor": "#166534",
        "negativeColor": "#991b1b",
        "mutedBarColor": "#a1a1a1",
        "axisColor": "border",
        "gridColor": "lightOnly",
        "labelColor": "ink",
        "mutedLabelColor": "muted",
        "forecastZoneFill": "#f1f5f9b4",
        "legendCardFill": "#ffffffeb",
        "legendCardBorder": "border",
        "calloutFill": "bg",
        "referenceLineColor": "muted",
        "markerHaloColor": "bg",
        "compactThresholds": { "narrowWidth": 300.0, "shortHeight": 190.0 },
        "minPlotSize": { "width": 80.0, "height": 50.0 },
        "typography": {
            "regular": { "tickSize": 8.5, "axisLabelSize": 9.0, "valueSize": 8.5, "legendSize": 8.5 },
            "compact": { "tickSize": 7.0, "axisLabelSize": 7.5, "valueSize": 7.0, "legendSize": 7.0 }
        }
    });
    doc["themes"]["dark"]["chart"] = json!({
        "fontRole": "mono",
        "series": ["darkOnly", "#fbbf24"],
        "actualColor": "ink",
        "forecastColor": "darkOnly",
        "positiveColor": "#4ade80",
        "negativeColor": "#f87171",
        "mutedBarColor": "#737373",
        "axisColor": "border",
        "gridColor": "border",
        "labelColor": "ink",
        "mutedLabelColor": "#94a3b8",
        "forecastZoneFill": "#1e293b99",
        "legendCardFill": "#0f172ae6",
        "legendCardBorder": "border",
        "calloutFill": "bg",
        "referenceLineColor": "#94a3b8",
        "markerHaloColor": "bg",
        "compactThresholds": { "narrowWidth": 280.0, "shortHeight": 170.0 },
        "minPlotSize": { "width": 70.0, "height": 45.0 },
        "typography": {
            "regular": { "tickSize": 8.0, "axisLabelSize": 8.5, "valueSize": 8.0, "legendSize": 8.0 },
            "compact": { "tickSize": 6.5, "axisLabelSize": 7.0, "valueSize": 6.5, "legendSize": 6.5 }
        }
    });

    let bound_a = bind_value(&doc, &fonts).unwrap();
    let bound_b = bind_value(&doc, &fonts).unwrap();
    assert_eq!(bound_a, bound_b);

    let light_theme_chart = bound_a.themes["light"].chart.as_ref().unwrap();
    let dark_theme_chart = bound_a.themes["dark"].chart.as_ref().unwrap();

    // Node 1: light-lines.
    let BoundNode::Chart(light_chart) = &bound_a.node(NodeId::new(1)).unwrap().kind else {
        panic!("expected BoundNode::Chart at node 1");
    };
    assert!(Arc::ptr_eq(&light_chart.theme, light_theme_chart));
    assert_eq!(light_chart.spec.preset_name(), "multiScenarioLines");
    let ChartRenderSpec::MultiScenarioLines(ref light_msl) = light_chart.spec else {
        panic!("expected MultiScenarioLines");
    };
    assert_eq!(
        light_msl.series[0].color,
        Some(rgba(0x25, 0x63, 0xeb, 0xff))
    );
    assert_eq!(light_msl.series[1].color, None);
    let ChartMark::ReferenceLine(ref l_rl) = light_msl.marks[0] else {
        panic!("expected ReferenceLine");
    };
    assert_eq!(l_rl.color, Some(rgba(0xe5, 0xe7, 0xeb, 0xff)));
    let ChartMark::Callout(ref l_co) = light_msl.marks[1] else {
        panic!("expected Callout");
    };
    assert_eq!(l_co.color, None);

    // Node 3: dark-lines inside dark box.
    let BoundNode::Chart(dark_chart) = &bound_a.node(NodeId::new(3)).unwrap().kind else {
        panic!("expected BoundNode::Chart at node 3");
    };
    assert!(Arc::ptr_eq(&dark_chart.theme, dark_theme_chart));
    assert_eq!(dark_chart.spec.preset_name(), "multiScenarioLines");
    let ChartRenderSpec::MultiScenarioLines(ref dark_msl) = dark_chart.spec else {
        panic!("expected MultiScenarioLines");
    };
    assert_eq!(dark_msl.series[0].color, Some(rgba(0x22, 0xc5, 0x5e, 0xff)));
    let ChartMark::ReferenceLine(ref d_rl) = dark_msl.marks[0] else {
        panic!("expected ReferenceLine");
    };
    assert_eq!(d_rl.color, None);
    let ChartMark::Callout(ref d_co) = dark_msl.marks[1] else {
        panic!("expected Callout");
    };
    assert_eq!(d_co.color, Some(rgba(0xf5, 0x9e, 0x0b, 0xcc)));
}

#[test]
fn span_text_style_cascades_inline_axes_and_lexical_context_while_preserving_leading() {
    let fonts = default_latin_fonts();
    let mut doc = two_theme_base_doc(json!([
        {
            "type": "page",
            "root": {
                "type": "stack",
                "children": [
                    {
                        "node": {
                            "type": "text",
                            "textStyle": "body",
                            "runs": [
                                { "type": "text", "text": "before " },
                                {
                                    "type": "emph",
                                    "runs": [{
                                        "type": "span",
                                        "style": { "textStyle": "badge" },
                                        "runs": [
                                            { "type": "text", "text": "base " },
                                            { "type": "strong", "runs": [{ "type": "text", "text": "bold " }] },
                                            {
                                                "type": "link",
                                                "href": "https://example.com/badge",
                                                "runs": [{ "type": "text", "text": "href" }]
                                            }
                                        ]
                                    }]
                                },
                                {
                                    "type": "span",
                                    "style": { "textStyle": "badge", "color": "accent", "size": 12.0 },
                                    "runs": [
                                        { "type": "text", "text": " override " },
                                        {
                                            "type": "span",
                                            "style": { "italic": true },
                                            "runs": [{
                                                "type": "strong",
                                                "runs": [{ "type": "text", "text": "nestedBold" }]
                                            }]
                                        }
                                    ]
                                },
                                {
                                    "type": "sup",
                                    "runs": [{
                                        "type": "link",
                                        "href": "https://example.com/outer",
                                        "runs": [{
                                            "type": "span",
                                            "style": { "textStyle": "badge" },
                                            "runs": [{ "type": "text", "text": "supLink" }]
                                        }]
                                    }]
                                },
                                { "type": "strong", "runs": [{ "type": "text", "text": " after" }] }
                            ]
                        }
                    },
                    {
                        "node": {
                            "type": "box",
                            "theme": "dark",
                            "child": {
                                "type": "text",
                                "textStyle": "body",
                                "runs": [{
                                    "type": "span",
                                    "style": { "textStyle": "badge" },
                                    "runs": [{ "type": "text", "text": "darkBadge" }]
                                }]
                            }
                        }
                    }
                ]
            }
        }
    ]));
    doc["themes"]["light"]["textStyles"]["badge"] = json!({
        "fontRole": "mono",
        "size": 8.5,
        "weight": 600,
        "italic": false,
        "leading": 30.0,
        "letterSpacing": 0.4,
        "color": "muted",
        "strongColor": "lightOnly",
        "linkColor": "ink",
        "linkUnderline": false,
        "tnum": true
    });
    doc["themes"]["dark"]["textStyles"]["badge"] = json!({
        "fontRole": "mono",
        "size": 13.0,
        "weight": 700,
        "italic": true,
        "leading": 24.0,
        "letterSpacing": -0.2,
        "color": "darkOnly",
        "tnum": true
    });

    let bound = bind_value(&doc, &fonts).unwrap();
    let BoundNode::Text(light_text) = &bound.node(NodeId::new(1)).unwrap().kind else {
        panic!("expected BoundNode::Text at node 1");
    };
    // Paragraph leading stays on outer `body` (14pt), ignoring `badge.leading` (30pt).
    assert_eq!(light_text.leading, pt(14.0));
    assert_eq!(light_text.runs.len(), 8);

    let sans_stack = light_text.runs[0].style.font_stack;
    let mono_stack = light_text.runs[1].style.font_stack;
    assert_ne!(sans_stack, mono_stack);

    // Run 1: `badge` resets italic=false despite outer `emph`, applying all 7 inline axes.
    assert_eq!(light_text.runs[1].text, "base ");
    assert_eq!(light_text.runs[1].style.size, pt(8.5));
    assert_eq!(light_text.runs[1].style.weight, 600);
    assert!(!light_text.runs[1].style.italic);
    assert_eq!(light_text.runs[1].style.letter_spacing, pt(0.4));
    assert_eq!(light_text.runs[1].style.color, rgba(0x6b, 0x72, 0x80, 0xff));
    assert!(light_text.runs[1].style.tnum);
    assert!(!light_text.runs[1].style.underline);
    assert!(!light_text.runs[1].style.superscript);

    // Run 2: nested `strong` uses `badge`'s lexical context (no strongWeight -> max(600, 700)=700,
    // strongColor=lightOnly instead of outer `body`'s strongWeight=600 / strongColor=strong).
    assert_eq!(light_text.runs[2].text, "bold ");
    assert_eq!(light_text.runs[2].style.weight, 700);
    assert_eq!(light_text.runs[2].style.color, rgba(0xe5, 0xe7, 0xeb, 0xff));

    // Run 3: nested `link` uses `badge`'s linkColor=ink and linkUnderline=false (not `body`'s).
    assert_eq!(light_text.runs[3].text, "href");
    assert_eq!(light_text.runs[3].style.color, rgba(0x11, 0x18, 0x27, 0xff));
    assert!(!light_text.runs[3].style.underline);

    // Run 4: explicit sibling overrides (`color`, `size`) beat `badge` while keeping its other axes.
    assert_eq!(light_text.runs[4].text, " override ");
    assert_eq!(light_text.runs[4].style.font_stack, mono_stack);
    assert_eq!(light_text.runs[4].style.size, pt(12.0));
    assert_eq!(light_text.runs[4].style.weight, 600);
    assert_eq!(light_text.runs[4].style.color, rgba(0x25, 0x63, 0xeb, 0xff));
    assert!(light_text.runs[4].style.tnum);

    // Run 5: inner textStyle-less `span` preserves enclosing `badge` lexical `strong` context.
    assert_eq!(light_text.runs[5].text, "nestedBold");
    assert_eq!(light_text.runs[5].style.font_stack, mono_stack);
    assert_eq!(light_text.runs[5].style.size, pt(12.0));
    assert!(light_text.runs[5].style.italic);
    assert_eq!(light_text.runs[5].style.weight, 700);
    assert_eq!(light_text.runs[5].style.color, rgba(0xe5, 0xe7, 0xeb, 0xff));
    assert!(light_text.runs[5].style.tnum);

    // Run 6: outer `sup`, `link` underline, and link target stay preserved across `span({ textStyle })`,
    // while `badge.color` (`muted`) overrides outer `linkColor` (`accent`).
    assert_eq!(light_text.runs[6].text, "supLink");
    assert!(light_text.runs[6].style.superscript);
    assert!(light_text.runs[6].style.underline);
    assert_eq!(light_text.runs[6].style.size, pt(8.5));
    assert_eq!(light_text.runs[6].style.color, rgba(0x6b, 0x72, 0x80, 0xff));
    assert_eq!(light_text.runs[6].link_index, Some(1));

    // Run 7: trailing sibling `strong` reverts to enclosing `body` context (weight=600, strong color).
    assert_eq!(light_text.runs[7].text, " after");
    assert_eq!(light_text.runs[7].style.font_stack, sans_stack);
    assert_eq!(light_text.runs[7].style.weight, 600);
    assert_eq!(light_text.runs[7].style.color, rgba(0x00, 0x00, 0x00, 0xff));

    // Dark-scoped box resolves `badge` against `dark` theme.
    let BoundNode::Text(dark_text) = &bound.node(NodeId::new(3)).unwrap().kind else {
        panic!("expected BoundNode::Text at node 3");
    };
    assert_eq!(dark_text.leading, pt(15.0));
    assert_eq!(dark_text.runs[0].text, "darkBadge");
    assert_eq!(dark_text.runs[0].style.size, pt(13.0));
    assert_eq!(dark_text.runs[0].style.weight, 700);
    assert!(dark_text.runs[0].style.italic);
    assert_eq!(dark_text.runs[0].style.color, rgba(0x22, 0xc5, 0x5e, 0xff));
}

#[test]
fn parent_links_and_nearest_ancestor_label_handle_all_containers_and_cycles() {
    let fonts = default_latin_fonts();
    let doc = two_theme_base_doc(json!([
        {
            "type": "page",
            "root": {
                "type": "box",
                "label": "outer",
                "child": {
                    "type": "stack",
                    "children": [
                        {
                            "node": {
                                "type": "row",
                                "label": "row-lbl",
                                "children": [
                                    { "node": { "type": "box", "label": "self-lbl" } },
                                    { "node": { "type": "box" } }
                                ]
                            }
                        },
                        {
                            "node": {
                                "type": "grid",
                                "columns": [{ "type": "fr", "weight": 1.0 }],
                                "children": [
                                    { "col": 0, "row": 0, "node": { "type": "box" } }
                                ]
                            }
                        },
                        {
                            "node": {
                                "type": "grid",
                                "columns": [{ "type": "fr", "weight": 1.0 }],
                                "children": [
                                    { "node": { "type": "box" } }
                                ]
                            }
                        },
                        {
                            "node": {
                                "type": "layer",
                                "label": "layer-lbl",
                                "children": [
                                    {
                                        "inset": { "top": 0.0, "right": 0.0, "bottom": 0.0, "left": 0.0 },
                                        "node": { "type": "box" }
                                    }
                                ]
                            }
                        }
                    ]
                }
            }
        }
    ]));

    let mut bound = bind_value(&doc, &fonts).unwrap();
    let by_path = |b: &crate::compiler::bind::BoundDocument, path: &str| {
        b.nodes()
            .iter()
            .find(|n| n.ast_path == path)
            .unwrap_or_else(|| panic!("missing node at {path}"))
            .id
    };

    let root_id = by_path(&bound, "pages[0].root");
    let stack_id = by_path(&bound, "pages[0].root.child");
    let row_id = by_path(&bound, "pages[0].root.child.children[0].node");
    let self_box_id = by_path(
        &bound,
        "pages[0].root.child.children[0].node.children[0].node",
    );
    let anon_row_box_id = by_path(
        &bound,
        "pages[0].root.child.children[0].node.children[1].node",
    );
    let pinned_grid_child_id = by_path(
        &bound,
        "pages[0].root.child.children[1].node.children[0].node",
    );
    let auto_grid_child_id = by_path(
        &bound,
        "pages[0].root.child.children[2].node.children[0].node",
    );
    let layer_child_id = by_path(
        &bound,
        "pages[0].root.child.children[3].node.children[0].node",
    );

    assert_eq!(bound.node(root_id).unwrap().parent, None);
    assert_eq!(bound.nearest_ancestor_label(root_id), None);
    assert_eq!(bound.node(stack_id).unwrap().parent, Some(root_id));
    assert_eq!(bound.nearest_ancestor_label(stack_id), Some("outer"));
    assert_eq!(bound.nearest_ancestor_label(row_id), Some("outer"));
    // Excludes self label, walks upward to enclosing row.
    assert_eq!(bound.nearest_ancestor_label(self_box_id), Some("row-lbl"));
    assert_eq!(
        bound.nearest_ancestor_label(anon_row_box_id),
        Some("row-lbl")
    );
    assert_eq!(
        bound.nearest_ancestor_label(pinned_grid_child_id),
        Some("outer")
    );
    assert_eq!(
        bound.nearest_ancestor_label(auto_grid_child_id),
        Some("outer")
    );
    assert_eq!(
        bound.nearest_ancestor_label(layer_child_id),
        Some("layer-lbl")
    );

    // Cycle guard terminates on labeled cycles (`a -> b -> a` and `a -> a` without returning `a`'s
    // own label), unlabeled 2-node cycles, and unlabeled self-loops.
    bound.nodes_mut()[root_id.as_usize()].parent = Some(stack_id);
    assert_eq!(bound.nearest_ancestor_label(root_id), None);
    bound.nodes_mut()[root_id.as_usize()].parent = Some(root_id);
    assert_eq!(bound.nearest_ancestor_label(root_id), None);
    bound.nodes_mut()[root_id.as_usize()].label = None;
    bound.nodes_mut()[root_id.as_usize()].parent = Some(stack_id);
    assert_eq!(bound.nearest_ancestor_label(stack_id), None);
    bound.nodes_mut()[root_id.as_usize()].parent = Some(root_id);
    assert_eq!(bound.nearest_ancestor_label(stack_id), None);
}

#[test]
fn stacked_timeline_bars_pass2_hydrates_scoped_theme_colors_and_marks() {
    use crate::charts::{ChartMark, ChartRenderSpec};
    use std::sync::Arc;

    let fonts = default_latin_fonts();
    let mut doc = two_theme_base_doc(json!([
        {
            "type": "page",
            "root": {
                "type": "stack",
                "children": [
                    {
                        "node": {
                            "type": "chart",
                            "label": "light-stacked",
                            "spec": {
                                "type": "stackedTimelineBars",
                                "categories": ["Q1", "Q2"],
                                "series": [
                                    { "name": "Core", "values": [40.0, 50.0], "color": "accent" },
                                    { "name": "Cloud", "values": [20.0, 30.0] }
                                ],
                                "marks": [
                                    { "type": "referenceLine", "value": 90.0, "color": "lightOnly" },
                                    { "type": "callout", "categoryIndex": 1, "value": 80.0, "text": "Peak" }
                                ]
                            }
                        }
                    },
                    {
                        "node": {
                            "type": "box",
                            "theme": "dark",
                            "child": {
                                "type": "chart",
                                "label": "dark-stacked",
                                "spec": {
                                    "type": "stackedTimelineBars",
                                    "categories": ["Q1", "Q2"],
                                    "series": [
                                        { "name": "Core", "values": [30.0, 40.0], "color": "darkOnly" },
                                        { "name": "Cloud", "values": [10.0, 15.0], "color": "#f59e0bcc" }
                                    ],
                                    "showTotals": false,
                                    "marks": [
                                        { "type": "callout", "categoryIndex": 0, "value": 40.0, "text": "Base", "color": "#22c55e" }
                                    ]
                                }
                            }
                        }
                    }
                ]
            }
        }
    ]));

    let chart_theme = json!({
        "fontRole": "sans",
        "series": ["ink", "#10b981"],
        "actualColor": "ink",
        "forecastColor": "#93c5fd",
        "positiveColor": "#166534",
        "negativeColor": "#991b1b",
        "mutedBarColor": "#a1a1a1",
        "axisColor": "border",
        "gridColor": "border",
        "labelColor": "ink",
        "mutedLabelColor": "#94a3b8",
        "forecastZoneFill": "#f1f5f9b4",
        "legendCardFill": "#ffffffeb",
        "legendCardBorder": "border",
        "calloutFill": "bg",
        "referenceLineColor": "#94a3b8",
        "markerHaloColor": "bg",
        "compactThresholds": { "narrowWidth": 280.0, "shortHeight": 180.0 },
        "minPlotSize": { "width": 70.0, "height": 45.0 },
        "typography": {
            "regular": { "tickSize": 8.0, "axisLabelSize": 8.5, "valueSize": 8.0, "legendSize": 8.0 },
            "compact": { "tickSize": 6.5, "axisLabelSize": 7.0, "valueSize": 6.5, "legendSize": 6.5 }
        }
    });
    doc["themes"]["light"]["chart"] = chart_theme.clone();
    doc["themes"]["dark"]["chart"] = chart_theme;

    let bound_a = bind_value(&doc, &fonts).unwrap();
    let bound_b = bind_value(&doc, &fonts).unwrap();
    assert_eq!(bound_a, bound_b);

    let BoundNode::Chart(light_chart) = &bound_a.node(NodeId::new(1)).unwrap().kind else {
        panic!("expected BoundNode::Chart at node 1");
    };
    assert!(Arc::ptr_eq(
        &light_chart.theme,
        bound_a.themes["light"].chart.as_ref().unwrap()
    ));
    assert_eq!(light_chart.spec.preset_name(), "stackedTimelineBars");
    let ChartRenderSpec::StackedTimelineBars(ref l_stb) = light_chart.spec else {
        panic!("expected StackedTimelineBars");
    };
    assert!(l_stb.show_totals);
    assert_eq!(l_stb.series[0].color, Some(rgba(0x25, 0x63, 0xeb, 0xff)));
    assert_eq!(l_stb.series[1].color, None);
    let ChartMark::ReferenceLine(ref l_rl) = l_stb.marks[0] else {
        panic!("expected ReferenceLine");
    };
    assert_eq!(l_rl.color, Some(rgba(0xe5, 0xe7, 0xeb, 0xff)));

    let BoundNode::Chart(dark_chart) = &bound_a.node(NodeId::new(3)).unwrap().kind else {
        panic!("expected BoundNode::Chart at node 3");
    };
    assert!(Arc::ptr_eq(
        &dark_chart.theme,
        bound_a.themes["dark"].chart.as_ref().unwrap()
    ));
    let ChartRenderSpec::StackedTimelineBars(ref d_stb) = dark_chart.spec else {
        panic!("expected StackedTimelineBars");
    };
    assert!(!d_stb.show_totals);
    assert_eq!(d_stb.series[0].color, Some(rgba(0x22, 0xc5, 0x5e, 0xff)));
    assert_eq!(d_stb.series[1].color, Some(rgba(0xf5, 0x9e, 0x0b, 0xcc)));
    let ChartMark::Callout(ref d_co) = d_stb.marks[0] else {
        panic!("expected Callout");
    };
    assert_eq!(d_co.color, Some(rgba(0x22, 0xc5, 0x5e, 0xff)));
}

#[test]
fn grouped_bars_pass2_hydrates_scoped_theme_colors_and_marks() {
    use crate::charts::{ChartMark, ChartRenderSpec};
    use std::sync::Arc;

    let fonts = default_latin_fonts();
    let mut doc = two_theme_base_doc(json!([
        {
            "type": "page",
            "root": {
                "type": "stack",
                "children": [
                    {
                        "node": {
                            "type": "chart",
                            "label": "light-grouped",
                            "spec": {
                                "type": "groupedBars",
                                "categories": ["Q1", "Q2"],
                                "series": [
                                    { "name": "FY23", "values": [40.0, 50.0], "color": "accent" },
                                    { "name": "FY24", "values": [45.0, 58.0] }
                                ],
                                "marks": [
                                    { "type": "referenceLine", "value": 55.0, "color": "lightOnly" },
                                    { "type": "callout", "categoryIndex": 1, "value": 58.0, "text": "Peak" }
                                ]
                            }
                        }
                    },
                    {
                        "node": {
                            "type": "box",
                            "theme": "dark",
                            "child": {
                                "type": "chart",
                                "label": "dark-grouped",
                                "spec": {
                                    "type": "groupedBars",
                                    "categories": ["Q1", "Q2"],
                                    "series": [
                                        { "name": "FY23", "values": [30.0, 40.0], "color": "darkOnly" },
                                        { "name": "FY24", "values": [35.0, 48.0], "color": "#f59e0bcc" },
                                        { "name": "FY25", "values": [42.0, 52.0], "color": "#10b981" }
                                    ],
                                    "showValues": false,
                                    "marks": [
                                        { "type": "callout", "categoryIndex": 0, "value": 42.0, "text": "Base", "color": "darkOnly" }
                                    ]
                                }
                            }
                        }
                    }
                ]
            }
        }
    ]));

    let chart_theme = json!({
        "fontRole": "sans",
        "series": ["ink", "#10b981"],
        "actualColor": "ink",
        "forecastColor": "#93c5fd",
        "positiveColor": "#166534",
        "negativeColor": "#991b1b",
        "mutedBarColor": "#a1a1a1",
        "axisColor": "border",
        "gridColor": "border",
        "labelColor": "ink",
        "mutedLabelColor": "#94a3b8",
        "forecastZoneFill": "#f1f5f9b4",
        "legendCardFill": "#ffffffeb",
        "legendCardBorder": "border",
        "calloutFill": "bg",
        "referenceLineColor": "#94a3b8",
        "markerHaloColor": "bg",
        "compactThresholds": { "narrowWidth": 280.0, "shortHeight": 180.0 },
        "minPlotSize": { "width": 70.0, "height": 45.0 },
        "typography": {
            "regular": { "tickSize": 8.0, "axisLabelSize": 8.5, "valueSize": 8.0, "legendSize": 8.0 },
            "compact": { "tickSize": 6.5, "axisLabelSize": 7.0, "valueSize": 6.5, "legendSize": 6.5 }
        }
    });
    doc["themes"]["light"]["chart"] = chart_theme.clone();
    doc["themes"]["dark"]["chart"] = chart_theme;

    let bound_a = bind_value(&doc, &fonts).unwrap();
    let bound_b = bind_value(&doc, &fonts).unwrap();
    assert_eq!(bound_a, bound_b);

    let BoundNode::Chart(light_chart) = &bound_a.node(NodeId::new(1)).unwrap().kind else {
        panic!("expected BoundNode::Chart at node 1");
    };
    assert!(Arc::ptr_eq(
        &light_chart.theme,
        bound_a.themes["light"].chart.as_ref().unwrap()
    ));
    assert_eq!(light_chart.spec.preset_name(), "groupedBars");
    let ChartRenderSpec::GroupedBars(ref l_gb) = light_chart.spec else {
        panic!("expected GroupedBars");
    };
    assert!(l_gb.show_values);
    assert_eq!(l_gb.series[0].color, Some(rgba(0x25, 0x63, 0xeb, 0xff)));
    assert_eq!(l_gb.series[1].color, None);
    let ChartMark::ReferenceLine(ref l_rl) = l_gb.marks[0] else {
        panic!("expected ReferenceLine");
    };
    assert_eq!(l_rl.color, Some(rgba(0xe5, 0xe7, 0xeb, 0xff)));

    let BoundNode::Chart(dark_chart) = &bound_a.node(NodeId::new(3)).unwrap().kind else {
        panic!("expected BoundNode::Chart at node 3");
    };
    assert!(Arc::ptr_eq(
        &dark_chart.theme,
        bound_a.themes["dark"].chart.as_ref().unwrap()
    ));
    let ChartRenderSpec::GroupedBars(ref d_gb) = dark_chart.spec else {
        panic!("expected GroupedBars");
    };
    assert!(!d_gb.show_values);
    assert_eq!(d_gb.series[0].color, Some(rgba(0x22, 0xc5, 0x5e, 0xff)));
    assert_eq!(d_gb.series[1].color, Some(rgba(0xf5, 0x9e, 0x0b, 0xcc)));
    assert_eq!(d_gb.series[2].color, Some(rgba(0x10, 0xb9, 0x81, 0xff)));
    let ChartMark::Callout(ref d_co) = d_gb.marks[0] else {
        panic!("expected Callout");
    };
    assert_eq!(d_co.color, Some(rgba(0x22, 0xc5, 0x5e, 0xff)));
}

#[test]
fn c02_scenario_8_variance_bridge_lexical_theme_scoping_and_new_theme_slots() {
    use std::sync::Arc;

    use crate::charts::{ChartMark, ChartRenderSpec};

    let fonts = default_latin_fonts();
    let mut doc = two_theme_base_doc(json!([
        {
            "type": "page",
            "root": {
                "type": "stack",
                "children": [
                    {
                        "node": {
                            "type": "chart",
                            "label": "light-bridge",
                            "spec": {
                                "type": "varianceBridge",
                                "steps": [
                                    { "label": "FY25", "kind": "total", "value": 100.0 },
                                    { "label": "Vol", "kind": "delta", "value": 25.0 },
                                    { "label": "Mix", "kind": "delta", "value": -10.0 },
                                    { "label": "FY26", "kind": "total", "value": 115.0 }
                                ],
                                "totalColor": "accent",
                                "positiveColor": "lightOnly",
                                "marks": [
                                    { "type": "referenceLine", "value": 120.0, "color": "lightOnly" }
                                ]
                            }
                        }
                    },
                    {
                        "node": {
                            "type": "box",
                            "theme": "dark",
                            "child": {
                                "type": "chart",
                                "label": "dark-bridge",
                                "spec": {
                                    "type": "varianceBridge",
                                    "steps": [
                                        { "label": "FY25", "kind": "total", "value": 80.0 },
                                        { "label": "Drop", "kind": "delta", "value": -15.0 }
                                    ],
                                    "negativeColor": "darkOnly",
                                    "showValues": false,
                                    "legendLoc": "top",
                                    "marks": [
                                        { "type": "callout", "categoryIndex": 1, "value": 65.0, "text": "Dip", "color": "darkOnly" }
                                    ]
                                }
                            }
                        }
                    }
                ]
            }
        }
    ]));

    doc["themes"]["light"]["chart"] = json!({
        "fontRole": "sans",
        "series": ["ink"],
        "actualColor": "accent",
        "forecastColor": "#93c5fd",
        "positiveColor": "#166534",
        "negativeColor": "#991b1b",
        "mutedBarColor": "#a1a1a1",
        "axisColor": "border",
        "gridColor": "border",
        "labelColor": "ink",
        "mutedLabelColor": "#64748b",
        "forecastZoneFill": "#f1f5f9",
        "legendCardFill": "#ffffff",
        "legendCardBorder": "border",
        "calloutFill": "bg",
        "referenceLineColor": "#64748b",
        "markerHaloColor": "bg",
        "compactThresholds": { "narrowWidth": 280.0, "shortHeight": 180.0 },
        "minPlotSize": { "width": 70.0, "height": 45.0 },
        "typography": {
            "regular": { "tickSize": 8.0, "axisLabelSize": 8.5, "valueSize": 8.0, "legendSize": 8.0 },
            "compact": { "tickSize": 6.5, "axisLabelSize": 7.0, "valueSize": 6.5, "legendSize": 6.5 }
        }
    });
    doc["themes"]["dark"]["chart"] = json!({
        "fontRole": "sans",
        "series": ["ink"],
        "actualColor": "ink",
        "forecastColor": "darkOnly",
        "positiveColor": "darkOnly",
        "negativeColor": "#f87171",
        "mutedBarColor": "#737373",
        "axisColor": "border",
        "gridColor": "border",
        "labelColor": "ink",
        "mutedLabelColor": "#94a3b8",
        "forecastZoneFill": "#1e293b",
        "legendCardFill": "#0f172a",
        "legendCardBorder": "border",
        "calloutFill": "bg",
        "referenceLineColor": "#94a3b8",
        "markerHaloColor": "bg",
        "compactThresholds": { "narrowWidth": 280.0, "shortHeight": 180.0 },
        "minPlotSize": { "width": 70.0, "height": 45.0 },
        "typography": {
            "regular": { "tickSize": 8.0, "axisLabelSize": 8.5, "valueSize": 8.0, "legendSize": 8.0 },
            "compact": { "tickSize": 6.5, "axisLabelSize": 7.0, "valueSize": 6.5, "legendSize": 6.5 }
        }
    });

    let bound_a = bind_value(&doc, &fonts).unwrap();
    let bound_b = bind_value(&doc, &fonts).unwrap();
    assert_eq!(bound_a, bound_b);

    let BoundNode::Chart(light_chart) = &bound_a.node(NodeId::new(1)).unwrap().kind else {
        panic!("expected BoundNode::Chart at node 1");
    };
    assert_eq!(
        light_chart.theme.positive_color,
        rgba(0x16, 0x65, 0x34, 0xff)
    );
    assert_eq!(
        light_chart.theme.negative_color,
        rgba(0x99, 0x1b, 0x1b, 0xff)
    );
    assert_eq!(
        light_chart.theme.muted_bar_color,
        rgba(0xa1, 0xa1, 0xa1, 0xff)
    );
    assert_eq!(light_chart.spec.preset_name(), "varianceBridge");
    let ChartRenderSpec::VarianceBridge(ref l_vb) = light_chart.spec else {
        panic!("expected VarianceBridge");
    };
    assert!(l_vb.show_values);
    assert_eq!(l_vb.total_color, Some(rgba(0x25, 0x63, 0xeb, 0xff)));
    assert_eq!(l_vb.positive_color, Some(rgba(0xe5, 0xe7, 0xeb, 0xff)));
    assert_eq!(l_vb.negative_color, None);

    let BoundNode::Chart(dark_chart) = &bound_a.node(NodeId::new(3)).unwrap().kind else {
        panic!("expected BoundNode::Chart at node 3");
    };
    assert!(Arc::ptr_eq(
        &dark_chart.theme,
        bound_a.themes["dark"].chart.as_ref().unwrap()
    ));
    assert_eq!(
        dark_chart.theme.positive_color,
        rgba(0x22, 0xc5, 0x5e, 0xff)
    );
    assert_eq!(
        dark_chart.theme.negative_color,
        rgba(0xf8, 0x71, 0x71, 0xff)
    );
    assert_eq!(
        dark_chart.theme.muted_bar_color,
        rgba(0x73, 0x73, 0x73, 0xff)
    );
    let ChartRenderSpec::VarianceBridge(ref d_vb) = dark_chart.spec else {
        panic!("expected VarianceBridge");
    };
    assert!(!d_vb.show_values);
    assert_eq!(d_vb.negative_color, Some(rgba(0x22, 0xc5, 0x5e, 0xff)));
    let ChartMark::Callout(ref d_co) = d_vb.marks[0] else {
        panic!("expected Callout");
    };
    assert_eq!(d_co.color, Some(rgba(0x22, 0xc5, 0x5e, 0xff)));
}
