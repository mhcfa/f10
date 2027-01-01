//! Public API integration tests for `f10_core::compile` and `CompiledDocument` (S06).

mod common;

use std::num::NonZeroU32;
use std::sync::Arc;
use std::thread;

use f10_core::{
    CompiledDocument, DebugPdfOptions, DiagnosticCode, DocumentSummary, EmitTarget, ErrorCode,
    F10Error, FontSet, ImageAssets, MarkdownOptions, MarkdownView, PageSelector, PageSummary,
    WrapperDisplay, compile,
};
use f10_fonts::DEFAULT_LATIN_FONTS;
use serde_json::{Value, json};

use common::font_fixtures::{
    StaticTtfSpec, VARIATION_TABLE_TAGS, VariableAxisSpec, VariableTtfSpec, build_renamed_font,
    build_static_ttf, build_synthetic_cjk_font, build_variable_cff2_otf, build_variable_ttf,
    pack_ttc,
};
use common::image_fixtures::{
    JpegColorMode, TiffByteOrder, make_asymmetric_jpeg, make_gif89a_bytes, make_jpeg,
    make_jpeg_with_app1_exif, make_jpeg_with_orientation, make_png_rgb, make_png_rgba, make_svgz,
    make_webp_rgb, make_webp_rgba,
};
use common::pdf_inspector::{
    ParsedLinkAnnot, ParsedLinkTarget, ParsedNamedDest, ParsedOutlineItem, ParsedPdf,
    ParsedXyzDest, StreamToken, extract_f32_array, extract_name_value, extract_text_value,
    extract_usize, tokenize_content_stream,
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
                "mono": ["JetBrains Mono"]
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
            },
            "tableStyles": {}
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
    let empty_images = ImageAssets::new();
    let compiled = Arc::new(compile(&spec_json, &fonts, &empty_images).unwrap());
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
    let compiled_fresh: CompiledDocument =
        compile(&spec_json, &fresh_fonts, &empty_images).unwrap();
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
                    "mono": ["JetBrains Mono"]
                },
                "textStyles": {
                    "body": {
                        "fontRole": "sans",
                        "size": 10.5,
                        "weight": 400,
                        "leading": 14.0,
                        "color": "ink"
                    }
                },
                "tableStyles": {}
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

    let compiled = compile(&to_json(&spec), &fonts, &ImageAssets::new()).unwrap();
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

    let compiled = compile(&to_json(&spec), &fonts, &ImageAssets::new()).unwrap();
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
    let empty_images = ImageAssets::new();
    let pdf1 = compile(&spec_json, &fonts, &empty_images)
        .unwrap()
        .emit_pdf()
        .unwrap();
    let pdf2 = compile(&spec_json, &fonts, &empty_images)
        .unwrap()
        .emit_pdf()
        .unwrap();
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
    let empty_images = ImageAssets::new();
    let invalid_json = compile("{", &fonts, &empty_images).unwrap_err();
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
                },
                "tableStyles": {}
            }
        },
        "defaultTheme": "light",
        "pages": [{ "type": "page" }]
    });
    let unknown_font_err =
        compile(&to_json(&unknown_font_spec), &fonts, &empty_images).unwrap_err();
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
    let compiled = compile(&to_json(&multi_error_spec), &fonts, &empty_images).unwrap();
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
        F10Error::EmitBlocked {
            target: EmitTarget::Pdf,
            error_count,
        } if error_count.get() == err_count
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
    let empty_images = ImageAssets::new();
    let compiled_1 = compile(&spec_json, &fonts_1, &empty_images).unwrap();
    let compiled_2 = compile(&spec_json, &fonts_2, &empty_images).unwrap();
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
    let invalid_err = compile(&to_json(&invalid_grid), &fonts_1, &empty_images).unwrap_err();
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
    let compiled_broken = compile(&to_json(&broken_grid), &fonts_1, &empty_images).unwrap();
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
        F10Error::EmitBlocked {
            target: EmitTarget::Pdf,
            error_count,
        } if error_count.get() == 2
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
    let empty_images = ImageAssets::new();
    let compiled_1 = compile(&spec_json, &fonts_1, &empty_images).unwrap();
    let compiled_2 = compile(&spec_json, &fonts_2, &empty_images).unwrap();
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
    let bare_pdf = compile(&to_json(&bare_spec), &fonts_1, &empty_images)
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
    let bm_err = compile(&to_json(&bad_bookmark), &fonts_1, &empty_images).unwrap_err();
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
    let anchor_err = compile(&to_json(&missing_anchor), &fonts_1, &empty_images).unwrap_err();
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
    let compiled_unbounded = compile(&to_json(&unbounded_layer), &fonts_1, &empty_images).unwrap();
    assert!(compiled_unbounded.has_errors());
    assert_eq!(compiled_unbounded.diagnostics().len(), 1);
    assert_eq!(
        compiled_unbounded.diagnostics()[0].code,
        DiagnosticCode::UnboundedSize
    );
    let blocked = compiled_unbounded.emit_pdf().unwrap_err();
    assert!(matches!(
        blocked,
        F10Error::EmitBlocked {
            target: EmitTarget::Pdf,
            error_count,
        } if error_count.get() == 1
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
    let empty_images = ImageAssets::new();
    let compiled_1 = compile(&raw, &fonts_1, &empty_images).unwrap();
    let compiled_2 = compile(&raw, &fonts_2, &empty_images).unwrap();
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
    let compiled_err = compile(&to_json(&failing_list), &fonts_1, &empty_images).unwrap();
    assert!(compiled_err.has_errors());
    assert_eq!(compiled_err.diagnostics().len(), 2);
    let err = compiled_err.emit_pdf().unwrap_err();
    assert!(matches!(
        err,
        F10Error::EmitBlocked {
            target: EmitTarget::Pdf,
            error_count,
        } if error_count.get() == 2
    ));
}

#[test]
fn image_assets_raster_exif_svg_dedup_determinism_and_error_contracts_end_to_end() {
    let fonts_1 = default_latin_fonts();
    let fonts_2 = default_latin_fonts();

    // Create a real temp PNG on disk to prove SVG external <image href="..."> never reads disk.
    let temp_png_path =
        std::env::temp_dir().join(format!("f10-s10-it-blocked-{}.png", std::process::id()));
    std::fs::write(&temp_png_path, make_png_rgb(6, 6)).unwrap();
    let temp_href = temp_png_path.to_string_lossy().into_owned();

    let png_rgb = make_png_rgb(20, 10);
    let png_rgba = make_png_rgba(12, 12);
    let jpeg_rot6 = make_jpeg_with_orientation(4, 2, TiffByteOrder::Little, 6);
    let jpeg_rot8 = make_jpeg_with_orientation(4, 2, TiffByteOrder::Big, 8);
    let jpeg_bad_exif = make_jpeg_with_app1_exif(4, 2, b"not-valid-tiff");
    let webp = make_webp_rgb(16, 8);
    let svg_text_and_blocked = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="160" height="40">
            <rect x="0" y="0" width="160" height="40" fill="#f3f4f6"/>
            <text x="6" y="24" font-family="Instrument Sans" font-size="12" fill="#111827">SVG Report</text>
            <image href="{temp_href}" x="0" y="0" width="20" height="20"/>
        </svg>"##
    );
    let svgz = make_svgz(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="60" height="30"><circle cx="30" cy="15" r="12" fill="#2563eb"/></svg>"##,
    );

    // Two ImageAssets maps in opposite insertion orders + distinct unused corrupt entries.
    let mut assets_a = ImageAssets::new();
    assets_a.insert("unused_garbage", b"corrupt-unused-bytes".to_vec());
    assets_a.insert("hero", png_rgb.clone());
    assets_a.insert("badge", png_rgba.clone());
    assets_a.insert("exif6", jpeg_rot6.clone());
    assets_a.insert("exif8", jpeg_rot8.clone());
    assets_a.insert("exif_bad", jpeg_bad_exif.clone());
    assets_a.insert("chart_webp", webp.clone());
    assets_a.insert("vector_svg", svg_text_and_blocked.clone().into_bytes());
    assets_a.insert("vector_svgz", svgz.clone());

    let mut assets_b = ImageAssets::new();
    assets_b.insert("vector_svgz", svgz.clone());
    assets_b.insert("vector_svg", svg_text_and_blocked.into_bytes());
    assets_b.insert("chart_webp", webp);
    assets_b.insert("exif_bad", jpeg_bad_exif);
    assets_b.insert("exif8", jpeg_rot8);
    assets_b.insert("exif6", jpeg_rot6);
    assets_b.insert("badge", png_rgba);
    assets_b.insert("hero", png_rgb);
    assets_b.insert("unused_gif", make_gif89a_bytes());
    assets_b.insert("unused_webp_rgba", make_webp_rgba(8, 6));
    for (idx, mode) in JpegColorMode::ALL.into_iter().enumerate() {
        assets_b.insert(
            format!("unused_asym_jpeg_{idx}"),
            make_asymmetric_jpeg(mode, TiffByteOrder::Little, 6),
        );
    }

    let p1_children = vec![
        json!({
            "node": {
                "type": "box",
                "width": 160.0,
                "height": 120.0,
                "radius": 10.0,
                "clip": true,
                "align": "stretch",
                "valign": "stretch",
                "child": { "type": "image", "key": "hero", "fit": "cover" }
            }
        }),
        json!({
            "node": {
                "type": "box",
                "width": 60.0,
                "child": { "type": "image", "key": "exif6" }
            }
        }),
        json!({
            "node": {
                "type": "box",
                "width": 60.0,
                "child": { "type": "image", "key": "exif8" }
            }
        }),
        json!({
            "node": {
                "type": "box",
                "width": 60.0,
                "child": { "type": "image", "key": "exif_bad" }
            }
        }),
        #[cfg(feature = "svg")]
        json!({
            "node": {
                "type": "box",
                "width": 160.0,
                "child": { "type": "image", "key": "vector_svg" }
            }
        }),
    ];
    let p2_children = vec![
        // Reuse hero across pages -> deduplicated to 1 Image XObject.
        json!({
            "node": {
                "type": "box",
                "width": 120.0,
                "height": 60.0,
                "align": "stretch",
                "valign": "stretch",
                "child": { "type": "image", "key": "hero", "fit": "fill" }
            }
        }),
        json!({
            "node": {
                "type": "box",
                "width": 48.0,
                "child": { "type": "image", "key": "badge" }
            }
        }),
        json!({
            "node": {
                "type": "box",
                "width": 120.0,
                "child": { "type": "image", "key": "chart_webp" }
            }
        }),
        #[cfg(feature = "svg")]
        json!({
            "node": {
                "type": "box",
                "width": 160.0,
                "child": { "type": "image", "key": "vector_svg" }
            }
        }),
        #[cfg(feature = "svg")]
        json!({
            "node": {
                "type": "box",
                "width": 60.0,
                "child": { "type": "image", "key": "vector_svgz" }
            }
        }),
    ];

    let spec = json!({
        "defaultPageSize": { "width": 700.0, "height": 260.0 },
        "themes": standard_themes(),
        "defaultTheme": "light",
        "pages": [
            {
                "type": "page",
                "root": { "type": "row", "gap": 12.0, "children": p1_children }
            },
            {
                "type": "page",
                "root": { "type": "row", "gap": 12.0, "children": p2_children }
            }
        ]
    });
    let raw = to_json(&spec);

    let compiled_a = compile(&raw, &fonts_1, &assets_a).unwrap();
    let compiled_b = compile(&raw, &fonts_2, &assets_b).unwrap();
    let _ = std::fs::remove_file(&temp_png_path);

    assert!(compiled_a.diagnostics().is_empty());
    assert!(compiled_b.diagnostics().is_empty());

    let pdf_a = compiled_a.emit_pdf().unwrap();
    let pdf_b = compiled_b.emit_pdf().unwrap();
    assert_eq!(
        pdf_a, pdf_b,
        "different ImageAssets insertion order and unused entries must emit bit-for-bit identical PDFs"
    );

    // Mutating caller's ImageAssets after compile must not change emitted PDF bytes.
    assets_a.insert("hero", b"overwritten-corrupt".to_vec());
    assert_eq!(compiled_a.emit_pdf().unwrap(), pdf_a);

    let parsed = ParsedPdf::parse(&pdf_a);
    let pages = parsed.page_ids();
    assert_eq!(pages.len(), 2);

    // 6 raster assets referenced: hero (1), badge (1 + 1 SMask), exif6 (1), exif8 (1), exif_bad (1), chart_webp (1) = 7 Image XObjects.
    // Note: temp PNG referenced inside vector_svg MUST NOT be embedded!
    assert_eq!(parsed.image_xobject_ids().len(), 7);
    let dct_count = parsed
        .image_xobject_ids()
        .iter()
        .filter(|&&id| extract_name_value(&parsed.obj(id).dict, "Filter") == Some("DCTDecode"))
        .count();
    assert_eq!(dct_count, 3, "all 3 JPEGs must preserve /DCTDecode");

    // Hero XObject ID is reused identically on page 1 and page 2.
    let p1_draws = parsed.xobject_draw_ops(pages[0]);
    let p2_draws = parsed.xobject_draw_ops(pages[1]);
    assert_eq!(p1_draws[0].obj_id, p2_draws[0].obj_id);

    #[cfg(feature = "svg")]
    {
        // vector_svg reused across page 1 & page 2 (1 Form XObject) + vector_svgz (1 Form XObject) = 2 Form XObjects total.
        assert_eq!(parsed.form_xobject_ids().len(), 2);
        assert!(parsed.extract_page_text(pages[0]).contains("SVG Report"));
        assert!(parsed.extract_page_text(pages[1]).contains("SVG Report"));

        // Verify FontSet::register invalidates cached svg_fontdb end-to-end:
        // compile an SVG referencing `JetBrains Mono` before vs after registering it on the same FontSet.
        let mut growing_fonts = FontSet::new();
        growing_fonts
            .register(DEFAULT_LATIN_FONTS[0].bytes)
            .unwrap(); // Instrument Sans only
        let mut mono_assets = ImageAssets::new();
        mono_assets.insert(
            "mono_svg",
            br##"<svg xmlns="http://www.w3.org/2000/svg" width="140" height="30">
                <text x="4" y="20" font-family="JetBrains Mono" font-size="12" fill="#111827">MONO42</text>
            </svg>"##
                .as_slice(),
        );
        let mono_spec = json!({
            "defaultPageSize": { "width": 200.0, "height": 100.0 },
            "themes": {
                "light": {
                    "colors": { "ink": "#111827" },
                    "fonts": { "sans": ["Instrument Sans"] },
                    "textStyles": {
                        "body": { "fontRole": "sans", "size": 10.0, "weight": 400, "leading": 14.0, "color": "ink" }
                    },
                    "tableStyles": {}
                }
            },
            "defaultTheme": "light",
            "pages": [{ "type": "page", "root": { "type": "image", "key": "mono_svg" } }]
        });
        let before_pdf = compile(&to_json(&mono_spec), &growing_fonts, &mono_assets)
            .unwrap()
            .emit_pdf()
            .unwrap();
        let before_parsed = ParsedPdf::parse(&before_pdf);
        assert!(
            before_parsed
                .extract_page_text(before_parsed.page_ids()[0])
                .is_empty(),
            "JetBrains Mono is not registered yet; SVG must not resolve host OS fonts"
        );

        growing_fonts
            .register(DEFAULT_LATIN_FONTS[2].bytes)
            .unwrap(); // JetBrains Mono Variable
        let after_pdf = compile(&to_json(&mono_spec), &growing_fonts, &mono_assets)
            .unwrap()
            .emit_pdf()
            .unwrap();
        let after_parsed = ParsedPdf::parse(&after_pdf);
        assert!(
            after_parsed
                .extract_page_text(after_parsed.page_ids()[0])
                .contains("MONO42"),
            "registering JetBrains Mono must invalidate cached svg_fontdb so subsequent SVG compiles resolve it"
        );

        // Embedded data:image/png with truncated IDAT inside SVG must fail fast in compile().
        let full_png = make_png_rgb(8, 8);
        let trunc_png = &full_png[..full_png.len() - 16];
        let mut bad_embedded = ImageAssets::new();
        bad_embedded.insert(
            "bad_data_svg",
            format!(
                r##"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="40"><image width="40" height="40" href="data:image/png;base64,{}"/></svg>"##,
                common::image_fixtures::encode_base64(trunc_png)
            )
            .into_bytes(),
        );
        let bad_embedded_spec = json!({
            "defaultPageSize": { "width": 200.0, "height": 100.0 },
            "themes": standard_themes(),
            "defaultTheme": "light",
            "pages": [{ "type": "page", "root": { "type": "image", "key": "bad_data_svg" } }]
        });
        let err = compile(&to_json(&bad_embedded_spec), &fonts_1, &bad_embedded).unwrap_err();
        assert_eq!(err.code(), ErrorCode::InvalidImageAsset);
        assert_eq!(err.ast_path(), Some("pages[0].root.key"));
    }

    #[cfg(not(feature = "svg"))]
    {
        assert_eq!(parsed.form_xobject_ids().len(), 0);
        // Under --no-default-features, SVG assets fail fast in Pass 2 with InvalidImageAsset.
        let svg_spec = json!({
            "defaultPageSize": { "width": 200.0, "height": 100.0 },
            "themes": standard_themes(),
            "defaultTheme": "light",
            "pages": [{ "type": "page", "root": { "type": "image", "key": "vector_svg" } }]
        });
        let err = compile(&to_json(&svg_spec), &fonts_1, &assets_b).unwrap_err();
        assert_eq!(err.code(), ErrorCode::InvalidImageAsset);
        assert_eq!(err.ast_path(), Some("pages[0].root.key"));
        assert!(err.to_string().contains("disabled"));
    }

    // Pass 2 fail-fast on missing key and corrupt raster bytes + Pass 3 UNBOUNDED_SIZE -> EmitBlocked.
    let missing_spec = json!({
        "defaultPageSize": { "width": 200.0, "height": 100.0 },
        "themes": standard_themes(),
        "defaultTheme": "light",
        "pages": [{ "type": "page", "root": { "type": "image", "key": "nope" } }]
    });
    let err = compile(&to_json(&missing_spec), &fonts_1, &assets_b).unwrap_err();
    assert_eq!(err.code(), ErrorCode::UnknownImageAsset);
    assert_eq!(err.ast_path(), Some("pages[0].root.key"));

    let mut corrupt_assets = ImageAssets::new();
    let valid_jpg = make_jpeg(4, 2);
    corrupt_assets.insert("bad_jpg", valid_jpg[..valid_jpg.len() - 3].to_vec());
    let bad_jpg_spec = json!({
        "defaultPageSize": { "width": 200.0, "height": 100.0 },
        "themes": standard_themes(),
        "defaultTheme": "light",
        "pages": [{ "type": "page", "root": { "type": "image", "key": "bad_jpg" } }]
    });
    let err = compile(&to_json(&bad_jpg_spec), &fonts_1, &corrupt_assets).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidImageAsset);
    assert_eq!(err.ast_path(), Some("pages[0].root.key"));

    let unbounded_spec = json!({
        "defaultPageSize": { "width": 200.0, "height": 100.0 },
        "themes": standard_themes(),
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "root": {
                "type": "stack",
                "children": [{
                    "node": {
                        "type": "row",
                        "children": [{ "node": { "type": "image", "key": "hero" } }]
                    }
                }]
            }
        }]
    });
    let compiled_unbounded = compile(&to_json(&unbounded_spec), &fonts_1, &assets_b).unwrap();
    assert!(compiled_unbounded.has_errors());
    assert_eq!(
        compiled_unbounded.diagnostics()[0].code,
        DiagnosticCode::UnboundedSize
    );
    assert!(matches!(
        compiled_unbounded.emit_pdf().unwrap_err(),
        F10Error::EmitBlocked {
            target: EmitTarget::Pdf,
            error_count,
        } if error_count.get() == 1
    ));
}

#[test]
fn s12_table_end_to_end_determinism_and_emit_blocked() {
    let fonts_1 = default_latin_fonts();
    let fonts_2 = default_latin_fonts();
    let empty_images = ImageAssets::new();

    let mut themes = standard_themes();
    themes["light"]["tableStyles"] = json!({
        "summary": {
            "cellPadding": { "top": 4.0, "right": 6.0, "bottom": 4.0, "left": 6.0 },
            "textStyle": "body",
            "headerFill": { "type": "solid", "color": "surface" },
            "stripeFill": { "type": "solid", "color": "surface" },
            "topRule": { "type": "solid", "weight": 1.0, "color": "ink" },
            "headerBottom": { "type": "solid", "weight": 0.75, "color": "ink" },
            "bottomRule": { "type": "double", "weight": 0.5, "gap": 1.0, "color": "ink" },
            "colRule": { "type": "solid", "weight": 0.5, "color": "ink" }
        }
    });

    let valid_spec = json!({
        "defaultPageSize": { "width": 400.0, "height": 260.0 },
        "themes": themes,
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "id": "tbl-page",
            "root": {
                "type": "box",
                "padding": { "top": 20.0, "right": 20.0, "bottom": 20.0, "left": 20.0 },
                "align": "stretch",
                "child": {
                    "type": "table",
                    "tableStyle": "summary",
                    "columns": [
                        { "width": { "type": "auto" } },
                        { "width": { "type": "fr", "weight": 1.0 }, "align": "end" }
                    ],
                    "headers": [{
                        "cells": [
                            { "runs": [{ "type": "text", "text": "Account" }] },
                            { "runs": [{ "type": "text", "text": "FY25 ($M)" }] }
                        ]
                    }],
                    "rows": [
                        {
                            "cells": [
                                {
                                    "runs": [{
                                        "type": "link",
                                        "href": "https://example.com/rev",
                                        "runs": [{ "type": "text", "text": "Revenue" }]
                                    }]
                                },
                                { "runs": [{ "type": "text", "text": "420.5" }] }
                            ]
                        },
                        {
                            "kind": "total",
                            "cells": [
                                { "runs": [{ "type": "text", "text": "Total" }] },
                                { "runs": [{ "type": "text", "text": "420.5" }] }
                            ]
                        }
                    ]
                }
            }
        }]
    });

    let valid_json = to_json(&valid_spec);
    let c1 = compile(&valid_json, &fonts_1, &empty_images).unwrap();
    let c2 = compile(&valid_json, &fonts_2, &empty_images).unwrap();
    assert!(c1.diagnostics().is_empty());
    assert!(c2.diagnostics().is_empty());
    let pdf_1 = c1.emit_pdf().unwrap();
    let pdf_2 = c2.emit_pdf().unwrap();
    assert_eq!(pdf_1, pdf_2);

    let parsed = ParsedPdf::parse(&pdf_1);
    let page_id = parsed.page_ids()[0];
    let text = parsed.extract_page_text(page_id);
    assert!(text.contains("Account"));
    assert!(text.contains("Revenue"));
    assert!(text.contains("420.5"));
    assert_eq!(parsed.page_link_annotations(page_id).len(), 1);

    // Pass 1 fail-fast on omitted `tableStyles` -> InvalidJson.
    let mut missing_reg = valid_spec.clone();
    missing_reg["themes"]["light"]
        .as_object_mut()
        .unwrap()
        .remove("tableStyles");
    let err = compile(&to_json(&missing_reg), &fonts_1, &empty_images).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidJson);

    // Pass 3 hard table diagnostics (UNBOUNDED_SIZE + OVERFLOW + MISSING_GLYPH) block emit_pdf().
    let failing_spec = json!({
        "defaultPageSize": { "width": 200.0, "height": 120.0 },
        "themes": themes,
        "defaultTheme": "light",
        "pages": [
            {
                "type": "page",
                "id": "p-unbounded",
                "root": {
                    "type": "row",
                    "children": [{
                        "size": { "type": "auto" },
                        "node": {
                            "type": "table",
                            "tableStyle": "summary",
                            "columns": [{ "width": { "type": "fr", "weight": 1.0 } }],
                            "rows": [{ "cells": [{ "runs": [{ "type": "text", "text": "X" }] }] }]
                        }
                    }]
                }
            },
            {
                "type": "page",
                "id": "p-overflow",
                "root": {
                    "type": "box",
                    "width": 30.0,
                    "height": 15.0,
                    "child": {
                        "type": "table",
                        "tableStyle": "summary",
                        "columns": [{ "width": { "type": "pt", "value": 50.0 } }],
                        "rows": [{ "cells": [{ "runs": [{ "type": "text", "text": "Overflow \u{4E2D}" }] }] }]
                    }
                }
            }
        ]
    });
    let compiled_fail = compile(&to_json(&failing_spec), &fonts_1, &empty_images).unwrap();
    assert!(compiled_fail.has_errors());
    let codes: Vec<DiagnosticCode> = compiled_fail.diagnostics().iter().map(|d| d.code).collect();
    assert!(codes.contains(&DiagnosticCode::UnboundedSize));
    assert!(codes.contains(&DiagnosticCode::Overflow));
    assert!(codes.contains(&DiagnosticCode::MissingGlyph));
    assert!(matches!(
        compiled_fail.emit_pdf().unwrap_err(),
        F10Error::EmitBlocked {
            target: EmitTarget::Pdf,
            error_count,
        } if error_count.get() == compiled_fail.diagnostics().len()
    ));
}

#[test]
fn s12_scenario_5_consulting_12x6_hairline_slide_with_table_list_callout_and_footer() {
    let themes = json!({
        "light": {
            "colors": {
                "bg": "#ffffff",
                "surface": "#f3f4f6",
                "stripeBg": "#eef2ff",
                "sectionBg": "#e5e7eb",
                "ink": "#111827",
                "muted": "#6b7280",
                "navy": "#1e3a8a",
                "accent": "#2563eb",
                "hairline": "#9ca3af"
            },
            "fonts": {
                "sans": ["Instrument Sans"],
                "mono": ["JetBrains Mono"]
            },
            "textStyles": {
                "actionTitle": {
                    "fontRole": "sans",
                    "size": 15.0,
                    "weight": 700,
                    "leading": 19.0,
                    "color": "ink"
                },
                "subhead": {
                    "fontRole": "sans",
                    "size": 9.0,
                    "weight": 600,
                    "leading": 12.0,
                    "color": "navy"
                },
                "body": {
                    "fontRole": "sans",
                    "size": 8.5,
                    "weight": 400,
                    "leading": 11.5,
                    "color": "ink",
                    "linkColor": "accent",
                    "linkUnderline": true
                },
                "tblHdr": {
                    "fontRole": "sans",
                    "size": 7.5,
                    "weight": 700,
                    "leading": 10.0,
                    "color": "bg"
                },
                "tblNum": {
                    "fontRole": "sans",
                    "size": 7.5,
                    "weight": 400,
                    "leading": 10.0,
                    "color": "ink",
                    "linkColor": "accent",
                    "linkUnderline": false,
                    "tnum": true
                },
                "tblBoldNum": {
                    "fontRole": "sans",
                    "size": 7.5,
                    "weight": 700,
                    "leading": 10.0,
                    "color": "ink",
                    "tnum": true
                },
                "footer": {
                    "fontRole": "sans",
                    "size": 7.5,
                    "weight": 400,
                    "leading": 10.0,
                    "color": "muted"
                }
            },
            "tableStyles": {
                "financial": {
                    "cellPadding": { "top": 2.0, "right": 5.0, "bottom": 2.0, "left": 5.0 },
                    "headerPadding": { "top": 3.0, "right": 5.0, "bottom": 3.0, "left": 5.0 },
                    "valign": "center",
                    "textStyle": "tblNum",
                    "headerTextStyle": "tblHdr",
                    "sectionTextStyle": "tblBoldNum",
                    "subtotalTextStyle": "tblBoldNum",
                    "totalTextStyle": "tblBoldNum",
                    "baseFill": { "type": "solid", "color": "bg" },
                    "headerFill": { "type": "solid", "color": "navy" },
                    "stripeFill": { "type": "solid", "color": "stripeBg" },
                    "sectionFill": { "type": "solid", "color": "sectionBg" },
                    "subtotalFill": { "type": "solid", "color": "surface" },
                    "totalFill": { "type": "solid", "color": "surface" },
                    "topRule": { "type": "solid", "weight": 1.0, "color": "navy" },
                    "headerRowRule": { "type": "solid", "weight": 0.5, "color": "hairline" },
                    "headerBottom": { "type": "solid", "weight": 0.75, "color": "navy" },
                    "rowRule": { "type": "dotted", "weight": 0.5, "color": "hairline" },
                    "subtotalTop": { "type": "solid", "weight": 0.5, "color": "ink" },
                    "totalTop": { "type": "solid", "weight": 0.75, "color": "ink" },
                    "totalBottom": { "type": "double", "weight": 0.5, "gap": 1.0, "color": "navy" },
                    "colRule": { "type": "solid", "weight": 0.5, "color": "hairline" }
                }
            }
        },
        "dark": {
            "colors": {
                "bg": "#0f172a",
                "ink": "#f8fafc",
                "accent": "#38bdf8",
                "muted": "#94a3b8"
            },
            "fonts": {
                "sans": ["Instrument Sans"],
                "mono": ["JetBrains Mono"]
            },
            "textStyles": {
                "calloutTitle": {
                    "fontRole": "sans",
                    "size": 10.0,
                    "weight": 700,
                    "leading": 13.0,
                    "color": "accent"
                },
                "calloutBody": {
                    "fontRole": "sans",
                    "size": 8.5,
                    "weight": 400,
                    "leading": 12.0,
                    "color": "ink"
                }
            },
            "tableStyles": {}
        }
    });

    let financial_table = json!({
        "type": "table",
        "tableStyle": "financial",
        "label": "q4-pnl-table",
        "columns": [
            { "width": { "type": "fr", "weight": 2.0 } },
            { "width": { "type": "fr", "weight": 1.0 }, "align": "end" },
            { "width": { "type": "fr", "weight": 1.0 }, "align": "end" }
        ],
        "headers": [
            {
                "cells": [
                    { "runs": [{ "type": "text", "text": "Segment ($M)" }] },
                    { "colSpan": 2, "align": "center", "runs": [{ "type": "text", "text": "FY24-FY25" }] }
                ]
            },
            {
                "cells": [
                    { "runs": [{ "type": "text", "text": "Line Item" }] },
                    { "runs": [{ "type": "text", "text": "FY24" }] },
                    { "runs": [{ "type": "text", "text": "FY25" }] }
                ]
            }
        ],
        "rows": [
            {
                "cells": [
                    { "runs": [{ "type": "text", "text": "Licensing" }] },
                    { "runs": [{ "type": "text", "text": "500.0" }] },
                    { "runs": [{ "type": "text", "text": "620.0" }] }
                ]
            },
            {
                "kind": "section",
                "cells": [{ "colSpan": 3, "runs": [{ "type": "text", "text": "Operating Revenue" }] }]
            },
            {
                "cells": [
                    {
                        "runs": [
                            {
                                "type": "link",
                                "href": "https://example.com/cloud",
                                "runs": [{ "type": "text", "text": "Cloud Platform" }]
                            },
                            { "type": "sup", "runs": [{ "type": "text", "text": "1" }] }
                        ]
                    },
                    { "runs": [{ "type": "text", "text": "1,111.0" }] },
                    { "runs": [{ "type": "text", "text": "1,480.0" }] }
                ]
            },
            {
                "cells": [
                    { "runs": [{ "type": "text", "text": "Enterprise Advisory" }] },
                    { "runs": [{ "type": "text", "text": "8,888.0" }] },
                    { "runs": [{ "type": "text", "text": "9,120.0" }] }
                ]
            },
            {
                "kind": "subtotal",
                "cells": [
                    { "runs": [{ "type": "text", "text": "Core Subtotal" }] },
                    { "runs": [{ "type": "text", "text": "9,999.0" }] },
                    { "runs": [{ "type": "text", "text": "10,600.0" }] }
                ]
            },
            {
                "kind": "total",
                "cells": [
                    {
                        "runs": [{
                            "type": "link",
                            "href": "#consulting-slide",
                            "runs": [{ "type": "text", "text": "Consolidated Total" }]
                        }]
                    },
                    { "runs": [{ "type": "text", "text": "10,499.0" }] },
                    { "runs": [{ "type": "text", "text": "11,220.0" }] }
                ]
            }
        ]
    });

    let nested_list = json!({
        "type": "list",
        "textStyle": "body",
        "marker": { "type": "disc", "size": 3.5 },
        "markerColor": "navy",
        "indent": 12.0,
        "subIndent": 14.0,
        "itemGap": 4.0,
        "items": [
            {
                "runs": [
                    { "type": "strong", "runs": [{ "type": "text", "text": "Cloud expansion: " }] },
                    { "type": "text", "text": "+33% YoY driven by multi-year enterprise renewals." }
                ],
                "children": [
                    {
                        "runs": [{ "type": "text", "text": "Net dollar retention reached 118% across top-100 logos." }]
                    }
                ]
            },
            {
                "runs": [
                    { "type": "strong", "runs": [{ "type": "text", "text": "Margin discipline: " }] },
                    { "type": "text", "text": "Operating leverage lifted EBITDA margin by 210 bps." }
                ]
            }
        ]
    });

    let scoped_callout = json!({
        "type": "box",
        "theme": "dark",
        "fill": { "type": "solid", "color": "bg" },
        "padding": { "top": 12.0, "right": 14.0, "bottom": 12.0, "left": 14.0 },
        "radius": 4.0,
        "child": {
            "type": "stack",
            "gap": 6.0,
            "children": [
                {
                    "node": {
                        "type": "text",
                        "textStyle": "calloutTitle",
                        "runs": [{ "type": "text", "text": "EXECUTIVE TAKEAWAY" }]
                    }
                },
                {
                    "node": {
                        "type": "text",
                        "textStyle": "calloutBody",
                        "runs": [{ "type": "text", "text": "Recurring cloud mix shift positions FY26 free cash flow conversion above 82%." }]
                    }
                }
            ]
        }
    });

    let grid_children = json!([
        {
            "col": 0,
            "row": 0,
            "colSpan": 12,
            "rowSpan": 1,
            "node": {
                "type": "box",
                "padding": { "top": 8.0, "right": 8.0, "bottom": 8.0, "left": 8.0 },
                "stroke": { "bottom": { "weight": 0.5, "color": "hairline" } },
                "child": {
                    "type": "stack",
                    "gap": 4.0,
                    "children": [
                        {
                            "node": {
                                "type": "text",
                                "textStyle": "actionTitle",
                                "runs": [{ "type": "text", "text": "Cloud Acceleration Drove 6% Consolidated Revenue Growth in FY25" }]
                            }
                        },
                        {
                            "node": {
                                "type": "text",
                                "textStyle": "subhead",
                                "runs": [{ "type": "text", "text": "12x6 Consulting Hairline Exhibit — Segment P&L and Key Drivers" }]
                            }
                        }
                    ]
                }
            }
        },
        {
            "col": 0,
            "row": 1,
            "colSpan": 6,
            "rowSpan": 2,
            "node": {
                "type": "box",
                "padding": { "top": 8.0, "right": 12.0, "bottom": 8.0, "left": 4.0 },
                "align": "stretch",
                "stroke": {
                    "right": { "weight": 0.5, "color": "hairline" },
                    "bottom": { "weight": 0.5, "color": "hairline" }
                },
                "child": financial_table
            }
        },
        {
            "col": 6,
            "row": 1,
            "colSpan": 6,
            "rowSpan": 2,
            "node": {
                "type": "box",
                "padding": { "top": 8.0, "right": 4.0, "bottom": 8.0, "left": 12.0 },
                "align": "stretch",
                "stroke": {
                    "bottom": { "weight": 0.5, "color": "hairline" }
                },
                "child": {
                    "type": "stack",
                    "gap": 6.0,
                    "children": [
                        {
                            "node": {
                                "type": "text",
                                "textStyle": "subhead",
                                "runs": [{ "type": "text", "text": "Key Performance Drivers" }]
                            }
                        },
                        { "node": nested_list }
                    ]
                }
            }
        },
        {
            "col": 0,
            "row": 3,
            "colSpan": 6,
            "rowSpan": 2,
            "node": {
                "type": "box",
                "padding": { "top": 12.0, "right": 12.0, "bottom": 12.0, "left": 4.0 },
                "align": "stretch",
                "stroke": {
                    "right": { "weight": 0.5, "color": "hairline" }
                },
                "child": scoped_callout
            }
        },
        {
            "col": 6,
            "row": 3,
            "colSpan": 6,
            "rowSpan": 2,
            "node": {
                "type": "box",
                "padding": { "top": 12.0, "right": 4.0, "bottom": 12.0, "left": 12.0 },
                "child": {
                    "type": "stack",
                    "gap": 6.0,
                    "children": [
                        {
                            "node": {
                                "type": "text",
                                "textStyle": "subhead",
                                "runs": [{ "type": "text", "text": "Methodology & Notes" }]
                            }
                        },
                        {
                            "node": {
                                "type": "text",
                                "textStyle": "body",
                                "runs": [
                                    { "type": "sup", "runs": [{ "type": "text", "text": "1" }] },
                                    { "type": "text", "text": " Constant-currency figures audited per management reporting conventions." }
                                ]
                            }
                        }
                    ]
                }
            }
        },
        {
            "col": 0,
            "row": 5,
            "colSpan": 12,
            "rowSpan": 1,
            "node": {
                "type": "box",
                "padding": { "top": 8.0, "right": 4.0, "bottom": 4.0, "left": 4.0 },
                "stroke": { "top": { "weight": 0.5, "color": "hairline" } },
                "align": "stretch",
                "child": {
                    "type": "row",
                    "justify": "space-between",
                    "children": [
                        {
                            "node": {
                                "type": "text",
                                "textStyle": "footer",
                                "runs": [{ "type": "text", "text": "Source: Company filings, internal FP&A model." }]
                            }
                        },
                        {
                            "node": {
                                "type": "text",
                                "textStyle": "footer",
                                "runs": [
                                    { "type": "text", "text": "Page " },
                                    { "type": "pageNumber" },
                                    { "type": "text", "text": " of " },
                                    { "type": "totalPages" }
                                ]
                            }
                        }
                    ]
                }
            }
        }
    ]);

    let spec = json!({
        "metadata": { "title": "Consulting Hairline Stress Spread" },
        "defaultPageSize": { "width": 960.0, "height": 540.0 },
        "themes": themes,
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
                    "children": grid_children
                }
            }
        }]
    });

    let spec_json = to_json(&spec);
    let fonts_1 = default_latin_fonts();
    let fonts_2 = default_latin_fonts();
    let empty_images = ImageAssets::new();
    let c1 = compile(&spec_json, &fonts_1, &empty_images).unwrap();
    let c2 = compile(&spec_json, &fonts_2, &empty_images).unwrap();
    assert!(
        c1.diagnostics().is_empty(),
        "expected zero diagnostics on Scenario 5 spread, got {:?}",
        c1.diagnostics()
    );
    assert!(!c1.has_errors());

    let pdf_1 = c1.emit_pdf().unwrap();
    let pdf_2 = c2.emit_pdf().unwrap();
    assert_eq!(pdf_1, pdf_2);

    let parsed = ParsedPdf::parse(&pdf_1);
    let page_id = parsed.page_ids()[0];
    assert_eq!(parsed.page_media_box(page_id), [0.0, 0.0, 960.0, 540.0]);

    // Verify all 0.5pt hairline segments meet cleanly at top T-junction (480, 114),
    // 4-way interior corner (480, 270), and bottom T-junction (480, 426) with zero notches or seam drift.
    let stream = parsed.page_content_stream(page_id);
    let tokens = tokenize_content_stream(stream.as_bytes());
    let has_seg = |ex1: f32, ey1: f32, ex2: f32, ey2: f32| {
        tokens.windows(6).any(|w| {
            matches!(
                w,
                [
                    StreamToken::Number(x1),
                    StreamToken::Number(y1),
                    StreamToken::Op(op1),
                    StreamToken::Number(x2),
                    StreamToken::Number(y2),
                    StreamToken::Op(op2),
                ] if (*x1 - ex1).abs() < 0.01
                    && (*y1 - ey1).abs() < 0.01
                    && op1 == "m"
                    && (*x2 - ex2).abs() < 0.01
                    && (*y2 - ey2).abs() < 0.01
                    && op2 == "l"
            )
        })
    };

    // Header bottom: x = 36..924, y = 36 + 78 - 0.25 = 113.75 (meets top-left right at y = 114.0).
    assert!(
        has_seg(36.0, 113.75, 924.0, 113.75),
        "missing header bottom hairline"
    );
    // Top-left right: x = 36 + 444 - 0.25 = 479.75, y = 114..270.
    assert!(
        has_seg(479.75, 114.0, 479.75, 270.0),
        "missing top-left vertical hairline"
    );
    // Bottom-left right: x = 479.75, y = 270..426 (meets top-left right cleanly at y = 270.0).
    assert!(
        has_seg(479.75, 270.0, 479.75, 426.0),
        "missing bottom-left vertical hairline"
    );
    // Top-left bottom: x = 36..480, y = 36 + 234 - 0.25 = 269.75.
    assert!(
        has_seg(36.0, 269.75, 480.0, 269.75),
        "missing top-left horizontal hairline"
    );
    // Top-right bottom: x = 480..924, y = 269.75 (meets top-left bottom cleanly at x = 480.0).
    assert!(
        has_seg(480.0, 269.75, 924.0, 269.75),
        "missing top-right horizontal hairline"
    );
    // Footer top: x = 36..924, y = 36 + 390 + 0.25 = 426.25 (meets bottom-left right at y = 426.0).
    assert!(
        has_seg(36.0, 426.25, 924.0, 426.25),
        "missing footer top hairline"
    );

    // Verify financial table Double bottom rule (2 horizontal lines 1.5pt apart within top-left quadrant x = 40..467.5).
    let table_horiz_ys: Vec<f32> = tokens
        .windows(6)
        .filter_map(|w| match w {
            [
                StreamToken::Number(x1),
                StreamToken::Number(y1),
                StreamToken::Op(op1),
                StreamToken::Number(x2),
                StreamToken::Number(y2),
                StreamToken::Op(op2),
            ] if op1 == "m"
                && op2 == "l"
                && (*y1 - *y2).abs() < 0.005
                && (*x1 - 40.0).abs() < 0.1
                && (*x2 - 467.5).abs() < 0.2 =>
            {
                Some(*y1)
            }
            _ => None,
        })
        .collect();
    assert!(
        table_horiz_ys
            .windows(2)
            .any(|pair| ((pair[1] - pair[0]).abs() - 1.5).abs() < 0.02),
        "expected Double totalBottom rule (weight 0.5 + gap 1.0 = 1.5pt center delta) in {table_horiz_ys:?}"
    );

    // Verify segmented interior vertical `colRule`s inside the top-left financial table (`x` strictly within 40..467.5):
    // 2 interior column boundaries each split around the `colSpan: 3` section row (and col 1|2 also around `colSpan: 2` header) -> 4 vertical segments.
    let table_vert_segs: Vec<(f32, f32, f32)> = tokens
        .windows(6)
        .filter_map(|w| match w {
            [
                StreamToken::Number(x1),
                StreamToken::Number(y1),
                StreamToken::Op(op1),
                StreamToken::Number(x2),
                StreamToken::Number(y2),
                StreamToken::Op(op2),
            ] if op1 == "m"
                && op2 == "l"
                && (*x1 - *x2).abs() < 0.005
                && *x1 > 45.0
                && *x1 < 460.0
                && (*y2 - *y1).abs() > 5.0 =>
            {
                Some((*x1, *y1, *y2))
            }
            _ => None,
        })
        .collect();
    assert_eq!(
        table_vert_segs.len(),
        4,
        "expected 4 segmented vertical colRule strokes across 2 interior boundaries, got {table_vert_segs:?}"
    );

    // Verify `section` resets stripe parity `1 -> 0` in the emitted PDF cell fills:
    // - Body row 0 (`Licensing`, parity 0 -> advances to 1) uses `baseFill` (`#ffffff`, `1 1 1 rg`).
    // - Body row 1 (`Operating Revenue`, `section`) uses `sectionFill` (`#e5e7eb`) and resets parity `1 -> 0`.
    // - Body row 2 (`Cloud Platform`, post-reset parity 0) uses `baseFill` (`#ffffff`), NOT `stripeFill`.
    // - Body row 3 (`Enterprise Advisory`, parity 1) uses `stripeFill` (`#eef2ff`).
    let mut active_rgb = (0.0_f32, 0.0_f32, 0.0_f32);
    let mut rgb_stack: Vec<(f32, f32, f32)> = Vec::new();
    let mut ops_buf: Vec<StreamToken> = Vec::new();
    let mut path_start_y: Option<f32> = None;
    let mut base_fill_ys: Vec<f32> = Vec::new();
    let mut section_fill_ys: Vec<f32> = Vec::new();
    let mut stripe_fill_ys: Vec<f32> = Vec::new();
    let matches_rgb = |actual: (f32, f32, f32), (r, g, b): (u8, u8, u8)| {
        (actual.0 - f32::from(r) / 255.0).abs() < 0.01
            && (actual.1 - f32::from(g) / 255.0).abs() < 0.01
            && (actual.2 - f32::from(b) / 255.0).abs() < 0.01
    };
    for tok in &tokens {
        match tok {
            StreamToken::Op(op) => {
                match op.as_str() {
                    "q" => rgb_stack.push(active_rgb),
                    "Q" => {
                        if let Some(prev) = rgb_stack.pop() {
                            active_rgb = prev;
                        }
                        path_start_y = None;
                    }
                    "rg" if ops_buf.len() >= 3 => {
                        if let (
                            StreamToken::Number(r),
                            StreamToken::Number(g),
                            StreamToken::Number(b),
                        ) = (
                            &ops_buf[ops_buf.len() - 3],
                            &ops_buf[ops_buf.len() - 2],
                            &ops_buf[ops_buf.len() - 1],
                        ) {
                            active_rgb = (*r, *g, *b);
                        }
                    }
                    "g" if !ops_buf.is_empty() => {
                        if let Some(StreamToken::Number(v)) = ops_buf.last() {
                            active_rgb = (*v, *v, *v);
                        }
                    }
                    "m" if ops_buf.len() >= 2 && path_start_y.is_none() => {
                        if let (StreamToken::Number(x), StreamToken::Number(y)) =
                            (&ops_buf[ops_buf.len() - 2], &ops_buf[ops_buf.len() - 1])
                            && *x >= 39.5
                            && *x <= 468.0
                            && *y >= 120.0
                            && *y <= 265.0
                        {
                            path_start_y = Some(*y);
                        }
                    }
                    "re" if ops_buf.len() >= 4 => {
                        if let (StreamToken::Number(x), StreamToken::Number(y)) =
                            (&ops_buf[ops_buf.len() - 4], &ops_buf[ops_buf.len() - 3])
                            && *x >= 39.5
                            && *x <= 468.0
                            && *y >= 120.0
                            && *y <= 265.0
                        {
                            path_start_y = Some(*y);
                        }
                    }
                    "f" | "f*" => {
                        if let Some(y) = path_start_y.take() {
                            if matches_rgb(active_rgb, (0xff, 0xff, 0xff)) {
                                base_fill_ys.push(y);
                            } else if matches_rgb(active_rgb, (0xe5, 0xe7, 0xeb)) {
                                section_fill_ys.push(y);
                            } else if matches_rgb(active_rgb, (0xee, 0xf2, 0xff)) {
                                stripe_fill_ys.push(y);
                            }
                        }
                    }
                    "S" | "n" | "B" | "B*" => {
                        path_start_y = None;
                    }
                    _ => {}
                }
                ops_buf.clear();
            }
            other => ops_buf.push(other.clone()),
        }
    }
    assert_eq!(
        section_fill_ys.len(),
        1,
        "expected 1 spanning section fill rect, got {section_fill_ys:?}"
    );
    assert_eq!(
        base_fill_ys.len(),
        6,
        "expected 6 baseFill cell rects (3 before section + 3 after 1->0 reset), got {base_fill_ys:?}"
    );
    assert_eq!(
        stripe_fill_ys.len(),
        3,
        "expected 3 stripeFill cell rects strictly on odd data row after reset, got {stripe_fill_ys:?}"
    );
    let sec_y = section_fill_ys[0];
    let pre_sec_y = base_fill_ys[0];
    let post_reset_base_y = base_fill_ys[3];
    let stripe_y = stripe_fill_ys[0];
    assert!(
        pre_sec_y < sec_y && sec_y < post_reset_base_y && post_reset_base_y < stripe_y,
        "expected Licensing(base y={pre_sec_y}) < section(y={sec_y}) < Cloud(post-reset base y={post_reset_base_y}) < Advisory(stripe y={stripe_y})"
    );

    // Verify extracted text across header, financial table, nested list, dark callout, and footer.
    let extracted = parsed.extract_page_text(page_id);
    for expected in [
        "Cloud Acceleration Drove 6% Consolidated Revenue Growth in FY25",
        "FY24-FY25",
        "Licensing",
        "Operating Revenue",
        "Cloud Platform",
        "1,111.0",
        "8,888.0",
        "Core Subtotal",
        "Consolidated Total",
        "11,220.0",
        "Net dollar retention reached 118%",
        "EXECUTIVE TAKEAWAY",
        "Page 1 of 1",
    ] {
        assert!(
            extracted.contains(expected),
            "missing expected text {expected:?} in {extracted:?}"
        );
    }

    // Verify external URL and internal anchor links inside the financial table.
    let links = parsed.page_link_annotations(page_id);
    assert!(
        links
            .iter()
            .any(|a| a.target == ParsedLinkTarget::Uri("https://example.com/cloud".to_owned())),
        "expected external cloud URI link, got {links:?}"
    );
    assert!(
        links
            .iter()
            .any(|a| a.target == ParsedLinkTarget::NamedDest("consulting-slide".to_owned())),
        "expected internal #consulting-slide anchor link, got {links:?}"
    );
}

#[test]
fn s12_scenario_6_dark_photo_scrim_cover_stress_fixture() {
    let dark_themes = json!({
        "dark": {
            "colors": {
                "bg": "#0f172a",
                "ink": "#f8fafc",
                "muted": "#cbd5e1",
                "accent": "#38bdf8",
                "scrimTop": "#0f172a40",
                "scrimBottom": "#0f172ae6"
            },
            "fonts": {
                "sans": ["Instrument Sans"],
                "mono": ["JetBrains Mono"]
            },
            "textStyles": {
                "coverTitle": {
                    "fontRole": "sans",
                    "size": 34.0,
                    "weight": 700,
                    "leading": 40.0,
                    "color": "ink"
                },
                "coverSubtitle": {
                    "fontRole": "sans",
                    "size": 14.0,
                    "weight": 400,
                    "leading": 20.0,
                    "color": "muted"
                }
            },
            "tableStyles": {}
        }
    });

    let build_cover_spec = |badge_key: &str| {
        json!({
            "metadata": { "title": "FY25 Strategic Outlook" },
            "defaultPageSize": { "width": 960.0, "height": 540.0 },
            "themes": dark_themes,
            "defaultTheme": "dark",
            "pages": [{
                "type": "page",
                "id": "cover",
                "theme": "dark",
                "bookmark": "Cover — FY25 Strategic Outlook",
                "root": {
                    "type": "layer",
                    "label": "cover-layer",
                    "children": [
                        {
                            "align": "stretch",
                            "valign": "stretch",
                            "node": {
                                "type": "image",
                                "key": "hero_photo",
                                "fit": "cover",
                                "label": "bg-photo"
                            }
                        },
                        {
                            "align": "stretch",
                            "valign": "stretch",
                            "node": {
                                "type": "box",
                                "label": "gradient-scrim",
                                "fill": {
                                    "type": "linearGradient",
                                    "start": { "x": 0.0, "y": 0.0 },
                                    "end": { "x": 0.0, "y": 1.0 },
                                    "stops": [
                                        { "offset": 0.0, "color": "scrimTop" },
                                        { "offset": 1.0, "color": "scrimBottom" }
                                    ]
                                }
                            }
                        },
                        {
                            "align": "stretch",
                            "valign": "end",
                            "inset": { "top": 48.0, "right": 56.0, "bottom": 56.0, "left": 56.0 },
                            "node": {
                                "type": "stack",
                                "gap": 12.0,
                                "align": "stretch",
                                "children": [
                                    {
                                        "node": {
                                            "type": "box",
                                            "width": 72.0,
                                            "child": {
                                                "type": "rule",
                                                "direction": "horizontal",
                                                "weight": 3.0,
                                                "color": "accent"
                                            }
                                        }
                                    },
                                    {
                                        "node": {
                                            "type": "text",
                                            "textStyle": "coverTitle",
                                            "runs": [{ "type": "text", "text": "FY25 Strategic Outlook" }]
                                        }
                                    },
                                    {
                                        "node": {
                                            "type": "text",
                                            "textStyle": "coverSubtitle",
                                            "runs": [{ "type": "text", "text": "Capital Allocation, Cloud Margin Expansion, and Regional Growth" }]
                                        }
                                    }
                                ]
                            }
                        },
                        {
                            "align": "end",
                            "valign": "start",
                            "inset": { "top": 36.0, "right": 56.0, "bottom": 0.0, "left": 0.0 },
                            "node": {
                                "type": "box",
                                "width": 48.0,
                                "height": 48.0,
                                "align": "stretch",
                                "valign": "stretch",
                                "child": {
                                    "type": "image",
                                    "key": badge_key,
                                    "fit": "contain",
                                    "label": "corner-badge"
                                }
                            }
                        }
                    ]
                }
            }]
        })
    };

    let mut images = ImageAssets::new();
    images.insert("hero_photo", make_jpeg(160, 120));
    images.insert("png_badge", make_png_rgb(24, 24));

    let spec_json = to_json(&build_cover_spec("png_badge"));
    let fonts_1 = default_latin_fonts();
    let fonts_2 = default_latin_fonts();
    let c1 = compile(&spec_json, &fonts_1, &images).unwrap();
    let c2 = compile(&spec_json, &fonts_2, &images).unwrap();
    assert!(
        c1.diagnostics().is_empty(),
        "expected zero diagnostics on Scenario 6 cover, got {:?}",
        c1.diagnostics()
    );
    assert!(!c1.has_errors());

    let pdf_1 = c1.emit_pdf().unwrap();
    let pdf_2 = c2.emit_pdf().unwrap();
    assert_eq!(pdf_1, pdf_2);

    let parsed = ParsedPdf::parse(&pdf_1);
    let page_id = parsed.page_ids()[0];
    assert_eq!(parsed.page_media_box(page_id), [0.0, 0.0, 960.0, 540.0]);

    // Verify /DCTDecode (JPEG), /ShadingType 2 (linear gradient scrim), scrim /SMask on ExtGState
    // (with opaque RGB PNG badge emitting zero image /SMask), and /Outlines.
    assert!(
        parsed
            .image_xobject_ids()
            .iter()
            .any(|&id| extract_name_value(&parsed.obj(id).dict, "Filter") == Some("DCTDecode")),
        "expected /DCTDecode JPEG XObject on dark photo cover"
    );
    assert!(
        parsed
            .image_xobject_ids()
            .iter()
            .all(|&id| !parsed.obj(id).dict.contains("/SMask")),
        "opaque JPEG + RGB PNG badge must emit zero image /SMask so scrim /SMask is isolated"
    );
    assert!(
        parsed
            .objects
            .values()
            .any(|obj| extract_usize(&obj.dict, "ShadingType") == Some(2)),
        "expected /ShadingType 2 axial shading for RGBA LinearGradient scrim"
    );
    let page_resources = parsed.resolve_resources_dict(&parsed.obj(page_id).dict);
    let has_extgstate_smask = parsed.objects.values().any(|obj| {
        extract_name_value(&obj.dict, "Type") == Some("ExtGState") && obj.dict.contains("/SMask")
    });
    assert!(
        page_resources.contains("/ExtGState") && has_extgstate_smask,
        "expected /ExtGState object with /SMask soft mask for RGBA LinearGradient scrim (page resources: {page_resources})"
    );
    assert_eq!(
        parsed.outlines(),
        Some(vec![ParsedOutlineItem {
            title: "Cover — FY25 Strategic Outlook".to_owned(),
            dest: ParsedXyzDest {
                page_obj_id: page_id,
                x: 0.0,
                y: 540.0,
                zoom: Some(0.0),
            },
        }])
    );

    // Verify strict content-stream paint order: background image `Do` -> gradient scrim `f` -> foreground text `BT`.
    let tokens = tokenize_content_stream(parsed.page_content_stream(page_id).as_bytes());
    let first_do = tokens
        .iter()
        .position(|t| matches!(t, StreamToken::Op(op) if op == "Do"))
        .expect("expected background image Do");
    let first_fill_after_do = tokens
        .iter()
        .enumerate()
        .skip(first_do + 1)
        .find_map(|(idx, t)| {
            matches!(t, StreamToken::Op(op) if op == "f" || op == "f*").then_some(idx)
        })
        .expect("expected gradient scrim fill `f` after background image Do");
    let first_bt = tokens
        .iter()
        .position(|t| matches!(t, StreamToken::Op(op) if op == "BT"))
        .expect("expected foreground text BT");
    assert!(
        first_do < first_fill_after_do && first_fill_after_do < first_bt,
        "expected image Do ({first_do}) -> gradient scrim f ({first_fill_after_do}) -> foreground text BT ({first_bt})"
    );

    let extracted = parsed.extract_page_text(page_id);
    assert!(extracted.contains("FY25 Strategic Outlook"));
    assert!(extracted.contains("Capital Allocation, Cloud Margin Expansion, and Regional Growth"));

    // Optional SVG corner logo assertion when `svg` feature is enabled.
    #[cfg(feature = "svg")]
    {
        images.insert(
            "svg_badge",
            br##"<svg xmlns="http://www.w3.org/2000/svg" width="48" height="48">
                <rect x="2" y="2" width="44" height="44" rx="8" fill="#38bdf8"/>
                <circle cx="24" cy="24" r="10" fill="#0f172a"/>
            </svg>"##
                .as_slice(),
        );
        let svg_json = to_json(&build_cover_spec("svg_badge"));
        let sc1 = compile(&svg_json, &fonts_1, &images).unwrap();
        let sc2 = compile(&svg_json, &fonts_2, &images).unwrap();
        assert!(sc1.diagnostics().is_empty());
        let spdf_1 = sc1.emit_pdf().unwrap();
        let spdf_2 = sc2.emit_pdf().unwrap();
        assert_eq!(spdf_1, spdf_2);

        let sparsed = ParsedPdf::parse(&spdf_1);
        assert_eq!(
            sparsed.image_xobject_ids().len(),
            1,
            "SVG cover embeds only the JPEG hero photo as an Image XObject"
        );
        assert_eq!(
            sparsed.form_xobject_ids().len(),
            parsed.form_xobject_ids().len() + 1,
            "SVG cover adds exactly 1 isolated Form XObject for the vector corner badge"
        );
        assert!(sparsed.objects.values().any(|obj| {
            extract_name_value(&obj.dict, "Type") == Some("ExtGState")
                && obj.dict.contains("/SMask")
        }));
        assert!(sparsed.outlines().is_some());
    }
}

#[test]
fn audit_facade_end_to_end_summary_layout_markdown_filtering_and_determinism() {
    let fonts_1 = default_latin_fonts();
    let fonts_2 = default_latin_fonts();
    let mut images = ImageAssets::new();
    images.insert("hero_photo", make_jpeg(800, 600));

    let mut themes = standard_themes();
    themes["light"]["tableStyles"]["compact"] = json!({
        "cellPadding": { "top": 4.0, "right": 6.0, "bottom": 4.0, "left": 6.0 },
        "textStyle": "body",
        "headerBottom": { "type": "solid", "weight": 1.0, "color": "ink" }
    });
    themes["dark"] = json!({
        "colors": { "bg": "#0f172a", "ink": "#f8fafc", "accent": "#38bdf8" },
        "fonts": { "sans": ["Instrument Sans"], "mono": ["JetBrains Mono"] },
        "textStyles": {
            "body": { "fontRole": "sans", "size": 10.0, "weight": 400, "leading": 14.0, "color": "ink" },
            "heading": { "fontRole": "sans", "size": 16.0, "weight": 700, "leading": 20.0, "color": "ink" }
        },
        "tableStyles": {}
    });

    let right_table = json!({
        "type": "table",
        "tableStyle": "compact",
        "columns": [
            { "width": { "type": "pt", "value": 160.0 }, "align": "start" },
            { "width": { "type": "fr", "weight": 1.0 }, "align": "end" },
            { "width": { "type": "fr", "weight": 1.0 }, "align": "end" }
        ],
        "headers": [{
            "cells": [
                { "runs": [{ "type": "text", "text": "Region" }] },
                { "runs": [{ "type": "text", "text": "FY24" }] },
                { "runs": [{ "type": "text", "text": "FY25" }] }
            ]
        }],
        "rows": [{
            "kind": "data",
            "cells": [
                { "runs": [{ "type": "text", "text": "EMEA" }] },
                { "runs": [{ "type": "text", "text": "$84M" }] },
                { "runs": [{ "type": "text", "text": "$102M" }] }
            ]
        }]
    });

    let page_slide = json!({
        "type": "page",
        "id": "consulting-slide",
        "size": { "width": 960.0, "height": 540.0 },
        "bookmark": "Operating Summary",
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
                            "stroke": { "bottom": { "weight": 0.5, "color": "ink" } },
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
                            "stroke": { "right": { "weight": 0.5, "color": "ink" } },
                            "child": {
                                "type": "text",
                                "textStyle": "body",
                                "runs": [{ "type": "text", "text": "Left exhibit panel: North America enterprise software revenue expanded 18.4% YoY on strong net retention." }]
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
                            "child": right_table
                        }
                    }
                ]
            }
        }
    });

    let page_cover = json!({
        "type": "page",
        "id": "cover-hero",
        "pageNumber": "A-1",
        "theme": "dark",
        "fill": { "type": "solid", "color": "bg" },
        "root": {
            "type": "layer",
            "children": [
                {
                    "align": "stretch",
                    "valign": "stretch",
                    "node": { "type": "image", "key": "hero_photo", "fit": "cover" }
                },
                {
                    "align": "start",
                    "valign": "end",
                    "inset": { "top": 24.0, "right": 24.0, "bottom": 24.0, "left": 24.0 },
                    "node": {
                        "type": "text",
                        "label": "cover-title",
                        "textStyle": "heading",
                        "runs": [{ "type": "text", "text": "Annual Strategy Deck" }]
                    }
                }
            ]
        }
    });

    let spec = json!({
        "metadata": { "title": "Board Briefing" },
        "defaultPageSize": { "width": 595.0, "height": 842.0 },
        "themes": themes,
        "defaultTheme": "light",
        "pages": [
            page_slide,
            page_cover,
            { "type": "page", "id": "notes" }
        ]
    });
    let spec_json = to_json(&spec);

    let compiled_1 = compile(&spec_json, &fonts_1, &images).unwrap();
    let compiled_2 = compile(&spec_json, &fonts_2, &images).unwrap();

    // Summary public contract & determinism.
    let summary_1: DocumentSummary = compiled_1.summary();
    let summary_2: DocumentSummary = compiled_2.summary();
    assert_eq!(summary_1, summary_2);
    assert!(summary_1.can_emit_pdf);
    assert_eq!(summary_1.page_count, 3);
    assert_eq!(summary_1.error_count, 0);
    assert_eq!(summary_1.warning_count, 0);
    let page_2: &PageSummary = &summary_1.pages[1];
    assert_eq!(page_2.page, NonZeroU32::new(2).unwrap());
    assert_eq!(page_2.page_id.as_deref(), Some("cover-hero"));
    assert_eq!(page_2.page_number, "A-1");
    assert_eq!(page_2.theme, "dark");
    assert_eq!(summary_1.pages[2].node_count, 0);

    // Clean document emits valid deterministic PDF alongside audit facade.
    assert_eq!(
        compiled_1.emit_pdf().unwrap(),
        compiled_2.emit_pdf().unwrap()
    );

    // Collapsed vs Expanded layout Markdown determinism & content.
    let md_collapsed_1 = compiled_1
        .to_markdown(MarkdownView::Layout, &MarkdownOptions::default())
        .unwrap();
    let md_collapsed_2 = compiled_2
        .to_markdown(MarkdownView::Layout, &MarkdownOptions::default())
        .unwrap();
    assert_eq!(md_collapsed_1, md_collapsed_2);
    assert!(md_collapsed_1.starts_with(
        "# Board Briefing\nPages: 3 | Nodes: 11 | Errors: 0 | Warnings: 0 | Emit PDF: ok\n"
    ));
    assert!(md_collapsed_1.contains("| cols: 12x74pt | rows: 6x78pt |"));
    assert!(md_collapsed_1.contains(
        "  - [0,1 6x5] `box` [36,114 444x390pt] | inner: 423.5x370pt | slack: +342pt v\n"
    ));
    assert!(md_collapsed_1.contains("    - `text` [44,124 "));
    assert!(md_collapsed_1.contains("[6,1 6x5] `table` [492,124 "));
    assert!(md_collapsed_1.contains("| compact | 3c x 2r (1h+1b) | cols: 160pt, 2x132pt"));
    assert!(md_collapsed_1.contains("## Page 2 (`cover-hero`, number=\"A-1\")\n"));
    assert!(md_collapsed_1.contains("| key=\"hero_photo\" | JPEG 800x600 | fit=cover (cropped)"));
    assert!(md_collapsed_1.contains("## Page 3 (`notes`)\n"));
    assert!(md_collapsed_1.ends_with("_(empty)_\n"));

    let md_expanded = compiled_1
        .to_markdown(
            MarkdownView::Layout,
            &MarkdownOptions {
                pages: Some(vec![PageSelector::Id("consulting-slide".to_owned())]),
                wrappers: WrapperDisplay::Expanded,
            },
        )
        .unwrap();
    assert!(md_expanded.contains("- `box` [0,0 960x540pt] | inner: 888x468pt\n"));
    assert!(md_expanded.contains(
        "    - [0,1 6x5] `box` [36,114 444x390pt] | inner: 423.5x370pt | slack: +342pt v\n"
    ));
    assert!(!md_expanded.contains("## Page 2"));

    // Page filtering deduplication, empty allowlist, and invalid selector fail-fast.
    let md_filtered = compiled_1
        .to_markdown(
            MarkdownView::Layout,
            &MarkdownOptions {
                pages: Some(vec![
                    PageSelector::Id("notes".to_owned()),
                    PageSelector::Number(NonZeroU32::new(1).unwrap()),
                    PageSelector::Id("consulting-slide".to_owned()),
                ]),
                wrappers: WrapperDisplay::Collapsed,
            },
        )
        .unwrap();
    let p1 = md_filtered.find("## Page 1 (`consulting-slide`)").unwrap();
    let p3 = md_filtered.find("## Page 3 (`notes`)").unwrap();
    assert!(p1 < p3);
    assert_eq!(md_filtered.matches("## Page 1").count(), 1);
    assert!(!md_filtered.contains("## Page 2"));

    let md_empty = compiled_1
        .to_markdown(
            MarkdownView::Layout,
            &MarkdownOptions {
                pages: Some(vec![]),
                wrappers: WrapperDisplay::Collapsed,
            },
        )
        .unwrap();
    assert_eq!(
        md_empty,
        "# Board Briefing\nPages: 3 | Nodes: 11 | Errors: 0 | Warnings: 0 | Emit PDF: ok\n"
    );

    let bad_err = compiled_1
        .to_markdown(
            MarkdownView::Layout,
            &MarkdownOptions {
                pages: Some(vec![PageSelector::Number(NonZeroU32::new(99).unwrap())]),
                wrappers: WrapperDisplay::Collapsed,
            },
        )
        .unwrap_err();
    assert_eq!(bad_err.code(), ErrorCode::InvalidPageSelector);
    assert_eq!(bad_err.ast_path(), None);
}

#[test]
fn audit_facade_end_to_end_failing_document_blocks_pdf_and_reports_deduplicated_diagnostics() {
    let fonts = default_latin_fonts();
    let images = ImageAssets::new();
    let spec = json!({
        "metadata": { "title": "Failing Audit" },
        "defaultPageSize": { "width": 200.0, "height": 120.0 },
        "themes": standard_themes(),
        "defaultTheme": "light",
        "pages": [
            {
                "type": "page",
                "id": "p1",
                "root": {
                    "type": "box",
                    "label": "clip-card",
                    "width": 32.0,
                    "height": 10.0,
                    "child": {
                        "type": "text",
                        "label": "overflow-copy",
                        "textStyle": "body",
                        "runs": [{ "type": "text", "text": "UnbreakableSuperLongIdentifier 中文\nLine2" }]
                    }
                }
            },
            {
                "type": "page",
                "id": "p2",
                "root": {
                    "type": "text",
                    "textStyle": "body",
                    "runs": [{ "type": "text", "text": "Healthy page" }]
                }
            }
        ]
    });

    let compiled = compile(&to_json(&spec), &fonts, &images).unwrap();
    let summary = compiled.summary();
    assert!(!summary.can_emit_pdf);
    assert_eq!(summary.error_count, 3);
    assert_eq!(
        summary.diagnostics_by_code.get(&DiagnosticCode::Overflow),
        Some(&2)
    );
    assert_eq!(
        summary
            .diagnostics_by_code
            .get(&DiagnosticCode::MissingGlyph),
        Some(&1)
    );
    assert_eq!(
        compiled.emit_pdf().unwrap_err().code(),
        ErrorCode::EmitBlocked
    );

    let md = compiled
        .to_markdown(MarkdownView::Layout, &MarkdownOptions::default())
        .unwrap();
    assert!(md.starts_with(
        "# Failing Audit\nPages: 2 | Nodes: 3 | Errors: 3 | Warnings: 0 | Emit PDF: blocked\n\n## Diagnostics\n\n"
    ));
    let text_line = md
        .lines()
        .find(|line| line.contains("`text` (`overflow-copy`)"))
        .expect("expected overflow-copy line");
    assert!(text_line.contains("| overflow: +"));
    assert!(text_line.contains("| !OVERFLOW, !MISSING_GLYPH |"));
    assert_eq!(text_line.matches("!OVERFLOW").count(), 1);
}

// ---------------------------------------------------------------------------
// S14: Debug X-Ray PDF (`emit_debug_pdf`) public API integration tests
// ---------------------------------------------------------------------------

#[test]
fn s14_scenario_1_and_2_debug_xray_failing_overflow_and_all_pass3_errors() {
    let fonts = default_latin_fonts();
    let mut images = ImageAssets::new();
    images.insert("img", make_png_rgb(8, 8));

    let spec = json!({
        "metadata": { "title": "S14 Failure Matrix" },
        "defaultPageSize": { "width": 320.0, "height": 180.0 },
        "themes": standard_themes(),
        "defaultTheme": "light",
        "pages": [
            {
                "type": "page",
                "id": "overflow-page",
                "root": {
                    "type": "stack",
                    "label": "overflow-stack",
                    "children": [
                        { "node": { "type": "box", "width": 340.0, "height": 120.0 } },
                        { "node": { "type": "box", "width": 160.0, "height": 84.0 } }
                    ]
                }
            },
            {
                "type": "page",
                "id": "diagnostics-page",
                "root": {
                    "type": "stack",
                    "gap": 4.0,
                    "children": [
                        { "node": { "type": "layer", "label": "unbounded-layer", "children": [] } },
                        {
                            "node": {
                                "type": "row",
                                "children": [
                                    { "node": { "type": "image", "label": "unbounded-img", "key": "img" } }
                                ]
                            }
                        },
                        {
                            "node": {
                                "type": "grid",
                                "columns": [{ "type": "pt", "value": 80.0 }],
                                "rows": [{ "type": "pt", "value": 24.0 }],
                                "children": [
                                    { "col": 0, "row": 0, "node": { "type": "box", "width": 40.0, "height": 16.0 } },
                                    { "col": 0, "row": 0, "node": { "type": "box", "label": "grid-hit", "width": 40.0, "height": 16.0 } },
                                    { "col": 3, "row": 0, "node": { "type": "box", "label": "grid-oob", "width": 40.0, "height": 16.0 } }
                                ]
                            }
                        },
                        {
                            "node": {
                                "type": "list",
                                "label": "marker-list",
                                "textStyle": "body",
                                "marker": { "type": "number", "start": 100, "suffix": "." },
                                "indent": 2.0,
                                "subIndent": 8.0,
                                "items": [{ "runs": [{ "type": "text", "text": "Row 中文" }] }]
                            }
                        },
                        {
                            "node": {
                                "type": "box",
                                "width": 80.0,
                                "height": 20.0,
                                "child": {
                                    "type": "layer",
                                    "label": "inset-layer",
                                    "children": [{
                                        "inset": { "top": 15.0, "right": 50.0, "bottom": 15.0, "left": 50.0 },
                                        "node": { "type": "box", "width": 8.0, "height": 8.0 }
                                    }]
                                }
                            }
                        }
                    ]
                }
            }
        ]
    });

    let compiled = compile(&to_json(&spec), &fonts, &images).unwrap();
    assert!(compiled.has_errors());
    assert!(!compiled.summary().can_emit_pdf);
    assert!(matches!(
        compiled.emit_pdf(),
        Err(F10Error::EmitBlocked { .. })
    ));

    let bytes = compiled
        .emit_debug_pdf(&DebugPdfOptions::default())
        .unwrap();
    assert!(bytes.starts_with(b"%PDF-1.7"));
    assert!(bytes.trim_ascii_end().ends_with(b"%%EOF"));

    let parsed = ParsedPdf::parse(&bytes);
    let pages = parsed.page_ids();
    assert_eq!(pages.len(), 2);
    assert_eq!(parsed.page_media_box(pages[0]), [0.0, 0.0, 368.0, 240.0]);
    assert_eq!(parsed.page_media_box(pages[1]), [0.0, 0.0, 368.0, 240.0]);

    let p0_text = parsed.extract_page_text(pages[0]);
    assert!(
        p0_text.contains("Page 1 (overflow-page) | 320x180pt | light | 2 errors: OVERFLOW"),
        "got: {p0_text}"
    );
    assert!(
        p0_text.contains("overflow-stack: !OVERFLOW +20pt h +24pt v"),
        "got: {p0_text}"
    );

    let p1_text = parsed.extract_page_text_allowing_notdef(pages[1]);
    assert!(p1_text.contains("UNBOUNDED_SIZE"), "got: {p1_text}");
    assert!(p1_text.contains("GRID_COLLISION"), "got: {p1_text}");
    assert!(p1_text.contains("GRID_OUT_OF_BOUNDS"), "got: {p1_text}");
    assert!(p1_text.contains("MISSING_GLYPH"), "got: {p1_text}");
    assert!(p1_text.contains("OVERFLOW"), "got: {p1_text}");
    assert!(
        p1_text.contains("unbounded-layer: !UNBOUNDED_SIZE"),
        "got: {p1_text}"
    );
    assert!(
        p1_text.contains("unbounded-img: !UNBOUNDED_SIZE"),
        "got: {p1_text}"
    );
    assert!(
        p1_text.contains("grid-hit: !GRID_COLLISION"),
        "got: {p1_text}"
    );
    assert!(
        p1_text.contains("grid-oob: !GRID_OUT_OF_BOUNDS"),
        "got: {p1_text}"
    );
    assert!(
        p1_text.contains("marker-list: !OVERFLOW, !MISSING_GLYPH"),
        "got: {p1_text}"
    );
    assert!(
        p1_text.contains("inset-layer: !OVERFLOW +28pt h +18pt v"),
        "got: {p1_text}"
    );
    let md = compiled
        .to_markdown(MarkdownView::Layout, &MarkdownOptions::default())
        .unwrap();
    assert!(
        md.contains("`layer` (`inset-layer`)") && md.contains("overflow: +28pt h, +18pt v"),
        "expected parity with layout Markdown, got:\n{md}"
    );

    // Scenario 6 determinism on failing multi-error document (Layer 3 overlays, header codes, pill nudging):
    // repeated calls on the same CompiledDocument and independent compiles yield byte-for-byte identical PDFs.
    let repeat_bytes = compiled
        .emit_debug_pdf(&DebugPdfOptions::default())
        .unwrap();
    assert_eq!(bytes, repeat_bytes);

    let mut fresh_images = ImageAssets::new();
    fresh_images.insert("img", make_png_rgb(8, 8));
    let fresh_compiled = compile(&to_json(&spec), &default_latin_fonts(), &fresh_images).unwrap();
    let fresh_bytes = fresh_compiled
        .emit_debug_pdf(&DebugPdfOptions::default())
        .unwrap();
    assert_eq!(bytes, fresh_bytes);
    assert!(matches!(
        compiled.emit_pdf(),
        Err(F10Error::EmitBlocked { .. })
    ));
}

#[test]
fn s14_scenario_3_debug_xray_clean_containers_slack_grid_and_wrapper_modes() {
    let fonts = default_latin_fonts();
    let images = ImageAssets::new();
    let spec = json!({
        "metadata": { "title": "Clean X-Ray" },
        "defaultPageSize": { "width": 480.0, "height": 320.0 },
        "themes": standard_themes(),
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "id": "exec",
            "root": {
                "type": "box",
                "padding": { "top": 20.0, "right": 20.0, "bottom": 20.0, "left": 20.0 },
                "align": "stretch",
                "valign": "stretch",
                "child": {
                    "type": "stack",
                    "label": "layout-root",
                    "align": "stretch",
                    "children": [
                        {
                            "node": {
                                "type": "grid",
                                "label": "metrics-grid",
                                "columns": [
                                    { "type": "fr", "weight": 1.0 },
                                    { "type": "fr", "weight": 1.0 }
                                ],
                                "rows": [{ "type": "pt", "value": 40.0 }],
                                "colGap": 8.0,
                                "children": [
                                    { "node": { "type": "text", "textStyle": "heading", "runs": [{ "type": "text", "text": "KPI 1" }] } },
                                    { "node": { "type": "text", "textStyle": "heading", "runs": [{ "type": "text", "text": "KPI 2" }] } }
                                ]
                            }
                        },
                        {
                            "size": { "type": "flex", "weight": 1.0 },
                            "node": { "type": "box" }
                        },
                        {
                            "node": {
                                "type": "box",
                                "label": "footer-bar",
                                "height": 20.0,
                                "child": {
                                    "type": "text",
                                    "textStyle": "body",
                                    "runs": [{ "type": "text", "text": "Confidential" }]
                                }
                            }
                        }
                    ]
                }
            }
        }]
    });

    let compiled = compile(&to_json(&spec), &fonts, &images).unwrap();
    assert!(!compiled.has_errors());
    let normal_pdf = compiled.emit_pdf().unwrap();
    let md = compiled
        .to_markdown(MarkdownView::Layout, &MarkdownOptions::default())
        .unwrap();
    assert!(md.contains("slack: +220pt v"), "md:\n{md}");

    let collapsed = compiled
        .emit_debug_pdf(&DebugPdfOptions::default())
        .unwrap();
    let expanded = compiled
        .emit_debug_pdf(&DebugPdfOptions {
            pages: None,
            wrappers: WrapperDisplay::Expanded,
        })
        .unwrap();
    assert_ne!(collapsed, expanded);
    assert_eq!(normal_pdf, compiled.emit_pdf().unwrap());

    let c_pdf = ParsedPdf::parse(&collapsed);
    let e_pdf = ParsedPdf::parse(&expanded);
    let c_page = c_pdf.page_ids()[0];
    let e_page = e_pdf.page_ids()[0];
    assert_eq!(c_pdf.page_media_box(c_page), [0.0, 0.0, 528.0, 380.0]);

    for (pdf, pid) in [(&c_pdf, c_page), (&e_pdf, e_page)] {
        let text = pdf.extract_page_text(pid);
        assert!(
            text.contains("Page 1 (exec) | 480x320pt | light | OK"),
            "got: {text}"
        );
        assert!(text.contains("stack (layout-root)"), "got: {text}");
        assert!(text.contains("grid (metrics-grid)"), "got: {text}");
        assert!(text.contains("box (footer-bar)"), "got: {text}");
        assert!(text.contains("slack +220pt"), "got: {text}");
    }
}

#[test]
fn s14_scenario_4_debug_xray_page_selection_remapped_links_outlines_labels_and_errors() {
    let fonts = default_latin_fonts();
    let images = ImageAssets::new();
    let spec = json!({
        "defaultPageSize": { "width": 360.0, "height": 240.0 },
        "themes": standard_themes(),
        "defaultTheme": "light",
        "pages": [
            {
                "type": "page",
                "id": "p1",
                "size": { "width": 360.0, "height": 240.0 },
                "pageNumber": "I",
                "bookmark": "Cover",
                "root": {
                    "type": "text",
                    "textStyle": "body",
                    "runs": [
                        { "type": "link", "href": "#p2", "runs": [{ "type": "text", "text": "Drop" }] },
                        { "type": "text", "text": " " },
                        { "type": "link", "href": "#p3", "runs": [{ "type": "text", "text": "Keep" }] }
                    ]
                }
            },
            {
                "type": "page",
                "id": "p2",
                "size": { "width": 500.0, "height": 700.0 },
                "bookmark": "Skipped",
                "root": { "type": "text", "textStyle": "body", "runs": [{ "type": "text", "text": "Middle" }] }
            },
            {
                "type": "page",
                "id": "p3",
                "size": { "width": 600.0, "height": 340.0 },
                "pageNumber": "A-3",
                "bookmark": "Appendix",
                "root": {
                    "type": "text",
                    "textStyle": "body",
                    "runs": [
                        { "type": "link", "href": "#p1", "runs": [{ "type": "text", "text": "Home" }] }
                    ]
                }
            }
        ]
    });

    let compiled = compile(&to_json(&spec), &fonts, &images).unwrap();
    let normal_pdf = ParsedPdf::parse(&compiled.emit_pdf().unwrap());
    let orig_p1_links = normal_pdf.page_link_annotations(normal_pdf.page_ids()[0]);
    assert_eq!(orig_p1_links.len(), 2);

    let filtered = compiled
        .emit_debug_pdf(&DebugPdfOptions {
            pages: Some(vec![
                PageSelector::Id("p3".to_owned()),
                PageSelector::Number(NonZeroU32::new(1).unwrap()),
                PageSelector::Id("p3".to_owned()),
            ]),
            wrappers: WrapperDisplay::Collapsed,
        })
        .unwrap();
    let pdf = ParsedPdf::parse(&filtered);
    let pages = pdf.page_ids();
    assert_eq!(pages.len(), 2);
    assert_eq!(pdf.page_media_box(pages[0]), [0.0, 0.0, 408.0, 300.0]);
    assert_eq!(pdf.page_media_box(pages[1]), [0.0, 0.0, 648.0, 400.0]);
    assert_eq!(
        pdf.page_labels(),
        Some(vec![(0, "I".to_owned()), (1, "A-3".to_owned())])
    );

    let outlines = pdf.outlines().expect("expected outlines");
    assert_eq!(
        outlines
            .iter()
            .map(|o| (o.title.as_str(), o.dest.page_obj_id))
            .collect::<Vec<_>>(),
        vec![("Cover", pages[0]), ("Appendix", pages[1])]
    );

    let dests = pdf.named_destinations().expect("expected dests");
    assert_eq!(
        dests
            .iter()
            .map(|d| (d.name.as_str(), d.dest.page_obj_id))
            .collect::<Vec<_>>(),
        vec![("p1", pages[0]), ("p3", pages[1])]
    );

    // Internal link to excluded `#p2` dropped; `#p3` preserved and translated by (24, 36) top-left.
    let p0_links = pdf.page_link_annotations(pages[0]);
    assert_eq!(p0_links.len(), 1);
    assert_eq!(
        p0_links[0].target,
        ParsedLinkTarget::NamedDest("p3".to_owned())
    );
    let orig_keep = &orig_p1_links[1];
    assert!((p0_links[0].rect[0] - (orig_keep.rect[0] + 24.0)).abs() < 0.05);
    assert!((p0_links[0].rect[1] - (orig_keep.rect[1] + 24.0)).abs() < 0.05);
    assert!((p0_links[0].rect[2] - (orig_keep.rect[2] + 24.0)).abs() < 0.05);
    assert!((p0_links[0].rect[3] - (orig_keep.rect[3] + 24.0)).abs() < 0.05);

    // Empty and invalid selectors fail fast with InvalidPageSelector.
    for invalid_pages in [
        vec![],
        vec![PageSelector::Number(NonZeroU32::new(9).unwrap())],
        vec![PageSelector::Id(String::new())],
        vec![PageSelector::Id("unknown".to_owned())],
    ] {
        let err = compiled
            .emit_debug_pdf(&DebugPdfOptions {
                pages: Some(invalid_pages),
                wrappers: WrapperDisplay::Collapsed,
            })
            .unwrap_err();
        assert_eq!(err.code(), ErrorCode::InvalidPageSelector);
    }
}

#[test]
fn s14_scenario_5_and_6_font_fallback_fontless_determinism_repeatability_and_serde() {
    // 1. Serde contract: defaults, camelCase, round-trip, deny_unknown_fields.
    let from_empty: DebugPdfOptions = serde_json::from_str("{}").unwrap();
    assert_eq!(from_empty, DebugPdfOptions::default());

    let parsed_opts: DebugPdfOptions =
        serde_json::from_str(r#"{"pages":[1,"summary"],"wrappers":"expanded"}"#).unwrap();
    assert_eq!(
        parsed_opts,
        DebugPdfOptions {
            pages: Some(vec![
                PageSelector::Number(NonZeroU32::new(1).unwrap()),
                PageSelector::Id("summary".to_owned()),
            ]),
            wrappers: WrapperDisplay::Expanded,
        }
    );
    assert_eq!(
        serde_json::to_value(&parsed_opts).unwrap(),
        json!({ "pages": [1, "summary"], "wrappers": "expanded" })
    );
    assert!(serde_json::from_str::<DebugPdfOptions>(r#"{"extraField":1}"#).is_err());

    // 2. Determinism, repeatability, Send + Sync concurrency, and CompiledDocument reusability.
    let fonts = default_latin_fonts();
    let images = ImageAssets::new();
    let spec = json!({
        "metadata": { "title": "Deterministic X-Ray" },
        "defaultPageSize": { "width": 300.0, "height": 200.0 },
        "themes": standard_themes(),
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "id": "summary",
            "root": {
                "type": "box",
                "label": "card",
                "padding": { "top": 12.0, "right": 12.0, "bottom": 12.0, "left": 12.0 },
                "child": {
                    "type": "text",
                    "textStyle": "body",
                    "runs": [{ "type": "text", "text": "Repeatable body" }]
                }
            }
        }]
    });
    let spec_json = to_json(&spec);
    let compiled = Arc::new(compile(&spec_json, &fonts, &images).unwrap());

    let first = compiled
        .emit_debug_pdf(&DebugPdfOptions::default())
        .unwrap();
    let second = compiled
        .emit_debug_pdf(&DebugPdfOptions::default())
        .unwrap();
    assert_eq!(first, second);

    let (t1, t2) = thread::scope(|scope| {
        let c1 = Arc::clone(&compiled);
        let c2 = Arc::clone(&compiled);
        let h1 = scope.spawn(move || c1.emit_debug_pdf(&DebugPdfOptions::default()).unwrap());
        let h2 = scope.spawn(move || c2.emit_debug_pdf(&DebugPdfOptions::default()).unwrap());
        (h1.join().unwrap(), h2.join().unwrap())
    });
    assert_eq!(first, t1);
    assert_eq!(first, t2);

    // Independent compile yields byte-for-byte identical debug PDF.
    let fresh = compile(&spec_json, &default_latin_fonts(), &images).unwrap();
    assert_eq!(
        first,
        fresh.emit_debug_pdf(&DebugPdfOptions::default()).unwrap()
    );

    // CompiledDocument remains reusable for summary / to_markdown / emit_pdf.
    assert!(compiled.summary().can_emit_pdf);
    assert!(
        compiled
            .to_markdown(MarkdownView::Layout, &MarkdownOptions::default())
            .unwrap()
            .contains("# Deterministic X-Ray")
    );
    assert!(compiled.emit_pdf().unwrap().starts_with(b"%PDF-1.7"));

    // 3. Fontless pure box/rule document degrades gracefully without errors.
    let fontless_spec = json!({
        "defaultPageSize": { "width": 200.0, "height": 100.0 },
        "themes": {
            "bare": {
                "colors": { "ink": "#111827" },
                "fonts": {},
                "textStyles": {},
                "tableStyles": {}
            }
        },
        "defaultTheme": "bare",
        "pages": [{
            "type": "page",
            "root": {
                "type": "box",
                "width": 100.0,
                "height": 40.0,
                "fill": { "type": "solid", "color": "ink" }
            }
        }]
    });
    let fontless = compile(&to_json(&fontless_spec), &FontSet::new(), &images).unwrap();
    let fontless_debug = fontless
        .emit_debug_pdf(&DebugPdfOptions::default())
        .unwrap();
    let fontless_parsed = ParsedPdf::parse(&fontless_debug);
    let pid = fontless_parsed.page_ids()[0];
    assert_eq!(
        fontless_parsed.page_media_box(pid),
        [0.0, 0.0, 248.0, 160.0]
    );
    let tokens = tokenize_content_stream(fontless_parsed.page_content_stream(pid).as_bytes());
    assert!(
        !tokens
            .iter()
            .any(|t| matches!(t, StreamToken::Op(op) if op == "BT"))
    );
}

#[test]
fn c06_growth_arrow_pdf_emit_determinism_and_collision_blocking() {
    let fonts = default_latin_fonts();
    let images = ImageAssets::new();
    let mut themes = standard_themes();
    themes["light"]["chart"] = json!({
        "fontRole": "sans",
        "series": ["accent", "#10b981"],
        "actualColor": "#1e3a8a",
        "forecastColor": "#93c5fd",
        "positiveColor": "#166534",
        "negativeColor": "#991b1b",
        "mutedBarColor": "#a1a1a1",
        "axisColor": "#64748b",
        "gridColor": "#e2e8f0",
        "labelColor": "ink",
        "mutedLabelColor": "#475569",
        "forecastZoneFill": "#f1f5f9",
        "legendCardFill": "#ffffff",
        "legendCardBorder": "#cbd5e1",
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

    let doc = json!({
        "metadata": { "title": "C06 Growth Arrow PDF" },
        "defaultPageSize": { "width": 540.0, "height": 300.0 },
        "themes": themes,
        "defaultTheme": "light",
        "pages": [
            {
                "type": "page",
                "id": "vertical",
                "root": {
                    "type": "box",
                    "padding": { "top": 18.0, "right": 18.0, "bottom": 18.0, "left": 18.0 },
                    "child": {
                        "type": "chart",
                        "label": "rev-cagr",
                        "spec": {
                            "type": "timelineBars",
                            "categories": ["FY21", "FY22", "FY23", "FY24", "FY25"],
                            "values": [100.0, 118.0, 140.0, 165.0, 200.0],
                            "valueFmt": "${:.0f}M",
                            "marks": [
                                {
                                    "type": "growthArrow",
                                    "startIndex": 0,
                                    "endIndex": 4,
                                    "startValue": 100.0,
                                    "endValue": 200.0,
                                    "label": "+18.9% CAGR"
                                }
                            ]
                        }
                    }
                }
            },
            {
                "type": "page",
                "id": "horizontal",
                "root": {
                    "type": "box",
                    "padding": { "top": 18.0, "right": 18.0, "bottom": 18.0, "left": 18.0 },
                    "child": {
                        "type": "chart",
                        "label": "peer-delta",
                        "spec": {
                            "type": "horizontalBars",
                            "categories": ["Alpha", "Beta", "Gamma"],
                            "values": [90.0, 125.0, 180.0],
                            "marks": [
                                {
                                    "type": "growthArrow",
                                    "startIndex": 2,
                                    "endIndex": 0,
                                    "startValue": 180.0,
                                    "endValue": 90.0,
                                    "label": "-50% Delta"
                                }
                            ]
                        }
                    }
                }
            }
        ]
    });

    let raw = to_json(&doc);
    let c1 = compile(&raw, &fonts, &images).unwrap();
    let c2 = compile(&raw, &fonts, &images).unwrap();
    assert!(c1.diagnostics().is_empty(), "{:?}", c1.diagnostics());
    assert!(c1.summary().can_emit_pdf);

    let pdf1 = c1.emit_pdf().unwrap();
    let pdf2 = c2.emit_pdf().unwrap();
    assert!(pdf1.starts_with(b"%PDF-1.7"));
    assert_eq!(pdf1, pdf2);

    let parsed = ParsedPdf::parse(&pdf1);
    let page_ids = parsed.page_ids();
    assert_eq!(page_ids.len(), 2);
    assert!(
        parsed
            .extract_page_text(page_ids[0])
            .contains("+18.9% CAGR")
    );
    assert!(parsed.extract_page_text(page_ids[1]).contains("-50% Delta"));

    // Forced CHART_LABEL_COLLISION blocks strict emit_pdf().
    let mut blocked_doc = doc;
    blocked_doc["defaultPageSize"] = json!({ "width": 160.0, "height": 160.0 });
    blocked_doc["pages"] = json!([{
        "type": "page",
        "root": {
            "type": "chart",
            "spec": {
                "type": "timelineBars",
                "categories": ["A", "B"],
                "values": [50.0, 80.0],
                "showValues": false,
                "marks": [{
                    "type": "growthArrow",
                    "startIndex": 0,
                    "endIndex": 1,
                    "startValue": 50.0,
                    "endValue": 80.0,
                    "label": "EXTREMELY LONG GROWTH ARROW LABEL EXCEEDING VIEWPORT WIDTH"
                }]
            }
        }
    }]);
    let blocked = compile(&to_json(&blocked_doc), &fonts, &images).unwrap();
    assert!(
        blocked
            .diagnostics()
            .iter()
            .any(|d| d.code == DiagnosticCode::ChartLabelCollision),
        "{:?}",
        blocked.diagnostics()
    );
    let err = blocked.emit_pdf().unwrap_err();
    assert_eq!(err.code(), ErrorCode::EmitBlocked);
}

#[test]
fn table_column_color_and_text_style_match_explicit_single_col_body_cells_in_pdf() {
    let fonts = default_latin_fonts();
    let images = ImageAssets::new();
    let mut themes = standard_themes();
    themes["light"]["textStyles"]["colMono"] = json!({
        "fontRole": "mono",
        "size": 9.0,
        "weight": 400,
        "leading": 12.0,
        "color": "ink",
        "tnum": true
    });
    themes["light"]["tableStyles"]["basic"] = json!({
        "cellPadding": { "top": 4.0, "right": 6.0, "bottom": 4.0, "left": 6.0 },
        "textStyle": "body",
        "headerTextStyle": "heading"
    });

    let via_column = json!({
        "defaultPageSize": { "width": 400.0, "height": 240.0 },
        "themes": themes,
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "root": {
                "type": "table",
                "tableStyle": "basic",
                "columns": [
                    { "width": { "type": "fr", "weight": 1.0 }, "color": "accent", "textStyle": "colMono" },
                    { "width": { "type": "fr", "weight": 1.0 } }
                ],
                "headers": [{ "cells": [
                    { "runs": [{ "type": "text", "text": "Col A" }] },
                    { "runs": [{ "type": "text", "text": "Col B" }] }
                ]}],
                "rows": [
                    { "cells": [
                        { "runs": [{ "type": "text", "text": "123.4" }] },
                        { "runs": [{ "type": "text", "text": "plain" }] }
                    ]},
                    { "cells": [
                        { "colSpan": 2, "runs": [{ "type": "text", "text": "spanned" }] }
                    ]},
                    { "cells": [
                        { "textStyle": "heading", "runs": [{ "type": "text", "text": "override" }] },
                        { "runs": [{ "type": "text", "text": "plain2" }] }
                    ]}
                ]
            }
        }]
    });

    // Equivalent document repeating `color`/`textStyle` only on the single-column body cell
    // without an explicit `cell.textStyle` must emit bit-for-bit identical PDF bytes.
    let via_cells = json!({
        "defaultPageSize": { "width": 400.0, "height": 240.0 },
        "themes": themes,
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "root": {
                "type": "table",
                "tableStyle": "basic",
                "columns": [
                    { "width": { "type": "fr", "weight": 1.0 } },
                    { "width": { "type": "fr", "weight": 1.0 } }
                ],
                "headers": [{ "cells": [
                    { "runs": [{ "type": "text", "text": "Col A" }] },
                    { "runs": [{ "type": "text", "text": "Col B" }] }
                ]}],
                "rows": [
                    { "cells": [
                        { "color": "accent", "textStyle": "colMono", "runs": [{ "type": "text", "text": "123.4" }] },
                        { "runs": [{ "type": "text", "text": "plain" }] }
                    ]},
                    { "cells": [
                        { "colSpan": 2, "runs": [{ "type": "text", "text": "spanned" }] }
                    ]},
                    { "cells": [
                        { "textStyle": "heading", "runs": [{ "type": "text", "text": "override" }] },
                        { "runs": [{ "type": "text", "text": "plain2" }] }
                    ]}
                ]
            }
        }]
    });

    let pdf_col = compile(&to_json(&via_column), &fonts, &images)
        .unwrap()
        .emit_pdf()
        .unwrap();
    let pdf_cell = compile(&to_json(&via_cells), &fonts, &images)
        .unwrap()
        .emit_pdf()
        .unwrap();
    assert_eq!(pdf_col, pdf_cell);
}

// ---------------------------------------------------------------------------
// Variable Font Acceptance Criteria (Scenarios 2, 3, 4, 5, 7, 8)
// ---------------------------------------------------------------------------

/// Parses a subsetted TrueType font stream extracted from a PDF `/FontFile2` object, verifies
/// zero raw variable tables remain, and returns sorted `(advance_width, bbox_width, x_max)`
/// for every non-empty glyph in the subset.
fn inspect_embedded_static_ttf_stream(stream_bytes: &[u8]) -> Vec<(u16, i16, i16)> {
    use skrifa::raw::TableProvider as _;
    use skrifa::raw::tables::glyf::Glyph;
    use skrifa::raw::types::GlyphId;
    use skrifa::{FontRef, Tag};

    let font_ref = FontRef::from_index(stream_bytes, 0)
        .unwrap_or_else(|err| panic!("embedded /FontFile2 must be a valid static SFNT: {err}"));
    for forbidden in VARIATION_TABLE_TAGS.iter().chain(std::iter::once(b"CFF2")) {
        assert!(
            font_ref.data_for_tag(Tag::new(forbidden)).is_none(),
            "embedded PDF font stream must not retain raw variable table {:?}",
            std::str::from_utf8(forbidden)
        );
    }
    let maxp = font_ref
        .maxp()
        .unwrap_or_else(|err| panic!("embedded /FontFile2 missing maxp: {err}"));
    let hmtx = font_ref
        .hmtx()
        .unwrap_or_else(|err| panic!("embedded /FontFile2 missing hmtx: {err}"));
    let loca = font_ref
        .loca(None)
        .unwrap_or_else(|err| panic!("embedded /FontFile2 missing loca: {err}"));
    let glyf = font_ref
        .glyf()
        .unwrap_or_else(|err| panic!("embedded /FontFile2 missing glyf: {err}"));

    let mut glyph_stats = Vec::new();
    for gid in 1..maxp.num_glyphs() {
        let adv = hmtx.advance(GlyphId::from(gid)).unwrap_or(0);
        if let Ok(Some(Glyph::Simple(simple))) = loca.get_glyf(GlyphId::from(gid), &glyf) {
            let bbox_w = simple.x_max() - simple.x_min();
            glyph_stats.push((adv, bbox_w, simple.x_max()));
        }
    }
    glyph_stats
}

#[test]
fn variable_font_scenario_2_multi_weight_text_strong_and_chart_emission() {
    let var_ttf = build_variable_ttf(&VariableTtfSpec {
        base_bytes: DEFAULT_LATIN_FONTS[0].bytes,
        family: "Var Sans",
        postscript: "VarSans-Regular",
        os2_weight: Some(400),
        axes: &[VariableAxisSpec {
            tag: *b"wght",
            min: 100.0,
            default: 400.0,
            max: 900.0,
        }],
        wght_advance_delta: 200,
        wght_outline_dx: 90,
        slant_shear_dx: 0,
        mvar_cpht_delta: None,
    });

    let mut fonts = FontSet::new();
    fonts.register(var_ttf).unwrap();

    let spec = json!({
        "defaultPageSize": { "width": 520.0, "height": 360.0 },
        "themes": {
            "light": {
                "colors": {
                    "ink": "#111827",
                    "muted": "#4b5563",
                    "accent": "#2563eb",
                    "grid": "#e5e7eb",
                    "bg": "#ffffff"
                },
                "fonts": { "sans": ["Var Sans"] },
                "textStyles": {
                    "body": { "fontRole": "sans", "size": 12.0, "weight": 400, "leading": 16.0, "color": "ink" },
                    "bold": { "fontRole": "sans", "size": 12.0, "weight": 700, "leading": 16.0, "color": "ink" }
                },
                "tableStyles": {},
                "chart": {
                    "fontRole": "sans",
                    "series": ["accent"],
                    "actualColor": "accent",
                    "forecastColor": "#93c5fd",
                    "positiveColor": "#166534",
                    "negativeColor": "#991b1b",
                    "mutedBarColor": "#a1a1a1",
                    "axisColor": "ink",
                    "gridColor": "grid",
                    "labelColor": "ink",
                    "mutedLabelColor": "muted",
                    "forecastZoneFill": "#f1f5f9",
                    "legendCardFill": "bg",
                    "legendCardBorder": "grid",
                    "calloutFill": "bg",
                    "referenceLineColor": "muted",
                    "markerHaloColor": "bg",
                    "compactThresholds": { "narrowWidth": 280.0, "shortHeight": 180.0 },
                    "minPlotSize": { "width": 70.0, "height": 45.0 },
                    "typography": {
                        "regular": { "tickSize": 8.5, "axisLabelSize": 9.0, "valueSize": 9.0, "legendSize": 8.5 },
                        "compact": { "tickSize": 7.0, "axisLabelSize": 7.5, "valueSize": 7.5, "legendSize": 7.0 }
                    }
                }
            }
        },
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "root": {
                "type": "box",
                "padding": { "top": 16.0, "right": 16.0, "bottom": 16.0, "left": 16.0 },
                "child": {
                    "type": "stack",
                    "gap": 10.0,
                    "align": "start",
                    "children": [
                        {
                            "node": {
                                "type": "text",
                                "label": "regular-line",
                                "textStyle": "body",
                                "runs": [{ "type": "text", "text": "HELLO" }]
                            }
                        },
                        {
                            "node": {
                                "type": "text",
                                "label": "bold-line",
                                "textStyle": "bold",
                                "runs": [{ "type": "text", "text": "HELLO" }]
                            }
                        },
                        {
                            "node": {
                                "type": "text",
                                "label": "mixed-inline",
                                "textStyle": "body",
                                "runs": [
                                    { "type": "text", "text": "Alpha " },
                                    { "type": "strong", "runs": [{ "type": "text", "text": "Beta" }] }
                                ]
                            }
                        },
                        {
                            "node": {
                                "type": "box",
                                "width": 440.0,
                                "height": 180.0,
                                "child": {
                                    "type": "chart",
                                    "spec": {
                                        "type": "timelineBars",
                                        "categories": ["Q1", "Q2"],
                                        "values": [40.0, 75.0],
                                        "valueFmt": "${:,.0f}M"
                                    }
                                }
                            }
                        }
                    ]
                }
            }
        }]
    });

    let compiled = compile(&to_json(&spec), &fonts, &ImageAssets::new()).unwrap();
    assert!(
        compiled.diagnostics().is_empty(),
        "unexpected diagnostics: {:?}",
        compiled.diagnostics()
    );

    // Shaped width of "HELLO" at weight 700 must strictly exceed weight 400 in layout Markdown.
    let md = compiled
        .to_markdown(MarkdownView::Layout, &MarkdownOptions::default())
        .unwrap();
    let parse_w = |label: &str| -> f32 {
        let line = md
            .lines()
            .find(|l| l.contains(&format!("(`{label}`)")))
            .unwrap_or_else(|| panic!("missing {label} in layout md:\n{md}"));
        let bracket = line.split('[').nth(1).unwrap().split(']').next().unwrap();
        let dims = bracket.split_whitespace().nth(1).unwrap();
        dims.split('x').next().unwrap().parse().unwrap()
    };
    assert!(
        parse_w("bold-line") > parse_w("regular-line"),
        "expected bold-line width > regular-line width in layout:\n{md}"
    );

    let pdf_bytes = compiled.emit_pdf().unwrap();
    let parsed = ParsedPdf::parse(&pdf_bytes);

    // Distinct indirect CIDFont objects + distinct /FontFile2 streams for weight 400 (body + ticks),
    // weight 500 (timelineBars value labels), and weight 700 (bold + strong).
    let cid_streams = parsed.cid_font_streams();
    assert_eq!(
        cid_streams.len(),
        3,
        "expected exactly 3 CIDFont objects (400, 500 chart labels, and 700), got {}",
        cid_streams.len()
    );
    let unique_obj_ids: indexmap::IndexSet<u32> = cid_streams.iter().map(|s| s.0).collect();
    assert_eq!(unique_obj_ids.len(), 3);
    let unique_streams: indexmap::IndexSet<&[u8]> =
        cid_streams.iter().map(|s| s.2.as_slice()).collect();
    assert_eq!(
        unique_streams.len(),
        3,
        "embedded /FontFile2 streams for 400, 500, and 700 must be distinct"
    );

    // Verify embedded static TrueType streams have zero variable tables and genuinely distinct advances.
    let mut avg_advances = Vec::with_capacity(cid_streams.len());
    for (_, subtype, stream) in &cid_streams {
        assert_eq!(*subtype, "CIDFontType2");
        let stats = inspect_embedded_static_ttf_stream(stream);
        assert!(!stats.is_empty());
        let avg = stats.iter().map(|s| f32::from(s.0)).sum::<f32>() / (stats.len() as f32);
        avg_advances.push(avg);
    }
    avg_advances.sort_by(|a, b| a.total_cmp(b));
    assert!(
        avg_advances[2] - avg_advances[0] > 50.0,
        "expected distinct embedded glyph advances across weights: {avg_advances:?}"
    );

    // Extracted PDF text preserves body, inline strong, and chart labels.
    let extracted = parsed.extract_page_text(parsed.page_ids()[0]);
    for expected in ["HELLO", "Alpha", "Beta", "Q1", "Q2", "$40M", "$75M"] {
        assert!(
            extracted.contains(expected),
            "extracted PDF text missing `{expected}`: {extracted:?}"
        );
    }
}

#[test]
fn variable_font_scenario_3_ital_and_slnt_outline_instancing() {
    let ital_ttf = build_variable_ttf(&VariableTtfSpec {
        base_bytes: DEFAULT_LATIN_FONTS[0].bytes,
        family: "Var Ital PDF",
        postscript: "VarItalPDF-Regular",
        os2_weight: Some(400),
        axes: &[VariableAxisSpec {
            tag: *b"ital",
            min: 0.0,
            default: 0.0,
            max: 1.0,
        }],
        wght_advance_delta: 0,
        wght_outline_dx: 0,
        slant_shear_dx: 220,
        mvar_cpht_delta: None,
    });
    let slnt_ttf = build_variable_ttf(&VariableTtfSpec {
        base_bytes: DEFAULT_LATIN_FONTS[0].bytes,
        family: "Var Slnt PDF",
        postscript: "VarSlntPDF-Regular",
        os2_weight: Some(400),
        axes: &[VariableAxisSpec {
            tag: *b"slnt",
            min: -10.0,
            default: 0.0,
            max: 0.0,
        }],
        wght_advance_delta: 0,
        wght_outline_dx: 0,
        slant_shear_dx: 220,
        mvar_cpht_delta: None,
    });

    for (family, font_bytes) in [("Var Ital PDF", ital_ttf), ("Var Slnt PDF", slnt_ttf)] {
        let mut fonts = FontSet::new();
        fonts.register(font_bytes).unwrap();
        let spec = json!({
            "defaultPageSize": { "width": 320.0, "height": 160.0 },
            "themes": {
                "light": {
                    "colors": { "ink": "#111827" },
                    "fonts": { "sans": [family] },
                    "textStyles": {
                        "upright": { "fontRole": "sans", "size": 14.0, "weight": 400, "italic": false, "leading": 18.0, "color": "ink" },
                        "slanted": { "fontRole": "sans", "size": 14.0, "weight": 400, "italic": true, "leading": 18.0, "color": "ink" }
                    },
                    "tableStyles": {}
                }
            },
            "defaultTheme": "light",
            "pages": [{
                "type": "page",
                "root": {
                    "type": "stack",
                    "gap": 8.0,
                    "children": [
                        { "node": { "type": "text", "textStyle": "upright", "runs": [{ "type": "text", "text": "H" }] } },
                        { "node": { "type": "text", "textStyle": "slanted", "runs": [{ "type": "text", "text": "H" }] } }
                    ]
                }
            }]
        });

        let compiled = compile(&to_json(&spec), &fonts, &ImageAssets::new()).unwrap();
        assert!(compiled.diagnostics().is_empty());
        let pdf = compiled.emit_pdf().unwrap();
        let parsed = ParsedPdf::parse(&pdf);

        let cid_streams = parsed.cid_font_streams();
        assert_eq!(
            cid_streams.len(),
            2,
            "{family}: expected 2 CIDFonts (upright + slanted)"
        );
        let upright_stats = inspect_embedded_static_ttf_stream(&cid_streams[0].2);
        let slanted_stats = inspect_embedded_static_ttf_stream(&cid_streams[1].2);
        assert_eq!(upright_stats.len(), 1);
        assert_eq!(slanted_stats.len(), 1);
        // Shearing top points right shifts x_max significantly compared to upright default.
        assert_ne!(
            upright_stats[0].2, slanted_stats[0].2,
            "{family}: expected slanted glyph x_max ({}) != upright x_max ({})",
            slanted_stats[0].2, upright_stats[0].2
        );
        let max_x = upright_stats[0].2.max(slanted_stats[0].2);
        let min_x = upright_stats[0].2.min(slanted_stats[0].2);
        assert!(
            max_x - min_x >= 100,
            "{family}: expected shear shift >= 100 font units, got {}",
            max_x - min_x
        );
    }
}

#[test]
fn variable_font_scenario_4_cidfont_deduplication_across_default_max_and_clamped_above_max() {
    let var_ttf = build_variable_ttf(&VariableTtfSpec {
        base_bytes: DEFAULT_LATIN_FONTS[0].bytes,
        family: "Var Dedup",
        postscript: "VarDedup-Regular",
        os2_weight: Some(400),
        axes: &[VariableAxisSpec {
            tag: *b"wght",
            min: 100.0,
            default: 400.0,
            max: 900.0,
        }],
        wght_advance_delta: 200,
        wght_outline_dx: 80,
        slant_shear_dx: 0,
        mvar_cpht_delta: None,
    });

    let mut fonts = FontSet::new();
    fonts.register(var_ttf).unwrap();

    let spec = json!({
        "defaultPageSize": { "width": 360.0, "height": 200.0 },
        "themes": {
            "light": {
                "colors": { "ink": "#111827" },
                "fonts": { "sans": ["Var Dedup"] },
                "textStyles": {
                    "w400": { "fontRole": "sans", "size": 12.0, "weight": 400, "leading": 16.0, "color": "ink" },
                    "w900": { "fontRole": "sans", "size": 12.0, "weight": 900, "leading": 16.0, "color": "ink" },
                    "w950": { "fontRole": "sans", "size": 12.0, "weight": 950, "leading": 16.0, "color": "ink" }
                },
                "tableStyles": {}
            }
        },
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "root": {
                "type": "stack",
                "gap": 6.0,
                "children": [
                    { "node": { "type": "text", "textStyle": "w400", "runs": [{ "type": "text", "text": "Default 400" }] } },
                    { "node": { "type": "text", "textStyle": "w900", "runs": [{ "type": "text", "text": "Max 900" }] } },
                    { "node": { "type": "text", "textStyle": "w950", "runs": [{ "type": "text", "text": "Clamped 950" }] } }
                ]
            }
        }]
    });

    let compiled = compile(&to_json(&spec), &fonts, &ImageAssets::new()).unwrap();
    assert!(compiled.diagnostics().is_empty());
    let pdf = compiled.emit_pdf().unwrap();
    let parsed = ParsedPdf::parse(&pdf);

    // 400 uses default cached Font; 900 and 950 both canonicalize to wght=900 -> 2 CIDFonts total (not 3).
    let cid_streams = parsed.cid_font_streams();
    assert_eq!(
        cid_streams.len(),
        2,
        "expected exactly 2 CIDFont objects (400 default + 900/950 deduplicated), got {}",
        cid_streams.len()
    );
    let text = parsed.extract_page_text(parsed.page_ids()[0]);
    assert!(text.contains("Default 400"));
    assert!(text.contains("Max 900"));
    assert!(text.contains("Clamped 950"));
}

#[test]
fn variable_font_scenario_5_cff2_conversion_and_mixed_static_variable_ttc() {
    // Part A: CFF2 variable `.otf` -> subsetter converts CFF2 to static TrueType (`CIDFontType2` + `/FontFile2`).
    let cff2_otf = build_variable_cff2_otf("Var CFF2 PDF", "VarCFF2PDF-Regular");
    let mut cff2_fonts = FontSet::new();
    let cff2_faces = cff2_fonts.register(cff2_otf).unwrap();
    assert_eq!(cff2_faces.len(), 1);
    assert_eq!(cff2_faces[0].axes.len(), 1);
    assert_eq!(cff2_faces[0].axes[0].tag, "wght");

    let cff2_spec = json!({
        "defaultPageSize": { "width": 320.0, "height": 160.0 },
        "themes": {
            "light": {
                "colors": { "ink": "#111827" },
                "fonts": { "sans": ["Var CFF2 PDF"] },
                "textStyles": {
                    "w400": { "fontRole": "sans", "size": 14.0, "weight": 400, "leading": 18.0, "color": "ink" },
                    "w700": { "fontRole": "sans", "size": 14.0, "weight": 700, "leading": 18.0, "color": "ink" }
                },
                "tableStyles": {}
            }
        },
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "root": {
                "type": "stack",
                "gap": 8.0,
                "children": [
                    { "node": { "type": "text", "textStyle": "w400", "runs": [{ "type": "text", "text": "AB" }] } },
                    { "node": { "type": "text", "textStyle": "w700", "runs": [{ "type": "text", "text": "AB" }] } }
                ]
            }
        }]
    });

    let cff2_compiled = compile(&to_json(&cff2_spec), &cff2_fonts, &ImageAssets::new()).unwrap();
    assert!(cff2_compiled.diagnostics().is_empty());
    let cff2_pdf = cff2_compiled.emit_pdf().unwrap();
    let cff2_parsed = ParsedPdf::parse(&cff2_pdf);
    let cff2_cids = cff2_parsed.cid_font_streams();
    assert_eq!(cff2_cids.len(), 2);
    assert_eq!(cff2_cids[0].1, "CIDFontType2");
    assert_eq!(cff2_cids[1].1, "CIDFontType2");
    let cff2_stats_0 = inspect_embedded_static_ttf_stream(&cff2_cids[0].2);
    let cff2_stats_1 = inspect_embedded_static_ttf_stream(&cff2_cids[1].2);
    assert_eq!(cff2_stats_0.len(), 2);
    assert_eq!(cff2_stats_1.len(), 2);
    // Both advance width (via HVAR) and outline width (via CFF2 blend) differ between 400 and 700!
    assert_ne!(cff2_stats_0[0].0, cff2_stats_1[0].0);
    assert_ne!(cff2_stats_0[0].1, cff2_stats_1[0].1);
    let cff2_text = cff2_parsed.extract_page_text(cff2_parsed.page_ids()[0]);
    assert!(cff2_text.contains("AB"));

    // Part B: 2-face `.ttc` mixing static face 0 + variable face 1.
    let static_face = build_static_ttf(&StaticTtfSpec {
        base_bytes: DEFAULT_LATIN_FONTS[0].bytes,
        rename: None,
        os2_weight: None,
    });
    let var_face = build_variable_ttf(&VariableTtfSpec {
        base_bytes: DEFAULT_LATIN_FONTS[2].bytes,
        family: "TTC Var Face",
        postscript: "TTCVarFace-Regular",
        os2_weight: Some(400),
        axes: &[VariableAxisSpec {
            tag: *b"wght",
            min: 100.0,
            default: 400.0,
            max: 900.0,
        }],
        wght_advance_delta: 200,
        wght_outline_dx: 80,
        slant_shear_dx: 0,
        mvar_cpht_delta: None,
    });
    let mixed_ttc = pack_ttc(&[&static_face, &var_face]);
    let mut ttc_fonts = FontSet::new();
    let ttc_faces = ttc_fonts.register(mixed_ttc).unwrap();
    assert_eq!(ttc_faces.len(), 2);
    assert!(ttc_faces[0].axes.is_empty());
    assert_eq!(ttc_faces[1].axes.len(), 1);

    let ttc_spec = json!({
        "defaultPageSize": { "width": 360.0, "height": 180.0 },
        "themes": {
            "light": {
                "colors": { "ink": "#111827" },
                "fonts": {
                    "staticRole": ["Instrument Sans"],
                    "varRole": ["TTC Var Face"]
                },
                "textStyles": {
                    "staticStyle": { "fontRole": "staticRole", "size": 11.0, "weight": 400, "leading": 15.0, "color": "ink" },
                    "varRegular": { "fontRole": "varRole", "size": 11.0, "weight": 400, "leading": 15.0, "color": "ink" },
                    "varBold": { "fontRole": "varRole", "size": 11.0, "weight": 700, "leading": 15.0, "color": "ink" }
                },
                "tableStyles": {}
            }
        },
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "root": {
                "type": "stack",
                "gap": 6.0,
                "children": [
                    { "node": { "type": "text", "textStyle": "staticStyle", "runs": [{ "type": "text", "text": "Static face 0" }] } },
                    { "node": { "type": "text", "textStyle": "varRegular", "runs": [{ "type": "text", "text": "Var face 1 regular" }] } },
                    { "node": { "type": "text", "textStyle": "varBold", "runs": [{ "type": "text", "text": "Var face 1 bold" }] } }
                ]
            }
        }]
    });
    let ttc_compiled = compile(&to_json(&ttc_spec), &ttc_fonts, &ImageAssets::new()).unwrap();
    assert!(ttc_compiled.diagnostics().is_empty());
    let ttc_pdf = ttc_compiled.emit_pdf().unwrap();
    let ttc_parsed = ParsedPdf::parse(&ttc_pdf);
    let ttc_cids = ttc_parsed.cid_font_streams();
    assert_eq!(ttc_cids.len(), 3);
    for (_, subtype, stream) in &ttc_cids {
        assert_eq!(*subtype, "CIDFontType2");
        let stats = inspect_embedded_static_ttf_stream(stream);
        assert!(!stats.is_empty());
    }
    let ttc_text = ttc_parsed.extract_page_text(ttc_parsed.page_ids()[0]);
    assert!(ttc_text.contains("Static face 0"));
    assert!(ttc_text.contains("Var face 1 regular"));
    assert!(ttc_text.contains("Var face 1 bold"));
}

#[test]
fn variable_font_scenario_7_bit_for_bit_determinism_with_tables_charts_and_svg_text() {
    let var_ttf = build_variable_ttf(&VariableTtfSpec {
        base_bytes: DEFAULT_LATIN_FONTS[0].bytes,
        family: "Var Determinism",
        postscript: "VarDeterminism-Regular",
        os2_weight: Some(400),
        axes: &[
            VariableAxisSpec {
                tag: *b"wght",
                min: 100.0,
                default: 400.0,
                max: 900.0,
            },
            VariableAxisSpec {
                tag: *b"slnt",
                min: -12.0,
                default: 0.0,
                max: 0.0,
            },
        ],
        wght_advance_delta: 180,
        wght_outline_dx: 70,
        slant_shear_dx: 160,
        mvar_cpht_delta: Some(80),
    });

    #[cfg(feature = "svg")]
    let svg_bytes = br##"<svg xmlns="http://www.w3.org/2000/svg" width="200" height="48" viewBox="0 0 200 48">
  <rect x="2" y="2" width="196" height="44" rx="4" fill="#f1f5f9" stroke="#334155" stroke-width="1"/>
  <text x="12" y="30" font-family="Var Determinism" font-size="14" font-weight="700" fill="#0f172a">SVG Var Bold</text>
</svg>"##
        .to_vec();

    let children = vec![
        json!({
            "node": {
                "type": "text",
                "label": "lead",
                "textStyle": "body",
                "runs": [
                    { "type": "text", "text": "Normal, " },
                    { "type": "strong", "runs": [{ "type": "text", "text": "Bold 700" }] },
                    { "type": "text", "text": ", " },
                    { "type": "emph", "runs": [{ "type": "text", "text": "Slanted" }] }
                ]
            }
        }),
        json!({
            "node": {
                "type": "table",
                "tableStyle": "grid",
                "columns": [
                    { "width": { "type": "fr", "weight": 1.0 } },
                    { "width": { "type": "pt", "value": 80.0 }, "align": "end" }
                ],
                "headers": [{ "cells": [
                    { "runs": [{ "type": "text", "text": "Metric" }] },
                    { "runs": [{ "type": "text", "text": "Value" }] }
                ]}],
                "rows": [{ "cells": [
                    { "runs": [{ "type": "text", "text": "ARR" }] },
                    { "runs": [{ "type": "text", "text": "125.4" }] }
                ]}]
            }
        }),
        #[cfg(feature = "svg")]
        json!({
            "node": {
                "type": "box",
                "width": 200.0,
                "height": 48.0,
                "child": {
                    "type": "image",
                    "key": "svg-var",
                    "fit": "contain"
                }
            }
        }),
        json!({
            "node": {
                "type": "box",
                "width": 460.0,
                "height": 150.0,
                "child": {
                    "type": "chart",
                    "spec": {
                        "type": "timelineBars",
                        "categories": ["FY24", "FY25"],
                        "values": [100.0, 140.0],
                        "valueFmt": "${:,.0f}M"
                    }
                }
            }
        }),
    ];

    let spec = json!({
        "metadata": { "title": "Variable Determinism" },
        "defaultPageSize": { "width": 560.0, "height": 420.0 },
        "themes": {
            "light": {
                "colors": {
                    "ink": "#0f172a",
                    "muted": "#475569",
                    "accent": "#2563eb",
                    "border": "#cbd5e1",
                    "surface": "#f8fafc",
                    "bg": "#ffffff"
                },
                "fonts": {
                    "var": ["Var Determinism"],
                    "mono": ["JetBrains Mono"]
                },
                "textStyles": {
                    "body": { "fontRole": "var", "size": 11.0, "weight": 400, "leading": 15.0, "color": "ink" },
                    "heading": { "fontRole": "var", "size": 15.0, "weight": 700, "leading": 20.0, "color": "ink" },
                    "mono": { "fontRole": "mono", "size": 9.5, "weight": 400, "leading": 13.0, "color": "ink", "tnum": true }
                },
                "tableStyles": {
                    "grid": {
                        "cellPadding": { "top": 4.0, "right": 6.0, "bottom": 4.0, "left": 6.0 },
                        "textStyle": "mono",
                        "headerTextStyle": "heading",
                        "topRule": { "type": "solid", "weight": 1.0, "color": "ink" },
                        "bottomRule": { "type": "solid", "weight": 1.0, "color": "ink" }
                    }
                },
                "chart": {
                    "fontRole": "var",
                    "series": ["accent"],
                    "actualColor": "accent",
                    "forecastColor": "#93c5fd",
                    "positiveColor": "#166534",
                    "negativeColor": "#991b1b",
                    "mutedBarColor": "#a1a1a1",
                    "axisColor": "ink",
                    "gridColor": "border",
                    "labelColor": "ink",
                    "mutedLabelColor": "muted",
                    "forecastZoneFill": "surface",
                    "legendCardFill": "bg",
                    "legendCardBorder": "border",
                    "calloutFill": "bg",
                    "referenceLineColor": "muted",
                    "markerHaloColor": "bg",
                    "compactThresholds": { "narrowWidth": 280.0, "shortHeight": 180.0 },
                    "minPlotSize": { "width": 70.0, "height": 45.0 },
                    "typography": {
                        "regular": { "tickSize": 8.5, "axisLabelSize": 9.0, "valueSize": 9.0, "legendSize": 8.5 },
                        "compact": { "tickSize": 7.0, "axisLabelSize": 7.5, "valueSize": 7.5, "legendSize": 7.0 }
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
                "padding": { "top": 18.0, "right": 18.0, "bottom": 18.0, "left": 18.0 },
                "child": {
                    "type": "stack",
                    "gap": 10.0,
                    "align": "stretch",
                    "children": children
                }
            }
        }]
    });
    let spec_json = to_json(&spec);

    let static_mono = build_static_ttf(&StaticTtfSpec {
        base_bytes: DEFAULT_LATIN_FONTS[2].bytes,
        rename: None,
        os2_weight: None,
    });
    let run_once = || {
        let mut fonts = FontSet::new();
        fonts.register(static_mono.clone()).unwrap(); // JetBrains Mono static
        fonts.register(var_ttf.clone()).unwrap();
        #[cfg(feature = "svg")]
        let images = {
            let mut images = ImageAssets::new();
            images.insert("svg-var", svg_bytes.clone());
            images
        };
        #[cfg(not(feature = "svg"))]
        let images = ImageAssets::new();

        let compiled = compile(&spec_json, &fonts, &images).unwrap();
        assert!(
            compiled.diagnostics().is_empty(),
            "unexpected diagnostics: {:?}",
            compiled.diagnostics()
        );
        let md = compiled
            .to_markdown(MarkdownView::Layout, &MarkdownOptions::default())
            .unwrap();
        let pdf = compiled.emit_pdf().unwrap();
        let debug_pdf = compiled
            .emit_debug_pdf(&DebugPdfOptions::default())
            .unwrap();
        (md, pdf, debug_pdf)
    };

    let (md1, pdf1, debug1) = run_once();
    let (md2, pdf2, debug2) = run_once();

    assert_eq!(md1, md2, "layout Markdown must be identical");
    assert_eq!(pdf1, pdf2, "strict PDF bytes must be bit-for-bit identical");
    assert_eq!(
        debug1, debug2,
        "debug X-ray PDF bytes must be bit-for-bit identical"
    );

    let parsed = ParsedPdf::parse(&pdf1);
    #[cfg(feature = "svg")]
    assert!(
        !parsed.form_xobject_ids().is_empty(),
        "expected SVG Form XObject in emitted PDF"
    );
    let extracted = parsed.extract_page_text(parsed.page_ids()[0]);
    for expected in [
        "Normal,",
        "Bold 700",
        "Slanted",
        "Metric",
        "125.4",
        #[cfg(feature = "svg")]
        "SVG Var Bold",
        "FY24",
        "FY25",
    ] {
        assert!(
            extracted.contains(expected),
            "expected `{expected}` in extracted PDF text: {extracted:?}"
        );
    }
    for (_, subtype, stream) in parsed.cid_font_streams() {
        assert_eq!(subtype, "CIDFontType2");
        let _ = inspect_embedded_static_ttf_stream(&stream);
    }
}

#[test]
fn bundled_variable_fonts_emit_distinct_static_cid_subsets_across_weights_and_italics() {
    let fonts = default_latin_fonts();
    let cases: [(&str, &str, u16, bool); 26] = [
        ("is_400", "sans", 400, false),
        ("is_400i", "sans", 400, true),
        ("is_500", "sans", 500, false),
        ("is_500i", "sans", 500, true),
        ("is_600", "sans", 600, false),
        ("is_600i", "sans", 600, true),
        ("is_700", "sans", 700, false),
        ("is_700i", "sans", 700, true),
        ("jb_300", "mono", 300, false),
        ("jb_300i", "mono", 300, true),
        ("jb_400", "mono", 400, false),
        ("jb_400i", "mono", 400, true),
        ("jb_500", "mono", 500, false),
        ("jb_500i", "mono", 500, true),
        ("jb_700", "mono", 700, false),
        ("jb_700i", "mono", 700, true),
        ("jb_800", "mono", 800, false),
        ("jb_800i", "mono", 800, true),
        ("nr_300", "serif", 300, false),
        ("nr_300i", "serif", 300, true),
        ("nr_400", "serif", 400, false),
        ("nr_400i", "serif", 400, true),
        ("nr_600", "serif", 600, false),
        ("nr_600i", "serif", 600, true),
        ("nr_700", "serif", 700, false),
        ("nr_700i", "serif", 700, true),
    ];

    let mut text_styles = serde_json::Map::new();
    let mut children = Vec::with_capacity(cases.len());
    for (name, role, weight, italic) in cases {
        text_styles.insert(
            name.to_owned(),
            json!({
                "fontRole": role,
                "size": 10.0,
                "weight": weight,
                "italic": italic,
                "leading": 13.0,
                "color": "ink"
            }),
        );
        children.push(json!({
            "node": {
                "type": "text",
                "textStyle": name,
                "runs": [{ "type": "text", "text": format!("Sample {name} 0123") }]
            }
        }));
    }

    let spec = json!({
        "defaultPageSize": { "width": 400.0, "height": 500.0 },
        "themes": {
            "light": {
                "colors": { "ink": "#111827" },
                "fonts": {
                    "sans": ["Instrument Sans"],
                    "mono": ["JetBrains Mono"],
                    "serif": ["Newsreader"]
                },
                "textStyles": Value::Object(text_styles),
                "tableStyles": {}
            }
        },
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "root": {
                "type": "box",
                "padding": { "top": 12.0, "right": 12.0, "bottom": 12.0, "left": 12.0 },
                "child": {
                    "type": "stack",
                    "gap": 2.0,
                    "children": children
                }
            }
        }]
    });
    let spec_json = to_json(&spec);

    let compiled_a = compile(&spec_json, &fonts, &ImageAssets::new()).unwrap();
    assert!(
        compiled_a.diagnostics().is_empty(),
        "unexpected diagnostics: {:?}",
        compiled_a.diagnostics()
    );
    let pdf_a = compiled_a.emit_pdf().unwrap();
    let pdf_b = compile(&spec_json, &fonts, &ImageAssets::new())
        .unwrap()
        .emit_pdf()
        .unwrap();
    assert_eq!(
        pdf_a, pdf_b,
        "bundled variable font PDF must be bit-for-bit deterministic"
    );

    let parsed = ParsedPdf::parse(&pdf_a);
    let cids = parsed.cid_font_streams();
    assert_eq!(
        cids.len(),
        cases.len(),
        "expected {} distinct static CIDFontType2 subsets (one per family/slant/weight), got {}",
        cases.len(),
        cids.len()
    );
    for (_, subtype, stream) in &cids {
        assert_eq!(*subtype, "CIDFontType2");
        let stats = inspect_embedded_static_ttf_stream(stream);
        assert!(
            !stats.is_empty(),
            "embedded subset must contain valid glyphs"
        );
    }
    let extracted = parsed.extract_page_text(parsed.page_ids()[0]);
    for (name, _, _, _) in cases {
        assert!(
            extracted.contains(&format!("Sample {name} 0123")),
            "missing text for {name} in extracted PDF text"
        );
    }
}

#[test]
fn variable_font_auto_opsz_embeds_distinct_static_cid_subsets_clamps_and_applies_to_charts() {
    let fonts = default_latin_fonts();
    // Same text `"HH"` across distinct Newsreader sizes:
    // - 4pt & 6pt both clamp to opsz=6 (must deduplicate to 1 CIDFont subset)
    // - 8pt -> opsz=8
    // - 18pt -> default opsz=18 (empty canonical variations, uses base cached KrillaFont)
    // - 48pt -> opsz=48
    // - 72pt & 96pt both clamp to opsz=72 (must deduplicate to 1 CIDFont subset)
    // - chart ticks (`weight: 400`) & bar value labels (`weight: 600`) at 9pt -> 2 subsets at opsz=9
    // Total expected distinct static CIDFontType2 subsets: 7 (5 text opsz cuts + 2 chart weights at opsz=9).
    let spec = json!({
        "defaultPageSize": { "width": 500.0, "height": 620.0 },
        "themes": {
            "light": {
                "colors": {
                    "ink": "#111827",
                    "muted": "#6B7280",
                    "accent": "#1D4ED8",
                    "grid": "#E5E7EB",
                    "surface": "#F9FAFB",
                    "white": "#FFFFFF"
                },
                "fonts": {
                    "serif": ["Newsreader"]
                },
                "textStyles": {
                    "s4":  { "fontRole": "serif", "size": 4.0,  "weight": 400, "leading": 6.0,   "color": "ink" },
                    "s6":  { "fontRole": "serif", "size": 6.0,  "weight": 400, "leading": 8.0,   "color": "ink" },
                    "s8":  { "fontRole": "serif", "size": 8.0,  "weight": 400, "leading": 11.0,  "color": "ink" },
                    "s18": { "fontRole": "serif", "size": 18.0, "weight": 400, "leading": 22.0,  "color": "ink" },
                    "s48": { "fontRole": "serif", "size": 48.0, "weight": 400, "leading": 54.0,  "color": "ink" },
                    "s72": { "fontRole": "serif", "size": 72.0, "weight": 400, "leading": 78.0,  "color": "ink" },
                    "s96": { "fontRole": "serif", "size": 96.0, "weight": 400, "leading": 102.0, "color": "ink" }
                },
                "tableStyles": {},
                "chart": {
                    "fontRole": "serif",
                    "series": ["accent"],
                    "actualColor": "accent",
                    "forecastColor": "accent",
                    "positiveColor": "accent",
                    "negativeColor": "accent",
                    "mutedBarColor": "muted",
                    "axisColor": "ink",
                    "gridColor": "grid",
                    "labelColor": "ink",
                    "mutedLabelColor": "muted",
                    "forecastZoneFill": "surface",
                    "legendCardFill": "white",
                    "legendCardBorder": "grid",
                    "calloutFill": "white",
                    "referenceLineColor": "accent",
                    "markerHaloColor": "white",
                    "compactThresholds": { "narrowWidth": 200.0, "shortHeight": 120.0 },
                    "minPlotSize": { "width": 80.0, "height": 50.0 },
                    "typography": {
                        "regular": { "tickSize": 9.0, "axisLabelSize": 9.0, "valueSize": 9.0, "legendSize": 9.0 },
                        "compact": { "tickSize": 9.0, "axisLabelSize": 9.0, "valueSize": 9.0, "legendSize": 9.0 }
                    }
                }
            }
        },
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "root": {
                "type": "box",
                "padding": { "top": 12.0, "right": 12.0, "bottom": 12.0, "left": 12.0 },
                "child": {
                    "type": "stack",
                    "gap": 4.0,
                    "children": [
                        { "node": { "type": "text", "textStyle": "s4",  "runs": [{ "type": "text", "text": "HH" }] } },
                        { "node": { "type": "text", "textStyle": "s6",  "runs": [{ "type": "text", "text": "HH" }] } },
                        { "node": { "type": "text", "textStyle": "s8",  "runs": [{ "type": "text", "text": "HH" }] } },
                        { "node": { "type": "text", "textStyle": "s18", "runs": [{ "type": "text", "text": "HH" }] } },
                        { "node": { "type": "text", "textStyle": "s48", "runs": [{ "type": "text", "text": "HH" }] } },
                        { "node": { "type": "text", "textStyle": "s72", "runs": [{ "type": "text", "text": "HH" }] } },
                        { "node": { "type": "text", "textStyle": "s96", "runs": [{ "type": "text", "text": "HH" }] } },
                        {
                            "size": { "type": "flex", "weight": 1.0 },
                            "node": {
                                "type": "chart",
                                "spec": {
                                    "type": "timelineBars",
                                    "categories": ["Q1", "Q2"],
                                    "values": [10.0, 20.0],
                                    "showValues": true
                                }
                            }
                        }
                    ]
                }
            }
        }]
    });
    let spec_json = to_json(&spec);

    let compiled = compile(&spec_json, &fonts, &ImageAssets::new()).unwrap();
    assert!(
        compiled.diagnostics().is_empty(),
        "unexpected diagnostics: {:?}",
        compiled.diagnostics()
    );
    let pdf_a = compiled.emit_pdf().unwrap();
    let pdf_b = compile(&spec_json, &fonts, &ImageAssets::new())
        .unwrap()
        .emit_pdf()
        .unwrap();
    assert_eq!(
        pdf_a, pdf_b,
        "auto-opsz PDF must be bit-for-bit deterministic"
    );

    let parsed = ParsedPdf::parse(&pdf_a);
    let cids = parsed.cid_font_streams();
    assert_eq!(
        cids.len(),
        7,
        "expected 7 deduplicated CIDFontType2 subsets (5 text opsz cuts + 2 chart weights at opsz=9), got {}",
        cids.len()
    );

    // Every embedded stream is a valid static TrueType subset with zero variable tables;
    // the 5 `"HH"`-only text subsets (opsz 6, 8, 18, 48, 72) must carry distinct instanced advances.
    let mut single_glyph_advances = Vec::new();
    for (_, subtype, stream) in &cids {
        assert_eq!(*subtype, "CIDFontType2");
        let stats = inspect_embedded_static_ttf_stream(stream);
        assert!(!stats.is_empty());
        if stats.len() == 1 {
            single_glyph_advances.push(stats[0].0);
        }
    }
    single_glyph_advances.sort_unstable();
    single_glyph_advances.dedup();
    assert_eq!(
        single_glyph_advances.len(),
        5,
        "expected 5 distinct instanced H advance widths across opsz 6/8/18/48/72, got {single_glyph_advances:?}"
    );
}

#[cfg(feature = "svg")]
#[test]
fn svg_embeds_bundled_variable_fonts_with_expected_pdf_font_descriptors() {
    let fonts = default_latin_fonts();
    let mut images = ImageAssets::new();
    images.insert(
        "multi-family",
        br##"<svg xmlns="http://www.w3.org/2000/svg" width="320" height="80" viewBox="0 0 320 80">
  <text x="10" y="20" font-family="Instrument Sans" font-size="12" font-weight="600" fill="#111827">SANS-600</text>
  <text x="10" y="42" font-family="JetBrains Mono" font-size="11" font-weight="700" fill="#111827">MONO-700</text>
  <text x="10" y="64" font-family="Newsreader" font-size="13" font-weight="600" fill="#111827">SERIF-600</text>
</svg>"##
            .as_slice(),
    );

    let spec = json!({
        "defaultPageSize": { "width": 360.0, "height": 120.0 },
        "themes": {
            "light": {
                "colors": { "ink": "#111827" },
                "fonts": { "sans": ["Instrument Sans"] },
                "textStyles": {
                    "body": { "fontRole": "sans", "size": 10.0, "weight": 400, "leading": 14.0, "color": "ink" }
                },
                "tableStyles": {}
            }
        },
        "defaultTheme": "light",
        "pages": [{ "type": "page", "root": { "type": "image", "key": "multi-family" } }]
    });

    let compiled = compile(&to_json(&spec), &fonts, &images).unwrap();
    assert!(compiled.diagnostics().is_empty());
    let pdf = compiled.emit_pdf().unwrap();
    let parsed = ParsedPdf::parse(&pdf);

    let extracted = parsed.extract_page_text(parsed.page_ids()[0]);
    for expected in ["SANS-600", "MONO-700", "SERIF-600"] {
        assert!(
            extracted.contains(expected),
            "expected SVG label `{expected}` in PDF text: {extracted:?}"
        );
    }

    let font_descriptor_names: Vec<&str> = parsed
        .objects
        .values()
        .filter(|obj| extract_name_value(&obj.dict, "Type") == Some("FontDescriptor"))
        .filter_map(|obj| extract_name_value(&obj.dict, "FontName"))
        .collect();
    for descriptor_prefix in ["InstrumentSans", "JetBrainsMono", "Newsreader"] {
        assert!(
            font_descriptor_names
                .iter()
                .any(|name| name.contains(descriptor_prefix)),
            "expected PDF FontDescriptor containing `{descriptor_prefix}` for SVG variable font, got {font_descriptor_names:?}"
        );
    }

    let cids = parsed.cid_font_streams();
    assert!(
        cids.len() >= 3,
        "expected >= 3 CIDFontType2 subsets for 3 SVG families"
    );
    for (_, subtype, stream) in &cids {
        assert_eq!(*subtype, "CIDFontType2");
        assert!(!inspect_embedded_static_ttf_stream(stream).is_empty());
    }
}

#[derive(Debug, Clone)]
struct ParsedVectorOp {
    points: Vec<(f32, f32)>,
    closed: bool,
    dash: Option<Vec<f32>>,
    paint_op: String,
}

fn extract_vector_ops(tokens: &[StreamToken]) -> Vec<ParsedVectorOp> {
    let mut out = Vec::new();
    let mut cur_points: Vec<(f32, f32)> = Vec::new();
    let mut cur_closed = false;
    let mut cur_dash: Option<Vec<f32>> = None;
    let mut dash_stack: Vec<Option<Vec<f32>>> = Vec::new();
    let mut i = 0;

    while i < tokens.len() {
        match &tokens[i] {
            StreamToken::Op(op) if op == "q" => {
                dash_stack.push(cur_dash.clone());
                i += 1;
            }
            StreamToken::Op(op) if op == "Q" => {
                cur_dash = dash_stack.pop().unwrap_or(None);
                i += 1;
            }
            StreamToken::ArrayStart => {
                let mut arr = Vec::new();
                let mut j = i + 1;
                while j < tokens.len() {
                    match &tokens[j] {
                        StreamToken::Number(n) => arr.push(*n),
                        StreamToken::ArrayEnd => break,
                        _ => break,
                    }
                    j += 1;
                }
                if j + 2 < tokens.len()
                    && matches!(tokens[j], StreamToken::ArrayEnd)
                    && matches!(tokens[j + 1], StreamToken::Number(_))
                    && matches!(&tokens[j + 2], StreamToken::Op(op) if op == "d")
                {
                    cur_dash = if arr.is_empty() { None } else { Some(arr) };
                    i = j + 3;
                    continue;
                }
                i += 1;
            }
            StreamToken::Number(x) if i + 2 < tokens.len() => {
                if let (StreamToken::Number(y), StreamToken::Op(op)) =
                    (&tokens[i + 1], &tokens[i + 2])
                    && (op == "m" || op == "l")
                {
                    cur_points.push((*x, *y));
                    i += 3;
                    continue;
                }
                i += 1;
            }
            StreamToken::Op(op) if op == "h" => {
                cur_closed = true;
                i += 1;
            }
            StreamToken::Op(op)
                if op == "S" || op == "s" || op == "f" || op == "f*" || op == "B" =>
            {
                if !cur_points.is_empty() {
                    out.push(ParsedVectorOp {
                        points: std::mem::take(&mut cur_points),
                        closed: cur_closed,
                        dash: cur_dash.clone(),
                        paint_op: op.clone(),
                    });
                }
                cur_closed = false;
                i += 1;
            }
            StreamToken::Op(op) if op == "n" => {
                cur_points.clear();
                cur_closed = false;
                i += 1;
            }
            _ => {
                i += 1;
            }
        }
    }
    out
}

fn approx_pt(a: (f32, f32), b: (f32, f32)) -> bool {
    (a.0 - b.0).abs() < 0.01 && (a.1 - b.1).abs() < 0.01
}

fn triangle_matches(actual: &[(f32, f32)], expected: [(f32, f32); 3]) -> bool {
    actual.len() == 3
        && expected
            .iter()
            .all(|exp| actual.iter().any(|act| approx_pt(*act, *exp)))
}

#[test]
fn rule_arrowheads_pdf_vector_geometry_trimming_short_zero_opacity_and_determinism() {
    let fonts = default_latin_fonts();
    let empty_images = ImageAssets::new();

    // 1. Horizontal start/end/both/dashed + vertical both (weight 3.0 -> len 9.0, width 8.4)
    //    + short rules (single 4pt, double 10pt, exact-boundary 12pt) + 0pt-length rule + opacity < 1.
    let spec = json!({
        "defaultPageSize": { "width": 200.0, "height": 200.0 },
        "themes": standard_themes(),
        "defaultTheme": "light",
        "pages": [
            {
                // Page 0: horizontal end-only (x=20..120, y=10..15.6, y_mid=12.8, weight=1.5)
                "type": "page",
                "root": {
                    "type": "box",
                    "padding": { "top": 10.0, "right": 0.0, "bottom": 0.0, "left": 20.0 },
                    "child": {
                        "type": "box",
                        "width": 100.0,
                        "child": {
                            "type": "rule",
                            "direction": "horizontal",
                            "weight": 1.5,
                            "color": "ink",
                            "endArrow": "triangle"
                        }
                    }
                }
            },
            {
                // Page 1: horizontal start-only dashed (x=20..120, y=10..15.6, y_mid=12.8, weight=1.5)
                "type": "page",
                "root": {
                    "type": "box",
                    "padding": { "top": 10.0, "right": 0.0, "bottom": 0.0, "left": 20.0 },
                    "child": {
                        "type": "box",
                        "width": 100.0,
                        "child": {
                            "type": "rule",
                            "direction": "horizontal",
                            "weight": 1.5,
                            "color": "ink",
                            "style": "dashed",
                            "startArrow": "triangle"
                        }
                    }
                }
            },
            {
                // Page 2: horizontal both arrows (x=20..120, y=10..15.6, y_mid=12.8, weight=1.5)
                "type": "page",
                "root": {
                    "type": "box",
                    "padding": { "top": 10.0, "right": 0.0, "bottom": 0.0, "left": 20.0 },
                    "child": {
                        "type": "box",
                        "width": 100.0,
                        "child": {
                            "type": "rule",
                            "direction": "horizontal",
                            "weight": 1.5,
                            "color": "ink",
                            "startArrow": "triangle",
                            "endArrow": "triangle"
                        }
                    }
                }
            },
            {
                // Page 3: vertical both arrows (x=10..18.4, x_mid=14.2, y=20..120, weight=3.0 -> len=9.0, w=8.4)
                "type": "page",
                "root": {
                    "type": "box",
                    "padding": { "top": 20.0, "right": 0.0, "bottom": 0.0, "left": 10.0 },
                    "child": {
                        "type": "box",
                        "height": 100.0,
                        "child": {
                            "type": "rule",
                            "direction": "vertical",
                            "weight": 3.0,
                            "color": "ink",
                            "startArrow": "triangle",
                            "endArrow": "triangle"
                        }
                    }
                }
            },
            {
                // Page 4: short single-arrow (4pt <= 6pt): shaft omitted, 1 unscaled triangle tip at x=24, base at x=18
                "type": "page",
                "root": {
                    "type": "box",
                    "padding": { "top": 10.0, "right": 0.0, "bottom": 0.0, "left": 20.0 },
                    "child": {
                        "type": "box",
                        "width": 4.0,
                        "child": {
                            "type": "rule",
                            "direction": "horizontal",
                            "weight": 1.5,
                            "color": "ink",
                            "endArrow": "triangle"
                        }
                    }
                }
            },
            {
                // Page 5: short double-arrow (10pt < 12pt): shaft omitted (no reversal), 2 unscaled triangles
                "type": "page",
                "root": {
                    "type": "box",
                    "padding": { "top": 10.0, "right": 0.0, "bottom": 0.0, "left": 20.0 },
                    "child": {
                        "type": "box",
                        "width": 10.0,
                        "child": {
                            "type": "rule",
                            "direction": "horizontal",
                            "weight": 1.5,
                            "color": "ink",
                            "startArrow": "triangle",
                            "endArrow": "triangle"
                        }
                    }
                }
            },
            {
                // Page 6: exact-boundary double-arrow (12pt == start_trim + end_trim): shaft omitted, bases meet at x=26
                "type": "page",
                "root": {
                    "type": "box",
                    "padding": { "top": 10.0, "right": 0.0, "bottom": 0.0, "left": 20.0 },
                    "child": {
                        "type": "box",
                        "width": 12.0,
                        "child": {
                            "type": "rule",
                            "direction": "horizontal",
                            "weight": 1.5,
                            "color": "ink",
                            "startArrow": "triangle",
                            "endArrow": "triangle"
                        }
                    }
                }
            },
            {
                // Page 7: 0pt-length arrowed rule -> emits nothing
                "type": "page",
                "root": {
                    "type": "box",
                    "width": 0.0,
                    "height": 10.0,
                    "child": {
                        "type": "rule",
                        "direction": "horizontal",
                        "weight": 1.5,
                        "color": "ink",
                        "startArrow": "triangle",
                        "endArrow": "triangle"
                    }
                }
            },
            {
                // Page 8: box.opacity < 1 wrapping arrowed rule
                "type": "page",
                "root": {
                    "type": "box",
                    "width": 100.0,
                    "opacity": 0.5,
                    "child": {
                        "type": "rule",
                        "direction": "horizontal",
                        "weight": 1.5,
                        "color": "ink",
                        "endArrow": "triangle"
                    }
                }
            }
        ]
    });

    let spec_json = to_json(&spec);
    let compiled_a = compile(&spec_json, &fonts, &empty_images).unwrap();
    assert!(compiled_a.diagnostics().is_empty());
    let pdf_a = compiled_a.emit_pdf().unwrap();
    let pdf_b = compile(&spec_json, &fonts, &empty_images)
        .unwrap()
        .emit_pdf()
        .unwrap();
    assert_eq!(
        pdf_a, pdf_b,
        "PDF arrowed rules output must be deterministic"
    );

    let parsed = ParsedPdf::parse(&pdf_a);
    let pages = parsed.page_ids();
    assert_eq!(pages.len(), 9);

    // Page 0: horizontal end-only
    let p0_ops = extract_vector_ops(&tokenize_content_stream(
        parsed.page_content_stream(pages[0]).as_bytes(),
    ));
    let p0_strokes: Vec<&ParsedVectorOp> = p0_ops.iter().filter(|o| o.paint_op == "S").collect();
    let p0_fills: Vec<&ParsedVectorOp> = p0_ops.iter().filter(|o| o.paint_op == "f").collect();
    assert_eq!(
        p0_strokes.len(),
        1,
        "expected 1 trimmed shaft on page 0: {p0_ops:?}"
    );
    assert_eq!(p0_strokes[0].points.len(), 2);
    assert!(approx_pt(p0_strokes[0].points[0], (20.0, 12.8)));
    assert!(approx_pt(p0_strokes[0].points[1], (114.0, 12.8)));
    assert_eq!(
        p0_fills.len(),
        1,
        "expected 1 filled triangle on page 0: {p0_ops:?}"
    );
    assert!(p0_fills[0].closed);
    assert!(
        triangle_matches(
            &p0_fills[0].points,
            [(120.0, 12.8), (114.0, 10.0), (114.0, 15.6)]
        ),
        "unexpected end triangle vertices: {:?}",
        p0_fills[0].points
    );

    // Page 1: horizontal start-only dashed (`[6 3] 0 d`)
    let p1_ops = extract_vector_ops(&tokenize_content_stream(
        parsed.page_content_stream(pages[1]).as_bytes(),
    ));
    let p1_strokes: Vec<&ParsedVectorOp> = p1_ops.iter().filter(|o| o.paint_op == "S").collect();
    let p1_fills: Vec<&ParsedVectorOp> = p1_ops.iter().filter(|o| o.paint_op == "f").collect();
    assert_eq!(p1_strokes.len(), 1);
    assert!(approx_pt(p1_strokes[0].points[0], (26.0, 12.8)));
    assert!(approx_pt(p1_strokes[0].points[1], (120.0, 12.8)));
    let dash = p1_strokes[0]
        .dash
        .as_ref()
        .expect("expected dash pattern on dashed arrowed rule");
    assert_eq!(dash.len(), 2);
    assert!((dash[0] - 6.0).abs() < 0.01 && (dash[1] - 3.0).abs() < 0.01);
    assert_eq!(p1_fills.len(), 1);
    assert!(p1_fills[0].closed);
    assert!(
        triangle_matches(
            &p1_fills[0].points,
            [(20.0, 12.8), (26.0, 10.0), (26.0, 15.6)]
        ),
        "unexpected start triangle vertices: {:?}",
        p1_fills[0].points
    );

    // Page 2: horizontal both arrows
    let p2_ops = extract_vector_ops(&tokenize_content_stream(
        parsed.page_content_stream(pages[2]).as_bytes(),
    ));
    let p2_strokes: Vec<&ParsedVectorOp> = p2_ops.iter().filter(|o| o.paint_op == "S").collect();
    let p2_fills: Vec<&ParsedVectorOp> = p2_ops.iter().filter(|o| o.paint_op == "f").collect();
    assert_eq!(p2_strokes.len(), 1);
    assert!(approx_pt(p2_strokes[0].points[0], (26.0, 12.8)));
    assert!(approx_pt(p2_strokes[0].points[1], (114.0, 12.8)));
    assert_eq!(p2_fills.len(), 2);
    assert!(triangle_matches(
        &p2_fills[0].points,
        [(20.0, 12.8), (26.0, 10.0), (26.0, 15.6)]
    ));
    assert!(triangle_matches(
        &p2_fills[1].points,
        [(120.0, 12.8), (114.0, 10.0), (114.0, 15.6)]
    ));

    // Page 3: vertical both arrows (weight 3.0 -> len 9.0, width 8.4 -> half_w 4.2, x_mid 14.2)
    let p3_ops = extract_vector_ops(&tokenize_content_stream(
        parsed.page_content_stream(pages[3]).as_bytes(),
    ));
    let p3_strokes: Vec<&ParsedVectorOp> = p3_ops.iter().filter(|o| o.paint_op == "S").collect();
    let p3_fills: Vec<&ParsedVectorOp> = p3_ops.iter().filter(|o| o.paint_op == "f").collect();
    assert_eq!(p3_strokes.len(), 1);
    assert!(approx_pt(p3_strokes[0].points[0], (14.2, 29.0)));
    assert!(approx_pt(p3_strokes[0].points[1], (14.2, 111.0)));
    assert_eq!(p3_fills.len(), 2);
    assert!(triangle_matches(
        &p3_fills[0].points,
        [(14.2, 20.0), (10.0, 29.0), (18.4, 29.0)]
    ));
    assert!(triangle_matches(
        &p3_fills[1].points,
        [(14.2, 120.0), (10.0, 111.0), (18.4, 111.0)]
    ));

    // Page 4: short single-arrow (4pt <= 6pt) -> shaft omitted, 1 unscaled triangle
    let p4_ops = extract_vector_ops(&tokenize_content_stream(
        parsed.page_content_stream(pages[4]).as_bytes(),
    ));
    assert!(
        p4_ops.iter().all(|o| o.paint_op != "S"),
        "expected omitted shaft on short single-arrow rule: {p4_ops:?}"
    );
    let p4_fills: Vec<&ParsedVectorOp> = p4_ops.iter().filter(|o| o.paint_op == "f").collect();
    assert_eq!(p4_fills.len(), 1);
    assert!(triangle_matches(
        &p4_fills[0].points,
        [(24.0, 12.8), (18.0, 10.0), (18.0, 15.6)]
    ));

    // Page 5: short double-arrow (10pt <= 12pt) -> shaft omitted without reversal, 2 unscaled triangles
    let p5_ops = extract_vector_ops(&tokenize_content_stream(
        parsed.page_content_stream(pages[5]).as_bytes(),
    ));
    assert!(
        p5_ops.iter().all(|o| o.paint_op != "S"),
        "expected omitted shaft on short double-arrow rule: {p5_ops:?}"
    );
    let p5_fills: Vec<&ParsedVectorOp> = p5_ops.iter().filter(|o| o.paint_op == "f").collect();
    assert_eq!(p5_fills.len(), 2);
    assert!(triangle_matches(
        &p5_fills[0].points,
        [(20.0, 12.8), (26.0, 10.0), (26.0, 15.6)]
    ));
    assert!(triangle_matches(
        &p5_fills[1].points,
        [(30.0, 12.8), (24.0, 10.0), (24.0, 15.6)]
    ));

    // Page 6: exact-boundary double-arrow (12pt == 6pt + 6pt) -> shaft omitted, 2 triangles meet at x=26
    let p6_ops = extract_vector_ops(&tokenize_content_stream(
        parsed.page_content_stream(pages[6]).as_bytes(),
    ));
    assert!(
        p6_ops.iter().all(|o| o.paint_op != "S"),
        "expected omitted shaft at exact main_len == start_trim + end_trim: {p6_ops:?}"
    );
    let p6_fills: Vec<&ParsedVectorOp> = p6_ops.iter().filter(|o| o.paint_op == "f").collect();
    assert_eq!(p6_fills.len(), 2);
    assert!(triangle_matches(
        &p6_fills[0].points,
        [(20.0, 12.8), (26.0, 10.0), (26.0, 15.6)]
    ));
    assert!(triangle_matches(
        &p6_fills[1].points,
        [(32.0, 12.8), (26.0, 10.0), (26.0, 15.6)]
    ));

    // Page 7: 0pt-length arrowed rule -> zero stroked or filled paths emitted
    let p7_ops = extract_vector_ops(&tokenize_content_stream(
        parsed.page_content_stream(pages[7]).as_bytes(),
    ));
    assert!(
        p7_ops.is_empty(),
        "expected zero vector ops for 0pt-length arrowed rule: {p7_ops:?}"
    );

    // Page 8: box.opacity = 0.5 -> emits transparency group Form XObject containing trimmed shaft + triangle
    let p8_stream = parsed.page_content_stream(pages[8]);
    assert!(
        p8_stream.contains("Do"),
        "expected opacity Form XObject invocation on page 8: {p8_stream}"
    );
    let form_ops: Vec<ParsedVectorOp> = parsed
        .objects
        .values()
        .filter(|obj| extract_name_value(&obj.dict, "Subtype") == Some("Form"))
        .filter_map(|obj| obj.stream.as_deref())
        .flat_map(|s| extract_vector_ops(&tokenize_content_stream(s)))
        .collect();
    let form_strokes: Vec<&ParsedVectorOp> =
        form_ops.iter().filter(|o| o.paint_op == "S").collect();
    let form_fills: Vec<&ParsedVectorOp> = form_ops.iter().filter(|o| o.paint_op == "f").collect();
    assert_eq!(form_strokes.len(), 1);
    assert!(approx_pt(form_strokes[0].points[0], (0.0, 2.8)));
    assert!(approx_pt(form_strokes[0].points[1], (94.0, 2.8)));
    assert_eq!(form_fills.len(), 1);
    assert!(triangle_matches(
        &form_fills[0].points,
        [(100.0, 2.8), (94.0, 0.0), (94.0, 5.6)]
    ));
    let has_half_opacity_gs = parsed.objects.values().any(|obj| {
        extract_name_value(&obj.dict, "Type") == Some("ExtGState")
            && (obj.dict.contains("/ca 0.5") || obj.dict.contains("/CA 0.5"))
    });
    assert!(
        has_half_opacity_gs,
        "expected ExtGState with 0.5 opacity for box.opacity=0.5"
    );

    // 2. Arrowless rules: omitted vs explicit `"none"` produce bit-for-bit identical PDF bytes
    //    and emit a single untrimmed shaft with zero filled triangles.
    let plain_omitted = json!({
        "defaultPageSize": { "width": 200.0, "height": 100.0 },
        "themes": standard_themes(),
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "root": {
                "type": "box",
                "width": 100.0,
                "child": {
                    "type": "rule",
                    "direction": "horizontal",
                    "weight": 1.5,
                    "color": "ink"
                }
            }
        }]
    });
    let plain_explicit_none = json!({
        "defaultPageSize": { "width": 200.0, "height": 100.0 },
        "themes": standard_themes(),
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "root": {
                "type": "box",
                "width": 100.0,
                "child": {
                    "type": "rule",
                    "direction": "horizontal",
                    "weight": 1.5,
                    "color": "ink",
                    "startArrow": "none",
                    "endArrow": "none"
                }
            }
        }]
    });
    let plain_pdf_a = compile(&to_json(&plain_omitted), &fonts, &empty_images)
        .unwrap()
        .emit_pdf()
        .unwrap();
    let plain_pdf_b = compile(&to_json(&plain_explicit_none), &fonts, &empty_images)
        .unwrap()
        .emit_pdf()
        .unwrap();
    assert_eq!(
        plain_pdf_a, plain_pdf_b,
        "omitted and explicit-none arrowless rules must emit byte-identical PDFs"
    );
    let plain_parsed = ParsedPdf::parse(&plain_pdf_a);
    let plain_ops = extract_vector_ops(&tokenize_content_stream(
        plain_parsed
            .page_content_stream(plain_parsed.page_ids()[0])
            .as_bytes(),
    ));
    assert_eq!(plain_ops.len(), 1);
    assert_eq!(plain_ops[0].paint_op, "S");
    assert!(approx_pt(plain_ops[0].points[0], (0.0, 0.75)));
    assert!(approx_pt(plain_ops[0].points[1], (100.0, 0.75)));
}

#[test]
fn scenario_7_diagram_pdf_vector_paths_shaft_trim_z_order_debug_pdf_and_determinism() {
    let fonts = default_latin_fonts();
    let empty_images = ImageAssets::new();

    // Page 0: straight (solid + endArrow), elbow (dashed + both arrows + pill box->text label),
    //         corridor (dotted + endArrow), short-end-segment elbow (trim >= end_seg_len never eats 90° corner),
    //         and zero-length collapsed edge with label (skips stroke, still renders label text).
    // Page 1: opacity = 0.5 wrapping diagram.
    let spec = json!({
        "defaultPageSize": { "width": 400.0, "height": 260.0 },
        "themes": standard_themes(),
        "defaultTheme": "light",
        "pages": [
            {
                "type": "page",
                "root": {
                    "type": "diagram",
                    "label": "pdf-diag",
                    "child": {
                        "type": "box",
                        "width": 400.0,
                        "height": 260.0,
                        "child": {
                            "type": "layer",
                            "children": [
                                {
                                    "inset": { "top": 40.0, "right": 0.0, "bottom": 0.0, "left": 20.0 },
                                    "node": {
                                        "type": "box",
                                        "anchor": "a",
                                        "width": 60.0,
                                        "height": 40.0,
                                        "fill": { "type": "solid", "color": "#00ff00" }
                                    }
                                },
                                {
                                    "inset": { "top": 40.0, "right": 0.0, "bottom": 0.0, "left": 180.0 },
                                    "node": {
                                        "type": "box",
                                        "anchor": "b",
                                        "width": 60.0,
                                        "height": 40.0,
                                        "fill": { "type": "solid", "color": "#00ff00" }
                                    }
                                },
                                {
                                    "inset": { "top": 140.0, "right": 0.0, "bottom": 0.0, "left": 180.0 },
                                    "node": {
                                        "type": "box",
                                        "anchor": "c",
                                        "width": 60.0,
                                        "height": 40.0,
                                        "fill": { "type": "solid", "color": "#00ff00" }
                                    }
                                },
                                {
                                    // Abuts `a` at x=80, y=40..80 -> zero-length straight edge from a.right to d.left!
                                    "inset": { "top": 40.0, "right": 0.0, "bottom": 0.0, "left": 80.0 },
                                    "node": {
                                        "type": "box",
                                        "anchor": "d",
                                        "width": 20.0,
                                        "height": 40.0
                                    }
                                },
                                {
                                    // Short end-segment elbow test: a.right (80,60) -> e.top (140,63):
                                    // elbow [(80,60), (140,60), (140,63)] has end segment length = 3pt < 6pt arrow trim!
                                    "inset": { "top": 63.0, "right": 0.0, "bottom": 0.0, "left": 120.0 },
                                    "node": {
                                        "type": "box",
                                        "anchor": "e",
                                        "width": 40.0,
                                        "height": 20.0
                                    }
                                }
                            ]
                        }
                    },
                    "connectors": [
                        // 0: straight a.right (80,60) -> b.left (180,60), red stroke, endArrow.
                        {
                            "type": "edge",
                            "from": { "anchor": "a", "side": "right" },
                            "to": { "anchor": "b", "side": "left" },
                            "stroke": { "weight": 1.5, "color": "#ff0000" },
                            "endArrow": "triangle",
                            "labels": [{
                                "node": {
                                    "type": "box",
                                    "padding": { "top": 2.0, "right": 4.0, "bottom": 2.0, "left": 4.0 },
                                    "fill": { "type": "solid", "color": "#0000ff" },
                                    "child": {
                                        "type": "text",
                                        "textStyle": "body",
                                        "runs": [{ "type": "text", "text": "PILL-1" }]
                                    }
                                }
                            }]
                        },
                        // 1: perpendicular elbow a.bottom (50,80) -> c.left (180,160), dashed, both arrows.
                        //    Points: (50,80) -> (50,160) -> (180,160). Trimmed start -> (50,86), end -> (174,160).
                        {
                            "type": "edge",
                            "from": { "anchor": "a", "side": "bottom" },
                            "to": { "anchor": "c", "side": "left" },
                            "route": { "type": "elbow" },
                            "stroke": { "weight": 1.5, "color": "#ff0000", "style": "dashed" },
                            "startArrow": "triangle",
                            "endArrow": "triangle"
                        },
                        // 2: corridor top a.top (50,40) -> b.top (210,40), clearance 20 -> lane y=20, dotted, endArrow.
                        {
                            "type": "edge",
                            "from": { "anchor": "a", "side": "top" },
                            "to": { "anchor": "b", "side": "top" },
                            "route": { "type": "corridor", "clearance": 20.0 },
                            "stroke": { "weight": 1.5, "color": "#ff0000", "style": "dotted" },
                            "endArrow": "triangle"
                        },
                        // 3: short-end-segment elbow a.right (80,60) -> e.top (140,63), endArrow (trim=6pt >= 3pt).
                        //    Multi-segment arc-length trimming consumes the 3pt vertical stub and 3pt along the
                        //    horizontal leg -> shaft [(80,60), (137,60)] with zero protrusion into the arrowhead!
                        {
                            "type": "edge",
                            "from": { "anchor": "a", "side": "right" },
                            "to": { "anchor": "e", "side": "top" },
                            "route": { "type": "elbow" },
                            "stroke": { "weight": 1.5, "color": "#ff0000" },
                            "endArrow": "triangle"
                        },
                        // 4: zero-length collapsed straight edge a.right (80,60) -> d.left (80,60) with label.
                        {
                            "type": "edge",
                            "from": { "anchor": "a", "side": "right" },
                            "to": { "anchor": "d", "side": "left" },
                            "stroke": { "weight": 1.5, "color": "#ff0000" },
                            "endArrow": "triangle",
                            "labels": [{
                                "node": {
                                    "type": "text",
                                    "textStyle": "body",
                                    "runs": [{ "type": "text", "text": "ZERO-LBL" }]
                                }
                            }]
                        }
                    ]
                }
            },
            {
                "type": "page",
                "root": {
                    "type": "box",
                    "width": 260.0,
                    "height": 100.0,
                    "opacity": 0.5,
                    "child": {
                        "type": "diagram",
                        "child": {
                            "type": "row",
                            "gap": 80.0,
                            "children": [
                                {
                                    "node": {
                                        "type": "box",
                                        "anchor": "op-a",
                                        "width": 60.0,
                                        "height": 40.0,
                                        "fill": { "type": "solid", "color": "#00ff00" }
                                    }
                                },
                                {
                                    "node": {
                                        "type": "box",
                                        "anchor": "op-b",
                                        "width": 60.0,
                                        "height": 40.0,
                                        "fill": { "type": "solid", "color": "#00ff00" }
                                    }
                                }
                            ]
                        },
                        "connectors": [{
                            "type": "edge",
                            "from": { "anchor": "op-a", "side": "right" },
                            "to": { "anchor": "op-b", "side": "left" },
                            "stroke": { "weight": 1.5, "color": "#ff0000" },
                            "endArrow": "triangle",
                            "labels": [{
                                "node": {
                                    "type": "box",
                                    "padding": { "top": 2.0, "right": 4.0, "bottom": 2.0, "left": 4.0 },
                                    "fill": { "type": "solid", "color": "#0000ff" },
                                    "child": {
                                        "type": "text",
                                        "textStyle": "body",
                                        "runs": [{ "type": "text", "text": "HALF-OP" }]
                                    }
                                }
                            }]
                        }]
                    }
                }
            }
        ]
    });

    let spec_json = to_json(&spec);
    let compiled_a = compile(&spec_json, &fonts, &empty_images).unwrap();
    assert!(
        !compiled_a.has_errors()
            && compiled_a
                .diagnostics()
                .iter()
                .all(|d| d.code == f10_core::DiagnosticCode::ConnectorCollision),
        "unexpected non-advisory diagnostics: {:?}",
        compiled_a.diagnostics()
    );
    let pdf_a = compiled_a.emit_pdf().unwrap();
    let pdf_b = compile(&spec_json, &fonts, &empty_images)
        .unwrap()
        .emit_pdf()
        .unwrap();
    assert_eq!(pdf_a, pdf_b, "diagram PDF output must be deterministic");

    let parsed = ParsedPdf::parse(&pdf_a);
    let pages = parsed.page_ids();
    assert_eq!(pages.len(), 2);
    let stream = parsed.page_content_stream(pages[0]);
    let tokens = tokenize_content_stream(stream.as_bytes());
    let ops = extract_vector_ops(&tokens);

    // 4 stroked connectors (edge 4 is zero-length and skipped cleanly!).
    let strokes: Vec<&ParsedVectorOp> = ops.iter().filter(|o| o.paint_op == "S").collect();
    assert_eq!(
        strokes.len(),
        4,
        "expected 4 stroked connectors, got {}",
        strokes.len()
    );

    // Edge 0: straight trimmed shaft (80,60) -> (174,60).
    assert_eq!(strokes[0].points.len(), 2);
    assert!(approx_pt(strokes[0].points[0], (80.0, 60.0)));
    assert!(approx_pt(strokes[0].points[1], (174.0, 60.0)));

    // Edge 1: continuous 3-point mitered path (50,86) -> (50,160) -> (174,160) with dashed stroke.
    assert_eq!(strokes[1].points.len(), 3);
    assert!(approx_pt(strokes[1].points[0], (50.0, 86.0)));
    assert!(approx_pt(strokes[1].points[1], (50.0, 160.0)));
    assert!(approx_pt(strokes[1].points[2], (174.0, 160.0)));

    // Edge 2: continuous 4-point corridor path (50,40) -> (50,20) -> (210,20) -> (210,34).
    assert_eq!(strokes[2].points.len(), 4);
    assert!(approx_pt(strokes[2].points[0], (50.0, 40.0)));
    assert!(approx_pt(strokes[2].points[1], (50.0, 20.0)));
    assert!(approx_pt(strokes[2].points[2], (210.0, 20.0)));
    assert!(approx_pt(strokes[2].points[3], (210.0, 34.0)));

    // Edge 3: short end segment (3pt < 6pt trim) continues trimming 3pt along the preceding horizontal leg -> [(80,60), (137,60)].
    assert_eq!(strokes[3].points.len(), 2);
    assert!(approx_pt(strokes[3].points[0], (80.0, 60.0)));
    assert!(approx_pt(strokes[3].points[1], (137.0, 60.0)));

    // Z-order: green boxes (diagram.child) -> red connector strokes & triangles -> blue label pill & text.
    let last_green_pos = tokens
        .windows(4)
        .rposition(|w| {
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
        .expect("expected green child boxes");
    let first_red_stroke = tokens
        .windows(4)
        .position(|w| {
            matches!(
                w,
                [
                    StreamToken::Number(r),
                    StreamToken::Number(g),
                    StreamToken::Number(b),
                    StreamToken::Op(op)
                ] if (*r - 1.0).abs() < 0.001 && *g == 0.0 && *b == 0.0 && op == "RG"
            )
        })
        .expect("expected red connector stroke");
    let last_red_fill = tokens
        .windows(4)
        .rposition(|w| {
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
        .expect("expected red arrowhead fills");
    let blue_pill_pos = tokens
        .windows(4)
        .position(|w| {
            matches!(
                w,
                [
                    StreamToken::Number(r),
                    StreamToken::Number(g),
                    StreamToken::Number(b),
                    StreamToken::Op(op)
                ] if *r == 0.0 && *g == 0.0 && (*b - 1.0).abs() < 0.001 && op == "rg"
            )
        })
        .expect("expected blue label pill fill");
    assert!(
        last_green_pos < first_red_stroke && last_red_fill < blue_pill_pos,
        "expected child < connector strokes/arrows < connector labels z-order"
    );

    // Both pill label AND zero-length connector's label text rendered.
    let page_text = parsed.extract_page_text(pages[0]);
    assert!(
        page_text.contains("PILL-1"),
        "missing PILL-1 in {page_text:?}"
    );
    assert!(
        page_text.contains("ZERO-LBL"),
        "missing ZERO-LBL in {page_text:?}"
    );

    // Page 1: box(opacity: 0.5) wrapping diagram emits transparency-group Form XObject + /ca 0.5 ExtGState
    // containing the diagram's boxes, trimmed connector shaft, filled triangle, and label pill/text.
    let p1_stream = parsed.page_content_stream(pages[1]);
    assert!(
        p1_stream.contains("Do"),
        "expected opacity Form XObject invocation on page 1: {p1_stream}"
    );
    let has_half_opacity_gs = parsed.objects.values().any(|obj| {
        extract_name_value(&obj.dict, "Type") == Some("ExtGState")
            && (obj.dict.contains("/ca 0.5") || obj.dict.contains("/CA 0.5"))
    });
    assert!(
        has_half_opacity_gs,
        "expected ExtGState with 0.5 opacity for box.opacity=0.5 wrapping diagram"
    );
    let form_streams: Vec<&[u8]> = parsed
        .objects
        .values()
        .filter(|obj| extract_name_value(&obj.dict, "Subtype") == Some("Form"))
        .filter_map(|obj| obj.stream.as_deref())
        .collect();
    assert!(
        !form_streams.is_empty(),
        "expected Form XObject stream for opacity=0.5 diagram"
    );
    let form_tokens: Vec<StreamToken> = form_streams
        .iter()
        .flat_map(|s| tokenize_content_stream(s))
        .collect();
    let form_ops = extract_vector_ops(&form_tokens);
    let form_strokes: Vec<&ParsedVectorOp> =
        form_ops.iter().filter(|o| o.paint_op == "S").collect();
    assert_eq!(
        form_strokes.len(),
        1,
        "expected 1 connector shaft stroke inside opacity Form XObject"
    );
    assert!(approx_pt(form_strokes[0].points[0], (60.0, 20.0)));
    assert!(approx_pt(form_strokes[0].points[1], (134.0, 20.0)));
    let form_fills: Vec<&ParsedVectorOp> = form_ops.iter().filter(|o| o.paint_op == "f").collect();
    assert!(
        form_fills
            .iter()
            .any(|op| triangle_matches(&op.points, [(140.0, 20.0), (134.0, 17.2), (134.0, 22.8)])),
        "expected connector triangle fill inside opacity Form XObject"
    );
    assert!(
        form_tokens
            .iter()
            .any(|t| matches!(t, StreamToken::Op(op) if op == "BT")),
        "expected connector label text inside opacity Form XObject"
    );

    // Debug PDF renders cleanly even when Pass 3b reports connector & label errors.
    let err_spec = json!({
        "defaultPageSize": { "width": 200.0, "height": 120.0 },
        "themes": standard_themes(),
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "root": {
                "type": "diagram",
                "label": "err-diag",
                "child": {
                    "type": "row",
                    "gap": 40.0,
                    "children": [
                        { "node": { "type": "box", "anchor": "a", "width": 60.0, "height": 40.0 } },
                        { "node": { "type": "box", "anchor": "b", "width": 60.0, "height": 40.0 } }
                    ]
                },
                "connectors": [{
                    "type": "edge",
                    "from": { "anchor": "a", "side": "top" },
                    "to": { "anchor": "b", "side": "top" },
                    "route": { "type": "corridor", "clearance": 15.0 },
                    "stroke": { "weight": 1.0, "color": "ink" },
                    "labels": [{
                        "offset": { "x": 0.0, "y": -30.0 },
                        "node": {
                            "type": "box",
                            "label": "err-lbl",
                            "width": 40.0,
                            "height": 14.0,
                            "child": {
                                "type": "text",
                                "textStyle": "body",
                                "runs": [{ "type": "text", "text": "OOB" }]
                            }
                        }
                    }]
                }]
            }
        }]
    });
    let compiled_err = compile(&to_json(&err_spec), &fonts, &empty_images).unwrap();
    assert!(!compiled_err.diagnostics().is_empty());
    let debug_pdf = compiled_err
        .emit_debug_pdf(&DebugPdfOptions::default())
        .unwrap();
    let parsed_debug = ParsedPdf::parse(&debug_pdf);
    assert_eq!(parsed_debug.page_ids().len(), 1);
    let debug_text = parsed_debug.extract_page_text(parsed_debug.page_ids()[0]);
    assert!(
        debug_text.contains("err-lbl"),
        "expected debug PDF to visit connector label diagnostic pill, got: {debug_text:?}"
    );
}

#[test]
fn regression_diagram_pdf_preserves_both_arrows_when_f32_quantization_collapses_elbow_leg() {
    let fonts = default_latin_fonts();
    let empty_images = ImageAssets::new();
    let third_500 = 500.0_f32 / 3.0_f32;
    let third_200 = 200.0_f32 / 3.0_f32;

    let spec = json!({
        "defaultPageSize": { "width": 400.0, "height": 300.0 },
        "themes": standard_themes(),
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "root": {
                "type": "diagram",
                "child": {
                    "type": "box",
                    "width": 400.0,
                    "height": 300.0,
                    "child": {
                        "type": "layer",
                        "children": [
                            {
                                "inset": { "top": 60.0, "right": 0.0, "bottom": 0.0, "left": 100.0 },
                                "node": { "type": "box", "anchor": "a", "width": 100.0, "height": 40.0 }
                            },
                            {
                                "inset": { "top": 180.0, "right": 0.0, "bottom": 0.0, "left": third_500 },
                                "node": { "type": "box", "anchor": "b", "width": third_200, "height": 40.0 }
                            }
                        ]
                    }
                },
                "connectors": [{
                    "type": "edge",
                    "from": { "anchor": "a", "side": "right" },
                    "to": { "anchor": "b", "side": "top" },
                    "route": { "type": "elbow" },
                    "stroke": { "weight": 1.5, "color": "#ff0000" },
                    "startArrow": "triangle",
                    "endArrow": "triangle"
                }]
            }
        }]
    });

    let compiled = compile(&to_json(&spec), &fonts, &empty_images).unwrap();
    assert!(compiled.diagnostics().is_empty());
    let pdf = compiled.emit_pdf().unwrap();

    let parsed = ParsedPdf::parse(&pdf);
    let stream = parsed.page_content_stream(parsed.page_ids()[0]);
    let tokens = tokenize_content_stream(stream.as_bytes());
    let ops = extract_vector_ops(&tokens);

    let strokes: Vec<&ParsedVectorOp> = ops.iter().filter(|o| o.paint_op == "S").collect();
    assert_eq!(strokes.len(), 1);
    assert_eq!(strokes[0].points.len(), 2);
    // Both ends trimmed by 6pt (3 * max(1.5, 2.0)): (200, 86) -> (200, 174).
    assert!(approx_pt(strokes[0].points[0], (200.0, 86.0)));
    assert!(approx_pt(strokes[0].points[1], (200.0, 174.0)));

    let fills: Vec<&ParsedVectorOp> = ops.iter().filter(|o| o.paint_op == "f").collect();
    assert_eq!(
        fills.len(),
        2,
        "expected both startArrow and endArrow triangles, got {}",
        fills.len()
    );
    assert!(
        fills
            .iter()
            .any(|op| triangle_matches(&op.points, [(200.0, 80.0), (197.2, 86.0), (202.8, 86.0)])),
        "expected startArrow triangle at (200, 80)"
    );
    assert!(
        fills.iter().any(|op| triangle_matches(
            &op.points,
            [(200.0, 180.0), (197.2, 174.0), (202.8, 174.0)]
        )),
        "expected endArrow triangle at (200, 180)"
    );
}

#[test]
fn bus_scenario_6_and_9_pdf_all_directions_arrows_styles_collapse_opacity_and_z_order() {
    let fonts = default_latin_fonts();
    let empty_images = ImageAssets::new();

    let green_box = |anchor: &str, left: f64, top: f64, w: f64, h: f64| -> Value {
        json!({
            "inset": { "top": top, "right": 0.0, "bottom": 0.0, "left": left },
            "node": {
                "type": "box",
                "anchor": anchor,
                "width": w,
                "height": h,
                "fill": { "type": "solid", "color": "#00ff00" }
            }
        })
    };

    // Page 0 (500x360):
    // 0) Bottom fan-out (solid 1.5pt, endArrow): hub_b (120,20,60,20)->(150,40) to vb1 (40,100,40,20)->(60,100), vb2 (220,100,40,20)->(240,100)
    //    y_bar=70; trunk (150,40)->(150,70), crossbar (60,70)->(240,70), drops (60,70)->(60,94), (240,70)->(240,94) + 2 DOWN triangles.
    // 1) Top double-headed (dashed 1.5pt, startArrow+endArrow): hub_t (120,220,60,20)->(150,220) to vt1 (40,140,40,20)->(60,160), vt2 (220,140,40,20)->(240,160)
    //    y_bar=190; trunk (150,214)->(150,190) + 1 DOWN triangle, untrimmed crossbar (60,190)->(240,190), drops (60,190)->(60,166), (240,190)->(240,166) + 2 UP triangles.
    // 2) Right double-headed (dotted 1.5pt, startArrow+endArrow): hub_r (300,40,40,20)->(340,50) to hr1 (420,20,40,20)->(420,30), hr2 (420,60,40,20)->(420,70)
    //    x_bar=380; trunk (346,50)->(380,50) + 1 LEFT triangle, untrimmed crossbar (380,30)->(380,70), drops (380,30)->(414,30), (380,70)->(414,70) + 2 RIGHT triangles.
    // 3) Left translucent (solid 1.5pt, #ff000080, endArrow): hub_l (420,160,40,20)->(420,170) to hl1 (300,140,40,20)->(340,150), hl2 (300,180,40,20)->(340,190)
    //    x_bar=380; trunk (420,170)->(380,170), crossbar (380,150)->(380,190), drops (380,150)->(346,150), (380,190)->(346,190) + 2 LEFT triangles.
    // 4) Bottom N-to-1 fan-in (solid 1.5pt, startArrow ONLY, no endArrow): fi_hub (380,220,40,20)->(400,240) to fi_b1 (320,300,40,20)->(340,300), fi_b2 (440,300,40,20)->(460,300)
    //    y_bar=270; trimmed trunk (400,246)->(400,270) + 1 UP triangle at (400,240), untrimmed crossbar (340,270)->(460,270), untrimmed drops (340,270)->(340,300), (460,270)->(460,300).
    // 5) Collapsed zero-length trunk (Ratio(0.0)) + N=1 collinear crossbar collapse (x0==x1==150):
    //    c_hub (120,260,60,20)->(150,280) to c_dst (120,320,60,20)->(150,320) with bend Ratio(0.0):
    //    trunk=None, crossbar=None, drop0=(150,280)->(150,314) + 1 DOWN triangle at (150,320) + trunk label "ZERO-TRUNK" still rendered!
    // Total Page 0 stroked segments = 4 + 4 + 4 + 4 + 4 + 1 = 21; total closed 3-point arrowheads = 2 + 3 + 3 + 2 + 1 + 1 = 12!
    //
    // Page 1 (260x160): box(opacity=0.5) wrapping a 1-to-2 Bottom bus with endArrow and labels.
    let spec = json!({
        "defaultPageSize": { "width": 500.0, "height": 360.0 },
        "themes": standard_themes(),
        "defaultTheme": "light",
        "pages": [
            {
                "type": "page",
                "root": {
                    "type": "diagram",
                    "child": {
                        "type": "box",
                        "width": 500.0,
                        "height": 360.0,
                        "child": {
                            "type": "layer",
                            "children": [
                                green_box("hub_b", 120.0, 20.0, 60.0, 20.0),
                                green_box("vb1", 40.0, 100.0, 40.0, 20.0),
                                green_box("vb2", 220.0, 100.0, 40.0, 20.0),
                                green_box("hub_t", 120.0, 220.0, 60.0, 20.0),
                                green_box("vt1", 40.0, 140.0, 40.0, 20.0),
                                green_box("vt2", 220.0, 140.0, 40.0, 20.0),
                                green_box("hub_r", 300.0, 40.0, 40.0, 20.0),
                                green_box("hr1", 420.0, 20.0, 40.0, 20.0),
                                green_box("hr2", 420.0, 60.0, 40.0, 20.0),
                                green_box("hub_l", 420.0, 160.0, 40.0, 20.0),
                                green_box("hl1", 300.0, 140.0, 40.0, 20.0),
                                green_box("hl2", 300.0, 180.0, 40.0, 20.0),
                                green_box("fi_hub", 380.0, 220.0, 40.0, 20.0),
                                green_box("fi_b1", 320.0, 300.0, 40.0, 20.0),
                                green_box("fi_b2", 440.0, 300.0, 40.0, 20.0),
                                green_box("c_hub", 120.0, 260.0, 60.0, 20.0),
                                green_box("c_dst", 120.0, 320.0, 60.0, 20.0)
                            ]
                        }
                    },
                    "connectors": [
                        {
                            "type": "bus",
                            "from": { "anchor": "hub_b", "side": "bottom" },
                            "branches": [
                                {
                                    "to": { "anchor": "vb1", "side": "top" },
                                    "labels": [{
                                        "node": {
                                            "type": "box",
                                            "padding": { "top": 2.0, "right": 4.0, "bottom": 2.0, "left": 4.0 },
                                            "fill": { "type": "solid", "color": "#0000ff" },
                                            "child": { "type": "text", "textStyle": "body", "runs": [{ "type": "text", "text": "BR-LBL" }] }
                                        }
                                    }]
                                },
                                { "to": { "anchor": "vb2", "side": "top" } }
                            ],
                            "stroke": { "weight": 1.5, "color": "#ff0000" },
                            "endArrow": "triangle",
                            "labels": [{
                                "node": {
                                    "type": "box",
                                    "padding": { "top": 2.0, "right": 4.0, "bottom": 2.0, "left": 4.0 },
                                    "fill": { "type": "solid", "color": "#0000ff" },
                                    "child": { "type": "text", "textStyle": "body", "runs": [{ "type": "text", "text": "TRUNK-LBL" }] }
                                }
                            }]
                        },
                        {
                            "type": "bus",
                            "from": { "anchor": "hub_t", "side": "top" },
                            "branches": [
                                { "to": { "anchor": "vt1", "side": "bottom" } },
                                { "to": { "anchor": "vt2", "side": "bottom" } }
                            ],
                            "stroke": { "weight": 1.5, "color": "#ff0000", "style": "dashed" },
                            "startArrow": "triangle",
                            "endArrow": "triangle"
                        },
                        {
                            "type": "bus",
                            "from": { "anchor": "hub_r", "side": "right" },
                            "branches": [
                                { "to": { "anchor": "hr1", "side": "left" } },
                                { "to": { "anchor": "hr2", "side": "left" } }
                            ],
                            "stroke": { "weight": 1.5, "color": "#ff0000", "style": "dotted" },
                            "startArrow": "triangle",
                            "endArrow": "triangle"
                        },
                        {
                            "type": "bus",
                            "from": { "anchor": "hub_l", "side": "left" },
                            "branches": [
                                { "to": { "anchor": "hl1", "side": "right" } },
                                { "to": { "anchor": "hl2", "side": "right" } }
                            ],
                            "stroke": { "weight": 1.5, "color": "#ff000080" },
                            "endArrow": "triangle"
                        },
                        {
                            "type": "bus",
                            "from": { "anchor": "fi_hub", "side": "bottom" },
                            "branches": [
                                { "to": { "anchor": "fi_b1", "side": "top" } },
                                { "to": { "anchor": "fi_b2", "side": "top" } }
                            ],
                            "stroke": { "weight": 1.5, "color": "#ff0000" },
                            "startArrow": "triangle"
                        },
                        {
                            "type": "bus",
                            "from": { "anchor": "c_hub", "side": "bottom" },
                            "branches": [{ "to": { "anchor": "c_dst", "side": "top" } }],
                            "bend": { "type": "ratio", "value": 0.0 },
                            "stroke": { "weight": 1.5, "color": "#ff0000" },
                            "endArrow": "triangle",
                            "labels": [{
                                "node": { "type": "text", "textStyle": "body", "runs": [{ "type": "text", "text": "ZERO-TRUNK" }] }
                            }]
                        }
                    ]
                }
            },
            {
                "type": "page",
                "size": { "width": 260.0, "height": 160.0 },
                "root": {
                    "type": "box",
                    "width": 260.0,
                    "height": 160.0,
                    "opacity": 0.5,
                    "child": {
                        "type": "diagram",
                        "child": {
                            "type": "box",
                            "width": 260.0,
                            "height": 160.0,
                            "child": {
                                "type": "layer",
                                "children": [
                                    green_box("op_hub", 100.0, 20.0, 60.0, 20.0),
                                    green_box("op_b1", 30.0, 100.0, 40.0, 20.0),
                                    green_box("op_b2", 190.0, 100.0, 40.0, 20.0)
                                ]
                            }
                        },
                        "connectors": [{
                            "type": "bus",
                            "from": { "anchor": "op_hub", "side": "bottom" },
                            "branches": [
                                { "to": { "anchor": "op_b1", "side": "top" } },
                                { "to": { "anchor": "op_b2", "side": "top" } }
                            ],
                            "stroke": { "weight": 1.5, "color": "#ff0000" },
                            "endArrow": "triangle",
                            "labels": [{
                                "node": { "type": "text", "textStyle": "body", "runs": [{ "type": "text", "text": "OP-BUS" }] }
                            }]
                        }]
                    }
                }
            }
        ]
    });

    let spec_json = to_json(&spec);
    let compiled_a = compile(&spec_json, &fonts, &empty_images).unwrap();
    assert!(
        !compiled_a.has_errors()
            && compiled_a
                .diagnostics()
                .iter()
                .all(|d| d.code == f10_core::DiagnosticCode::ConnectorCollision),
        "unexpected non-advisory diagnostics: {:?}",
        compiled_a.diagnostics()
    );
    let pdf_a = compiled_a.emit_pdf().unwrap();
    let pdf_b = compile(&spec_json, &fonts, &empty_images)
        .unwrap()
        .emit_pdf()
        .unwrap();
    assert_eq!(pdf_a, pdf_b, "bus PDF output must be deterministic");

    let parsed = ParsedPdf::parse(&pdf_a);
    let pages = parsed.page_ids();
    assert_eq!(pages.len(), 2);

    let stream = parsed.page_content_stream(pages[0]);
    let tokens = tokenize_content_stream(stream.as_bytes());
    let ops = extract_vector_ops(&tokens);

    // Exactly 21 stroked segments (collapsed trunk + crossbar on bus 5 omitted cleanly).
    let strokes: Vec<&ParsedVectorOp> = ops.iter().filter(|o| o.paint_op == "S").collect();
    assert_eq!(
        strokes.len(),
        21,
        "expected 21 bus stroked segments (4+4+4+4+4+1), got {}",
        strokes.len()
    );

    // Verify stroke dash patterns across solid, dashed ([4w, 2w] = [6, 3]), and dotted ([w, 2w] = [1.5, 3]) buses.
    for s in &strokes[0..4] {
        assert_eq!(s.dash, None, "Bus 0 (solid) must have no dash pattern");
    }
    for s in &strokes[4..8] {
        assert_eq!(
            s.dash.as_deref(),
            Some([6.0_f32, 3.0_f32].as_slice()),
            "Bus 1 (dashed 1.5pt) must use [6.0, 3.0] dash pattern"
        );
    }
    for s in &strokes[8..12] {
        assert_eq!(
            s.dash.as_deref(),
            Some([1.5_f32, 3.0_f32].as_slice()),
            "Bus 2 (dotted 1.5pt) must use [1.5, 3.0] dash pattern"
        );
    }
    for s in &strokes[12..21] {
        assert_eq!(
            s.dash, None,
            "Buses 3, 4, and 5 (solid) must have no dash pattern"
        );
    }

    // Bus 0 (Bottom fan-out): untrimmed trunk & crossbar, trimmed drops.
    assert!(approx_pt(strokes[0].points[0], (150.0, 40.0)));
    assert!(approx_pt(strokes[0].points[1], (150.0, 70.0)));
    assert!(approx_pt(strokes[1].points[0], (60.0, 70.0)));
    assert!(approx_pt(strokes[1].points[1], (240.0, 70.0)));
    assert!(approx_pt(strokes[2].points[0], (60.0, 70.0)));
    assert!(approx_pt(strokes[2].points[1], (60.0, 94.0)));
    assert!(approx_pt(strokes[3].points[0], (240.0, 70.0)));
    assert!(approx_pt(strokes[3].points[1], (240.0, 94.0)));

    // Bus 1 (Top double-headed): trimmed trunk (150,214)->(150,190), UNTRIMMED crossbar (60,190)->(240,190),
    // and trimmed upward drops (60,190)->(60,166), (240,190)->(240,166).
    assert!(approx_pt(strokes[4].points[0], (150.0, 214.0)));
    assert!(approx_pt(strokes[4].points[1], (150.0, 190.0)));
    assert!(approx_pt(strokes[5].points[0], (60.0, 190.0)));
    assert!(approx_pt(strokes[5].points[1], (240.0, 190.0)));
    assert!(approx_pt(strokes[6].points[0], (60.0, 190.0)));
    assert!(approx_pt(strokes[6].points[1], (60.0, 166.0)));
    assert!(approx_pt(strokes[7].points[0], (240.0, 190.0)));
    assert!(approx_pt(strokes[7].points[1], (240.0, 166.0)));

    // Bus 2 (Right double-headed): trimmed trunk (346,50)->(380,50), UNTRIMMED crossbar (380,30)->(380,70),
    // and trimmed drops (380,30)->(414,30), (380,70)->(414,70).
    assert!(approx_pt(strokes[8].points[0], (346.0, 50.0)));
    assert!(approx_pt(strokes[8].points[1], (380.0, 50.0)));
    assert!(approx_pt(strokes[9].points[0], (380.0, 30.0)));
    assert!(approx_pt(strokes[9].points[1], (380.0, 70.0)));
    assert!(approx_pt(strokes[10].points[0], (380.0, 30.0)));
    assert!(approx_pt(strokes[10].points[1], (414.0, 30.0)));
    assert!(approx_pt(strokes[11].points[0], (380.0, 70.0)));
    assert!(approx_pt(strokes[11].points[1], (414.0, 70.0)));

    // Bus 4 (Bottom N-to-1 startArrow-only fan-in): trimmed trunk (400,246)->(400,270),
    // UNTRIMMED crossbar (340,270)->(460,270), and UNTRIMMED drops (340,270)->(340,300), (460,270)->(460,300).
    assert!(approx_pt(strokes[16].points[0], (400.0, 246.0)));
    assert!(approx_pt(strokes[16].points[1], (400.0, 270.0)));
    assert!(approx_pt(strokes[17].points[0], (340.0, 270.0)));
    assert!(approx_pt(strokes[17].points[1], (460.0, 270.0)));
    assert!(approx_pt(strokes[18].points[0], (340.0, 270.0)));
    assert!(approx_pt(strokes[18].points[1], (340.0, 300.0)));
    assert!(approx_pt(strokes[19].points[0], (460.0, 270.0)));
    assert!(approx_pt(strokes[19].points[1], (460.0, 300.0)));

    // Bus 5 (collapsed trunk & crossbar) only strokes drop (150,280)->(150,314).
    assert!(approx_pt(strokes[20].points[0], (150.0, 280.0)));
    assert!(approx_pt(strokes[20].points[1], (150.0, 314.0)));

    // Verify exact total closed 3-point arrowhead triangle fill count (2 + 3 + 3 + 2 + 1 + 1 = 12)
    // and directional arrowhead triangles in all 4 orientations!
    let arrow_tris: Vec<&ParsedVectorOp> = ops
        .iter()
        .filter(|o| o.paint_op == "f" && o.closed && o.points.len() == 3)
        .collect();
    assert_eq!(
        arrow_tris.len(),
        12,
        "expected exactly 12 closed 3-point bus arrowheads on Page 0 (2+3+3+2+1+1), got {}",
        arrow_tris.len()
    );
    // Bus 0: Bottom endArrow pointing DOWN into vb1 top (60, 100).
    assert!(
        arrow_tris
            .iter()
            .any(|op| triangle_matches(&op.points, [(60.0, 100.0), (57.2, 94.0), (62.8, 94.0)])),
        "missing Bottom endArrow triangle pointing down at (60, 100)"
    );
    // Bus 1: Top startArrow pointing DOWN into hub_t top (150, 220), and Top endArrows pointing UP into vt1/vt2 bottom.
    assert!(
        arrow_tris.iter().any(|op| triangle_matches(
            &op.points,
            [(150.0, 220.0), (147.2, 214.0), (152.8, 214.0)]
        )),
        "missing Top startArrow triangle pointing down into hub_t at (150, 220)"
    );
    assert!(
        arrow_tris
            .iter()
            .any(|op| triangle_matches(&op.points, [(60.0, 160.0), (57.2, 166.0), (62.8, 166.0)])),
        "missing Top endArrow triangle pointing up into vt1 at (60, 160)"
    );
    assert!(
        arrow_tris.iter().any(|op| triangle_matches(
            &op.points,
            [(240.0, 160.0), (237.2, 166.0), (242.8, 166.0)]
        )),
        "missing Top endArrow triangle pointing up into vt2 at (240, 160)"
    );
    // Bus 2: Right startArrow pointing LEFT into hub_r right (340, 50), and endArrow pointing RIGHT into hr1 left (420, 30).
    assert!(
        arrow_tris
            .iter()
            .any(|op| triangle_matches(&op.points, [(340.0, 50.0), (346.0, 47.2), (346.0, 52.8)])),
        "missing Right startArrow triangle pointing left at (340, 50)"
    );
    assert!(
        arrow_tris
            .iter()
            .any(|op| triangle_matches(&op.points, [(420.0, 30.0), (414.0, 27.2), (414.0, 32.8)])),
        "missing Right endArrow triangle pointing right at (420, 30)"
    );
    // Bus 3: Left endArrow pointing LEFT into hl1 right (340, 150).
    assert!(
        arrow_tris.iter().any(|op| triangle_matches(
            &op.points,
            [(340.0, 150.0), (346.0, 147.2), (346.0, 152.8)]
        )),
        "missing Left endArrow triangle pointing left at (340, 150)"
    );
    // Bus 4: Bottom N-to-1 fan-in startArrow pointing UP into fi_hub bottom (400, 240).
    assert!(
        arrow_tris.iter().any(|op| triangle_matches(
            &op.points,
            [(400.0, 240.0), (397.2, 246.0), (402.8, 246.0)]
        )),
        "missing Bottom fan-in startArrow triangle pointing up into fi_hub at (400, 240)"
    );

    // Verify Page 0 translucent `#ff000080` bus emits ExtGState with stroke & fill alpha == 128/255.
    let extract_dict_alpha = |dict: &str, key: &str| -> Option<f32> {
        let needle = format!("/{key}");
        let start = dict.find(&needle)? + needle.len();
        let token = dict[start..].split_whitespace().next()?;
        token
            .trim_end_matches(|c: char| !c.is_ascii_digit() && c != '.' && c != '-')
            .parse::<f32>()
            .ok()
    };
    let p0_resources = parsed.resolve_resources_dict(&parsed.obj(pages[0]).dict);
    assert!(
        p0_resources.contains("/ExtGState"),
        "expected Page 0 /Resources to include /ExtGState for translucent #ff000080 bus: {p0_resources}"
    );
    let expected_alpha = 128.0_f32 / 255.0_f32;
    let has_translucent_stroke_gs = parsed.objects.values().any(|obj| {
        extract_name_value(&obj.dict, "Type") == Some("ExtGState")
            && extract_dict_alpha(&obj.dict, "CA")
                .is_some_and(|v| (v - expected_alpha).abs() < 5e-4)
    });
    let has_translucent_fill_gs = parsed.objects.values().any(|obj| {
        extract_name_value(&obj.dict, "Type") == Some("ExtGState")
            && extract_dict_alpha(&obj.dict, "ca")
                .is_some_and(|v| (v - expected_alpha).abs() < 5e-4)
    });
    assert!(
        has_translucent_stroke_gs && has_translucent_fill_gs,
        "expected ExtGState with /CA and /ca == 128/255 ({expected_alpha}) for translucent #ff000080 bus"
    );

    // Z-order on Page 0: green child boxes < red bus strokes/arrowheads < blue trunk/branch label pills.
    let last_green = tokens
        .windows(4)
        .rposition(|w| {
            matches!(
                w,
                [StreamToken::Number(r), StreamToken::Number(g), StreamToken::Number(b), StreamToken::Op(op)]
                    if *r == 0.0 && (*g - 1.0).abs() < 0.001 && *b == 0.0 && op == "rg"
            )
        })
        .expect("expected green child boxes");
    let first_red_stroke = tokens
        .windows(4)
        .position(|w| {
            matches!(
                w,
                [StreamToken::Number(r), StreamToken::Number(g), StreamToken::Number(b), StreamToken::Op(op)]
                    if (*r - 1.0).abs() < 0.001 && *g == 0.0 && *b == 0.0 && op == "RG"
            )
        })
        .expect("expected red bus strokes");
    let last_red_fill = tokens
        .windows(4)
        .rposition(|w| {
            matches!(
                w,
                [StreamToken::Number(r), StreamToken::Number(g), StreamToken::Number(b), StreamToken::Op(op)]
                    if (*r - 1.0).abs() < 0.001 && *g == 0.0 && *b == 0.0 && op == "rg"
            )
        })
        .expect("expected red bus arrowhead fills");
    let first_blue_pill = tokens
        .windows(4)
        .position(|w| {
            matches!(
                w,
                [StreamToken::Number(r), StreamToken::Number(g), StreamToken::Number(b), StreamToken::Op(op)]
                    if *r == 0.0 && *g == 0.0 && (*b - 1.0).abs() < 0.001 && op == "rg"
            )
        })
        .expect("expected blue label pill fills");
    assert!(
        last_green < first_red_stroke && last_red_fill < first_blue_pill,
        "expected child < bus connectors/arrows < bus labels z-order"
    );

    // All label texts (trunk, branch, and collapsed-trunk label) rendered cleanly.
    let page0_text = parsed.extract_page_text(pages[0]);
    for expected in ["TRUNK-LBL", "BR-LBL", "ZERO-TRUNK"] {
        assert!(
            page0_text.contains(expected),
            "missing {expected} in {page0_text:?}"
        );
    }

    // Page 1: opacity 0.5 wraps bus diagram inside Form XObject with /ca 0.5 ExtGState,
    // 4 bus strokes, 2 arrowhead fills, and label text.
    let p1_stream = parsed.page_content_stream(pages[1]);
    assert!(p1_stream.contains("Do"));
    let has_half_opacity_gs = parsed.objects.values().any(|obj| {
        extract_name_value(&obj.dict, "Type") == Some("ExtGState")
            && (obj.dict.contains("/ca 0.5") || obj.dict.contains("/CA 0.5"))
    });
    assert!(
        has_half_opacity_gs,
        "expected ExtGState with 0.5 opacity for box.opacity=0.5 wrapping bus diagram"
    );
    let form_streams: Vec<&[u8]> = parsed
        .objects
        .values()
        .filter(|obj| extract_name_value(&obj.dict, "Subtype") == Some("Form"))
        .filter_map(|obj| obj.stream.as_deref())
        .collect();
    assert!(!form_streams.is_empty());
    let form_tokens: Vec<StreamToken> = form_streams
        .iter()
        .flat_map(|s| tokenize_content_stream(s))
        .collect();
    let form_ops = extract_vector_ops(&form_tokens);
    let form_strokes: Vec<&ParsedVectorOp> =
        form_ops.iter().filter(|o| o.paint_op == "S").collect();
    assert_eq!(
        form_strokes.len(),
        4,
        "expected 4 bus strokes (1+1+2) inside opacity Form XObject"
    );
    let form_fills: Vec<&ParsedVectorOp> = form_ops.iter().filter(|o| o.paint_op == "f").collect();
    assert!(
        form_fills
            .iter()
            .any(|op| triangle_matches(&op.points, [(50.0, 100.0), (47.2, 94.0), (52.8, 94.0)])),
        "expected left bus drop arrowhead triangle inside opacity Form XObject"
    );
    assert!(
        form_fills
            .iter()
            .any(|op| triangle_matches(&op.points, [(210.0, 100.0), (207.2, 94.0), (212.8, 94.0)])),
        "expected right bus drop arrowhead triangle inside opacity Form XObject"
    );
    assert!(
        form_tokens
            .iter()
            .any(|t| matches!(t, StreamToken::Op(op) if op == "BT")),
        "expected bus label text inside opacity Form XObject"
    );
}

#[test]
fn bus_scenario_8_debug_pdf_traverses_trunk_and_branch_labels() {
    let fonts = default_latin_fonts();
    let empty_images = ImageAssets::new();

    // AST `label` values (`bus-trunk-pill`, `bus-branch-pill`, `bus-trunk-err`, `bus-branch-err`)
    // are never painted in the normal document body; they appear in the debug PDF ONLY when
    // `OverlayCollector::visit_children` traverses `BoundConnector::Bus` trunk & branch labels.
    let spec = json!({
        "defaultPageSize": { "width": 300.0, "height": 200.0 },
        "themes": standard_themes(),
        "defaultTheme": "light",
        "pages": [
            {
                "type": "page",
                "root": {
                    "type": "diagram",
                    "label": "clean-bus-diag",
                    "child": {
                        "type": "box",
                        "width": 300.0,
                        "height": 200.0,
                        "child": {
                            "type": "layer",
                            "children": [
                                { "inset": { "top": 20.0, "right": 0.0, "bottom": 0.0, "left": 120.0 }, "node": { "type": "box", "anchor": "hub", "width": 60.0, "height": 24.0 } },
                                { "inset": { "top": 120.0, "right": 0.0, "bottom": 0.0, "left": 40.0 }, "node": { "type": "box", "anchor": "b1", "width": 60.0, "height": 24.0 } },
                                { "inset": { "top": 120.0, "right": 0.0, "bottom": 0.0, "left": 200.0 }, "node": { "type": "box", "anchor": "b2", "width": 60.0, "height": 24.0 } }
                            ]
                        }
                    },
                    "connectors": [{
                        "type": "bus",
                        "from": { "anchor": "hub", "side": "bottom" },
                        "branches": [
                            {
                                "to": { "anchor": "b1", "side": "top" },
                                "labels": [{
                                    "node": {
                                        "type": "box",
                                        "label": "bus-branch-pill",
                                        "width": 30.0,
                                        "height": 14.0
                                    }
                                }]
                            },
                            { "to": { "anchor": "b2", "side": "top" } }
                        ],
                        "stroke": { "weight": 1.0, "color": "ink" },
                        "labels": [{
                            "node": {
                                "type": "box",
                                "label": "bus-trunk-pill",
                                "width": 30.0,
                                "height": 14.0
                            }
                        }]
                    }]
                }
            },
            {
                "type": "page",
                "root": {
                    "type": "diagram",
                    "label": "err-bus-diag",
                    "child": {
                        "type": "box",
                        "width": 300.0,
                        "height": 200.0,
                        "child": {
                            "type": "layer",
                            "children": [
                                { "inset": { "top": 20.0, "right": 0.0, "bottom": 0.0, "left": 120.0 }, "node": { "type": "box", "anchor": "hub", "width": 60.0, "height": 24.0 } },
                                { "inset": { "top": 120.0, "right": 0.0, "bottom": 0.0, "left": 40.0 }, "node": { "type": "box", "anchor": "b1", "width": 60.0, "height": 24.0 } }
                            ]
                        }
                    },
                    "connectors": [{
                        "type": "bus",
                        "from": { "anchor": "hub", "side": "bottom" },
                        "branches": [{
                            "to": { "anchor": "b1", "side": "top" },
                            "labels": [{
                                "offset": { "x": -100.0, "y": 0.0 },
                                "node": {
                                    "type": "box",
                                    "label": "bus-branch-err",
                                    "width": 30.0,
                                    "height": 14.0
                                }
                            }]
                        }],
                        "stroke": { "weight": 1.0, "color": "ink" },
                        "labels": [{
                            "offset": { "x": 0.0, "y": -90.0 },
                            "node": {
                                "type": "box",
                                "label": "bus-trunk-err",
                                "width": 30.0,
                                "height": 14.0
                            }
                        }]
                    }]
                }
            }
        ]
    });

    let compiled = compile(&to_json(&spec), &fonts, &empty_images).unwrap();
    assert!(!compiled.diagnostics().is_empty());
    let debug_pdf = compiled
        .emit_debug_pdf(&DebugPdfOptions::default())
        .unwrap();
    let parsed_debug = ParsedPdf::parse(&debug_pdf);
    let page_ids = parsed_debug.page_ids();
    assert_eq!(page_ids.len(), 2);

    let p0_text = parsed_debug.extract_page_text(page_ids[0]);
    assert!(
        p0_text.contains("box (bus-trunk-pill)"),
        "expected debug PDF to render trunk label overlay pill, got: {p0_text:?}"
    );
    assert!(
        p0_text.contains("box (bus-branch-pill)"),
        "expected debug PDF to render branch label overlay pill, got: {p0_text:?}"
    );

    let p1_text = parsed_debug.extract_page_text(page_ids[1]);
    assert!(
        p1_text.contains("bus-trunk-err"),
        "expected debug PDF to render trunk diagnostic overlay pill, got: {p1_text:?}"
    );
    assert!(
        p1_text.contains("bus-branch-err"),
        "expected debug PDF to render branch diagnostic overlay pill, got: {p1_text:?}"
    );
}
