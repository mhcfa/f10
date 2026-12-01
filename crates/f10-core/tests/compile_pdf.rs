//! Public API integration tests for `f10_core::compile` and `CompiledDocument` (S06).

mod common;

use std::sync::Arc;
use std::thread;

use f10_core::{CompiledDocument, DiagnosticCode, ErrorCode, F10Error, FontSet, compile};
use f10_fonts::DEFAULT_LATIN_FONTS;
use serde_json::{Value, json};

use common::font_fixtures::{build_renamed_font, build_synthetic_cjk_font, pack_ttc};
use common::pdf_inspector::{
    ParsedLinkAnnot, ParsedLinkTarget, ParsedNamedDest, ParsedOutlineItem, ParsedPdf,
    ParsedXyzDest, StreamToken, extract_f32_array, extract_text_value, extract_usize,
    tokenize_content_stream,
};

fn default_latin_fonts() -> FontSet {
    let mut fonts = FontSet::new();
    for bundled in DEFAULT_LATIN_FONTS {
        if let Err(err) = fonts.register(bundled.bytes) {
            panic!(
                "failed to register bundled font {}: {err}",
                bundled.file_name
            );
        }
    }
    fonts
}

fn standard_themes() -> Value {
    json!({
        "light": {
            "colors": {
                "bg": "#ffffff",
                "surface": "#f3f4f6",
                "ink": "#111827",
                "accent": "#2563eb",
                "translucent": "#11223380",
                "clear": "#00000000"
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
                    "color": "ink",
                    "linkColor": "accent",
                    "linkUnderline": true
                },
                "heading": {
                    "fontRole": "sans",
                    "size": 16.0,
                    "weight": 700,
                    "leading": 20.0,
                    "color": "ink"
                }
            }
        }
    })
}

fn to_json(val: &Value) -> String {
    match serde_json::to_string(val) {
        Ok(s) => s,
        Err(err) => panic!("failed to serialize spec JSON: {err}"),
    }
}

// ---------------------------------------------------------------------------
// Public API integration tests
// ---------------------------------------------------------------------------

#[test]
fn multipage_mixed_orientation_determinism_metadata_page_labels_and_font_isolation() {
    let spec = json!({
        "metadata": {
            "title": "Annual Deck",
            "author": "f10 Author",
            "subject": "Executive Briefing",
            "keywords": ["finance", "deck"]
        },
        "defaultPageSize": { "width": 595.0, "height": 842.0 },
        "themes": standard_themes(),
        "defaultTheme": "light",
        "pages": [
            {
                "type": "page",
                "id": "cover",
                "size": { "width": 960.0, "height": 540.0 },
                "pageNumber": "A-1",
                "fill": {
                    "type": "linearGradient",
                    "start": { "x": 0.0, "y": 0.0 },
                    "end": { "x": 1.0, "y": 1.0 },
                    "stops": [
                        { "offset": 0.0, "color": "bg" },
                        { "offset": 1.0, "color": "surface" }
                    ]
                },
                "root": {
                    "type": "box",
                    "padding": { "top": 36.0, "right": 36.0, "bottom": 36.0, "left": 36.0 },
                    "child": {
                        "type": "text",
                        "textStyle": "heading",
                        "runs": [{ "type": "text", "text": "Executive Briefing" }]
                    }
                }
            },
            {
                "type": "page",
                "id": "content",
                "root": {
                    "type": "box",
                    "padding": { "top": 24.0, "right": 24.0, "bottom": 24.0, "left": 24.0 },
                    "child": {
                        "type": "text",
                        "textStyle": "body",
                        "runs": [
                            { "type": "text", "text": "Page " },
                            { "type": "pageNumber" },
                            { "type": "text", "text": " of " },
                            { "type": "totalPages" },
                            { "type": "text", "text": " (cover: " },
                            { "type": "pageRef", "targetId": "cover" },
                            { "type": "text", "text": ")" }
                        ]
                    }
                }
            },
            {
                "type": "page",
                "size": { "width": 320.0, "height": 240.0 },
                "fill": { "type": "solid", "color": "#00ff00" }
            }
        ]
    });
    let spec_json = to_json(&spec);

    let mut fonts = default_latin_fonts();
    let compiled = Arc::new(compile(&spec_json, &fonts).unwrap());
    assert!(compiled.diagnostics().is_empty());
    assert!(!compiled.has_errors());

    let pdf_initial = compiled.emit_pdf().unwrap();

    // Mutate caller's FontSet after compile: CompiledDocument snapshot stays isolated.
    fonts
        .register(build_renamed_font("Late Added", "LateAdded-Regular"))
        .unwrap();
    let pdf_after_mutation = compiled.emit_pdf().unwrap();
    assert_eq!(pdf_initial, pdf_after_mutation);

    // Concurrent Send + Sync emission from shared Arc<CompiledDocument>.
    let (pdf_t1, pdf_t2) = thread::scope(|scope| {
        let c1 = Arc::clone(&compiled);
        let c2 = Arc::clone(&compiled);
        let h1 = scope.spawn(move || c1.emit_pdf().unwrap());
        let h2 = scope.spawn(move || c2.emit_pdf().unwrap());
        (h1.join().unwrap(), h2.join().unwrap())
    });
    assert_eq!(pdf_initial, pdf_t1);
    assert_eq!(pdf_initial, pdf_t2);

    // Independent compile with fresh FontSet produces bit-for-bit identical bytes.
    let fresh_fonts = default_latin_fonts();
    let compiled_fresh: CompiledDocument = compile(&spec_json, &fresh_fonts).unwrap();
    assert_eq!(pdf_initial, compiled_fresh.emit_pdf().unwrap());

    // PDF structure, MediaBox, metadata (no volatile dates), and /PageLabels checks.
    assert!(pdf_initial.starts_with(b"%PDF-1.7"));
    assert!(pdf_initial.trim_ascii_end().ends_with(b"%%EOF"));

    let pdf = ParsedPdf::parse(&pdf_initial);
    let pages = pdf.page_ids();
    assert_eq!(pages.len(), 3);
    assert_eq!(pdf.page_media_box(pages[0]), [0.0, 0.0, 960.0, 540.0]);
    assert_eq!(pdf.page_media_box(pages[1]), [0.0, 0.0, 595.0, 842.0]);
    assert_eq!(pdf.page_media_box(pages[2]), [0.0, 0.0, 320.0, 240.0]);

    // Verify cover page 0 axial gradient canvas fill (/ShadingType 2, /Coords [0, 0, 960, 540])
    // paints before cover text (`f` precedes `BT`).
    let has_cover_gradient = pdf.objects.values().any(|obj| {
        if extract_usize(&obj.dict, "ShadingType") != Some(2) {
            return false;
        }
        let coords = extract_f32_array(&obj.dict, "Coords");
        coords.len() == 4
            && (coords[0] - 0.0).abs() < 0.01
            && (coords[1] - 0.0).abs() < 0.01
            && (coords[2] - 960.0).abs() < 0.01
            && (coords[3] - 540.0).abs() < 0.01
    });
    assert!(
        has_cover_gradient,
        "expected /ShadingType 2 axial shading with /Coords [0, 0, 960, 540] for cover page 0"
    );
    let page0_tokens = tokenize_content_stream(pdf.page_content_stream(pages[0]).as_bytes());
    let page0_fill = page0_tokens
        .iter()
        .position(|t| matches!(t, StreamToken::Op(op) if op == "f"))
        .expect("expected cover page 0 canvas fill `f`");
    let page0_bt = page0_tokens
        .iter()
        .position(|t| matches!(t, StreamToken::Op(op) if op == "BT"))
        .expect("expected cover page 0 text `BT`");
    assert!(
        page0_fill < page0_bt,
        "cover page 0 canvas fill must paint before cover text"
    );

    // Verify page 2 (`root: None`) solid canvas fill `#00ff00` emits `0 1 0 rg` + `f` with zero `BT`.
    let page2_tokens = tokenize_content_stream(pdf.page_content_stream(pages[2]).as_bytes());
    let page2_rg = page2_tokens
        .windows(4)
        .position(|w| {
            matches!(
                w,
                [
                    StreamToken::Number(r),
                    StreamToken::Number(g),
                    StreamToken::Number(b),
                    StreamToken::Op(op)
                ] if *r == 0.0 && (*g - 1.0).abs() < 0.001 && *b == 0.0 && op == "rg"
            )
        })
        .expect("expected solid green page fill `0 1 0 rg` on page 2");
    let page2_fill = page2_tokens
        .iter()
        .position(|t| matches!(t, StreamToken::Op(op) if op == "f"))
        .expect("expected solid page fill `f` on page 2");
    assert!(page2_rg < page2_fill);
    assert!(
        !page2_tokens
            .iter()
            .any(|t| matches!(t, StreamToken::Op(op) if op == "BT"))
    );

    let info = pdf.info_dict().unwrap();
    assert_eq!(
        extract_text_value(info, "Title").as_deref(),
        Some("Annual Deck")
    );
    assert_eq!(
        extract_text_value(info, "Author").as_deref(),
        Some("f10 Author")
    );
    assert_eq!(
        extract_text_value(info, "Subject").as_deref(),
        Some("Executive Briefing")
    );
    assert_eq!(
        extract_text_value(info, "Keywords").as_deref(),
        Some("finance, deck")
    );
    assert_eq!(extract_text_value(info, "Producer").as_deref(), Some("f10"));
    assert_eq!(extract_text_value(info, "Creator").as_deref(), Some("f10"));
    assert!(!info.contains("/CreationDate"));
    assert!(!info.contains("/ModDate"));

    let xmp = pdf.xmp_xml().unwrap();
    assert!(xmp.contains("Annual Deck"));
    assert!(xmp.contains("Executive Briefing"));
    assert!(xmp.contains("<pdf:Producer>f10</pdf:Producer>"));
    assert!(!xmp.contains("CreateDate"));
    assert!(!xmp.contains("ModifyDate"));

    assert_eq!(
        pdf.page_labels(),
        Some(vec![
            (0, "A-1".to_owned()),
            (1, "2".to_owned()),
            (2, "3".to_owned()),
        ])
    );

    let page1_text = pdf.extract_page_text(pages[1]);
    assert_eq!(page1_text, "Page 2 of 3 (cover: A-1)");
}

#[test]
fn rich_text_ligatures_superscripts_and_multiface_ttc_extraction() {
    let cjk = build_synthetic_cjk_font();
    let ttc = pack_ttc(&[DEFAULT_LATIN_FONTS[0].bytes, &cjk]);

    let mut fonts = FontSet::new();
    fonts.register(ttc).unwrap();
    for bundled in &DEFAULT_LATIN_FONTS[1..] {
        fonts.register(bundled.bytes).unwrap();
    }

    let spec = json!({
        "defaultPageSize": { "width": 420.0, "height": 300.0 },
        "themes": {
            "light": {
                "colors": { "ink": "#111827", "accent": "#2563eb" },
                "fonts": {
                    "sans": ["Instrument Sans", "Test CJK"],
                    "mono": ["IBM Plex Mono"]
                },
                "textStyles": {
                    "body": {
                        "fontRole": "sans",
                        "size": 10.5,
                        "weight": 400,
                        "leading": 14.0,
                        "color": "ink"
                    }
                }
            }
        },
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "id": "p1",
            "root": {
                "type": "box",
                "width": 240.0,
                "child": {
                    "type": "text",
                    "textStyle": "body",
                    "runs": [
                        { "type": "text", "text": "Efficient financial office " },
                        { "type": "strong", "runs": [{ "type": "text", "text": "strong " }] },
                        { "type": "emph", "runs": [{ "type": "text", "text": "emph" }] },
                        { "type": "sup", "runs": [{ "type": "text", "text": "3" }] },
                        { "type": "text", "text": " " },
                        {
                            "type": "span",
                            "style": { "fontRole": "mono", "tnum": true, "color": "accent" },
                            "runs": [{ "type": "text", "text": "9876.50" }]
                        },
                        { "type": "text", "text": " 中文测试" }
                    ]
                }
            }
        }]
    });

    let compiled = compile(&to_json(&spec), &fonts).unwrap();
    assert!(compiled.diagnostics().is_empty());
    let pdf_bytes = compiled.emit_pdf().unwrap();

    let pdf = ParsedPdf::parse(&pdf_bytes);
    let pages = pdf.page_ids();
    assert_eq!(pages.len(), 1);
    let extracted = pdf.extract_page_text(pages[0]);
    for expected in [
        "Efficient",
        "financial",
        "office",
        "strong",
        "emph",
        "3",
        "9876.50",
        "中文测试",
    ] {
        assert!(
            extracted.contains(expected),
            "expected `{extracted}` to contain `{expected}`"
        );
    }
    assert!(pdf.count_objects_with_name("Subtype", "Type0") >= 5);
}

#[test]
fn wrapped_external_links_emit_per_line_uri_annotations() {
    let fonts = default_latin_fonts();
    let page_h = 300.0_f32;
    let spec = json!({
        "defaultPageSize": { "width": 300.0, "height": page_h },
        "themes": standard_themes(),
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "root": {
                "type": "box",
                "width": 90.0,
                "child": {
                    "type": "text",
                    "textStyle": "body",
                    "runs": [
                        {
                            "type": "link",
                            "href": "https://example.com/guide",
                            "runs": [{ "type": "text", "text": "Comprehensive quarterly research guide" }]
                        },
                        { "type": "text", "text": " " },
                        {
                            "type": "link",
                            "href": "mailto:desk@example.com",
                            "runs": [{ "type": "text", "text": "contact desk" }]
                        }
                    ]
                }
            }
        }]
    });

    let compiled = compile(&to_json(&spec), &fonts).unwrap();
    assert!(compiled.diagnostics().is_empty());
    let pdf_bytes = compiled.emit_pdf().unwrap();

    let pdf = ParsedPdf::parse(&pdf_bytes);
    let annots = pdf.page_link_annotations(pdf.page_ids()[0]);
    let guide_annots: Vec<&ParsedLinkAnnot> = annots
        .iter()
        .filter(|a| a.target == ParsedLinkTarget::Uri("https://example.com/guide".to_owned()))
        .collect();
    assert!(
        guide_annots.len() >= 2,
        "wrapped https link must emit one /Annot per visible line, got {}",
        guide_annots.len()
    );
    // Subsequent wrapped lines descend downward in top-left layout space -> smaller PDF Y coords.
    for pair in guide_annots.windows(2) {
        assert!(pair[0].rect[2] > pair[0].rect[0]);
        assert!(pair[0].rect[3] > pair[0].rect[1]);
        assert!(
            pair[0].rect[1] > pair[1].rect[1],
            "wrapped link line 2 must sit below line 1 in PDF Y-up coordinates"
        );
    }
    assert!(
        annots
            .iter()
            .any(|a| a.target == ParsedLinkTarget::Uri("mailto:desk@example.com".to_owned())),
        "expected mailto link annotation"
    );
}

#[test]
fn surfaces_gradients_rounded_clip_opacity_and_rules_emit_deterministically() {
    let fonts = default_latin_fonts();
    let spec = json!({
        "defaultPageSize": { "width": 400.0, "height": 300.0 },
        "themes": standard_themes(),
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "root": {
                "type": "stack",
                "gap": 8.0,
                "children": [
                    {
                        "node": {
                            "type": "box",
                            "width": 140.0,
                            "height": 50.0,
                            "radius": 8.0,
                            "clip": true,
                            "opacity": 0.75,
                            "fill": {
                                "type": "linearGradient",
                                "start": { "x": 0.0, "y": 0.0 },
                                "end": { "x": 1.0, "y": 0.0 },
                                "stops": [
                                    { "offset": 0.0, "color": "clear" },
                                    { "offset": 1.0, "color": "accent" }
                                ]
                            },
                            "stroke": {
                                "top": { "weight": 2.0, "color": "ink", "style": "dashed" },
                                "right": { "weight": 2.0, "color": "ink", "style": "dashed" },
                                "bottom": { "weight": 2.0, "color": "ink", "style": "dashed" },
                                "left": { "weight": 2.0, "color": "ink", "style": "dashed" }
                            },
                            "child": {
                                "type": "box",
                                "width": 30.0,
                                "height": 20.0,
                                "fill": { "type": "solid", "color": "translucent" }
                            }
                        }
                    },
                    {
                        "node": {
                            "type": "rule",
                            "direction": "horizontal",
                            "weight": 1.0,
                            "color": "ink",
                            "style": "dotted"
                        }
                    }
                ]
            }
        }]
    });

    let spec_json = to_json(&spec);
    let pdf1 = compile(&spec_json, &fonts).unwrap().emit_pdf().unwrap();
    let pdf2 = compile(&spec_json, &fonts).unwrap().emit_pdf().unwrap();
    assert_eq!(pdf1, pdf2);

    let pdf = ParsedPdf::parse(&pdf1);
    assert!(pdf.count_objects_with_int("ShadingType", 2) >= 1);
    assert!(pdf.count_objects_with_key("SMask") >= 1);
    assert!(pdf.count_objects_with_name("Subtype", "Form") >= 1);
    let tokens = tokenize_content_stream(pdf.page_content_stream(pdf.page_ids()[0]).as_bytes());
    let has_dotted_rule = tokens.windows(6).any(|w| {
        matches!(
            w,
            [
                StreamToken::ArrayStart,
                StreamToken::Number(a),
                StreamToken::Number(b),
                StreamToken::ArrayEnd,
                StreamToken::Number(p),
                StreamToken::Op(op)
            ] if (*a - 1.0).abs() < 0.001 && (*b - 2.0).abs() < 0.001 && *p == 0.0 && op == "d"
        )
    });
    assert!(
        has_dotted_rule,
        "expected canonical dotted rule `[1 2] 0 d`"
    );
}

#[test]
fn emit_pdf_blocks_hard_pass3_errors_while_pass1_and_pass2_fail_fast() {
    let fonts = default_latin_fonts();

    // Pass 1 fail-fast.
    let invalid_json = compile("{", &fonts).unwrap_err();
    assert_eq!(invalid_json.code(), ErrorCode::InvalidJson);
    assert_eq!(invalid_json.ast_path(), None);

    // Pass 2 fail-fast.
    let unknown_font_spec = json!({
        "defaultPageSize": { "width": 200.0, "height": 200.0 },
        "themes": {
            "light": {
                "colors": { "ink": "#111827" },
                "fonts": { "sans": ["Missing Family"] },
                "textStyles": {
                    "body": {
                        "fontRole": "sans",
                        "size": 10.0,
                        "weight": 400,
                        "leading": 14.0,
                        "color": "ink"
                    }
                }
            }
        },
        "defaultTheme": "light",
        "pages": [{ "type": "page" }]
    });
    let unknown_font_err = compile(&to_json(&unknown_font_spec), &fonts).unwrap_err();
    assert_eq!(unknown_font_err.code(), ErrorCode::UnknownFontFamily);
    assert_eq!(
        unknown_font_err.ast_path(),
        Some("themes[\"light\"].fonts[\"sans\"][0]")
    );

    // Pass 3 multi-page hard errors collect across pages and block emit_pdf().
    let multi_error_spec = json!({
        "defaultPageSize": { "width": 100.0, "height": 100.0 },
        "themes": standard_themes(),
        "defaultTheme": "light",
        "pages": [
            {
                "type": "page",
                "root": {
                    "type": "box",
                    "width": 120.0,
                    "height": 20.0
                }
            },
            {
                "type": "page",
                "root": {
                    "type": "stack",
                    "children": [
                        {
                            "node": {
                                "type": "stack",
                                "children": [
                                    {
                                        "size": { "type": "flex", "weight": 1.0 },
                                        "node": { "type": "box" }
                                    }
                                ]
                            }
                        },
                        {
                            "node": {
                                "type": "text",
                                "textStyle": "body",
                                "runs": [{ "type": "text", "text": "Missing: 中文" }]
                            }
                        }
                    ]
                }
            }
        ]
    });
    let compiled = compile(&to_json(&multi_error_spec), &fonts).unwrap();
    assert!(compiled.has_errors());
    let codes: Vec<DiagnosticCode> = compiled.diagnostics().iter().map(|d| d.code).collect();
    assert!(codes.contains(&DiagnosticCode::Overflow));
    assert!(codes.contains(&DiagnosticCode::UnboundedSize));
    assert!(codes.contains(&DiagnosticCode::MissingGlyph));

    let err_count = compiled
        .diagnostics()
        .iter()
        .filter(|d| d.is_error())
        .count();
    let blocked = compiled.emit_pdf().unwrap_err();
    assert_eq!(blocked.code(), ErrorCode::EmitBlocked);
    assert_eq!(blocked.ast_path(), None);
    assert!(matches!(
        blocked,
        F10Error::EmitBlocked { error_count } if error_count.get() == err_count
    ));
}

#[test]
fn consulting_12x6_hairline_grid_emits_deterministically_and_grid_errors_block_emit() {
    // 16:9 960x540 spread with 36pt outer frame -> 888x468 inner 12x6 1fr gap: 0 hairline grid
    // (exact 74pt x 78pt cells) with spanned header, 2-panel body, and single-side-owned 0.5pt hairlines.
    let spec = json!({
        "defaultPageSize": { "width": 960.0, "height": 540.0 },
        "themes": standard_themes(),
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "id": "consulting-slide",
            "root": {
                "type": "box",
                "padding": { "top": 36.0, "right": 36.0, "bottom": 36.0, "left": 36.0 },
                "align": "stretch",
                "valign": "stretch",
                "child": {
                    "type": "grid",
                    "columns": vec![json!({ "type": "fr", "weight": 1.0 }); 12],
                    "rows": vec![json!({ "type": "fr", "weight": 1.0 }); 6],
                    "align": "stretch",
                    "valign": "stretch",
                    "children": [
                        {
                            "col": 0,
                            "row": 0,
                            "colSpan": 12,
                            "rowSpan": 1,
                            "node": {
                                "type": "box",
                                "padding": { "top": 8.0, "right": 8.0, "bottom": 8.0, "left": 8.0 },
                                "stroke": {
                                    "bottom": { "weight": 0.5, "color": "ink" }
                                },
                                "child": {
                                    "type": "text",
                                    "textStyle": "heading",
                                    "runs": [{ "type": "text", "text": "Q4 Operating Performance Across Regions" }]
                                }
                            }
                        },
                        {
                            "col": 0,
                            "row": 1,
                            "colSpan": 6,
                            "rowSpan": 5,
                            "node": {
                                "type": "box",
                                "padding": { "top": 10.0, "right": 12.0, "bottom": 10.0, "left": 8.0 },
                                "stroke": {
                                    "right": { "weight": 0.5, "color": "ink" }
                                },
                                "child": {
                                    "type": "text",
                                    "textStyle": "body",
                                    "runs": [{ "type": "text", "text": "Left exhibit panel: North America revenue grew steadily." }]
                                }
                            }
                        },
                        {
                            "col": 6,
                            "row": 1,
                            "colSpan": 6,
                            "rowSpan": 5,
                            "node": {
                                "type": "box",
                                "padding": { "top": 10.0, "right": 8.0, "bottom": 10.0, "left": 12.0 },
                                "child": {
                                    "type": "text",
                                    "textStyle": "body",
                                    "runs": [{ "type": "text", "text": "Right exhibit panel: EMEA margin expanded by 140 bps." }]
                                }
                            }
                        }
                    ]
                }
            }
        }]
    });
    let spec_json = to_json(&spec);

    let fonts_1 = default_latin_fonts();
    let fonts_2 = default_latin_fonts();
    let compiled_1 = compile(&spec_json, &fonts_1).unwrap();
    let compiled_2 = compile(&spec_json, &fonts_2).unwrap();
    assert!(compiled_1.diagnostics().is_empty());
    assert!(compiled_2.diagnostics().is_empty());

    let pdf_1 = compiled_1.emit_pdf().unwrap();
    let pdf_2 = compiled_2.emit_pdf().unwrap();
    assert_eq!(pdf_1, pdf_2);

    let parsed = ParsedPdf::parse(&pdf_1);
    let page_id = parsed.page_ids()[0];
    let extracted = parsed.extract_page_text(page_id);
    assert!(extracted.contains("Q4 Operating Performance Across Regions"));
    assert!(extracted.contains("Left exhibit panel: North America revenue grew steadily."));
    assert!(extracted.contains("Right exhibit panel: EMEA margin expanded by 140 bps."));

    // Verify 0.5pt T-junction hairlines in content stream:
    // Header bottom: x = 36..924, y = 36 + 78 - 0.25 = 113.75
    // Left panel right: x = 36 + 444 - 0.25 = 479.75, y = 114..504
    let stream = parsed.page_content_stream(page_id);
    let tokens = tokenize_content_stream(stream.as_bytes());
    let has_header_bottom = tokens.windows(6).any(|w| {
        matches!(
            w,
            [
                StreamToken::Number(x1),
                StreamToken::Number(y1),
                StreamToken::Op(op1),
                StreamToken::Number(x2),
                StreamToken::Number(y2),
                StreamToken::Op(op2),
            ] if (*x1 - 36.0).abs() < 0.01
                && (*y1 - 113.75).abs() < 0.01
                && op1 == "m"
                && (*x2 - 924.0).abs() < 0.01
                && (*y2 - 113.75).abs() < 0.01
                && op2 == "l"
        )
    });
    let has_panel_divider = tokens.windows(6).any(|w| {
        matches!(
            w,
            [
                StreamToken::Number(x1),
                StreamToken::Number(y1),
                StreamToken::Op(op1),
                StreamToken::Number(x2),
                StreamToken::Number(y2),
                StreamToken::Op(op2),
            ] if (*x1 - 479.75).abs() < 0.01
                && (*y1 - 114.0).abs() < 0.01
                && op1 == "m"
                && (*x2 - 479.75).abs() < 0.01
                && (*y2 - 504.0).abs() < 0.01
                && op2 == "l"
        )
    });
    assert!(has_header_bottom, "expected 0.5pt header bottom hairline");
    assert!(
        has_panel_divider,
        "expected 0.5pt vertical center divider hairline"
    );

    // Pass 1 fail-fast on InvalidGrid.
    let invalid_grid = json!({
        "defaultPageSize": { "width": 200.0, "height": 200.0 },
        "themes": standard_themes(),
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "root": {
                "type": "grid",
                "columns": [],
                "children": []
            }
        }]
    });
    let invalid_err = compile(&to_json(&invalid_grid), &fonts_1).unwrap_err();
    assert_eq!(invalid_err.code(), ErrorCode::InvalidGrid);
    assert_eq!(invalid_err.ast_path(), Some("pages[0].root.columns"));

    // Pass 3 grid collision & OOB diagnostics block emit_pdf() with EmitBlocked.
    let broken_grid = json!({
        "defaultPageSize": { "width": 200.0, "height": 100.0 },
        "themes": standard_themes(),
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "root": {
                "type": "grid",
                "columns": [
                    { "type": "fr", "weight": 1.0 },
                    { "type": "fr", "weight": 1.0 }
                ],
                "rows": [{ "type": "fr", "weight": 1.0 }],
                "children": [
                    { "col": 0, "row": 0, "node": { "type": "box" } },
                    { "col": 0, "row": 0, "node": { "type": "box" } },
                    { "col": 2, "row": 0, "node": { "type": "box" } }
                ]
            }
        }]
    });
    let compiled_broken = compile(&to_json(&broken_grid), &fonts_1).unwrap();
    assert!(compiled_broken.has_errors());
    let codes: Vec<DiagnosticCode> = compiled_broken
        .diagnostics()
        .iter()
        .map(|d| d.code)
        .collect();
    assert_eq!(
        codes,
        vec![
            DiagnosticCode::GridCollision,
            DiagnosticCode::GridOutOfBounds
        ]
    );
    let blocked = compiled_broken.emit_pdf().unwrap_err();
    assert_eq!(blocked.code(), ErrorCode::EmitBlocked);
    assert!(matches!(
        blocked,
        F10Error::EmitBlocked { error_count } if error_count.get() == 2
    ));
}

#[test]
fn layer_cover_outlines_named_dests_and_internal_links_end_to_end() {
    let page_cover = json!({
        "type": "page",
        "id": "z-cover",
        "size": { "width": 960.0, "height": 540.0 },
        "bookmark": "Cover — 概览",
        "root": {
            "type": "layer",
            "children": [
                {
                    "align": "stretch",
                    "valign": "stretch",
                    "node": {
                        "type": "box",
                        "fill": { "type": "solid", "color": "#00ff00" }
                    }
                },
                {
                    "align": "stretch",
                    "valign": "stretch",
                    "node": {
                        "type": "box",
                        "fill": {
                            "type": "linearGradient",
                            "start": { "x": 0.0, "y": 0.0 },
                            "end": { "x": 0.0, "y": 1.0 },
                            "stops": [
                                { "offset": 0.0, "color": "clear" },
                                { "offset": 1.0, "color": "translucent" }
                            ]
                        }
                    }
                },
                {
                    "align": "stretch",
                    "valign": "end",
                    "inset": { "top": 0.0, "right": 40.0, "bottom": 36.0, "left": 40.0 },
                    "node": {
                        "type": "stack",
                        "gap": 8.0,
                        "children": [
                            {
                                "node": {
                                    "type": "text",
                                    "textStyle": "heading",
                                    "runs": [{ "type": "text", "text": "Quarterly Research Deck" }]
                                }
                            },
                            {
                                "node": {
                                    "type": "text",
                                    "textStyle": "body",
                                    "runs": [
                                        {
                                            "type": "link",
                                            "href": "#a-summary",
                                            "runs": [
                                                { "type": "text", "text": "Summary p." },
                                                { "type": "pageRef", "targetId": "a-summary" }
                                            ]
                                        },
                                        { "type": "text", "text": " | " },
                                        {
                                            "type": "link",
                                            "href": "#z-cover",
                                            "runs": [{ "type": "text", "text": "Top" }]
                                        },
                                        { "type": "text", "text": " | " },
                                        {
                                            "type": "link",
                                            "href": "https://example.com/research",
                                            "runs": [{ "type": "text", "text": "Portal" }]
                                        }
                                    ]
                                }
                            }
                        ]
                    }
                },
                {
                    "align": "end",
                    "valign": "start",
                    "inset": { "top": 24.0, "right": 24.0, "bottom": 0.0, "left": 0.0 },
                    "node": {
                        "type": "box",
                        "padding": { "top": 4.0, "right": 8.0, "bottom": 4.0, "left": 8.0 },
                        "fill": { "type": "solid", "color": "#ff0000" },
                        "child": {
                            "type": "text",
                            "textStyle": "body",
                            "runs": [{ "type": "text", "text": "CONFIDENTIAL" }]
                        }
                    }
                }
            ]
        }
    });

    let page_summary = json!({
        "type": "page",
        "id": "a-summary",
        "bookmark": "Executive Summary",
        "root": {
            "type": "box",
            "width": 95.0,
            "height": 90.0,
            "clip": true,
            "child": {
                "type": "layer",
                "children": [
                    {
                        "align": "stretch",
                        "valign": "start",
                        "node": {
                            "type": "text",
                            "textStyle": "body",
                            "runs": [
                                {
                                    "type": "link",
                                    "href": "#z-cover",
                                    "runs": [{ "type": "text", "text": "Back to full cover spread" }]
                                },
                                { "type": "text", "text": " " },
                                {
                                    "type": "link",
                                    "href": "https://example.com/notes",
                                    "runs": [{ "type": "text", "text": "Notes" }]
                                }
                            ]
                        }
                    }
                ]
            }
        }
    });

    let spec = json!({
        "defaultPageSize": { "width": 595.0, "height": 842.0 },
        "themes": standard_themes(),
        "defaultTheme": "light",
        "pages": [
            page_cover,
            page_summary,
            {
                "type": "page",
                "id": "m-unlinked",
                "size": { "width": 400.0, "height": 300.0 }
            }
        ]
    });
    let spec_json = to_json(&spec);

    let fonts_1 = default_latin_fonts();
    let fonts_2 = default_latin_fonts();
    let compiled_1 = compile(&spec_json, &fonts_1).unwrap();
    let compiled_2 = compile(&spec_json, &fonts_2).unwrap();
    assert!(compiled_1.diagnostics().is_empty());
    assert!(compiled_2.diagnostics().is_empty());

    let pdf_1 = compiled_1.emit_pdf().unwrap();
    let pdf_2 = compiled_2.emit_pdf().unwrap();
    assert_eq!(pdf_1, pdf_2);

    let pdf = ParsedPdf::parse(&pdf_1);
    let pages = pdf.page_ids();
    assert_eq!(pages.len(), 3);

    // Z-order on Page 0: green background -> gradient scrim -> headline text -> red badge fill -> badge text.
    let p0_tokens = tokenize_content_stream(pdf.page_content_stream(pages[0]).as_bytes());
    let green_pos = p0_tokens
        .windows(4)
        .position(|w| {
            matches!(
                w,
                [
                    StreamToken::Number(r),
                    StreamToken::Number(g),
                    StreamToken::Number(b),
                    StreamToken::Op(op)
                ] if *r == 0.0 && (*g - 1.0).abs() < 0.001 && *b == 0.0 && op == "rg"
            )
        })
        .expect("expected green bg fill");
    let red_pos = p0_tokens
        .windows(4)
        .position(|w| {
            matches!(
                w,
                [
                    StreamToken::Number(r),
                    StreamToken::Number(g),
                    StreamToken::Number(b),
                    StreamToken::Op(op)
                ] if (*r - 1.0).abs() < 0.001 && *g == 0.0 && *b == 0.0 && op == "rg"
            )
        })
        .expect("expected red badge fill");
    let first_bt = p0_tokens
        .iter()
        .position(|t| matches!(t, StreamToken::Op(op) if op == "BT"))
        .expect("expected headline text");
    let last_bt = p0_tokens
        .iter()
        .rposition(|t| matches!(t, StreamToken::Op(op) if op == "BT"))
        .expect("expected badge text");
    let scrim_pos = p0_tokens
        .iter()
        .enumerate()
        .skip(green_pos + 4)
        .find_map(|(idx, tok)| match tok {
            StreamToken::Op(op) if op == "scn" || op == "sh" => Some(idx),
            _ => None,
        })
        .expect("expected gradient scrim pattern `scn` after green background");
    assert!(pdf.count_objects_with_int("ShadingType", 2) >= 1);
    assert!(pdf.count_objects_with_key("SMask") >= 1);
    assert!(
        green_pos < scrim_pos && scrim_pos < first_bt && first_bt < red_pos && red_pos < last_bt
    );

    // /Outlines contains strictly bookmarked pages in physical order with exact Unicode titles & XYZ dests.
    // Note: pdf-writer encodes `zoom = None` as `0` (equivalent to `null` per ISO 32000-1 Table 151).
    assert_eq!(
        pdf.outlines(),
        Some(vec![
            ParsedOutlineItem {
                title: "Cover — 概览".to_owned(),
                dest: ParsedXyzDest {
                    page_obj_id: pages[0],
                    x: 0.0,
                    y: 540.0,
                    zoom: Some(0.0),
                },
            },
            ParsedOutlineItem {
                title: "Executive Summary".to_owned(),
                dest: ParsedXyzDest {
                    page_obj_id: pages[1],
                    x: 0.0,
                    y: 842.0,
                    zoom: Some(0.0),
                },
            },
        ])
    );

    // /Names /Dests registers all Page.id pages (including unlinked `m-unlinked`) in byte-sorted order.
    assert!(pdf.has_names_dict());
    assert_eq!(
        pdf.named_destinations(),
        Some(vec![
            ParsedNamedDest {
                name: "a-summary".to_owned(),
                dest: ParsedXyzDest {
                    page_obj_id: pages[1],
                    x: 0.0,
                    y: 842.0,
                    zoom: Some(0.0),
                },
            },
            ParsedNamedDest {
                name: "m-unlinked".to_owned(),
                dest: ParsedXyzDest {
                    page_obj_id: pages[2],
                    x: 0.0,
                    y: 300.0,
                    zoom: Some(0.0),
                },
            },
            ParsedNamedDest {
                name: "z-cover".to_owned(),
                dest: ParsedXyzDest {
                    page_obj_id: pages[0],
                    x: 0.0,
                    y: 540.0,
                    zoom: Some(0.0),
                },
            },
        ])
    );

    // Page 0 text and forward/self internal + external links.
    let p0_text = pdf.extract_page_text(pages[0]);
    assert!(p0_text.contains("Quarterly Research Deck"));
    assert!(p0_text.contains("Summary p.2"));
    assert!(p0_text.contains("CONFIDENTIAL"));

    let p0_annots = pdf.page_link_annotations(pages[0]);
    assert_eq!(p0_annots.len(), 3);
    assert_eq!(
        p0_annots[0].target,
        ParsedLinkTarget::NamedDest("a-summary".to_owned())
    );
    assert_eq!(
        p0_annots[1].target,
        ParsedLinkTarget::NamedDest("z-cover".to_owned())
    );
    assert_eq!(
        p0_annots[2].target,
        ParsedLinkTarget::Uri("https://example.com/research".to_owned())
    );

    // Page 1 wrapped internal `#z-cover` link inside box(clip: true) -> layer emits >= 2 per-line rects.
    let p1_annots = pdf.page_link_annotations(pages[1]);
    let wrapped_back: Vec<&ParsedLinkAnnot> = p1_annots
        .iter()
        .filter(|a| a.target == ParsedLinkTarget::NamedDest("z-cover".to_owned()))
        .collect();
    assert!(wrapped_back.len() >= 2);
    assert!(wrapped_back[0].rect[1] > wrapped_back[1].rect[1]);
    assert!(
        p1_annots
            .iter()
            .any(|a| a.target == ParsedLinkTarget::Uri("https://example.com/notes".to_owned()))
    );

    // Document with no bookmarks and no Page.id omits both /Outlines and /Names.
    let bare_spec = json!({
        "defaultPageSize": { "width": 300.0, "height": 200.0 },
        "themes": standard_themes(),
        "defaultTheme": "light",
        "pages": [{ "type": "page" }]
    });
    let bare_pdf = compile(&to_json(&bare_spec), &fonts_1)
        .unwrap()
        .emit_pdf()
        .unwrap();
    let bare_parsed = ParsedPdf::parse(&bare_pdf);
    assert_eq!(bare_parsed.outlines(), None);
    assert!(!bare_parsed.has_names_dict());
    assert_eq!(bare_parsed.named_destinations(), None);

    // Pass 1 fail-fast on blank bookmark & unknown internal page anchor.
    let bad_bookmark = json!({
        "defaultPageSize": { "width": 200.0, "height": 200.0 },
        "themes": standard_themes(),
        "defaultTheme": "light",
        "pages": [{ "type": "page", "bookmark": "   " }]
    });
    let bm_err = compile(&to_json(&bad_bookmark), &fonts_1).unwrap_err();
    assert_eq!(bm_err.code(), ErrorCode::InvalidValue);
    assert_eq!(bm_err.ast_path(), Some("pages[0].bookmark"));

    let missing_anchor = json!({
        "defaultPageSize": { "width": 200.0, "height": 200.0 },
        "themes": standard_themes(),
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "root": {
                "type": "text",
                "textStyle": "body",
                "runs": [{
                    "type": "link",
                    "href": "#nonexistent",
                    "runs": [{ "type": "text", "text": "Bad" }]
                }]
            }
        }]
    });
    let anchor_err = compile(&to_json(&missing_anchor), &fonts_1).unwrap_err();
    assert_eq!(anchor_err.code(), ErrorCode::UnknownPageRef);
    assert_eq!(anchor_err.ast_path(), Some("pages[0].root.runs[0].href"));

    // Pass 3 unbounded `layer` emits UNBOUNDED_SIZE and blocks emit_pdf() with EmitBlocked.
    let unbounded_layer = json!({
        "defaultPageSize": { "width": 200.0, "height": 200.0 },
        "themes": standard_themes(),
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "root": {
                "type": "stack",
                "children": [{
                    "node": {
                        "type": "layer",
                        "children": [{ "node": { "type": "box", "width": 50.0, "height": 20.0 } }]
                    }
                }]
            }
        }]
    });
    let compiled_unbounded = compile(&to_json(&unbounded_layer), &fonts_1).unwrap();
    assert!(compiled_unbounded.has_errors());
    assert_eq!(compiled_unbounded.diagnostics().len(), 1);
    assert_eq!(
        compiled_unbounded.diagnostics()[0].code,
        DiagnosticCode::UnboundedSize
    );
    let blocked = compiled_unbounded.emit_pdf().unwrap_err();
    assert!(matches!(
        blocked,
        F10Error::EmitBlocked { error_count } if error_count.get() == 1
    ));
}

#[test]
fn list_markers_nesting_wrapped_clipped_links_determinism_and_emit_blocked() {
    let fonts_1 = default_latin_fonts();
    let fonts_2 = default_latin_fonts();

    let mut themes = standard_themes();
    themes["light"]["textStyles"]["numMarker"] = json!({
        "fontRole": "mono",
        "size": 11.0,
        "weight": 700,
        "leading": 15.0,
        "color": "accent",
        "tnum": true
    });

    let disc_list = json!({
        "type": "list",
        "textStyle": "body",
        "marker": { "type": "disc", "size": 4.0 },
        "markerColor": "accent",
        "indent": 12.0,
        "subIndent": 16.0,
        "itemGap": 2.0,
        "items": [
            {
                "runs": [{ "type": "text", "text": "Key Drivers" }],
                "children": [
                    { "runs": [{ "type": "text", "text": "Volume growth" }] }
                ]
            }
        ]
    });
    let square_list = json!({
        "type": "list",
        "textStyle": "body",
        "marker": { "type": "square", "size": 3.0 },
        "indent": 10.0,
        "subIndent": 12.0,
        "items": [{ "runs": [{ "type": "text", "text": "Margin expansion" }] }]
    });
    let dash_list = json!({
        "type": "list",
        "textStyle": "body",
        "marker": { "type": "dash", "width": 6.0, "thickness": 1.25 },
        "indent": 12.0,
        "subIndent": 12.0,
        "items": [{ "runs": [{ "type": "text", "text": "Capital efficiency" }] }]
    });
    let number_list = json!({
        "type": "box",
        "width": 135.0,
        "child": {
            "type": "list",
            "textStyle": "body",
            "marker": { "type": "number", "start": 1, "suffix": "." },
            "markerTextStyle": "numMarker",
            "indent": 22.0,
            "subIndent": 14.0,
            "itemGap": 2.0,
            "items": [
                {
                    "runs": [
                        { "type": "strong", "runs": [{ "type": "text", "text": "Step " }] },
                        {
                            "type": "link",
                            "href": "https://example.com/model",
                            "runs": [{ "type": "text", "text": "review detailed quarterly model" }]
                        }
                    ],
                    "children": [
                        {
                            "runs": [
                                { "type": "emph", "runs": [{ "type": "text", "text": "Verify" }] },
                                { "type": "sup", "runs": [{ "type": "text", "text": "1" }] },
                                { "type": "text", "text": " p." },
                                { "type": "pageRef", "targetId": "notes" }
                            ]
                        }
                    ]
                },
                {
                    "runs": [
                        {
                            "type": "link",
                            "href": "#notes",
                            "runs": [{ "type": "text", "text": "Jump directly to appendix notes" }]
                        }
                    ]
                }
            ]
        }
    });
    let clipped_box = json!({
        "type": "box",
        "width": 100.0,
        "height": 40.0,
        "radius": 6.0,
        "clip": true,
        "child": {
            "type": "list",
            "textStyle": "body",
            "marker": { "type": "disc", "size": 3.5 },
            "indent": 10.0,
            "subIndent": 12.0,
            "items": [
                {
                    "runs": [{
                        "type": "link",
                        "href": "https://example.com/clipped-item",
                        "runs": [{ "type": "text", "text": "Clipped link wraps nicely" }]
                    }]
                }
            ]
        }
    });

    let spec = json!({
        "defaultPageSize": { "width": 400.0, "height": 500.0 },
        "themes": themes,
        "defaultTheme": "light",
        "pages": [
            {
                "type": "page",
                "id": "summary",
                "root": {
                    "type": "box",
                    "padding": { "top": 24.0, "right": 24.0, "bottom": 24.0, "left": 24.0 },
                    "child": {
                        "type": "stack",
                        "gap": 8.0,
                        "children": [
                            { "node": disc_list },
                            { "node": square_list },
                            { "node": dash_list },
                            { "node": number_list },
                            { "node": clipped_box }
                        ]
                    }
                }
            },
            {
                "type": "page",
                "id": "notes",
                "pageNumber": "N-1"
            }
        ]
    });

    let raw = to_json(&spec);
    let compiled_1 = compile(&raw, &fonts_1).unwrap();
    let compiled_2 = compile(&raw, &fonts_2).unwrap();
    assert!(
        compiled_1.diagnostics().is_empty(),
        "unexpected diagnostics: {:?}",
        compiled_1.diagnostics()
    );
    assert!(compiled_2.diagnostics().is_empty());

    let pdf_1 = compiled_1.emit_pdf().unwrap();
    let pdf_2 = compiled_2.emit_pdf().unwrap();
    assert_eq!(pdf_1, pdf_2);

    let parsed = ParsedPdf::parse(&pdf_1);
    let pages = parsed.page_ids();
    assert_eq!(pages.len(), 2);

    // Text extraction preserves markers and nested items in reading order.
    let extracted = parsed.extract_page_text(pages[0]);
    let expected_order = [
        "Key Drivers",
        "Volume growth",
        "Margin expansion",
        "Capital efficiency",
        "1.",
        "Step",
        "1.",
        "Verify",
        "1",
        "p.N-1",
        "2.",
        "Jump",
    ];
    let mut pos = 0_usize;
    for frag in expected_order {
        let Some(found) = extracted[pos..].find(frag) else {
            panic!("expected `{frag}` after offset {pos} in `{extracted}`");
        };
        pos += found + frag.len();
    }

    // Content stream emits rounded clip path (`W n`), filled cubic paths for disc, and filled polygon paths (`m l l l h f`) for square/dash.
    let stream = parsed.page_content_stream(pages[0]);
    assert!(
        stream.contains("W\nn") || stream.contains("W n"),
        "expected rounded clip path `W n` for clipped box around list"
    );
    let tokens = tokenize_content_stream(stream.as_bytes());
    let has_cubic = tokens
        .iter()
        .any(|t| matches!(t, StreamToken::Op(op) if op == "c"));
    let filled_rect_count = tokens
        .windows(14)
        .filter(|w| {
            matches!(
                w,
                [
                    StreamToken::Number(_),
                    StreamToken::Number(_),
                    StreamToken::Op(m_op),
                    StreamToken::Number(_),
                    StreamToken::Number(_),
                    StreamToken::Op(l1_op),
                    StreamToken::Number(_),
                    StreamToken::Number(_),
                    StreamToken::Op(l2_op),
                    StreamToken::Number(_),
                    StreamToken::Number(_),
                    StreamToken::Op(l3_op),
                    StreamToken::Op(h_op),
                    StreamToken::Op(f_op),
                ] if m_op == "m"
                    && l1_op == "l"
                    && l2_op == "l"
                    && l3_op == "l"
                    && h_op == "h"
                    && f_op == "f"
            )
        })
        .count();
    assert!(has_cubic, "expected disc cubic path operators in stream");
    assert!(
        filled_rect_count >= 2,
        "expected filled rect paths for square and dash markers in stream, got {filled_rect_count}"
    );

    // Wrapped external, internal `#notes`, and clipped links present.
    let annots = parsed.page_link_annotations(pages[0]);
    assert!(
        annots
            .iter()
            .filter(|a| a.target == ParsedLinkTarget::Uri("https://example.com/model".to_owned()))
            .count()
            >= 2
    );
    assert!(
        annots
            .iter()
            .filter(|a| a.target == ParsedLinkTarget::NamedDest("notes".to_owned()))
            .count()
            >= 2
    );
    assert_eq!(
        annots
            .iter()
            .filter(|a| {
                a.target == ParsedLinkTarget::Uri("https://example.com/clipped-item".to_owned())
            })
            .count(),
        2
    );

    // Failing list (marker exceeds indent + missing glyph) blocks emit_pdf() with EmitBlocked.
    let failing_list = json!({
        "defaultPageSize": { "width": 200.0, "height": 200.0 },
        "themes": standard_themes(),
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "root": {
                "type": "list",
                "textStyle": "body",
                "marker": { "type": "dash", "width": 16.0, "thickness": 1.0 },
                "indent": 8.0,
                "subIndent": 12.0,
                "items": [{ "runs": [{ "type": "text", "text": "Bad 中文" }] }]
            }
        }]
    });
    let compiled_err = compile(&to_json(&failing_list), &fonts_1).unwrap();
    assert!(compiled_err.has_errors());
    assert_eq!(compiled_err.diagnostics().len(), 2);
    let err = compiled_err.emit_pdf().unwrap_err();
    assert!(matches!(
        err,
        F10Error::EmitBlocked { error_count } if error_count.get() == 2
    ));
}
