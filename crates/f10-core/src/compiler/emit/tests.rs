//! Hermetic unit tests for Pass 4 `krilla` PDF emission and `CompiledDocument` gating (Scenarios 1–6).

use std::num::{NonZeroU32, NonZeroUsize};

use f10_fonts::DEFAULT_LATIN_FONTS;
use serde_json::{Value, json};

use crate::charts::{ChartClipState, ChartCompactMode};
use crate::compile;
use crate::compiler::bind::{BoundNode, bind_document};
use crate::compiler::compiled::CompiledDocument;
use crate::compiler::emit::debug::{PASTEBOARD_BOTTOM, PASTEBOARD_LEFT, select_debug_font_stack};
use crate::compiler::emit::{emit_debug_pdf, emit_pdf};
use crate::compiler::ingest::{ValidatedLinkTarget, ingest_json};
use crate::compiler::inspect::{DebugPdfOptions, PageSelector, WrapperDisplay};
use crate::compiler::layout::{LaidOutList, LaidOutListMarker, LaidOutNodeKind, layout_document};
use crate::diagnostic::{Diagnostic, DiagnosticCode, Severity};
use crate::error::{ErrorCode, F10Error};
use crate::fonts::FontSet;
use crate::geometry::{Point, Pt, Rect, Size};
use crate::id::{FontBlobId, NodeId};
use crate::images::ImageAssets;
use crate::spec::PageId;
use crate::test_support::font_fixtures::{
    build_format4_cmap, build_renamed_font, build_sfnt, build_synthetic_cjk_font,
    build_utf16_name_table, pack_ttc, read_sfnt_tables,
};
use crate::test_support::pdf_inspector::{
    ParsedLinkAnnot, ParsedLinkTarget, ParsedNamedDest, ParsedOutlineItem, ParsedPdf,
    ParsedXyzDest, StreamToken, extract_f32_array, extract_name_value, extract_text_value,
    extract_usize, find_top_level_key_value_start, is_pdf_delimiter_or_ws, tokenize_content_stream,
};
use crate::text::{ShapedGlyph, ShapedGlyphRun, ShapedLine};

// ---------------------------------------------------------------------------
// Unit-test-only helpers (shared SFNT & PDF inspector live in tests/common/)
// ---------------------------------------------------------------------------

fn default_latin_fonts() -> FontSet {
    let mut fonts = FontSet::new();
    for bundled in DEFAULT_LATIN_FONTS {
        fonts.register(bundled.bytes).unwrap();
    }
    fonts
}

fn build_synthetic_arabic_font() -> Vec<u8> {
    let (version, mut tables) = read_sfnt_tables(DEFAULT_LATIN_FONTS[6].bytes);
    tables.retain(|(tag, _)| tag != b"name" && tag != b"cmap");
    tables.push((
        *b"name",
        build_utf16_name_table("Test Arabic", "Regular", "TestArabic-Regular"),
    ));
    tables.push((
        *b"cmap",
        build_format4_cmap(&[
            (0x0020, 3), // space
            (0x0627, 4), // ا
            (0x0628, 5), // ب
            (0x062A, 6), // ت
        ]),
    ));
    build_sfnt(version, tables)
}

type DashPattern = (Vec<f32>, f32);

#[derive(Debug, Clone)]
struct StrokedSegment {
    x1: f32,
    y1: f32,
    x2: f32,
    y2: f32,
    line_width: f32,
    dash: Option<DashPattern>,
}

fn extract_f32_value(dict: &str, key: &str) -> Option<f32> {
    let start = find_top_level_key_value_start(dict, key)?;
    let bytes = dict.as_bytes();
    let mut end = start;
    while end < bytes.len() && !is_pdf_delimiter_or_ws(bytes[end]) {
        end += 1;
    }
    dict[start..end].parse().ok()
}

fn extract_page_text_matrices(parsed: &ParsedPdf, page_id: u32) -> Vec<(f32, f32, f32)> {
    // Returns `(font_size, tm_x, tm_y)` for each `Tm` in the page stream (in current CTM space).
    let content = parsed.page_content_stream(page_id);
    let tokens = tokenize_content_stream(content.as_bytes());
    let mut operands: Vec<StreamToken> = Vec::new();
    let mut font_size = 0.0_f32;
    let mut out = Vec::new();

    for tok in tokens {
        match tok {
            StreamToken::Op(op) => {
                if op == "Tf"
                    && let Some(StreamToken::Number(size)) = operands.last()
                {
                    font_size = *size;
                } else if op == "Tm" && operands.len() >= 6 {
                    let base = operands.len() - 6;
                    if let (StreamToken::Number(tx), StreamToken::Number(ty)) =
                        (&operands[base + 4], &operands[base + 5])
                    {
                        out.push((font_size, *tx, *ty));
                    }
                }
                operands.clear();
            }
            other => operands.push(other),
        }
    }
    out
}

fn collect_all_streams_text(parsed: &ParsedPdf, page_id: u32) -> String {
    let mut combined = String::new();
    let page_dict = &parsed.obj(page_id).dict;
    let content = parsed.page_content_stream(page_id);
    combined.push_str(&content);
    let resources = parsed.resolve_resources_dict(page_dict);
    append_xobject_streams(parsed, &resources, &mut combined);
    combined
}

fn append_xobject_streams(parsed: &ParsedPdf, resources: &str, out: &mut String) {
    for (_, xobj_id) in parsed.xobjects_from_resources(resources) {
        let xobj = parsed.obj(xobj_id);
        if let Some(bytes) = &xobj.stream {
            out.push('\n');
            out.push_str(&String::from_utf8_lossy(bytes));
            let nested_res = parsed.resolve_resources_dict(&xobj.dict);
            append_xobject_streams(parsed, &nested_res, out);
        }
    }
}

fn extract_page_stroked_segments(parsed: &ParsedPdf, page_id: u32) -> Vec<StrokedSegment> {
    let content = parsed.page_content_stream(page_id);
    let tokens = tokenize_content_stream(content.as_bytes());
    let mut operands: Vec<StreamToken> = Vec::new();
    let mut state_stack: Vec<(f32, Option<DashPattern>)> = Vec::new();
    let mut line_width = 1.0_f32;
    let mut dash: Option<DashPattern> = None;
    let mut path_ops: Vec<(char, f32, f32)> = Vec::new();
    let mut segments = Vec::new();

    for tok in tokens {
        match tok {
            StreamToken::Op(op) => {
                match op.as_str() {
                    "q" => state_stack.push((line_width, dash.clone())),
                    "Q" => {
                        if let Some((w, d)) = state_stack.pop() {
                            line_width = w;
                            dash = d;
                        }
                        path_ops.clear();
                    }
                    "w" => {
                        if let Some(StreamToken::Number(w)) = operands.last() {
                            line_width = *w;
                        }
                    }
                    "d" => {
                        if operands.len() >= 3
                            && let Some(StreamToken::Number(phase)) = operands.last()
                        {
                            let mut arr = Vec::new();
                            for tok in &operands[..operands.len() - 1] {
                                if let StreamToken::Number(n) = tok {
                                    arr.push(*n);
                                }
                            }
                            dash = Some((arr, *phase));
                        }
                    }
                    "m" => {
                        if operands.len() >= 2
                            && let (StreamToken::Number(x), StreamToken::Number(y)) =
                                (&operands[operands.len() - 2], &operands[operands.len() - 1])
                        {
                            path_ops.push(('m', *x, *y));
                        }
                    }
                    "l" => {
                        if operands.len() >= 2
                            && let (StreamToken::Number(x), StreamToken::Number(y)) =
                                (&operands[operands.len() - 2], &operands[operands.len() - 1])
                        {
                            path_ops.push(('l', *x, *y));
                        }
                    }
                    "S" => {
                        if path_ops.len() == 2 && path_ops[0].0 == 'm' && path_ops[1].0 == 'l' {
                            segments.push(StrokedSegment {
                                x1: path_ops[0].1,
                                y1: path_ops[0].2,
                                x2: path_ops[1].1,
                                y2: path_ops[1].2,
                                line_width,
                                dash: dash.clone(),
                            });
                        }
                        path_ops.clear();
                    }
                    "f" | "f*" | "B" | "B*" | "n" => {
                        path_ops.clear();
                    }
                    _ => {}
                }
                operands.clear();
            }
            other => operands.push(other),
        }
    }
    segments
}

fn assert_approx(actual: f32, expected: f32, tol: f32, label: &str) {
    assert!(
        (actual - expected).abs() <= tol,
        "{label}: expected {expected} +/- {tol}, got {actual}"
    );
}

fn base_themes() -> Value {
    json!({
        "light": {
            "colors": {
                "bg": "#ffffff",
                "surface": "#f3f4f6",
                "ink": "#111827",
                "accent": "#2563eb",
                "muted": "#6b7280",
                "border": "#d1d5db",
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
                    "size": 18.0,
                    "weight": 700,
                    "leading": 22.0,
                    "color": "ink"
                }
            },
            "tableStyles": {}
        }
    })
}

fn compile_and_emit(spec: &Value, fonts: &FontSet) -> Vec<u8> {
    compile_and_emit_with_images(spec, fonts, &ImageAssets::new())
}

fn compile_and_emit_with_images(spec: &Value, fonts: &FontSet, images: &ImageAssets) -> Vec<u8> {
    let json_str = serde_json::to_string(spec).unwrap();
    let compiled = compile(&json_str, fonts, images).expect("compile must succeed");
    assert!(
        compiled.diagnostics().is_empty(),
        "expected zero diagnostics, got {:?}",
        compiled.diagnostics()
    );
    assert!(!compiled.has_errors());
    compiled.emit_pdf().expect("emit_pdf must succeed")
}

// ---------------------------------------------------------------------------
// Scenario 1: Multi-page mixed-orientation, metadata, /PageLabels, determinism
// ---------------------------------------------------------------------------

#[test]
fn scenario_1_multipage_mixed_orientation_metadata_page_labels_and_determinism() {
    let spec = json!({
        "metadata": {
            "title": "Q4 Portfolio Review",
            "author": "Research Desk",
            "subject": "Quarterly Performance Summary",
            "keywords": ["equity", "q4", "summary"]
        },
        "defaultPageSize": { "width": 595.0, "height": 842.0 },
        "themes": base_themes(),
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
                    "padding": { "top": 40.0, "right": 40.0, "bottom": 40.0, "left": 40.0 },
                    "child": {
                        "type": "text",
                        "textStyle": "heading",
                        "runs": [{ "type": "text", "text": "Cover Slide" }]
                    }
                }
            },
            {
                "type": "page",
                "id": "body",
                "root": {
                    "type": "box",
                    "padding": { "top": 24.0, "right": 24.0, "bottom": 24.0, "left": 24.0 },
                    "child": {
                        "type": "text",
                        "textStyle": "body",
                        "runs": [{ "type": "text", "text": "Portrait A4 Body" }]
                    }
                }
            },
            {
                "type": "page",
                "id": "blank",
                "size": { "width": 400.0, "height": 300.0 },
                "fill": { "type": "solid", "color": "#00ff00" }
            }
        ]
    });

    let json_str = serde_json::to_string(&spec).unwrap();
    let mut fonts_a = default_latin_fonts();
    let empty_images = ImageAssets::new();
    let compiled_a = compile(&json_str, &fonts_a, &empty_images).unwrap();
    assert!(compiled_a.diagnostics().is_empty());
    assert!(!compiled_a.has_errors());

    let pdf_a1 = compiled_a.emit_pdf().unwrap();
    let pdf_a2 = compiled_a.emit_pdf().unwrap();

    // Mutate caller's FontSet after compile: CompiledDocument snapshot must remain isolated.
    let extra_font = build_renamed_font("Extra PostCompile", "ExtraPost-Regular");
    fonts_a.register(extra_font).unwrap();
    let pdf_a3 = compiled_a.emit_pdf().unwrap();

    // Independent compile with a fresh FontSet produces identical bytes.
    let fonts_b = default_latin_fonts();
    let compiled_b = compile(&json_str, &fonts_b, &empty_images).unwrap();
    let pdf_b = compiled_b.emit_pdf().unwrap();

    assert_eq!(pdf_a1, pdf_a2);
    assert_eq!(pdf_a1, pdf_a3);
    assert_eq!(pdf_a1, pdf_b);

    assert!(pdf_a1.starts_with(b"%PDF-1.7"));
    assert!(
        pdf_a1.trim_ascii_end().ends_with(b"%%EOF"),
        "PDF must end with %%EOF"
    );

    let parsed = ParsedPdf::parse(&pdf_a1);
    let pages = parsed.page_ids();
    assert_eq!(pages.len(), 3);
    assert_eq!(parsed.page_media_box(pages[0]), [0.0, 0.0, 960.0, 540.0]);
    assert_eq!(parsed.page_media_box(pages[1]), [0.0, 0.0, 595.0, 842.0]);
    assert_eq!(parsed.page_media_box(pages[2]), [0.0, 0.0, 400.0, 300.0]);

    // Verify cover page 0 gradient canvas fill: axial shading /ShadingType 2 with /Coords [0, 0, 960, 540]
    // and fill operator `f` emitted strictly before cover text `BT`.
    let has_cover_gradient = parsed.objects.values().any(|obj| {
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
        "expected /ShadingType 2 axial shading with /Coords [0, 0, 960, 540] for cover page 0 fill"
    );
    let page0_tokens = tokenize_content_stream(parsed.page_content_stream(pages[0]).as_bytes());
    let page0_fill_pos = page0_tokens
        .iter()
        .position(|t| matches!(t, StreamToken::Op(op) if op == "f"))
        .expect("expected cover page 0 canvas fill `f` operator");
    let page0_bt_pos = page0_tokens
        .iter()
        .position(|t| matches!(t, StreamToken::Op(op) if op == "BT"))
        .expect("expected cover page 0 text `BT` operator");
    assert!(
        page0_fill_pos < page0_bt_pos,
        "cover page 0 canvas fill `f` must paint before cover text `BT`"
    );

    // Verify page 2 (`root: None`) solid canvas fill `#00ff00`: `0 1 0 rg` followed by `f` and zero `BT`.
    let page2_tokens = tokenize_content_stream(parsed.page_content_stream(pages[2]).as_bytes());
    let page2_rg_pos = page2_tokens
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
    let page2_fill_pos = page2_tokens
        .iter()
        .position(|t| matches!(t, StreamToken::Op(op) if op == "f"))
        .expect("expected solid page fill `f` operator on page 2");
    assert!(
        page2_rg_pos < page2_fill_pos,
        "solid page fill color must precede `f` operator on page 2"
    );
    assert!(
        !page2_tokens
            .iter()
            .any(|t| matches!(t, StreamToken::Op(op) if op == "BT")),
        "root: None page must emit zero text blocks"
    );

    let info = parsed.info_dict().expect("PDF must have /Info dict");
    assert_eq!(
        extract_text_value(info, "Title").as_deref(),
        Some("Q4 Portfolio Review")
    );
    assert_eq!(
        extract_text_value(info, "Author").as_deref(),
        Some("Research Desk")
    );
    assert_eq!(
        extract_text_value(info, "Subject").as_deref(),
        Some("Quarterly Performance Summary")
    );
    assert_eq!(
        extract_text_value(info, "Keywords").as_deref(),
        Some("equity, q4, summary")
    );
    assert_eq!(extract_text_value(info, "Producer").as_deref(), Some("f10"));
    assert_eq!(extract_text_value(info, "Creator").as_deref(), Some("f10"));
    assert!(!info.contains("/CreationDate"));
    assert!(!info.contains("/ModDate"));

    let xmp = parsed.xmp_xml().expect("PDF must have XMP metadata");
    assert!(xmp.contains("Q4 Portfolio Review"));
    assert!(xmp.contains("Research Desk"));
    assert!(xmp.contains("Quarterly Performance Summary"));
    assert!(xmp.contains("equity, q4, summary"));
    assert!(xmp.contains("<pdf:Producer>f10</pdf:Producer>"));
    assert!(xmp.contains("<xmp:CreatorTool>f10</xmp:CreatorTool>"));
    assert!(!xmp.contains("CreateDate"));
    assert!(!xmp.contains("ModifyDate"));

    let page_labels = parsed.page_labels().expect("custom page labels expected");
    assert_eq!(
        page_labels,
        vec![
            (0, "A-1".to_owned()),
            (1, "2".to_owned()),
            (2, "3".to_owned()),
        ]
    );

    // Without custom pageNumber overrides, /PageLabels must be omitted.
    // Empty metadata fields (including empty keywords) must also be omitted uniformly.
    let default_spec = json!({
        "metadata": {
            "title": "",
            "author": "",
            "subject": "",
            "keywords": ["", ""]
        },
        "defaultPageSize": { "width": 500.0, "height": 500.0 },
        "themes": base_themes(),
        "defaultTheme": "light",
        "pages": [{ "type": "page" }, { "type": "page" }]
    });
    let default_pdf = compile_and_emit(&default_spec, &fonts_b);
    let default_parsed = ParsedPdf::parse(&default_pdf);
    assert_eq!(default_parsed.page_labels(), None);
    let default_info = default_parsed
        .info_dict()
        .expect("PDF must have /Info dict");
    assert_eq!(extract_text_value(default_info, "Title"), None);
    assert_eq!(extract_text_value(default_info, "Author"), None);
    assert_eq!(extract_text_value(default_info, "Subject"), None);
    assert_eq!(extract_text_value(default_info, "Keywords"), None);
    let default_xmp = default_parsed
        .xmp_xml()
        .expect("PDF must have XMP metadata");
    assert!(!default_xmp.contains("<pdf:Keywords>"));
}

// ---------------------------------------------------------------------------
// Scenario 2: Rich text, ligatures, superscripts, TTC fallback, y_offset sign
// ---------------------------------------------------------------------------

#[test]
fn scenario_2_rich_text_ligatures_superscripts_tokens_ttc_and_y_offset_normalization() {
    let synthetic_cjk = build_synthetic_cjk_font();
    let ttc_bytes = pack_ttc(&[DEFAULT_LATIN_FONTS[0].bytes, &synthetic_cjk]);

    let mut fonts = FontSet::new();
    // Register multi-face TTC first (face 0 = Instrument Sans Regular, face 1 = Test CJK),
    // then remaining Latin weights/styles + IBM Plex Mono.
    fonts.register(ttc_bytes).unwrap();
    for bundled in &DEFAULT_LATIN_FONTS[1..] {
        fonts.register(bundled.bytes).unwrap();
    }

    let spec = json!({
        "defaultPageSize": { "width": 400.0, "height": 400.0 },
        "themes": {
            "light": {
                "colors": {
                    "ink": "#111827",
                    "accent": "#2563eb"
                },
                "fonts": {
                    "sans": ["Instrument Sans", "Test CJK"],
                    "mono": ["IBM Plex Mono"]
                },
                "textStyles": {
                    "body": {
                        "fontRole": "sans",
                        "size": 11.0,
                        "weight": 400,
                        "leading": 15.0,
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
                "id": "main",
                "pageNumber": "I",
                "root": {
                    "type": "box",
                    "width": 220.0,
                    "child": {
                        "type": "text",
                        "textStyle": "body",
                        "runs": [
                            { "type": "text", "text": "Efficient financial office " },
                            { "type": "strong", "runs": [{ "type": "text", "text": "Bold " }] },
                            { "type": "emph", "runs": [{ "type": "text", "text": "Italic" }] },
                            { "type": "sup", "runs": [{ "type": "text", "text": "2" }] },
                            { "type": "text", "text": " " },
                            {
                                "type": "span",
                                "style": { "fontRole": "mono", "tnum": true, "color": "accent" },
                                "runs": [{ "type": "text", "text": "1234.56" }]
                            },
                            { "type": "text", "text": " 中文测试 p." },
                            { "type": "pageNumber" },
                            { "type": "text", "text": "/" },
                            { "type": "totalPages" },
                            { "type": "text", "text": " see " },
                            { "type": "pageRef", "targetId": "appendix" }
                        ]
                    }
                }
            },
            {
                "type": "page",
                "id": "appendix",
                "pageNumber": "A-9"
            }
        ]
    });

    let pdf = compile_and_emit(&spec, &fonts);
    let parsed = ParsedPdf::parse(&pdf);
    let pages = parsed.page_ids();
    assert_eq!(pages.len(), 2);

    let extracted = parsed.extract_page_text(pages[0]);
    let expected_fragments = [
        "Efficient",
        "financial",
        "office",
        "Bold",
        "Italic",
        "2",
        "1234.56",
        "中文测试",
        "p.I/2",
        "see",
        "A-9",
    ];
    for frag in expected_fragments {
        assert!(
            extracted.contains(frag),
            "expected extracted PDF text `{extracted}` to contain `{frag}`"
        );
    }

    // Verify multiple distinct subsetted Type0 fonts embedded (Regular, Bold, Italic, Mono, Test CJK face 1).
    let font_count = parsed.count_objects_with_name("Subtype", "Type0");
    assert!(
        font_count >= 5,
        "expected >= 5 embedded Type0 fonts (Regular, Bold, Italic, Mono, TTC face 1), got {font_count}"
    );

    // Verify real ligature clusters ("fi" / "ffi") exist as multi-character ToUnicode CMap entries.
    let page0_res = parsed.resolve_resources_dict(&parsed.obj(pages[0]).dict);
    let page0_cmaps = parsed.font_cmaps_from_resources(&page0_res);
    let has_ligature_mapping = page0_cmaps.values().any(|cmap| {
        cmap.values()
            .any(|mapped| mapped == "fi" || mapped == "ffi")
    });
    assert!(
        has_ligature_mapping,
        "expected ToUnicode CMap entry for 'fi' or 'ffi' ligature cluster"
    );

    // Verify superscript renders at 0.65x font size (7.15pt) shifted upward by 0.35 * 11pt = 3.85pt.
    let page0_tms = extract_page_text_matrices(&parsed, pages[0]);
    let sup_tm = page0_tms
        .iter()
        .find(|(size, _, _)| (*size - 11.0 * 0.65).abs() < 0.05)
        .expect("expected superscript Tm run at 0.65x font size");
    let matching_base_tm = page0_tms.iter().find(|(size, _, y)| {
        (*size - 11.0).abs() < 0.05 && (*y - (sup_tm.2 + 11.0 * 0.35)).abs() < 0.05
    });
    assert!(
        matching_base_tm.is_some(),
        "expected superscript baseline shifted upward by 3.85pt relative to line baseline; tms={page0_tms:?}"
    );

    // Direct x_offset, x_advance, and y_offset normalization check at font_size = 10.0pt:
    // - `x_offset = +2.0pt` on glyph 0 ('A') normalizes to `0.2`, emitting a `-200` PDF text-space
    //   TJ adjustment (failing if unnormalized `-2000` or omitted `0`).
    // - `x_advance / font_size` places glyph 1 ('B') at `base_x + glyph0.x_advance`.
    // - Y-down `y_offset = +3.0pt` on glyph 1 ('B') negates to `-0.3`, shifting PDF `Tm` Y by `+3.0`
    //   in krilla's Y-down user space (`cur_y - (-3.0 / 10.0) * 10.0 = cur_y + 3.0`).
    let simple_spec = json!({
        "defaultPageSize": { "width": 200.0, "height": 200.0 },
        "themes": base_themes(),
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "root": {
                "type": "text",
                "textStyle": "body",
                "runs": [{ "type": "text", "text": "AB" }]
            }
        }]
    });
    let validated = ingest_json(&serde_json::to_string(&simple_spec).unwrap()).unwrap();
    let bound = bind_document(&validated, &fonts, &ImageAssets::new()).unwrap();
    let baseline_out = layout_document(&bound, &fonts).unwrap();

    let baseline_pdf = emit_pdf(&bound, &baseline_out.layout, &fonts).unwrap();
    let baseline_parsed = ParsedPdf::parse(&baseline_pdf);
    let baseline_tms = extract_page_text_matrices(&baseline_parsed, baseline_parsed.page_ids()[0]);
    assert_eq!(baseline_tms.len(), 1);
    let base_x = baseline_tms[0].1;
    let base_y = baseline_tms[0].2;

    let mut shifted_layout = baseline_out.layout.clone();
    let LaidOutNodeKind::Text(ref mut para) = shifted_layout.nodes_mut()[0].kind else {
        panic!("expected text node");
    };
    let glyph0_advance = para.lines[0].glyph_runs[0].glyphs[0].x_advance.get();
    // Shift first glyph right by +2.0pt (x_offset at 10pt -> -200 TJ units) and second glyph down by +3.0pt.
    para.lines[0].glyph_runs[0].glyphs[0].x_offset = Pt::new("x_offset", 2.0).unwrap();
    para.lines[0].glyph_runs[0].glyphs[1].y_offset = Pt::new("y_offset", 3.0).unwrap();
    let shifted_pdf = emit_pdf(&bound, &shifted_layout, &fonts).unwrap();
    let shifted_parsed = ParsedPdf::parse(&shifted_pdf);
    let shifted_page_id = shifted_parsed.page_ids()[0];
    let shifted_tms = extract_page_text_matrices(&shifted_parsed, shifted_page_id);
    assert_eq!(
        shifted_tms.len(),
        2,
        "non-zero y_offset must split into 2 Tm runs, got {shifted_tms:?}"
    );
    assert_approx(shifted_tms[0].1, base_x, 0.01, "first glyph Tm x");
    assert_approx(shifted_tms[0].2, base_y, 0.01, "first glyph Tm y");
    assert_approx(
        shifted_tms[1].1,
        base_x + glyph0_advance,
        0.01,
        "second glyph Tm x (normalized x_advance)",
    );
    assert_approx(
        shifted_tms[1].2,
        base_y + 3.0,
        0.01,
        "second glyph Tm y (+3pt Y-down shift)",
    );

    let shifted_tokens = tokenize_content_stream(
        shifted_parsed
            .page_content_stream(shifted_page_id)
            .as_bytes(),
    );
    let has_expected_tj_x_offset = shifted_tokens.windows(5).any(|w| {
        matches!(
            w,
            [
                StreamToken::ArrayStart,
                StreamToken::Number(adj),
                StreamToken::Str(_),
                StreamToken::ArrayEnd,
                StreamToken::Op(op)
            ] if (*adj - (-200.0)).abs() < 0.5 && op == "TJ"
        )
    });
    assert!(
        has_expected_tj_x_offset,
        "expected TJ positioning adjustment `-200` for +2.0pt x_offset at 10pt; stream={}",
        shifted_parsed.page_content_stream(shifted_page_id)
    );
}

// ---------------------------------------------------------------------------
// Scenario 3: Multi-line wrapped links, clipped links, hanging-trimmed underlines
// ---------------------------------------------------------------------------

#[test]
fn scenario_3_wrapped_links_clipped_links_and_hanging_trimmed_underlines() {
    let fonts = default_latin_fonts();
    let page_h = 400.0_f32;
    let spec = json!({
        "defaultPageSize": { "width": 300.0, "height": page_h },
        "themes": base_themes(),
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "root": {
                "type": "stack",
                "gap": 10.0,
                "children": [
                    {
                        "node": {
                            "type": "box",
                            "width": 95.0,
                            "child": {
                                "type": "text",
                                "textStyle": "body",
                                "runs": [
                                    {
                                        "type": "link",
                                        "href": "https://example.com/docs",
                                        "runs": [{ "type": "text", "text": "Read detailed annual report" }]
                                    },
                                    { "type": "text", "text": " or " },
                                    {
                                        "type": "link",
                                        "href": "mailto:team@example.com",
                                        "runs": [{ "type": "text", "text": "email support desk" }]
                                    }
                                ]
                            }
                        }
                    },
                    {
                        // Clipped box (`height: 20`, `clip: true`) containing a 2-line link (height 28pt)
                        // followed by a second link shifted completely outside the clip rect.
                        "node": {
                            "type": "box",
                            "width": 90.0,
                            "height": 20.0,
                            "clip": true,
                            "child": {
                                "type": "stack",
                                "children": [
                                    {
                                        "node": {
                                            "type": "text",
                                            "textStyle": "body",
                                            "runs": [{
                                                "type": "link",
                                                "href": "https://example.com/partial",
                                                "runs": [{ "type": "text", "text": "Partial clip link wraps here" }]
                                            }]
                                        }
                                    },
                                    {
                                        "node": {
                                            "type": "text",
                                            "textStyle": "body",
                                            "runs": [{
                                                "type": "link",
                                                "href": "https://example.com/hidden",
                                                "runs": [{ "type": "text", "text": "Completely clipped" }]
                                            }]
                                        }
                                    }
                                ]
                            }
                        }
                    },
                    {
                        // Zero-area clipped box (`height: 0`, `clip: true`): skips entire subtree & link.
                        "node": {
                            "type": "box",
                            "width": 100.0,
                            "height": 0.0,
                            "clip": true,
                            "child": {
                                "type": "text",
                                "textStyle": "body",
                                "runs": [{
                                    "type": "link",
                                    "href": "https://example.com/zero-clip",
                                    "runs": [{ "type": "text", "text": "Invisible link" }]
                                }]
                            }
                        }
                    }
                ]
            }
        }]
    });

    // Note: clipped children intentionally exceed bounded clip box height, emitting Pass 3 OVERFLOW,
    // so call `emit_pdf` directly after Passes 1–3 to inspect exact clip intersection behavior.
    let validated = ingest_json(&serde_json::to_string(&spec).unwrap()).unwrap();
    let bound = bind_document(&validated, &fonts, &ImageAssets::new()).unwrap();
    let out = layout_document(&bound, &fonts).unwrap();
    let pdf = emit_pdf(&bound, &out.layout, &fonts).unwrap();
    let parsed = ParsedPdf::parse(&pdf);
    let page_id = parsed.page_ids()[0];
    let annots = parsed.page_link_annotations(page_id);

    // Collect expected unclipped first-text link spans directly from Pass 3 layout.
    let first_text_node = out.layout.node(NodeId::new(2)).unwrap();
    let LaidOutNodeKind::Text(ref first_para) = first_text_node.kind else {
        panic!("expected node 2 to be text");
    };
    let expected_docs_spans: Vec<Rect> = first_para
        .lines
        .iter()
        .flat_map(|line| line.link_spans.iter())
        .filter(|span| span.link_index == 0)
        .map(|span| span.rect)
        .collect();
    assert!(
        expected_docs_spans.len() >= 2,
        "https link must wrap across >= 2 lines"
    );

    let docs_annots: Vec<&ParsedLinkAnnot> = annots
        .iter()
        .filter(|a| a.target == ParsedLinkTarget::Uri("https://example.com/docs".to_owned()))
        .collect();
    assert_eq!(docs_annots.len(), expected_docs_spans.len());
    for (annot, span_rect) in docs_annots.iter().zip(&expected_docs_spans) {
        let x0 = first_text_node.rect.x().get() + span_rect.x().get();
        let y0 = first_text_node.rect.y().get() + span_rect.y().get();
        let x1 = x0 + span_rect.width().get();
        let y1 = y0 + span_rect.height().get();
        assert_approx(annot.rect[0], x0, 0.01, "annot left");
        assert_approx(annot.rect[1], page_h - y1, 0.01, "annot PDF bottom");
        assert_approx(annot.rect[2], x1, 0.01, "annot right");
        assert_approx(annot.rect[3], page_h - y0, 0.01, "annot PDF top");
    }

    let mailto_annots: Vec<&ParsedLinkAnnot> = annots
        .iter()
        .filter(|a| a.target == ParsedLinkTarget::Uri("mailto:team@example.com".to_owned()))
        .collect();
    assert!(!mailto_annots.is_empty());

    // Partial-clip box (height 20pt): line 1 (0..14) is full, line 2 (14..28) is clipped to 14..20 (height 6pt).
    let clip_box_rect = out.layout.node(NodeId::new(3)).unwrap().rect;
    let partial_annots: Vec<&ParsedLinkAnnot> = annots
        .iter()
        .filter(|a| a.target == ParsedLinkTarget::Uri("https://example.com/partial".to_owned()))
        .collect();
    assert_eq!(
        partial_annots.len(),
        2,
        "expected 2 visible line fragments inside 20pt clip box, got {partial_annots:?}"
    );
    let clip_bottom_pdf = page_h - (clip_box_rect.y().get() + clip_box_rect.height().get());
    assert_approx(
        partial_annots[1].rect[1],
        clip_bottom_pdf,
        0.01,
        "second line link rect must clamp to clip box bottom",
    );
    assert_approx(
        partial_annots[1].rect[3] - partial_annots[1].rect[1],
        6.0,
        0.01,
        "clipped second line link height must equal 6pt",
    );

    // Completely clipped link and zero-area clipped link must NOT appear in /Annots.
    assert!(
        !annots
            .iter()
            .any(|a| a.target == ParsedLinkTarget::Uri("https://example.com/hidden".to_owned())),
        "fully clipped link must be omitted"
    );
    assert!(
        !annots
            .iter()
            .any(|a| a.target == ParsedLinkTarget::Uri("https://example.com/zero-clip".to_owned())),
        "zero-area clipped link must be omitted"
    );
    // Zero-area clipped text must not even be drawn!
    let extracted_text = parsed.extract_page_text(page_id);
    assert!(!extracted_text.contains("Invisible link"));

    // Verify drawn underline segments on wrapped line 1 never extend past trimmed link span width
    // into hanging wrap whitespace!
    let segments = extract_page_stroked_segments(&parsed, page_id);
    let line0 = &first_para.lines[0];
    assert!(
        line0.advance > line0.visible_advance,
        "wrapped line 0 must have hanging trailing wrap whitespace to falsify clamping"
    );
    let expected_u_y = first_text_node.rect.y().get()
        + line0.glyph_runs[0].baseline_y.get()
        + line0.glyph_runs[0].underline_offset.get();
    let expected_u_end = first_text_node.rect.x().get()
        + line0.link_spans[0].rect.x().get()
        + line0.link_spans[0].rect.width().get();
    let raw_unclamped_end = first_text_node.rect.x().get()
        + line0.glyph_runs[0].x.get()
        + line0.glyph_runs[0].advance.get();
    assert!(raw_unclamped_end > expected_u_end + 0.5);

    let matching_underline = segments
        .iter()
        .find(|seg| (seg.y1 - expected_u_y).abs() < 0.05 && (seg.y2 - expected_u_y).abs() < 0.05)
        .expect("expected underline stroke for line 0");
    assert_approx(
        matching_underline.x2,
        expected_u_end,
        0.05,
        "LTR underline must clamp to trimmed ShapedLinkSpan right edge",
    );

    // Verify RTL hanging wrap whitespace on the LEFT edge also clamps cleanly!
    let arabic_font = build_synthetic_arabic_font();
    let mut rtl_fonts = FontSet::new();
    rtl_fonts.register(arabic_font).unwrap();
    let rtl_spec = json!({
        "defaultPageSize": { "width": 200.0, "height": 200.0 },
        "themes": {
            "light": {
                "colors": { "ink": "#111827", "accent": "#2563eb" },
                "fonts": { "ar": ["Test Arabic"] },
                "textStyles": {
                    "body": {
                        "fontRole": "ar",
                        "size": 12.0,
                        "weight": 400,
                        "leading": 16.0,
                        "color": "ink",
                        "linkColor": "accent",
                        "linkUnderline": true
                    }
                },
                "tableStyles": {}
            }
        },
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "root": {
                "type": "box",
                "width": 52.0,
                "child": {
                    "type": "text",
                    "textStyle": "body",
                    "runs": [{
                        "type": "link",
                        "href": "https://example.com/rtl",
                        "runs": [{ "type": "text", "text": "اب اب اب" }]
                    }]
                }
            }
        }]
    });
    let rtl_validated = ingest_json(&serde_json::to_string(&rtl_spec).unwrap()).unwrap();
    let rtl_bound = bind_document(&rtl_validated, &rtl_fonts, &ImageAssets::new()).unwrap();
    let rtl_out = layout_document(&rtl_bound, &rtl_fonts).unwrap();
    let rtl_pdf = emit_pdf(&rtl_bound, &rtl_out.layout, &rtl_fonts).unwrap();
    let rtl_parsed = ParsedPdf::parse(&rtl_pdf);
    let rtl_page = rtl_parsed.page_ids()[0];
    let rtl_text_node = rtl_out.layout.node(NodeId::new(1)).unwrap();
    let LaidOutNodeKind::Text(ref rtl_para) = rtl_text_node.kind else {
        panic!("expected RTL text node");
    };
    let rtl_line0 = &rtl_para.lines[0];
    assert!(
        rtl_para.lines.len() >= 2 && rtl_line0.advance > rtl_line0.visible_advance,
        "RTL link must wrap with hanging whitespace"
    );
    let rtl_span0 = &rtl_line0.link_spans[0];
    assert!(
        rtl_span0.rect.x() > rtl_line0.glyph_runs[0].x,
        "RTL hanging space must sit left of visible ShapedLinkSpan start"
    );
    let rtl_segments = extract_page_stroked_segments(&rtl_parsed, rtl_page);
    let rtl_u_y = rtl_text_node.rect.y().get()
        + rtl_line0.glyph_runs[0].baseline_y.get()
        + rtl_line0.glyph_runs[0].underline_offset.get();
    let rtl_u = rtl_segments
        .iter()
        .find(|seg| (seg.y1 - rtl_u_y).abs() < 0.05)
        .expect("expected RTL underline segment");
    assert_approx(
        rtl_u.x1,
        rtl_text_node.rect.x().get() + rtl_span0.rect.x().get(),
        0.05,
        "RTL underline must clamp left edge to trimmed ShapedLinkSpan",
    );
    assert_approx(
        rtl_u.x2,
        rtl_text_node.rect.x().get() + rtl_span0.rect.x().get() + rtl_span0.rect.width().get(),
        0.05,
        "RTL underline must clamp right edge to trimmed ShapedLinkSpan",
    );
}

// ---------------------------------------------------------------------------
// Scenario 4: Surfaces, strokes, gradients, rounded clip, opacity, rules
// ---------------------------------------------------------------------------

#[test]
fn scenario_4_box_surfaces_strokes_gradients_rounded_clip_opacity_and_rules() {
    let fonts = default_latin_fonts();
    let spec = json!({
        "defaultPageSize": { "width": 600.0, "height": 500.0 },
        "themes": base_themes(),
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "root": {
                "type": "stack",
                "gap": 12.0,
                "children": [
                    {
                        // 1. Rounded clipped box with solid semi-transparent fill, child block, and Uniform dashed stroke.
                        // Verifies paint order: fill -> W n rounded clip (cubic Bézier c) -> child -> Q -> stroke.
                        "node": {
                            "type": "box",
                            "width": 120.0,
                            "height": 60.0,
                            "radius": 10.0,
                            "clip": true,
                            "fill": { "type": "solid", "color": "translucent" },
                            "stroke": {
                                "top": { "weight": 2.0, "color": "accent", "style": "dashed" },
                                "right": { "weight": 2.0, "color": "accent", "style": "dashed" },
                                "bottom": { "weight": 2.0, "color": "accent", "style": "dashed" },
                                "left": { "weight": 2.0, "color": "accent", "style": "dashed" }
                            },
                            "child": {
                                "type": "box",
                                "width": 40.0,
                                "height": 20.0,
                                "fill": { "type": "solid", "color": "#ff0000" }
                            }
                        }
                    },
                    {
                        // 2. Multi-stop LinearGradient with transparent alpha stop + PerSide hairline strokes.
                        "node": {
                            "type": "box",
                            "width": 100.0,
                            "height": 50.0,
                            "fill": {
                                "type": "linearGradient",
                                "start": { "x": 0.0, "y": 0.0 },
                                "end": { "x": 1.0, "y": 0.0 },
                                "stops": [
                                    { "offset": 0.0, "color": "clear" },
                                    { "offset": 0.5, "color": "translucent" },
                                    { "offset": 1.0, "color": "accent" }
                                ]
                            },
                            "stroke": {
                                "top": { "weight": 1.0, "color": "ink", "style": "solid" },
                                "right": { "weight": 2.0, "color": "ink", "style": "dashed" },
                                "bottom": { "weight": 3.0, "color": "ink", "style": "dotted" },
                                "left": { "weight": 4.0, "color": "ink", "style": "solid" }
                            }
                        }
                    },
                    {
                        // 3. Nested opacity < 1.0 boxes (including 0.0).
                        "node": {
                            "type": "box",
                            "width": 80.0,
                            "height": 40.0,
                            "opacity": 0.5,
                            "fill": { "type": "solid", "color": "accent" },
                            "child": {
                                "type": "box",
                                "width": 30.0,
                                "height": 20.0,
                                "opacity": 0.0,
                                "fill": { "type": "solid", "color": "ink" }
                            }
                        }
                    },
                    {
                        // 4. Horizontal dashed rule and vertical dotted rule inside bounded row.
                        "node": {
                            "type": "box",
                            "width": 200.0,
                            "height": 30.0,
                            "child": {
                                "type": "row",
                                "gap": 10.0,
                                "children": [
                                    {
                                        "size": { "type": "flex", "weight": 1.0 },
                                        "node": {
                                            "type": "rule",
                                            "direction": "horizontal",
                                            "weight": 1.5,
                                            "color": "ink",
                                            "style": "dashed"
                                        }
                                    },
                                    {
                                        "node": {
                                            "type": "rule",
                                            "direction": "vertical",
                                            "weight": 2.0,
                                            "color": "accent",
                                            "style": "dotted"
                                        }
                                    }
                                ]
                            }
                        }
                    }
                ]
            }
        }]
    });

    let pdf = compile_and_emit(&spec, &fonts);
    let parsed = ParsedPdf::parse(&pdf);
    let page_id = parsed.page_ids()[0];
    let page_stream = parsed.page_content_stream(page_id);
    let all_streams = collect_all_streams_text(&parsed, page_id);

    // Verify paint order on box 1 via content-stream tokens (whitespace-independent):
    // Fill (`f`) -> Rounded clip (`c` + `W` + `n`) -> Child fill (`1 0 0 rg` + `f`) -> Pop clip (`Q`) -> Uniform dashed stroke (`[8 4] 0 d` + `S`).
    let page_tokens = tokenize_content_stream(page_stream.as_bytes());
    let first_fill_tok = page_tokens
        .iter()
        .position(|t| matches!(t, StreamToken::Op(op) if op == "f"))
        .expect("expected box fill `f` operator");
    let clip_tok = page_tokens
        .windows(2)
        .position(|w| {
            matches!(&w[0], StreamToken::Op(a) if a == "W")
                && matches!(&w[1], StreamToken::Op(b) if b == "n")
        })
        .expect("expected `W n` clip operator");
    assert!(
        page_tokens[first_fill_tok..clip_tok]
            .iter()
            .any(|t| matches!(t, StreamToken::Op(op) if op == "c")),
        "rounded clip path must use cubic Bézier `c` corners"
    );
    let child_red_tok = page_tokens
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
        .expect("expected red child fill `1 0 0 rg`");
    let uniform_dash_tok = page_tokens
        .windows(6)
        .position(|w| {
            matches!(
                w,
                [
                    StreamToken::ArrayStart,
                    StreamToken::Number(on),
                    StreamToken::Number(off),
                    StreamToken::ArrayEnd,
                    StreamToken::Number(phase),
                    StreamToken::Op(op)
                ] if (*on - 8.0).abs() < 0.001
                    && (*off - 4.0).abs() < 0.001
                    && *phase == 0.0
                    && op == "d"
            )
        })
        .expect("expected canonical dashed array `[8 4] 0 d` for uniform 2pt stroke");
    let stroke_after_dash = page_tokens[uniform_dash_tok..]
        .iter()
        .position(|t| matches!(t, StreamToken::Op(op) if op == "S"))
        .expect("expected `S` stroke after dash pattern");
    assert!(
        first_fill_tok < clip_tok,
        "box fill must occur before rounded clip"
    );
    assert!(
        clip_tok < child_red_tok,
        "rounded clip must wrap child painting"
    );
    assert!(
        child_red_tok < uniform_dash_tok && stroke_after_dash > 0,
        "box stroke must paint after child"
    );

    // Track `q`/`Q` nesting depth from the `q` that opens the `W n` clip through `uniform_dash_tok`
    // to prove the clip's own graphics state pops back to depth 0 strictly between child and stroke.
    let clip_q_tok = page_tokens[..clip_tok]
        .iter()
        .rposition(|t| matches!(t, StreamToken::Op(op) if op == "q"))
        .expect("expected `q` opening clip graphics state before `W n`");
    let mut clip_depth = 0_i32;
    let mut depth_at_clip = None;
    let mut depth_at_child = None;
    let mut clip_popped_before_child = false;
    let mut clip_popped_between_child_and_stroke = false;
    for (idx, tok) in page_tokens
        .iter()
        .enumerate()
        .take(uniform_dash_tok)
        .skip(clip_q_tok)
    {
        match tok {
            StreamToken::Op(op) if op == "q" => clip_depth += 1,
            StreamToken::Op(op) if op == "Q" => {
                clip_depth -= 1;
                if clip_depth == 0 {
                    if idx < child_red_tok {
                        clip_popped_before_child = true;
                    } else if idx > child_red_tok {
                        clip_popped_between_child_and_stroke = true;
                    }
                }
            }
            _ => {}
        }
        if idx == clip_tok {
            depth_at_clip = Some(clip_depth);
        }
        if idx == child_red_tok {
            depth_at_child = Some(clip_depth);
        }
    }
    assert_eq!(
        depth_at_clip,
        Some(1),
        "clip `W n` must run at clip depth 1"
    );
    assert!(
        depth_at_child.is_some_and(|d| d >= 2),
        "child fill must run nested inside clip state, got depth {depth_at_child:?}"
    );
    assert!(
        !clip_popped_before_child,
        "clip state must not pop before child paints"
    );
    assert!(
        clip_popped_between_child_and_stroke,
        "clip state itself must drop to depth 0 strictly between child fill and uniform stroke"
    );

    // Verify Uniform rounded stroke on box 1 (0, 0, 120, 60, r=10, w=2) is inset by w/2 = 1pt
    // with inner radius 9pt: top edge starts at (10, 1) and ends at (110, 1), right edge at x=119.
    let uniform_stroke_tokens =
        &page_tokens[uniform_dash_tok..=uniform_dash_tok + stroke_after_dash];
    let has_inset_move = uniform_stroke_tokens.windows(3).any(|w| {
        matches!(
            w,
            [StreamToken::Number(x), StreamToken::Number(y), StreamToken::Op(op)]
                if (*x - 10.0).abs() < 0.01 && (*y - 1.0).abs() < 0.01 && op == "m"
        )
    });
    let has_inset_top_line = uniform_stroke_tokens.windows(3).any(|w| {
        matches!(
            w,
            [StreamToken::Number(x), StreamToken::Number(y), StreamToken::Op(op)]
                if (*x - 110.0).abs() < 0.01 && (*y - 1.0).abs() < 0.01 && op == "l"
        )
    });
    assert!(
        has_inset_move && has_inset_top_line,
        "uniform rounded stroke must inset by weight/2 with inner radius (10, 1) -> (110, 1)"
    );

    // Axial shading (/ShadingType 2) with exact box-mapped /Coords [0, 72, 100, 72]
    // + transparency soft mask (/SMask) for gradient with transparent stop.
    assert!(
        parsed.count_objects_with_int("ShadingType", 2) >= 1,
        "expected /ShadingType 2 axial shading"
    );
    let has_expected_gradient_coords = parsed.objects.values().any(|obj| {
        if extract_usize(&obj.dict, "ShadingType") != Some(2) {
            return false;
        }
        let coords = extract_f32_array(&obj.dict, "Coords");
        coords.len() == 4
            && (coords[0] - 0.0).abs() < 0.01
            && (coords[1] - 72.0).abs() < 0.01
            && (coords[2] - 100.0).abs() < 0.01
            && (coords[3] - 72.0).abs() < 0.01
    });
    assert!(
        has_expected_gradient_coords,
        "expected axial shading /Coords mapped to box rect (0, 72) -> (100, 72)"
    );
    assert!(
        parsed.count_objects_with_key("SMask") >= 1,
        "expected /SMask for linearGradient transparent alpha stop"
    );

    // Opacity ExtGStates: `/CA` and `/ca` present for translucent fills and nested 0.5 / 0.0 opacity groups.
    let has_ca_half = parsed.objects.values().any(|obj| {
        extract_f32_value(&obj.dict, "CA") == Some(0.5)
            && extract_f32_value(&obj.dict, "ca") == Some(0.5)
    });
    let has_ca_zero = parsed.objects.values().any(|obj| {
        extract_f32_value(&obj.dict, "CA") == Some(0.0)
            && extract_f32_value(&obj.dict, "ca") == Some(0.0)
    });
    assert!(has_ca_half, "expected ExtGState with /CA 0.5 /ca 0.5");
    assert!(has_ca_zero, "expected ExtGState with /CA 0 /ca 0");
    assert!(
        parsed.count_objects_with_name("Subtype", "Form") >= 2,
        "expected Form XObjects for nested opacity groups"
    );
    assert!(all_streams.contains(" Do"));

    // Verify butt line caps everywhere (no round `1 J` or square `2 J`).
    assert!(!all_streams.contains("1 J"));
    assert!(!all_streams.contains("2 J"));

    // Verify PerSide inward coordinates in deterministic `top -> right -> bottom -> left` order
    // AND canonical dash arrays for box strokes and horizontal/vertical rules.
    let segments = extract_page_stroked_segments(&parsed, page_id);
    // Box 2 starts at x = 0, y = 60 + 12 = 72, w = 100, h = 50:
    // top (w=1): (0, 72.5) -> (100, 72.5) solid
    // right (w=2): (99, 72) -> (99, 122) dashed [8, 4]
    // bottom (w=3): (0, 120.5) -> (100, 120.5) dotted [3, 6]
    // left (w=4): (2, 72) -> (2, 122) solid
    assert!(
        segments.len() >= 6,
        "expected 4 PerSide edges + 2 rule segments, got {segments:?}"
    );
    let top = &segments[0];
    assert_approx(top.x1, 0.0, 0.01, "per-side top x1");
    assert_approx(top.y1, 72.5, 0.01, "per-side top y1");
    assert_approx(top.x2, 100.0, 0.01, "per-side top x2");
    assert_approx(top.y2, 72.5, 0.01, "per-side top y2");
    assert_approx(top.line_width, 1.0, 0.01, "per-side top width");
    assert_eq!(top.dash, None);

    let right = &segments[1];
    assert_approx(right.x1, 99.0, 0.01, "per-side right x1");
    assert_approx(right.y1, 72.0, 0.01, "per-side right y1");
    assert_approx(right.x2, 99.0, 0.01, "per-side right x2");
    assert_approx(right.y2, 122.0, 0.01, "per-side right y2");
    assert_approx(right.line_width, 2.0, 0.01, "per-side right width");
    assert_eq!(right.dash, Some((vec![8.0, 4.0], 0.0)));

    let bottom = &segments[2];
    assert_approx(bottom.x1, 0.0, 0.01, "per-side bottom x1");
    assert_approx(bottom.y1, 120.5, 0.01, "per-side bottom y1");
    assert_approx(bottom.x2, 100.0, 0.01, "per-side bottom x2");
    assert_approx(bottom.y2, 120.5, 0.01, "per-side bottom y2");
    assert_approx(bottom.line_width, 3.0, 0.01, "per-side bottom width");
    assert_eq!(bottom.dash, Some((vec![3.0, 6.0], 0.0)));

    let left = &segments[3];
    assert_approx(left.x1, 2.0, 0.01, "per-side left x1");
    assert_approx(left.y1, 72.0, 0.01, "per-side left y1");
    assert_approx(left.x2, 2.0, 0.01, "per-side left x2");
    assert_approx(left.y2, 122.0, 0.01, "per-side left y2");
    assert_approx(left.line_width, 4.0, 0.01, "per-side left width");
    assert_eq!(left.dash, None);

    // Rules (segments[4] horizontal dashed w=1.5 -> [6, 3], segments[5] vertical dotted w=2 -> [2, 4]).
    let h_rule = &segments[4];
    assert_approx(h_rule.y1, h_rule.y2, 0.01, "horizontal rule y");
    assert_approx(h_rule.line_width, 1.5, 0.01, "horizontal rule width");
    assert_eq!(h_rule.dash, Some((vec![6.0, 3.0], 0.0)));
    let v_rule = &segments[5];
    assert_approx(v_rule.x1, v_rule.x2, 0.01, "vertical rule x");
    assert_approx(v_rule.line_width, 2.0, 0.01, "vertical rule width");
    assert_eq!(v_rule.dash, Some((vec![2.0, 4.0], 0.0)));
}

// ---------------------------------------------------------------------------
// Scenario 5: Strict emit_pdf() refusal vs Pass 1–2 fail-fast & Warnings
// ---------------------------------------------------------------------------

#[test]
fn scenario_5_emit_gating_hard_errors_vs_warnings_and_fail_fast_passes() {
    let fonts = default_latin_fonts();

    // Pass 1 invalid JSON fails fast in compile().
    let empty_images = ImageAssets::new();
    let bad_json_err = compile("{not-json", &fonts, &empty_images).unwrap_err();
    assert_eq!(bad_json_err.code(), ErrorCode::InvalidJson);
    assert_eq!(bad_json_err.ast_path(), None);

    // Pass 1 INVALID_BOX_SIZING fails fast with 0-based ast_path.
    let bad_box_spec = json!({
        "defaultPageSize": { "width": 200.0, "height": 200.0 },
        "themes": base_themes(),
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "root": { "type": "box", "width": 100.0, "maxWidth": 80.0 }
        }]
    });
    let box_err = compile(
        &serde_json::to_string(&bad_box_spec).unwrap(),
        &fonts,
        &empty_images,
    )
    .unwrap_err();
    assert_eq!(box_err.code(), ErrorCode::InvalidBoxSizing);
    assert_eq!(box_err.ast_path(), Some("pages[0].root"));

    // Pass 2 UNKNOWN_FONT_FAMILY fails fast with exact theme font stack path.
    let bad_font_spec = json!({
        "defaultPageSize": { "width": 200.0, "height": 200.0 },
        "themes": {
            "light": {
                "colors": { "ink": "#111827" },
                "fonts": { "sans": ["NoSuchFontFamily"] },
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
    let font_err = compile(
        &serde_json::to_string(&bad_font_spec).unwrap(),
        &fonts,
        &empty_images,
    )
    .unwrap_err();
    assert_eq!(font_err.code(), ErrorCode::UnknownFontFamily);
    assert_eq!(
        font_err.ast_path(),
        Some("themes[\"light\"].fonts[\"sans\"][0]")
    );

    // Pass 3 multi-page hard diagnostics (OVERFLOW, UNBOUNDED_SIZE, MISSING_GLYPH):
    // compile() returns Ok(CompiledDocument), emit_pdf() returns EmitBlocked with exact count.
    let failing_layout_spec = json!({
        "defaultPageSize": { "width": 200.0, "height": 200.0 },
        "themes": base_themes(),
        "defaultTheme": "light",
        "pages": [
            {
                "type": "page",
                "id": "p1",
                "root": {
                    "type": "box",
                    "width": 50.0,
                    "height": 20.0,
                    "child": {
                        "type": "box",
                        "width": 80.0,
                        "height": 10.0
                    }
                }
            },
            {
                "type": "page",
                "id": "p2",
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
                                "runs": [{ "type": "text", "text": "Unmapped: 中文" }]
                            }
                        }
                    ]
                }
            }
        ]
    });
    let compiled_fail = compile(
        &serde_json::to_string(&failing_layout_spec).unwrap(),
        &fonts,
        &empty_images,
    )
    .unwrap();
    assert!(compiled_fail.has_errors());
    let codes: Vec<DiagnosticCode> = compiled_fail.diagnostics().iter().map(|d| d.code).collect();
    assert!(codes.contains(&DiagnosticCode::Overflow));
    assert!(codes.contains(&DiagnosticCode::UnboundedSize));
    assert!(codes.contains(&DiagnosticCode::MissingGlyph));
    let expected_err_count = compiled_fail
        .diagnostics()
        .iter()
        .filter(|d| d.is_error())
        .count();
    assert_eq!(expected_err_count, 3);

    let blocked = compiled_fail.emit_pdf().unwrap_err();
    assert_eq!(blocked.code(), ErrorCode::EmitBlocked);
    assert_eq!(blocked.ast_path(), None);
    assert!(matches!(
        blocked,
        F10Error::EmitBlocked { error_count } if error_count.get() == expected_err_count
    ));

    // Advisory Severity::Warning diagnostics MUST NOT block emit_pdf().
    let clean_spec = json!({
        "defaultPageSize": { "width": 200.0, "height": 200.0 },
        "themes": base_themes(),
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "root": {
                "type": "text",
                "textStyle": "body",
                "runs": [{ "type": "text", "text": "Advisory only" }]
            }
        }]
    });
    let validated = ingest_json(&serde_json::to_string(&clean_spec).unwrap()).unwrap();
    let bound = bind_document(&validated, &fonts, &ImageAssets::new()).unwrap();
    let layout_out = layout_document(&bound, &fonts).unwrap();
    let warning = Diagnostic {
        code: DiagnosticCode::ChartLabelCollision,
        severity: Severity::Warning,
        page: NonZeroU32::new(1),
        page_id: None,
        node_id: Some(NodeId::new(0)),
        ast_path: Some("pages[0].root".to_owned()),
        label: None,
        ancestor_label: None,
        message: "advisory warning".to_owned(),
    };
    let with_warning = CompiledDocument::new(
        bound.clone(),
        layout_out.layout.clone(),
        vec![warning.clone()],
        fonts.clone(),
    );
    assert!(!with_warning.has_errors());
    assert_eq!(with_warning.diagnostics().len(), 1);
    let pdf_ok = with_warning
        .emit_pdf()
        .expect("warning must not block emit_pdf");
    assert!(pdf_ok.starts_with(b"%PDF-1.7"));

    // Mixed Warning + Error: error_count counts ONLY Severity::Error.
    let hard_err = Diagnostic {
        code: DiagnosticCode::Overflow,
        severity: Severity::Error,
        page: NonZeroU32::new(1),
        page_id: None,
        node_id: Some(NodeId::new(0)),
        ast_path: Some("pages[0].root".to_owned()),
        label: None,
        ancestor_label: None,
        message: "hard overflow".to_owned(),
    };
    let mixed = CompiledDocument::new(bound, layout_out.layout, vec![hard_err, warning], fonts);
    assert!(mixed.has_errors());
    let mixed_err = mixed.emit_pdf().unwrap_err();
    assert!(matches!(
        mixed_err,
        F10Error::EmitBlocked { error_count } if error_count == NonZeroUsize::new(1).unwrap()
    ));
}

// ---------------------------------------------------------------------------
// Scenario 6: Degenerate geometry resilience & PdfEmitFailed defensive paths
// ---------------------------------------------------------------------------

#[test]
fn scenario_6_degenerate_geometry_and_pdf_emit_failed_paths() {
    let fonts = default_latin_fonts();

    // 1. Valid degenerate geometries via full compile() + emit_pdf():
    //    empty text runs, zero-width / zero-height boxes (fill, stroke, clip, opacity < 1),
    //    and radius larger than min(w, h) / 2.
    let degenerate_spec = json!({
        "defaultPageSize": { "width": 300.0, "height": 300.0 },
        "themes": base_themes(),
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "root": {
                "type": "stack",
                "gap": 4.0,
                "children": [
                    {
                        "node": {
                            "type": "text",
                            "textStyle": "body",
                            "runs": []
                        }
                    },
                    {
                        "node": {
                            "type": "text",
                            "textStyle": "body",
                            "runs": [{ "type": "text", "text": "" }]
                        }
                    },
                    {
                        "node": {
                            "type": "box",
                            "width": 0.0,
                            "height": 20.0,
                            "clip": true,
                            "opacity": 0.5,
                            "fill": { "type": "solid", "color": "accent" },
                            "stroke": {
                                "top": { "weight": 2.0, "color": "ink" },
                                "bottom": { "weight": 2.0, "color": "ink" }
                            }
                        }
                    },
                    {
                        "node": {
                            "type": "box",
                            "width": 40.0,
                            "height": 0.0,
                            "clip": true,
                            "opacity": 0.25,
                            "fill": { "type": "solid", "color": "ink" },
                            "stroke": {
                                "left": { "weight": 2.0, "color": "ink" },
                                "right": { "weight": 2.0, "color": "ink" }
                            }
                        }
                    },
                    {
                        "node": {
                            "type": "box",
                            "width": 40.0,
                            "height": 20.0,
                            "radius": 50.0,
                            "fill": { "type": "solid", "color": "surface" },
                            "stroke": {
                                "top": { "weight": 2.0, "color": "accent" },
                                "right": { "weight": 2.0, "color": "accent" },
                                "bottom": { "weight": 2.0, "color": "accent" },
                                "left": { "weight": 2.0, "color": "accent" }
                            }
                        }
                    }
                ]
            }
        }]
    });
    let degen_pdf = compile_and_emit(&degenerate_spec, &fonts);
    let degen_parsed = ParsedPdf::parse(&degen_pdf);
    let degen_page = degen_parsed.page_ids()[0];
    assert_eq!(degen_parsed.page_ids().len(), 1);
    // Zero-length PerSide strokes on zero-width/zero-height boxes must emit zero line segments,
    // and their Form XObjects (opacity < 1.0) must contain zero `S` stroke operators.
    assert!(
        extract_page_stroked_segments(&degen_parsed, degen_page).is_empty(),
        "zero-length PerSide strokes on zero-area boxes must emit zero stroke segments"
    );
    for obj in degen_parsed.objects.values() {
        if extract_name_value(&obj.dict, "Subtype") == Some("Form")
            && let Some(xstream) = &obj.stream
        {
            let xtokens = tokenize_content_stream(xstream);
            assert!(
                !xtokens
                    .iter()
                    .any(|t| matches!(t, StreamToken::Op(op) if op == "S")),
                "zero-area box Form XObject must emit zero `S` stroke operators"
            );
        }
    }

    // 2a. Zero-width (`0 x 20`) and zero-height (`40 x 0`) boxes with Uniform strokes tested
    //     directly at emit_pdf(): must skip cleanly with zero stroke or fill operators.
    let zero_uniform_spec = json!({
        "defaultPageSize": { "width": 100.0, "height": 100.0 },
        "themes": base_themes(),
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "root": {
                "type": "stack",
                "children": [
                    {
                        "node": {
                            "type": "box",
                            "width": 0.0,
                            "height": 20.0,
                            "stroke": {
                                "top": { "weight": 2.0, "color": "ink" },
                                "right": { "weight": 2.0, "color": "ink" },
                                "bottom": { "weight": 2.0, "color": "ink" },
                                "left": { "weight": 2.0, "color": "ink" }
                            }
                        }
                    },
                    {
                        "node": {
                            "type": "box",
                            "width": 40.0,
                            "height": 0.0,
                            "stroke": {
                                "top": { "weight": 2.0, "color": "ink" },
                                "right": { "weight": 2.0, "color": "ink" },
                                "bottom": { "weight": 2.0, "color": "ink" },
                                "left": { "weight": 2.0, "color": "ink" }
                            }
                        }
                    }
                ]
            }
        }]
    });
    let validated_zu = ingest_json(&serde_json::to_string(&zero_uniform_spec).unwrap()).unwrap();
    let bound_zu = bind_document(&validated_zu, &fonts, &ImageAssets::new()).unwrap();
    let out_zu = layout_document(&bound_zu, &fonts).unwrap();
    let zu_pdf = emit_pdf(&bound_zu, &out_zu.layout, &fonts).unwrap();
    let zu_parsed = ParsedPdf::parse(&zu_pdf);
    let zu_tokens = tokenize_content_stream(
        zu_parsed
            .page_content_stream(zu_parsed.page_ids()[0])
            .as_bytes(),
    );
    assert!(
        !zu_tokens
            .iter()
            .any(|t| matches!(t, StreamToken::Op(op) if op == "S" || op == "f")),
        "zero-width/zero-height boxes with Uniform strokes must emit zero `S` or `f` operators"
    );

    // 2b. Degenerate Uniform stroke where weight >= min(w, h) tested directly at emit_pdf():
    //    must fill outer rounded rect with side.color without constructing invalid negative inner rect.
    let tiny_box_spec = json!({
        "defaultPageSize": { "width": 100.0, "height": 100.0 },
        "themes": base_themes(),
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "root": {
                "type": "box",
                "width": 10.0,
                "height": 10.0,
                "radius": 4.0,
                "stroke": {
                    "top": { "weight": 12.0, "color": "#ff0000" },
                    "right": { "weight": 12.0, "color": "#ff0000" },
                    "bottom": { "weight": 12.0, "color": "#ff0000" },
                    "left": { "weight": 12.0, "color": "#ff0000" }
                }
            }
        }]
    });
    let validated_tiny = ingest_json(&serde_json::to_string(&tiny_box_spec).unwrap()).unwrap();
    let bound_tiny = bind_document(&validated_tiny, &fonts, &ImageAssets::new()).unwrap();
    let out_tiny = layout_document(&bound_tiny, &fonts).unwrap();
    let thick_stroke_pdf = emit_pdf(&bound_tiny, &out_tiny.layout, &fonts).unwrap();
    let thick_parsed = ParsedPdf::parse(&thick_stroke_pdf);
    let thick_stream = thick_parsed.page_content_stream(thick_parsed.page_ids()[0]);
    assert!(
        thick_stream.contains("1 0 0 rg"),
        "degenerate thick uniform stroke must fall back to filling outer rounded rect with stroke color"
    );
    assert!(
        thick_stream.contains("\nf\n") || thick_stream.contains(" f\n"),
        "degenerate thick uniform stroke must emit fill operator"
    );

    // 3. Unresolvable `(blob_id, face_index)` in an empty FontSet passed directly to emit_pdf(),
    //    nested inside an opacity + clip box to verify balanced pop() with zero Surface::drop panic!
    let text_in_group_spec = json!({
        "defaultPageSize": { "width": 200.0, "height": 200.0 },
        "themes": base_themes(),
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "root": {
                "type": "box",
                "width": 150.0,
                "height": 100.0,
                "opacity": 0.5,
                "clip": true,
                "child": {
                    "type": "text",
                    "textStyle": "body",
                    "runs": [{ "type": "text", "text": "Needs font" }]
                }
            }
        }]
    });
    let validated_text = ingest_json(&serde_json::to_string(&text_in_group_spec).unwrap()).unwrap();
    let bound_text = bind_document(&validated_text, &fonts, &ImageAssets::new()).unwrap();
    let out_text = layout_document(&bound_text, &fonts).unwrap();
    let empty_fonts = FontSet::new();
    let missing_font_err = emit_pdf(&bound_text, &out_text.layout, &empty_fonts).unwrap_err();
    assert_eq!(missing_font_err.code(), ErrorCode::PdfEmitFailed);
    assert_eq!(missing_font_err.ast_path(), None);
    assert!(
        missing_font_err
            .to_string()
            .contains("missing cached PDF font")
    );

    // 4. Invalid zero page size passed directly to emit_pdf() returns PdfEmitFailed.
    let mut bad_page_layout = out_text.layout.clone();
    bad_page_layout.pages[0].size = Size::ZERO;
    let bad_page_err = emit_pdf(&bound_text, &bad_page_layout, &fonts).unwrap_err();
    assert_eq!(bad_page_err.code(), ErrorCode::PdfEmitFailed);
    assert_eq!(bad_page_err.ast_path(), None);
    assert!(bad_page_err.to_string().contains("invalid page dimensions"));

    // 5. Synthetic non-positive font_size & empty glyph run skip cleanly without panic.
    let mut synthetic_layout = out_text.layout.clone();
    if let LaidOutNodeKind::Text(ref mut para) = synthetic_layout.nodes_mut()[1].kind {
        para.lines = vec![ShapedLine {
            top: Pt::ZERO,
            height: Pt::new("h", 14.0).unwrap(),
            baseline: Pt::new("b", 10.0).unwrap(),
            offset_x: Pt::ZERO,
            advance: Pt::ZERO,
            visible_advance: Pt::ZERO,
            text_range: 0..0,
            glyph_runs: vec![
                ShapedGlyphRun {
                    run_index: 0,
                    blob_id: FontBlobId::new(999),
                    face_index: 0,
                    font_size: Pt::ZERO,
                    x: Pt::ZERO,
                    baseline_y: Pt::new("b", 10.0).unwrap(),
                    advance: Pt::ZERO,
                    underline_offset: Pt::ZERO,
                    underline_thickness: Pt::ZERO,
                    glyphs: vec![ShapedGlyph {
                        id: 1,
                        x_offset: Pt::ZERO,
                        y_offset: Pt::ZERO,
                        x_advance: Pt::ZERO,
                        text_range: 0..0,
                    }],
                },
                ShapedGlyphRun {
                    run_index: 0,
                    blob_id: FontBlobId::new(999),
                    face_index: 0,
                    font_size: Pt::new("fs", 10.0).unwrap(),
                    x: Pt::ZERO,
                    baseline_y: Pt::new("b", 10.0).unwrap(),
                    advance: Pt::ZERO,
                    underline_offset: Pt::ZERO,
                    underline_thickness: Pt::ZERO,
                    glyphs: Vec::new(),
                },
            ],
            link_spans: Vec::new(),
        }];
    }
    let skipped_pdf = emit_pdf(&bound_text, &synthetic_layout, &empty_fonts).unwrap();
    assert!(skipped_pdf.starts_with(b"%PDF-1.7"));

    // 6. Extreme finite `f32::MAX` page dimensions must return PdfEmitFailed instead of panicking in krilla.
    let max_page_spec = json!({
        "defaultPageSize": { "width": f32::MAX, "height": f32::MAX },
        "themes": base_themes(),
        "defaultTheme": "light",
        "pages": [{ "type": "page" }]
    });
    let max_page_compiled = compile(
        &serde_json::to_string(&max_page_spec).unwrap(),
        &fonts,
        &ImageAssets::new(),
    )
    .unwrap();
    assert!(max_page_compiled.diagnostics().is_empty());
    let max_page_err = max_page_compiled.emit_pdf().unwrap_err();
    assert_eq!(max_page_err.code(), ErrorCode::PdfEmitFailed);
    assert_eq!(max_page_err.ast_path(), None);

    // 7. Non-finite normalized glyph metrics (both raw `x_advance / font_size` overflow at `1e-38`
    //    and `units_per_em` scaling overflow at `1e-35`) must return PdfEmitFailed cleanly
    //    (both direct and inside `opacity < 1.0`, zero panic / zero `-inf` stream).
    for (font_size, use_opacity) in [
        (1e-38_f32, false),
        (1e-38_f32, true),
        (1e-35_f32, false),
        (1e-35_f32, true),
    ] {
        let root = if use_opacity {
            json!({
                "type": "box",
                "opacity": 0.5,
                "child": {
                    "type": "text",
                    "textStyle": "extreme",
                    "runs": [{ "type": "text", "text": "AB" }]
                }
            })
        } else {
            json!({
                "type": "text",
                "textStyle": "extreme",
                "runs": [{ "type": "text", "text": "AB" }]
            })
        };
        let extreme_glyph_spec = json!({
            "defaultPageSize": { "width": 500.0, "height": 500.0 },
            "themes": {
                "light": {
                    "colors": { "ink": "#111827" },
                    "fonts": { "sans": ["Instrument Sans"] },
                    "textStyles": {
                        "extreme": {
                            "fontRole": "sans",
                            "size": font_size,
                            "weight": 400,
                            "leading": 14.0,
                            "letterSpacing": 10.0,
                            "color": "ink"
                        }
                    },
                    "tableStyles": {}
                }
            },
            "defaultTheme": "light",
            "pages": [{ "type": "page", "root": root }]
        });
        let extreme_compiled = compile(
            &serde_json::to_string(&extreme_glyph_spec).unwrap(),
            &fonts,
            &ImageAssets::new(),
        )
        .unwrap();
        assert!(extreme_compiled.diagnostics().is_empty());
        let extreme_err = extreme_compiled.emit_pdf().unwrap_err();
        assert_eq!(extreme_err.code(), ErrorCode::PdfEmitFailed);
        assert_eq!(extreme_err.ast_path(), None);
    }

    // 8. Dashed / dotted stroke weights whose canonical dash lengths overflow `f32` (`4 * w` / `2 * w`)
    //    must return PdfEmitFailed on both `rule` leaves and `box` strokes instead of emitting `[inf ...] 0 d`.
    for (style, weight) in [("dashed", 1e38_f32), ("dotted", 2e38_f32)] {
        let huge_dash_spec = json!({
            "defaultPageSize": { "width": 3e38_f32, "height": 3e38_f32 },
            "themes": base_themes(),
            "defaultTheme": "light",
            "pages": [{
                "type": "page",
                "root": {
                    "type": "rule",
                    "direction": "horizontal",
                    "weight": weight,
                    "color": "ink",
                    "style": style
                }
            }]
        });
        let dash_compiled = compile(
            &serde_json::to_string(&huge_dash_spec).unwrap(),
            &fonts,
            &ImageAssets::new(),
        )
        .unwrap();
        assert!(dash_compiled.diagnostics().is_empty());
        let dash_err = dash_compiled.emit_pdf().unwrap_err();
        assert_eq!(dash_err.code(), ErrorCode::PdfEmitFailed);
        assert_eq!(dash_err.ast_path(), None);
    }
    let huge_box_dash_spec = json!({
        "defaultPageSize": { "width": 3e38_f32, "height": 3e38_f32 },
        "themes": base_themes(),
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "root": {
                "type": "box",
                "width": 2.5e38_f32,
                "height": 2.5e38_f32,
                "stroke": {
                    "top": { "weight": 1e38_f32, "color": "ink", "style": "dashed" },
                    "right": { "weight": 1e38_f32, "color": "ink", "style": "dashed" },
                    "bottom": { "weight": 1e38_f32, "color": "ink", "style": "dashed" },
                    "left": { "weight": 1e38_f32, "color": "ink", "style": "dashed" }
                }
            }
        }]
    });
    let box_dash_compiled = compile(
        &serde_json::to_string(&huge_box_dash_spec).unwrap(),
        &fonts,
        &ImageAssets::new(),
    )
    .unwrap();
    assert!(box_dash_compiled.diagnostics().is_empty());
    let box_dash_err = box_dash_compiled.emit_pdf().unwrap_err();
    assert_eq!(box_dash_err.code(), ErrorCode::PdfEmitFailed);
    assert_eq!(box_dash_err.ast_path(), None);
}

// ---------------------------------------------------------------------------
// S07 Scenario 6: Deterministic Pass 4 PDF emission for grid spreads
// ---------------------------------------------------------------------------

#[test]
fn s07_scenario_6_grid_spread_emits_deterministically_with_exact_strokes_rules_and_text() {
    // 3x3 pinned grid (360 x 180, gap: 0) combining:
    // - row 0 (`pt 40`): spanned header (col 0..3) with bottom 1pt hairline + wrapped text
    // - row 1 (`fr 1` = 70pt) & row 2 (`fr 1` = 70pt):
    //   - col 0 (`pt 120`), row 1..3 (`rowSpan: 2` = 140pt): left rail box with right 1pt hairline + text
    //   - col 1..3 (`fr 1` = 120pt, `fr 1` = 120pt -> 240pt), row 1: right top box with bottom 1pt hairline + wrapped text
    //   - col 1, row 2: vertical rule (weight 1pt) spanning 70pt
    //   - col 2, row 2: bottom-right box with text
    let spec = json!({
        "defaultPageSize": { "width": 360.0, "height": 180.0 },
        "themes": base_themes(),
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "id": "grid-spread",
            "root": {
                "type": "grid",
                "columns": [
                    { "type": "pt", "value": 120.0 },
                    { "type": "fr", "weight": 1.0 },
                    { "type": "fr", "weight": 1.0 }
                ],
                "rows": [
                    { "type": "pt", "value": 40.0 },
                    { "type": "fr", "weight": 1.0 },
                    { "type": "fr", "weight": 1.0 }
                ],
                "align": "stretch",
                "valign": "stretch",
                "children": [
                    {
                        "col": 0,
                        "row": 0,
                        "colSpan": 3,
                        "node": {
                            "type": "box",
                            "padding": { "top": 6.0, "right": 8.0, "bottom": 6.0, "left": 8.0 },
                            "stroke": {
                                "bottom": { "weight": 1.0, "color": "border", "style": "solid" }
                            },
                            "child": {
                                "type": "text",
                                "textStyle": "heading",
                                "runs": [{ "type": "text", "text": "Grid Spread Header" }]
                            }
                        }
                    },
                    {
                        "col": 0,
                        "row": 1,
                        "rowSpan": 2,
                        "node": {
                            "type": "box",
                            "padding": { "top": 6.0, "right": 8.0, "bottom": 6.0, "left": 8.0 },
                            "stroke": {
                                "right": { "weight": 1.0, "color": "border", "style": "solid" }
                            },
                            "child": {
                                "type": "text",
                                "textStyle": "body",
                                "runs": [{ "type": "text", "text": "Spanned left rail commentary wrapping cleanly across two rows." }]
                            }
                        }
                    },
                    {
                        "col": 1,
                        "row": 1,
                        "colSpan": 2,
                        "node": {
                            "type": "box",
                            "padding": { "top": 6.0, "right": 8.0, "bottom": 6.0, "left": 8.0 },
                            "stroke": {
                                "bottom": { "weight": 1.0, "color": "border", "style": "solid" }
                            },
                            "child": {
                                "type": "text",
                                "textStyle": "body",
                                "runs": [{ "type": "text", "text": "Top right spanned exhibit panel with wrapped copy." }]
                            }
                        }
                    },
                    {
                        "col": 1,
                        "row": 2,
                        "node": {
                            "type": "rule",
                            "direction": "vertical",
                            "weight": 1.0,
                            "color": "ink",
                            "style": "dashed"
                        }
                    },
                    {
                        "col": 2,
                        "row": 2,
                        "node": {
                            "type": "box",
                            "padding": { "top": 6.0, "right": 8.0, "bottom": 6.0, "left": 8.0 },
                            "child": {
                                "type": "text",
                                "textStyle": "body",
                                "runs": [{ "type": "text", "text": "Bottom right metric" }]
                            }
                        }
                    }
                ]
            }
        }]
    });

    let fonts_a = default_latin_fonts();
    let fonts_b = default_latin_fonts();
    let pdf_a = compile_and_emit(&spec, &fonts_a);
    let pdf_b = compile_and_emit(&spec, &fonts_b);
    assert_eq!(
        pdf_a, pdf_b,
        "grid PDF emission must be bit-for-bit deterministic"
    );

    let parsed = ParsedPdf::parse(&pdf_a);
    let page_id = parsed.page_ids()[0];

    let extracted = parsed.extract_page_text(page_id);
    for expected in [
        "Grid Spread Header",
        "Spanned left rail commentary",
        "Top right spanned exhibit panel",
        "Bottom right metric",
    ] {
        assert!(
            extracted.contains(expected),
            "expected extracted text `{extracted}` to contain `{expected}`"
        );
    }

    // Verify painted stroke & rule coordinates in exact child-array order:
    // 0: header bottom stroke (w=1, box 0..360 x 0..40) -> (0, 39.5) .. (360, 39.5)
    // 1: left rail right stroke (w=1, box 0..120 x 40..180) -> (119.5, 40) .. (119.5, 180)
    // 2: top-right bottom stroke (w=1, box 120..360 x 40..110) -> (120, 109.5) .. (360, 109.5)
    // 3: vertical rule (w=1, rect x=120, y=110, w=1, h=70) -> (120.5, 110) .. (120.5, 180), dashed [4, 2]
    let segments = extract_page_stroked_segments(&parsed, page_id);
    assert_eq!(
        segments.len(),
        4,
        "expected 3 cell strokes + 1 rule, got {segments:?}"
    );

    assert_approx(segments[0].x1, 0.0, 0.01, "header bottom x1");
    assert_approx(segments[0].y1, 39.5, 0.01, "header bottom y1");
    assert_approx(segments[0].x2, 360.0, 0.01, "header bottom x2");
    assert_approx(segments[0].y2, 39.5, 0.01, "header bottom y2");

    assert_approx(segments[1].x1, 119.5, 0.01, "left rail right x1");
    assert_approx(segments[1].y1, 40.0, 0.01, "left rail right y1");
    assert_approx(segments[1].x2, 119.5, 0.01, "left rail right x2");
    assert_approx(segments[1].y2, 180.0, 0.01, "left rail right y2");

    assert_approx(segments[2].x1, 120.0, 0.01, "top-right bottom x1");
    assert_approx(segments[2].y1, 109.5, 0.01, "top-right bottom y1");
    assert_approx(segments[2].x2, 360.0, 0.01, "top-right bottom x2");
    assert_approx(segments[2].y2, 109.5, 0.01, "top-right bottom y2");

    assert_approx(segments[3].x1, 120.5, 0.01, "vrule x1");
    assert_approx(segments[3].y1, 110.0, 0.01, "vrule y1");
    assert_approx(segments[3].x2, 120.5, 0.01, "vrule x2");
    assert_approx(segments[3].y2, 180.0, 0.01, "vrule y2");
    assert_eq!(segments[3].dash, Some((vec![4.0, 2.0], 0.0)));

    // Auto-placed grid also paints children in ascending child-array order.
    let auto_spec = json!({
        "defaultPageSize": { "width": 200.0, "height": 100.0 },
        "themes": base_themes(),
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "root": {
                "type": "grid",
                "columns": [
                    { "type": "fr", "weight": 1.0 },
                    { "type": "fr", "weight": 1.0 }
                ],
                "align": "stretch",
                "valign": "stretch",
                "children": [
                    {
                        "node": {
                            "type": "box",
                            "height": 40.0,
                            "child": {
                                "type": "text",
                                "textStyle": "body",
                                "runs": [{ "type": "text", "text": "Alpha" }]
                            }
                        }
                    },
                    {
                        "node": {
                            "type": "rule",
                            "direction": "vertical",
                            "weight": 1.0,
                            "color": "ink"
                        }
                    }
                ]
            }
        }]
    });
    let auto_pdf = compile_and_emit(&auto_spec, &fonts_a);
    let auto_parsed = ParsedPdf::parse(&auto_pdf);
    let auto_page = auto_parsed.page_ids()[0];
    assert_eq!(auto_parsed.extract_page_text(auto_page), "Alpha");
    let auto_segs = extract_page_stroked_segments(&auto_parsed, auto_page);
    assert_eq!(auto_segs.len(), 1);
    assert_approx(auto_segs[0].x1, 100.5, 0.01, "auto stretched vrule x1");
    assert_approx(auto_segs[0].y1, 0.0, 0.01, "auto stretched vrule y1");
    assert_approx(auto_segs[0].y2, 40.0, 0.01, "auto stretched vrule y2");
}

// ---------------------------------------------------------------------------
// S08 Scenario 5: Layer Z-order, clip+wrapped internal links, /Outlines, /Names /Dests, guards
// ---------------------------------------------------------------------------

#[test]
fn s08_scenario_5_layer_zorder_outlines_named_dests_and_internal_links() {
    let fonts_a = default_latin_fonts();
    let fonts_b = default_latin_fonts();

    let page_cover = json!({
        "type": "page",
        "id": "z-cover",
        "size": { "width": 960.0, "height": 540.0 },
        "bookmark": "01 — 封面 Cover",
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
                    "inset": { "top": 0.0, "right": 36.0, "bottom": 36.0, "left": 36.0 },
                    "node": {
                        "type": "stack",
                        "gap": 6.0,
                        "children": [
                            {
                                "node": {
                                    "type": "text",
                                    "textStyle": "heading",
                                    "runs": [{ "type": "text", "text": "Cover Headline" }]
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
                                            "runs": [{ "type": "text", "text": "Go Summary" }]
                                        },
                                        { "type": "text", "text": " | " },
                                        {
                                            "type": "link",
                                            "href": "#z-cover",
                                            "runs": [{ "type": "text", "text": "Stay Top" }]
                                        },
                                        { "type": "text", "text": " | " },
                                        {
                                            "type": "link",
                                            "href": "https://example.com/cover",
                                            "runs": [{ "type": "text", "text": "External" }]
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
                            "runs": [{ "type": "text", "text": "BADGE" }]
                        }
                    }
                }
            ]
        }
    });

    let page_summary = json!({
        "type": "page",
        "id": "a-summary",
        "bookmark": "02 — Résumé §2",
        "root": {
            "type": "box",
            "width": 100.0,
            "height": 100.0,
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
                                    "runs": [{ "type": "text", "text": "Return to full cover spread now" }]
                                },
                                { "type": "text", "text": " " },
                                {
                                    "type": "link",
                                    "href": "https://example.com/summary",
                                    "runs": [{ "type": "text", "text": "Docs" }]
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
        "themes": base_themes(),
        "defaultTheme": "light",
        "pages": [
            page_cover,
            page_summary,
            {
                "type": "page",
                "id": "m-unlinked",
                "size": { "width": 400.0, "height": 300.0 }
            },
            {
                "type": "page",
                "size": { "width": 500.0, "height": 600.0 },
                "bookmark": "03 — Appendix Notes"
            }
        ]
    });

    let pdf_a = compile_and_emit(&spec, &fonts_a);
    let pdf_b = compile_and_emit(&spec, &fonts_b);
    assert_eq!(
        pdf_a, pdf_b,
        "S08 PDF output must be bit-for-bit deterministic"
    );

    let parsed = ParsedPdf::parse(&pdf_a);
    let pages = parsed.page_ids();
    assert_eq!(pages.len(), 4);

    // 1. Z-order on Page 0: green bg fill (`0 1 0 rg`) < gradient scrim (`sh`/`Do`) < headline `BT` < red badge (`1 0 0 rg`).
    let page0_tokens = tokenize_content_stream(parsed.page_content_stream(pages[0]).as_bytes());
    let green_pos = page0_tokens
        .windows(4)
        .position(|w| {
            matches!(
                w,
                [
                    StreamToken::Number(r),
                    StreamToken::Number(g),
                    StreamToken::Number(b),
                    StreamToken::Op(op),
                ] if *r == 0.0 && (*g - 1.0).abs() < 0.001 && *b == 0.0 && op == "rg"
            )
        })
        .expect("expected green background fill `0 1 0 rg`");
    let red_pos = page0_tokens
        .windows(4)
        .position(|w| {
            matches!(
                w,
                [
                    StreamToken::Number(r),
                    StreamToken::Number(g),
                    StreamToken::Number(b),
                    StreamToken::Op(op),
                ] if (*r - 1.0).abs() < 0.001 && *g == 0.0 && *b == 0.0 && op == "rg"
            )
        })
        .expect("expected red badge fill `1 0 0 rg`");
    let first_bt = page0_tokens
        .iter()
        .position(|t| matches!(t, StreamToken::Op(op) if op == "BT"))
        .expect("expected headline BT");
    let last_bt = page0_tokens
        .iter()
        .rposition(|t| matches!(t, StreamToken::Op(op) if op == "BT"))
        .expect("expected badge BT");
    let scrim_pos = page0_tokens
        .iter()
        .enumerate()
        .skip(green_pos + 4)
        .find_map(|(idx, tok)| match tok {
            StreamToken::Op(op) if op == "scn" || op == "sh" => Some(idx),
            _ => None,
        })
        .expect("expected gradient scrim pattern `scn` after green background");
    assert!(
        parsed.count_objects_with_int("ShadingType", 2) >= 1,
        "expected axial shading for gradient scrim"
    );
    assert!(
        parsed.count_objects_with_key("SMask") >= 1,
        "expected alpha SMask for semi-transparent gradient scrim"
    );
    assert!(
        green_pos < scrim_pos && scrim_pos < first_bt && first_bt < red_pos && red_pos < last_bt,
        "expected back-to-front Z-order green({green_pos}) < scrim({scrim_pos}) < headline_bt({first_bt}) < red_badge({red_pos}) < badge_bt({last_bt})"
    );

    // 2. Catalog /Outlines: only bookmarked pages (0, 1, 3) in physical page order with exact Unicode titles & XYZ dests.
    // Note: pdf-writer encodes `zoom = None` as `0` (equivalent to `null` per ISO 32000-1 Table 151).
    let outlines = parsed.outlines().expect("expected /Outlines in catalog");
    assert_eq!(
        outlines,
        vec![
            ParsedOutlineItem {
                title: "01 — 封面 Cover".to_owned(),
                dest: ParsedXyzDest {
                    page_obj_id: pages[0],
                    x: 0.0,
                    y: 540.0,
                    zoom: Some(0.0),
                },
            },
            ParsedOutlineItem {
                title: "02 — Résumé §2".to_owned(),
                dest: ParsedXyzDest {
                    page_obj_id: pages[1],
                    x: 0.0,
                    y: 842.0,
                    zoom: Some(0.0),
                },
            },
            ParsedOutlineItem {
                title: "03 — Appendix Notes".to_owned(),
                dest: ParsedXyzDest {
                    page_obj_id: pages[3],
                    x: 0.0,
                    y: 600.0,
                    zoom: Some(0.0),
                },
            },
        ]
    );

    // 3. Catalog /Names /Dests: all Page.id pages (including unlinked `m-unlinked`, excluding page 3)
    // registered in byte-sorted order with `/XYZ 0 <page_h> 0` (retain-zoom top-left).
    assert!(parsed.has_names_dict());
    let dests = parsed
        .named_destinations()
        .expect("expected /Names /Dests in catalog");
    assert_eq!(
        dests,
        vec![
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
        ]
    );

    // 4. Page 0 links: forward internal (`a-summary`), self internal (`z-cover`), and external URI.
    let p0_annots = parsed.page_link_annotations(pages[0]);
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
        ParsedLinkTarget::Uri("https://example.com/cover".to_owned())
    );

    // 5. Page 1 wrapped internal `#z-cover` link inside box(clip: true) -> layer emits >= 2 per-line rects + external URI.
    let p1_annots = parsed.page_link_annotations(pages[1]);
    let cover_annots: Vec<&ParsedLinkAnnot> = p1_annots
        .iter()
        .filter(|a| a.target == ParsedLinkTarget::NamedDest("z-cover".to_owned()))
        .collect();
    assert!(
        cover_annots.len() >= 2,
        "wrapped internal link must emit >= 2 per-line annotations, got {cover_annots:?}"
    );
    for pair in cover_annots.windows(2) {
        assert!(pair[0].rect[1] > pair[1].rect[1]);
    }
    assert!(
        p1_annots
            .iter()
            .any(|a| a.target == ParsedLinkTarget::Uri("https://example.com/summary".to_owned()))
    );

    // 6. Clipped layer propagating ClipBounds to wrapped internal link (partial clip + full clip + hanging-trimmed underline).
    let clip_page_h = 200.0_f32;
    let clip_spec = json!({
        "defaultPageSize": { "width": 200.0, "height": clip_page_h },
        "themes": base_themes(),
        "defaultTheme": "light",
        "pages": [
            {
                "type": "page",
                "id": "target",
                "root": {
                    "type": "box",
                    "width": 85.0,
                    "height": 20.0,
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
                                    "runs": [{
                                        "type": "link",
                                        "href": "#target",
                                        "runs": [{ "type": "text", "text": "Clipped wrapped anchor link text" }]
                                    }]
                                }
                            },
                            {
                                "align": "stretch",
                                "valign": "start",
                                "inset": { "top": 24.0, "right": 0.0, "bottom": 0.0, "left": 0.0 },
                                "node": {
                                    "type": "text",
                                    "textStyle": "body",
                                    "runs": [{
                                        "type": "link",
                                        "href": "#other",
                                        "runs": [{ "type": "text", "text": "Completely outside clip" }]
                                    }]
                                }
                            }
                        ]
                    }
                }
            },
            { "type": "page", "id": "other" }
        ]
    });
    let validated_clip = ingest_json(&serde_json::to_string(&clip_spec).unwrap()).unwrap();
    let bound_clip = bind_document(&validated_clip, &fonts_a, &ImageAssets::new()).unwrap();
    let laid_out_clip = layout_document(&bound_clip, &fonts_a).unwrap();
    let clip_pdf = emit_pdf(&bound_clip, &laid_out_clip.layout, &fonts_a).unwrap();
    let clip_parsed = ParsedPdf::parse(&clip_pdf);
    let clip_page0 = clip_parsed.page_ids()[0];
    let clip_annots = clip_parsed.page_link_annotations(clip_page0);

    // Line 1 (0..14) full, line 2 (14..28) clipped to 14..20 (height 6pt); line 3+ and `#other` completely clipped out.
    let target_annots: Vec<&ParsedLinkAnnot> = clip_annots
        .iter()
        .filter(|a| a.target == ParsedLinkTarget::NamedDest("target".to_owned()))
        .collect();
    assert_eq!(
        target_annots.len(),
        2,
        "expected exactly 2 visible line fragments inside 20pt clipped layer, got {target_annots:?}"
    );
    assert_approx(
        target_annots[1].rect[1],
        clip_page_h - 20.0,
        0.01,
        "clipped layer internal link line 2 PDF bottom",
    );
    assert_approx(
        target_annots[1].rect[3] - target_annots[1].rect[1],
        6.0,
        0.01,
        "clipped layer internal link line 2 height",
    );
    assert!(
        !clip_annots
            .iter()
            .any(|a| a.target == ParsedLinkTarget::NamedDest("other".to_owned())),
        "fully clipped internal link inside layer must be omitted"
    );

    // Verify hanging-trimmed underline on wrapped line 0 does not extend into trailing space.
    let clip_text_node = laid_out_clip.layout.node(NodeId::new(2)).unwrap();
    let LaidOutNodeKind::Text(ref clip_para) = clip_text_node.kind else {
        panic!("expected text at node 2");
    };
    let line0_span = &clip_para.lines[0].link_spans[0];
    assert!(
        clip_para.lines[0].advance > clip_para.lines[0].visible_advance,
        "expected hanging wrap whitespace on line 0"
    );
    let clip_segments = extract_page_stroked_segments(&clip_parsed, clip_page0);
    assert!(!clip_segments.is_empty());
    let line0_underline_end = clip_segments[0].x2;
    assert_approx(
        line0_underline_end,
        line0_span.rect.x().get() + line0_span.rect.width().get(),
        0.05,
        "internal link underline must stop at trimmed link span width",
    );

    // 7. Document with no bookmarks and no Page.id omits both /Outlines and /Names.
    let plain_spec = json!({
        "defaultPageSize": { "width": 300.0, "height": 200.0 },
        "themes": base_themes(),
        "defaultTheme": "light",
        "pages": [{ "type": "page" }, { "type": "page" }]
    });
    let plain_pdf = compile_and_emit(&plain_spec, &fonts_a);
    let plain_parsed = ParsedPdf::parse(&plain_pdf);
    assert_eq!(plain_parsed.outlines(), None);
    assert!(!plain_parsed.has_names_dict());
    assert_eq!(plain_parsed.named_destinations(), None);

    // 8. Non-ASCII UTF-8 Page.id round-trips through /Names /Dests and internal /Dest annotations.
    let utf8_id_spec = json!({
        "defaultPageSize": { "width": 300.0, "height": 200.0 },
        "themes": base_themes(),
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "id": "sec-章节",
            "root": {
                "type": "text",
                "textStyle": "body",
                "runs": [{
                    "type": "link",
                    "href": "#sec-章节",
                    "runs": [{ "type": "text", "text": "Self UTF-8" }]
                }]
            }
        }]
    });
    let utf8_pdf = compile_and_emit(&utf8_id_spec, &fonts_a);
    let utf8_parsed = ParsedPdf::parse(&utf8_pdf);
    let utf8_page = utf8_parsed.page_ids()[0];
    assert_eq!(
        utf8_parsed.named_destinations(),
        Some(vec![ParsedNamedDest {
            name: "sec-章节".to_owned(),
            dest: ParsedXyzDest {
                page_obj_id: utf8_page,
                x: 0.0,
                y: 200.0,
                zoom: Some(0.0),
            },
        }])
    );
    let utf8_annots = utf8_parsed.page_link_annotations(utf8_page);
    assert_eq!(utf8_annots.len(), 1);
    assert_eq!(
        utf8_annots[0].target,
        ParsedLinkTarget::NamedDest("sec-章节".to_owned())
    );
}

#[test]
fn s08_scenario_5_synthetic_internal_link_and_named_dest_emit_guards() {
    let fonts = default_latin_fonts();
    let spec = json!({
        "defaultPageSize": { "width": 200.0, "height": 200.0 },
        "themes": base_themes(),
        "defaultTheme": "light",
        "pages": [
            {
                "type": "page",
                "id": "p1",
                "root": {
                    "type": "text",
                    "textStyle": "body",
                    "runs": [{
                        "type": "link",
                        "href": "#p2",
                        "runs": [{ "type": "text", "text": "Jump" }]
                    }]
                }
            },
            {
                "type": "page",
                "id": "p2"
            }
        ]
    });

    let validated = ingest_json(&serde_json::to_string(&spec).unwrap()).unwrap();
    let bound_base = bind_document(&validated, &fonts, &ImageAssets::new()).unwrap();
    let out = layout_document(&bound_base, &fonts).unwrap();

    // 1. Out-of-range target_page_index returns PdfEmitFailed without panicking.
    let mut bad_index = bound_base.clone();
    let BoundNode::Text(ref mut text_node) = bad_index.nodes_mut()[0].kind else {
        panic!("expected text node");
    };
    text_node.links[0] = ValidatedLinkTarget::InternalPage {
        target_id: PageId::new_unchecked("p2".to_owned()),
        target_page_index: 99,
    };
    let err = emit_pdf(&bad_index, &out.layout, &fonts).unwrap_err();
    assert_eq!(err.code(), ErrorCode::PdfEmitFailed);
    assert!(err.to_string().contains("out-of-range"));

    // 2. Mismatched target_id (points at page with different id) returns PdfEmitFailed without panicking.
    let mut mismatch_id = bound_base.clone();
    let BoundNode::Text(ref mut text_node) = mismatch_id.nodes_mut()[0].kind else {
        panic!("expected text node");
    };
    text_node.links[0] = ValidatedLinkTarget::InternalPage {
        target_id: PageId::new_unchecked("p2".to_owned()),
        target_page_index: 0, // page 0 has id "p1", not "p2"
    };
    let err = emit_pdf(&mismatch_id, &out.layout, &fonts).unwrap_err();
    assert_eq!(err.code(), ErrorCode::PdfEmitFailed);
    assert!(err.to_string().contains("does not match"));

    // 3. Mismatched target_id when target page has id: None returns PdfEmitFailed without panicking.
    let mut cleared_target = bound_base.clone();
    cleared_target.pages[1].id = None;
    let err = emit_pdf(&cleared_target, &out.layout, &fonts).unwrap_err();
    assert_eq!(err.code(), ErrorCode::PdfEmitFailed);
    assert!(err.to_string().contains("does not match"));

    // 4. Duplicate Page.id across two pages converts register_named_destination == None into PdfEmitFailed.
    let mut dup_page_id = bound_base.clone();
    dup_page_id.pages[1].id = Some(PageId::new_unchecked("p1".to_owned()));
    let err = emit_pdf(&dup_page_id, &out.layout, &fonts).unwrap_err();
    assert_eq!(err.code(), ErrorCode::PdfEmitFailed);
    assert!(err.to_string().contains("duplicate named destination"));

    // 5. LaidOutNodeKind::Layer mismatch on BoundNode::Text returns PdfEmitFailed.
    let mut mismatched_layout = out.layout.clone();
    mismatched_layout.nodes_mut()[0].kind = LaidOutNodeKind::Layer;
    let err = emit_pdf(&bound_base, &mismatched_layout, &fonts).unwrap_err();
    assert_eq!(err.code(), ErrorCode::PdfEmitFailed);
    assert!(err.to_string().contains("layout kind mismatch"));
}

// ---------------------------------------------------------------------------
// S09 Scenario 5: `list` PDF emission, vector markers, reading order, links & clip
// ---------------------------------------------------------------------------

#[test]
fn s09_scenario_5_list_pdf_emission_markers_reading_order_links_clip_and_determinism() {
    let fonts = default_latin_fonts();
    let page_h = 500.0_f32;
    let mut themes = base_themes();
    themes["light"]["textStyles"]["numMarker"] = json!({
        "fontRole": "mono",
        "size": 12.0,
        "weight": 700,
        "leading": 16.0,
        "color": "accent",
        "tnum": true
    });

    let disc_list = json!({
        "type": "list",
        "label": "disc-list",
        "textStyle": "body",
        "marker": { "type": "disc", "size": 4.0 },
        "markerColor": "accent",
        "indent": 12.0,
        "subIndent": 16.0,
        "itemGap": 2.0,
        "items": [
            {
                "runs": [{ "type": "text", "text": "Disc Top" }],
                "children": [
                    { "runs": [{ "type": "text", "text": "Disc Child" }] }
                ]
            },
            { "runs": [] }
        ]
    });
    let square_list = json!({
        "type": "list",
        "label": "square-list",
        "textStyle": "body",
        "marker": { "type": "square", "size": 3.0 },
        "markerColor": "#ef4444",
        "indent": 10.0,
        "subIndent": 12.0,
        "items": [{ "runs": [{ "type": "text", "text": "Square One" }] }]
    });
    let dash_list = json!({
        "type": "list",
        "label": "dash-list",
        "textStyle": "body",
        "marker": { "type": "dash", "width": 6.0, "thickness": 1.5 },
        "indent": 12.0,
        "subIndent": 12.0,
        "items": [{ "runs": [{ "type": "text", "text": "Dash One" }] }]
    });
    let number_list = json!({
        "type": "box",
        "width": 130.0,
        "child": {
            "type": "list",
            "label": "number-list",
            "textStyle": "body",
            "marker": { "type": "number", "start": 1, "suffix": "." },
            "markerTextStyle": "numMarker",
            "indent": 24.0,
            "subIndent": 14.0,
            "itemGap": 2.0,
            "items": [
                {
                    "runs": [
                        { "type": "strong", "runs": [{ "type": "text", "text": "Alpha " }] },
                        {
                            "type": "link",
                            "href": "https://example.com/list-ext",
                            "runs": [{ "type": "text", "text": "wrapped external research link" }]
                        }
                    ],
                    "children": [
                        {
                            "runs": [
                                { "type": "emph", "runs": [{ "type": "text", "text": "SubOne" }] },
                                { "type": "sup", "runs": [{ "type": "text", "text": "1" }] }
                            ]
                        },
                        {
                            "runs": [
                                { "type": "text", "text": "See " },
                                { "type": "pageRef", "targetId": "target-page" }
                            ]
                        }
                    ]
                },
                {
                    "runs": [
                        {
                            "type": "link",
                            "href": "#target-page",
                            "runs": [{ "type": "text", "text": "Wrapped internal page anchor jump" }]
                        }
                    ]
                }
            ]
        }
    });

    let spec = json!({
        "defaultPageSize": { "width": 360.0, "height": page_h },
        "themes": themes,
        "defaultTheme": "light",
        "pages": [
            {
                "type": "page",
                "id": "lists-main",
                "root": {
                    "type": "box",
                    "padding": { "top": 20.0, "right": 20.0, "bottom": 20.0, "left": 20.0 },
                    "child": {
                        "type": "stack",
                        "gap": 8.0,
                        "children": [
                            { "node": disc_list },
                            { "node": square_list },
                            { "node": dash_list },
                            { "node": number_list }
                        ]
                    }
                }
            },
            {
                "type": "page",
                "id": "target-page",
                "pageNumber": "B-2"
            }
        ]
    });

    let raw = serde_json::to_string(&spec).unwrap();
    let validated = ingest_json(&raw).unwrap();
    let bound = bind_document(&validated, &fonts, &ImageAssets::new()).unwrap();
    let layout_out = layout_document(&bound, &fonts).unwrap();
    assert!(
        layout_out.diagnostics.is_empty(),
        "expected zero diagnostics, got {:?}",
        layout_out.diagnostics
    );

    // Determinism across two independent emit_pdf calls.
    let pdf1 = emit_pdf(&bound, &layout_out.layout, &fonts).unwrap();
    let pdf2 = emit_pdf(&bound, &layout_out.layout, &fonts).unwrap();
    assert_eq!(pdf1, pdf2);

    let parsed = ParsedPdf::parse(&pdf1);
    let pages = parsed.page_ids();
    assert_eq!(pages.len(), 2);

    // 1. /ToUnicode text extraction recovers markers and nested items in reading order.
    let extracted = parsed.extract_page_text(pages[0]);
    let ordered_fragments = [
        "Disc Top",
        "Disc Child",
        "Square One",
        "Dash One",
        "1.",
        "Alpha",
        "wrapped",
        "1.",
        "SubOne",
        "1",
        "2.",
        "See B-2",
        "2.",
        "Wrapped",
    ];
    let mut cursor = 0_usize;
    for frag in ordered_fragments {
        let Some(rel) = extracted[cursor..].find(frag) else {
            panic!("expected `{frag}` after offset {cursor} in `{extracted}`");
        };
        cursor += rel + frag.len();
    }

    // 2. Verify exact vector marker coordinates in PDF content stream (top-left CTM coordinates).
    let content = parsed.page_content_stream(pages[0]);
    let tokens = tokenize_content_stream(content.as_bytes());

    let node_by_lbl = |lbl: &str| {
        let id = bound
            .nodes()
            .iter()
            .find(|n| n.label.as_deref() == Some(lbl))
            .unwrap()
            .id;
        layout_out.layout.node(id).unwrap()
    };

    // Disc list items (including child at depth 1 and empty-run item 2):
    // circle_path begins with `cx (cy - r) m` followed by 4 `c` curves, `h`, `f`, with accent fill color `#2563eb`.
    let has_accent_rg = tokens.windows(4).any(|w| {
        matches!(
            w,
            [
                StreamToken::Number(r),
                StreamToken::Number(g),
                StreamToken::Number(b),
                StreamToken::Op(op),
            ] if (*r - (f32::from(0x25_u8) / 255.0)).abs() < 0.005
                && (*g - (f32::from(0x63_u8) / 255.0)).abs() < 0.005
                && (*b - (f32::from(0xeb_u8) / 255.0)).abs() < 0.005
                && op == "rg"
        )
    });
    assert!(
        has_accent_rg,
        "expected accent #2563eb marker fill color `rg` in stream"
    );

    let has_red_rg = tokens.windows(4).any(|w| {
        matches!(
            w,
            [
                StreamToken::Number(r),
                StreamToken::Number(g),
                StreamToken::Number(b),
                StreamToken::Op(op),
            ] if (*r - (f32::from(0xef_u8) / 255.0)).abs() < 0.005
                && (*g - (f32::from(0x44_u8) / 255.0)).abs() < 0.005
                && (*b - (f32::from(0x44_u8) / 255.0)).abs() < 0.005
                && op == "rg"
        )
    });
    assert!(
        has_red_rg,
        "expected #ef4444 square marker fill color `rg` in stream"
    );

    // Verify `number` list marker (12pt mono bold) and body text (10pt sans) share the exact same PDF `Tm` baseline Y!
    let page0_tms = extract_page_text_matrices(&parsed, pages[0]);
    let num_marker_tms: Vec<&(f32, f32, f32)> = page0_tms
        .iter()
        .filter(|(size, _, _)| (*size - 12.0).abs() < 0.05)
        .collect();
    assert_eq!(
        num_marker_tms.len(),
        4,
        "expected 4 12pt numbered markers, got {num_marker_tms:?}"
    );
    for &&(_, _, marker_tm_y) in &num_marker_tms {
        assert!(
            page0_tms
                .iter()
                .any(|&(size, _, body_tm_y)| (size - 10.0).abs() < 0.05
                    && (body_tm_y - marker_tm_y).abs() < 0.05),
            "expected 12pt number marker Tm y={marker_tm_y} to match a 10pt body line Tm y; tms={page0_tms:?}"
        );
    }

    let disc_node = node_by_lbl("disc-list");
    let LaidOutNodeKind::List(ref disc_lo) = disc_node.kind else {
        panic!("expected disc-list");
    };
    assert_eq!(disc_lo.items.len(), 3);
    for (idx, item) in disc_lo.items.iter().enumerate() {
        let LaidOutListMarker::Disc { center, diameter } = item.marker else {
            panic!("expected Disc marker");
        };
        let cx = disc_node.rect.x().get() + center.x.get();
        let top_y = disc_node.rect.y().get() + center.y.get() - diameter.get() * 0.5;
        let has_disc_move = tokens.windows(3).any(|w| {
            matches!(
                w,
                [StreamToken::Number(x), StreamToken::Number(y), StreamToken::Op(op)]
                    if (*x - cx).abs() < 0.02 && (*y - top_y).abs() < 0.02 && op == "m"
            )
        });
        assert!(
            has_disc_move,
            "expected disc item {idx} top move_to ({cx}, {top_y}) in content stream"
        );
    }

    // Square and dash filled rect paths at exact (node_x + rect.x, node_y + rect.y, w, h):
    // krilla emits `x y m (x+w) y l (x+w) (y+h) l x (y+h) l h f`.
    for (lbl, expected_w, expected_h) in [
        ("square-list", 3.0_f32, 3.0_f32),
        ("dash-list", 6.0_f32, 1.5_f32),
    ] {
        let marker_node = node_by_lbl(lbl);
        let LaidOutNodeKind::List(ref list_lo) = marker_node.kind else {
            panic!("expected {lbl}");
        };
        let marker_rect = match list_lo.items[0].marker {
            LaidOutListMarker::Square { rect } | LaidOutListMarker::Dash { rect } => rect,
            ref other => panic!("expected rect marker for {lbl}, got {other:?}"),
        };
        let rx = marker_node.rect.x().get() + marker_rect.x().get();
        let ry = marker_node.rect.y().get() + marker_rect.y().get();
        let rx2 = rx + expected_w;
        let ry2 = ry + expected_h;
        assert_approx(marker_rect.width().get(), expected_w, 1e-4, lbl);
        assert_approx(marker_rect.height().get(), expected_h, 1e-4, lbl);
        let has_filled_rect = tokens.windows(14).any(|w| {
            matches!(
                w,
                [
                    StreamToken::Number(x0),
                    StreamToken::Number(y0),
                    StreamToken::Op(m_op),
                    StreamToken::Number(x1),
                    StreamToken::Number(y1),
                    StreamToken::Op(l1_op),
                    StreamToken::Number(x2),
                    StreamToken::Number(y2),
                    StreamToken::Op(l2_op),
                    StreamToken::Number(x3),
                    StreamToken::Number(y3),
                    StreamToken::Op(l3_op),
                    StreamToken::Op(h_op),
                    StreamToken::Op(f_op),
                ] if (*x0 - rx).abs() < 0.02
                    && (*y0 - ry).abs() < 0.02
                    && m_op == "m"
                    && (*x1 - rx2).abs() < 0.02
                    && (*y1 - ry).abs() < 0.02
                    && l1_op == "l"
                    && (*x2 - rx2).abs() < 0.02
                    && (*y2 - ry2).abs() < 0.02
                    && l2_op == "l"
                    && (*x3 - rx).abs() < 0.02
                    && (*y3 - ry2).abs() < 0.02
                    && l3_op == "l"
                    && h_op == "h"
                    && f_op == "f"
            )
        });
        assert!(
            has_filled_rect,
            "expected filled rect path ({rx}, {ry}, {expected_w}, {expected_h}) for {lbl} in stream"
        );
    }

    // 3. Wrapped external and internal `#target-page` link annotations emit >= 2 per-line rects.
    let annots = parsed.page_link_annotations(pages[0]);
    let ext_annots: Vec<&ParsedLinkAnnot> = annots
        .iter()
        .filter(|a| a.target == ParsedLinkTarget::Uri("https://example.com/list-ext".to_owned()))
        .collect();
    assert!(
        ext_annots.len() >= 2,
        "expected >= 2 per-line rects for wrapped external link in list, got {ext_annots:?}"
    );
    for pair in ext_annots.windows(2) {
        assert!(pair[0].rect[1] > pair[1].rect[1]);
    }
    let int_annots: Vec<&ParsedLinkAnnot> = annots
        .iter()
        .filter(|a| a.target == ParsedLinkTarget::NamedDest("target-page".to_owned()))
        .collect();
    assert!(
        int_annots.len() >= 2,
        "expected >= 2 per-line rects for wrapped #target-page link in list, got {int_annots:?}"
    );
    for pair in int_annots.windows(2) {
        assert!(pair[0].rect[1] > pair[1].rect[1]);
    }

    // 4. List inside box(clip: true, radius: 6.0, height: 22.0) clips wrapped link line 2 and drops item 1's link.
    let clip_page_h = 200.0_f32;
    let clip_spec = json!({
        "defaultPageSize": { "width": 200.0, "height": clip_page_h },
        "themes": base_themes(),
        "defaultTheme": "light",
        "pages": [
            {
                "type": "page",
                "id": "clip-p1",
                "root": {
                    "type": "box",
                    "width": 96.0,
                    "height": 22.0,
                    "radius": 6.0,
                    "clip": true,
                    "child": {
                        "type": "list",
                        "textStyle": "body",
                        "marker": { "type": "disc", "size": 4.0 },
                        "indent": 10.0,
                        "subIndent": 12.0,
                        "items": [
                            {
                                "runs": [{
                                    "type": "link",
                                    "href": "https://example.com/clipped",
                                    "runs": [{ "type": "text", "text": "Clipped wrapped link inside list" }]
                                }]
                            },
                            {
                                "runs": [{
                                    "type": "link",
                                    "href": "#clip-p2",
                                    "runs": [{ "type": "text", "text": "Fully outside clip" }]
                                }]
                            }
                        ]
                    }
                }
            },
            { "type": "page", "id": "clip-p2" }
        ]
    });
    let clip_validated = ingest_json(&serde_json::to_string(&clip_spec).unwrap()).unwrap();
    let clip_bound = bind_document(&clip_validated, &fonts, &ImageAssets::new()).unwrap();
    let clip_layout = layout_document(&clip_bound, &fonts).unwrap();
    let clip_pdf = emit_pdf(&clip_bound, &clip_layout.layout, &fonts).unwrap();
    let clip_parsed = ParsedPdf::parse(&clip_pdf);
    let clip_annots = clip_parsed.page_link_annotations(clip_parsed.page_ids()[0]);
    let clipped_ext: Vec<&ParsedLinkAnnot> = clip_annots
        .iter()
        .filter(|a| a.target == ParsedLinkTarget::Uri("https://example.com/clipped".to_owned()))
        .collect();
    // Line 0: 0..14 (full), line 1: 14..28 clipped to 14..22 (height 8pt); line 2+ and item 1 clipped out!
    assert_eq!(
        clipped_ext.len(),
        2,
        "expected exactly 2 clipped line fragments inside 22pt rounded clip box, got {clipped_ext:?}"
    );
    assert_approx(
        clipped_ext[1].rect[1],
        clip_page_h - 22.0,
        0.01,
        "clipped list link line 2 PDF bottom",
    );
    assert_approx(
        clipped_ext[1].rect[3] - clipped_ext[1].rect[1],
        8.0,
        0.01,
        "clipped list link line 2 height",
    );
    assert!(
        !clip_annots
            .iter()
            .any(|a| a.target == ParsedLinkTarget::NamedDest("clip-p2".to_owned())),
        "fully clipped second list item link must be omitted"
    );
    // Rounded clip path emits cubic curves + W n before painting list content.
    let clip_stream = clip_parsed.page_content_stream(clip_parsed.page_ids()[0]);
    assert!(clip_stream.contains("W\nn") || clip_stream.contains("W n"));
}

#[test]
fn s09_scenario_5_synthetic_list_emit_guards() {
    let fonts = default_latin_fonts();
    let make_doc = |marker: Value| {
        json!({
            "defaultPageSize": { "width": 200.0, "height": 200.0 },
            "themes": base_themes(),
            "defaultTheme": "light",
            "pages": [{
                "type": "page",
                "root": {
                    "type": "list",
                    "textStyle": "body",
                    "marker": marker,
                    "indent": 20.0,
                    "subIndent": 12.0,
                    "items": [{
                        "runs": [{
                            "type": "link",
                            "href": "https://example.com",
                            "runs": [{ "type": "text", "text": "Item" }]
                        }]
                    }]
                }
            }]
        })
    };

    let disc_spec = make_doc(json!({ "type": "disc", "size": 4.0 }));
    let disc_val = ingest_json(&serde_json::to_string(&disc_spec).unwrap()).unwrap();
    let disc_bound = bind_document(&disc_val, &fonts, &ImageAssets::new()).unwrap();
    let disc_out = layout_document(&disc_bound, &fonts).unwrap();

    // 1. BoundNode::List with mismatched LaidOutNodeKind::Rule -> PdfEmitFailed.
    let mut bad_kind = disc_out.layout.clone();
    bad_kind.nodes_mut()[0].kind = LaidOutNodeKind::Rule;
    let err = emit_pdf(&disc_bound, &bad_kind, &fonts).unwrap_err();
    assert_eq!(err.code(), ErrorCode::PdfEmitFailed);
    assert!(
        err.to_string()
            .contains("layout kind mismatch for list node")
    );

    // 2. BoundNode::Text with mismatched LaidOutNodeKind::List -> PdfEmitFailed.
    let text_spec = json!({
        "defaultPageSize": { "width": 200.0, "height": 200.0 },
        "themes": base_themes(),
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "root": {
                "type": "text",
                "textStyle": "body",
                "runs": [{ "type": "text", "text": "Hi" }]
            }
        }]
    });
    let text_val = ingest_json(&serde_json::to_string(&text_spec).unwrap()).unwrap();
    let text_bound = bind_document(&text_val, &fonts, &ImageAssets::new()).unwrap();
    let mut text_bad_kind = layout_document(&text_bound, &fonts).unwrap().layout;
    text_bad_kind.nodes_mut()[0].kind = LaidOutNodeKind::List(LaidOutList { items: Vec::new() });
    let err = emit_pdf(&text_bound, &text_bad_kind, &fonts).unwrap_err();
    assert_eq!(err.code(), ErrorCode::PdfEmitFailed);
    assert!(
        err.to_string()
            .contains("layout kind mismatch for text node")
    );

    // 3. List item count mismatch -> PdfEmitFailed.
    let mut bad_count = disc_out.layout.clone();
    let LaidOutNodeKind::List(ref mut lo_list) = bad_count.nodes_mut()[0].kind else {
        panic!("expected list");
    };
    lo_list.items.clear();
    let err = emit_pdf(&disc_bound, &bad_count, &fonts).unwrap_err();
    assert_eq!(err.code(), ErrorCode::PdfEmitFailed);
    assert!(err.to_string().contains("list item count mismatch"));

    // 4. List marker kind mismatch (Bound Disc vs LaidOut Square) -> PdfEmitFailed.
    let mut bad_marker = disc_out.layout.clone();
    let LaidOutNodeKind::List(ref mut lo_list) = bad_marker.nodes_mut()[0].kind else {
        panic!("expected list");
    };
    lo_list.items[0].marker = LaidOutListMarker::Square {
        rect: Rect::new(
            Pt::ZERO,
            Pt::ZERO,
            Pt::new("w", 4.0).unwrap(),
            Pt::new("h", 4.0).unwrap(),
        )
        .unwrap(),
    };
    let err = emit_pdf(&disc_bound, &bad_marker, &fonts).unwrap_err();
    assert_eq!(err.code(), ErrorCode::PdfEmitFailed);
    assert!(err.to_string().contains("list marker kind mismatch"));

    // 5. Out-of-bounds body run_index -> PdfEmitFailed.
    let mut bad_body_run = disc_out.layout.clone();
    let LaidOutNodeKind::List(ref mut lo_list) = bad_body_run.nodes_mut()[0].kind else {
        panic!("expected list");
    };
    lo_list.items[0].paragraph.lines[0].glyph_runs[0].run_index = 99;
    let err = emit_pdf(&disc_bound, &bad_body_run, &fonts).unwrap_err();
    assert_eq!(err.code(), ErrorCode::PdfEmitFailed);
    assert!(err.to_string().contains("out of bounds"));

    // 6. Out-of-bounds body link_index -> PdfEmitFailed.
    let mut bad_link_idx = disc_out.layout.clone();
    let LaidOutNodeKind::List(ref mut lo_list) = bad_link_idx.nodes_mut()[0].kind else {
        panic!("expected list");
    };
    lo_list.items[0].paragraph.lines[0].link_spans[0].link_index = 99;
    let err = emit_pdf(&disc_bound, &bad_link_idx, &fonts).unwrap_err();
    assert_eq!(err.code(), ErrorCode::PdfEmitFailed);
    assert!(err.to_string().contains("link index"));

    // 7. Disc coordinate overflow (`f32::MAX` + `f32::MAX`) -> PdfEmitFailed without panicking.
    let mut bad_disc_coord = disc_out.layout.clone();
    let LaidOutNodeKind::List(ref mut lo_list) = bad_disc_coord.nodes_mut()[0].kind else {
        panic!("expected list");
    };
    lo_list.items[0].marker = LaidOutListMarker::Disc {
        center: Point {
            x: Pt::new("x", f32::MAX).unwrap(),
            y: Pt::ZERO,
        },
        diameter: Pt::new("d", f32::MAX).unwrap(),
    };
    let err = emit_pdf(&disc_bound, &bad_disc_coord, &fonts).unwrap_err();
    assert_eq!(err.code(), ErrorCode::PdfEmitFailed);
    assert!(err.to_string().contains("overflows PDF coordinate space"));

    // 7b. Square rect coordinate overflow (`f32::MAX` + `f32::MAX`) -> PdfEmitFailed without panicking.
    let sq_spec = make_doc(json!({ "type": "square", "size": 4.0 }));
    let sq_val = ingest_json(&serde_json::to_string(&sq_spec).unwrap()).unwrap();
    let sq_bound = bind_document(&sq_val, &fonts, &ImageAssets::new()).unwrap();
    let mut bad_sq_coord = layout_document(&sq_bound, &fonts).unwrap().layout;
    let LaidOutNodeKind::List(ref mut sq_list) = bad_sq_coord.nodes_mut()[0].kind else {
        panic!("expected square list");
    };
    sq_list.items[0].marker = LaidOutListMarker::Square {
        rect: Rect::new(
            Pt::new("x", f32::MAX).unwrap(),
            Pt::ZERO,
            Pt::new("w", f32::MAX).unwrap(),
            Pt::new("h", 4.0).unwrap(),
        )
        .unwrap(),
    };
    let err = emit_pdf(&sq_bound, &bad_sq_coord, &fonts).unwrap_err();
    assert_eq!(err.code(), ErrorCode::PdfEmitFailed);
    assert!(err.to_string().contains("overflows PDF coordinate space"));

    // 8. Number marker out-of-bounds run_index & marker kind mismatch -> PdfEmitFailed.
    let num_spec = make_doc(json!({ "type": "number" }));
    let num_val = ingest_json(&serde_json::to_string(&num_spec).unwrap()).unwrap();
    let num_bound = bind_document(&num_val, &fonts, &ImageAssets::new()).unwrap();
    let num_out = layout_document(&num_bound, &fonts).unwrap();

    let mut bad_num_run = num_out.layout.clone();
    let LaidOutNodeKind::List(ref mut lo_list) = bad_num_run.nodes_mut()[0].kind else {
        panic!("expected list");
    };
    let LaidOutListMarker::Number {
        ref mut paragraph, ..
    } = lo_list.items[0].marker
    else {
        panic!("expected number marker");
    };
    paragraph.lines[0].glyph_runs[0].run_index = 1;
    let err = emit_pdf(&num_bound, &bad_num_run, &fonts).unwrap_err();
    assert_eq!(err.code(), ErrorCode::PdfEmitFailed);
    assert!(err.to_string().contains("number marker glyph run index"));
}

// ---------------------------------------------------------------------------
// S10 Scenarios 4, 5, 6, 8: Pass 4 raster/EXIF/SVG emission, clipping,
// hermeticity, deduplication, empty/zero-area, and defensive PdfEmitFailed
// ---------------------------------------------------------------------------

fn assert_cm_approx(actual: [f32; 6], expected: [f32; 6], context: &str) {
    let eps = 1e-2;
    for (idx, (a, e)) in actual.iter().zip(expected.iter()).enumerate() {
        assert!(
            (a - e).abs() < eps,
            "{context}: cm[{idx}] mismatch: actual={actual:?}, expected={expected:?}"
        );
    }
}

#[test]
fn s10_scenario_4_jpeg_exif_orientations_1_to_8_preserve_dctdecode_and_exact_cm() {
    use crate::test_support::image_fixtures::{TiffByteOrder, make_jpeg_with_orientation};

    let fonts = default_latin_fonts();
    let page_h = 300.0_f32;
    let dx = 20.0_f32;
    let dy = 40.0_f32;

    for ori in 1_u16..=8 {
        let endian = if ori % 2 == 1 {
            TiffByteOrder::Little
        } else {
            TiffByteOrder::Big
        };
        let mut images = ImageAssets::new();
        images.insert("photo", make_jpeg_with_orientation(4, 2, endian, ori));

        // Box at (20, 40) with width=80 (no height) inside stack -> natural aspect determines height:
        // orientations 1..=4 (4x2 -> 2:1) => 80x40; orientations 5..=8 (2x4 -> 1:2) => 80x160.
        let spec = json!({
            "defaultPageSize": { "width": 400.0, "height": page_h },
            "themes": base_themes(),
            "defaultTheme": "light",
            "pages": [{
                "type": "page",
                "root": {
                    "type": "box",
                    "padding": { "top": dy, "right": 0.0, "bottom": 0.0, "left": dx },
                    "child": {
                        "type": "box",
                        "width": 80.0,
                        "child": { "type": "image", "key": "photo", "fit": "contain" }
                    }
                }
            }]
        });

        let pdf_bytes = compile_and_emit_with_images(&spec, &fonts, &images);
        let parsed = ParsedPdf::parse(&pdf_bytes);
        let img_ids = parsed.image_xobject_ids();
        assert_eq!(
            img_ids.len(),
            1,
            "orientation {ori} expected 1 Image XObject"
        );
        let img_dict = &parsed.obj(img_ids[0]).dict;
        assert_eq!(
            extract_name_value(img_dict, "Filter"),
            Some("DCTDecode"),
            "orientation {ori} must preserve lossless /DCTDecode passthrough: {img_dict}"
        );
        assert_eq!(extract_usize(img_dict, "Width"), Some(4));
        assert_eq!(extract_usize(img_dict, "Height"), Some(2));

        let page_id = parsed.page_ids()[0];
        let draws = parsed.xobject_draw_ops(page_id);
        assert_eq!(draws.len(), 1);
        assert_eq!(draws[0].obj_id, img_ids[0]);

        let (dw, dh) = if ori >= 5 {
            (80.0, 160.0)
        } else {
            (80.0, 40.0)
        };
        let y_top = page_h - dy;
        let y_bot = page_h - (dy + dh);
        let expected_cm = match ori {
            1 => [dw, 0.0, 0.0, dh, dx, y_bot],
            2 => [-dw, 0.0, 0.0, dh, dx + dw, y_bot],
            3 => [-dw, 0.0, 0.0, -dh, dx + dw, y_top],
            4 => [dw, 0.0, 0.0, -dh, dx, y_top],
            5 => [0.0, -dh, -dw, 0.0, dx + dw, y_top],
            6 => [0.0, -dh, dw, 0.0, dx, y_top],
            7 => [0.0, dh, dw, 0.0, dx, y_bot],
            8 => [0.0, dh, -dw, 0.0, dx + dw, y_bot],
            _ => unreachable!(),
        };
        assert_cm_approx(draws[0].cm, expected_cm, &format!("EXIF orientation {ori}"));
    }
}

#[test]
fn s10_scenario_8_fit_modes_cover_clip_rounded_box_dedup_and_zero_area() {
    use crate::test_support::image_fixtures::{make_png_rgb, make_png_rgba, make_webp_rgb};

    let fonts = default_latin_fonts();
    let mut images = ImageAssets::new();
    images.insert("hero_png", make_png_rgb(20, 10));
    images.insert("alpha_png", make_png_rgba(10, 10));
    images.insert("card_webp", make_webp_rgb(12, 6));
    #[cfg(feature = "svg")]
    {
        images.insert(
            "icon_svg",
            br##"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="20"><rect x="0" y="0" width="40" height="20" fill="#2563eb"/></svg>"##.as_slice(),
        );
        images.insert(
            "empty_svg",
            br#"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="50"></svg>"#.as_slice(),
        );
    }

    let page1_children = vec![
        // Contain inside 100x100 tight slot -> draw_rect (0, 25, 100, 50)
        json!({
            "node": {
                "type": "box",
                "width": 100.0,
                "height": 100.0,
                "align": "stretch",
                "valign": "stretch",
                "child": { "type": "image", "key": "hero_png", "fit": "contain" }
            }
        }),
        // Cover inside rounded clipped box 100x100 -> rounded clip + cover rect clip
        json!({
            "node": {
                "type": "box",
                "width": 100.0,
                "height": 100.0,
                "radius": 12.0,
                "clip": true,
                "align": "stretch",
                "valign": "stretch",
                "child": { "type": "image", "key": "hero_png", "fit": "cover" }
            }
        }),
        // Fill inside 100x100 -> draw_rect (220, 0, 100, 100)
        json!({
            "node": {
                "type": "box",
                "width": 100.0,
                "height": 100.0,
                "align": "stretch",
                "valign": "stretch",
                "child": { "type": "image", "key": "hero_png", "fit": "fill" }
            }
        }),
        // Zero-area slot -> skipped panic-free
        json!({
            "node": {
                "type": "box",
                "width": 0.0,
                "height": 100.0,
                "align": "stretch",
                "valign": "stretch",
                "child": { "type": "image", "key": "hero_png", "fit": "cover" }
            }
        }),
        #[cfg(feature = "svg")]
        json!({
            "node": {
                "type": "box",
                "width": 80.0,
                "height": 80.0,
                "align": "stretch",
                "valign": "stretch",
                "child": { "type": "image", "key": "icon_svg", "fit": "cover" }
            }
        }),
        #[cfg(feature = "svg")]
        json!({
            "node": {
                "type": "box",
                "width": 40.0,
                "child": { "type": "image", "key": "empty_svg", "fit": "cover" }
            }
        }),
    ];

    let page2_children = vec![
        // Reuse hero_png across pages (must still deduplicate to 1 Image XObject!)
        json!({
            "node": {
                "type": "box",
                "width": 80.0,
                "child": { "type": "image", "key": "hero_png", "fit": "contain" }
            }
        }),
        // RGBA PNG (creates Image XObject + SMask) and WebP
        json!({
            "node": {
                "type": "box",
                "width": 40.0,
                "child": { "type": "image", "key": "alpha_png" }
            }
        }),
        json!({
            "node": {
                "type": "box",
                "width": 60.0,
                "child": { "type": "image", "key": "card_webp" }
            }
        }),
        #[cfg(feature = "svg")]
        json!({
            "node": {
                "type": "box",
                "width": 120.0,
                "height": 40.0,
                "align": "stretch",
                "valign": "stretch",
                "child": { "type": "image", "key": "icon_svg", "fit": "fill" }
            }
        }),
    ];

    let spec = json!({
        "defaultPageSize": { "width": 600.0, "height": 200.0 },
        "themes": base_themes(),
        "defaultTheme": "light",
        "pages": [
            {
                "type": "page",
                "root": { "type": "row", "gap": 10.0, "children": page1_children }
            },
            {
                "type": "page",
                "root": { "type": "row", "gap": 10.0, "children": page2_children }
            }
        ]
    });

    let pdf_1 = compile_and_emit_with_images(&spec, &fonts, &images);
    let pdf_2 = compile_and_emit_with_images(&spec, &fonts, &images);
    assert_eq!(pdf_1, pdf_2, "repeated emits must be bit-for-bit identical");

    let parsed = ParsedPdf::parse(&pdf_1);
    let pages = parsed.page_ids();
    assert_eq!(pages.len(), 2);

    // Check hero_png deduplication: page 1 draws hero_png 3 times (4th is zero-area skipped),
    // page 2 draws hero_png once -> ALL 4 draw ops reference the EXACT same Image XObject ID!
    let p1_draws = parsed.xobject_draw_ops(pages[0]);
    let p2_draws = parsed.xobject_draw_ops(pages[1]);
    let hero_id = p1_draws[0].obj_id;
    assert_eq!(p1_draws[1].obj_id, hero_id);
    assert_eq!(p1_draws[2].obj_id, hero_id);
    assert_eq!(p2_draws[0].obj_id, hero_id);

    // Total Image XObjects: hero_png (1) + alpha_png color (1) + alpha_png SMask (1) + card_webp (1) = 4.
    assert_eq!(parsed.image_xobject_ids().len(), 4);

    // Verify exact placement cm on page 1 (page_h = 200):
    // Slot 0 (contain): rect (0,0,100,100), draw_rect (0,25,100,50) -> y_bot = 200 - 75 = 125
    assert_cm_approx(
        p1_draws[0].cm,
        [100.0, 0.0, 0.0, 50.0, 0.0, 125.0],
        "contain",
    );
    // Slot 1 (cover): rect (110,0,100,100), draw_rect (60,0,200,100) -> y_bot = 200 - 100 = 100
    assert_cm_approx(
        p1_draws[1].cm,
        [200.0, 0.0, 0.0, 100.0, 60.0, 100.0],
        "cover",
    );
    // Slot 2 (fill): rect (220,0,100,100), draw_rect (220,0,100,100) -> y_bot = 100
    assert_cm_approx(
        p1_draws[2].cm,
        [100.0, 0.0, 0.0, 100.0, 220.0, 100.0],
        "fill",
    );

    // Verify page 1 content stream contains both rounded cubic clip (`c` + `W`) and rectangular `cover` clip (`re` + `W`).
    let p1_stream = parsed.page_content_stream(pages[0]);
    let p1_tokens = tokenize_content_stream(p1_stream.as_bytes());
    let clip_count = p1_tokens
        .iter()
        .filter(|tok| matches!(tok, StreamToken::Op(op) if op == "W"))
        .count();
    let has_cubic = p1_tokens
        .iter()
        .any(|tok| matches!(tok, StreamToken::Op(op) if op == "c"));
    assert!(
        has_cubic,
        "expected rounded box clip curves in page 1 stream"
    );
    #[cfg(feature = "svg")]
    {
        // Rounded box clip (1) + hero_png cover clip (1) + icon_svg cover clip (1) = 3 clips (empty_svg emits 0!).
        assert_eq!(clip_count, 3);
        // SVG deduplication: icon_svg drawn on page 1 and page 2 emits EXACTLY 1 Form XObject (empty_svg emits 0!).
        let form_ids = parsed.form_xobject_ids();
        assert_eq!(form_ids.len(), 1);
        let svg_id = form_ids[0];
        assert_eq!(p1_draws.len(), 4); // 3 hero_png + 1 icon_svg (zero-area and empty_svg skipped!)
        assert_eq!(p1_draws[3].obj_id, svg_id);
        assert_eq!(p2_draws.len(), 4); // hero_png + alpha_png + card_webp + icon_svg
        assert_eq!(p2_draws[3].obj_id, svg_id);
    }
    #[cfg(not(feature = "svg"))]
    {
        assert_eq!(clip_count, 2); // rounded box clip + hero_png cover clip
        assert_eq!(parsed.form_xobject_ids().len(), 0);
        assert_eq!(p1_draws.len(), 3);
        assert_eq!(p2_draws.len(), 3);
    }
}

#[cfg(feature = "svg")]
#[test]
fn s10_scenario_5_svg_hermetic_fonts_and_disabled_filesystem_image_resolver() {
    use crate::test_support::image_fixtures::make_png_rgb;

    // Create a real temporary PNG file on disk so a non-hermetic resolver would succeed and embed it!
    let temp_path =
        std::env::temp_dir().join(format!("f10-s10-blocked-ref-{}.png", std::process::id()));
    std::fs::write(&temp_path, make_png_rgb(8, 8)).unwrap();
    let temp_href = temp_path.to_string_lossy().into_owned();

    let fonts = default_latin_fonts();
    let mut images = ImageAssets::new();
    images.insert(
        "registered_text",
        br##"<svg xmlns="http://www.w3.org/2000/svg" width="200" height="40">
            <text x="4" y="24" font-family="Instrument Sans" font-size="14" fill="#111827">Hermetic SVG</text>
        </svg>"##
            .as_slice(),
    );
    images.insert(
        "os_font_text",
        br##"<svg xmlns="http://www.w3.org/2000/svg" width="200" height="40">
            <text x="4" y="24" font-family="Arial, DejaVu Sans, Liberation Sans, Noto Sans, Helvetica" font-size="14" fill="#111827">Host OS Leak</text>
        </svg>"##
            .as_slice(),
    );
    images.insert(
        "blocked_external_images",
        format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="120" height="60">
                <rect x="0" y="0" width="120" height="60" fill="#e5e7eb"/>
                <image href="/etc/hosts" x="0" y="0" width="40" height="40"/>
                <image href="{temp_href}" x="40" y="0" width="40" height="40"/>
            </svg>"##
        )
        .into_bytes(),
    );

    let spec = json!({
        "defaultPageSize": { "width": 300.0, "height": 200.0 },
        "themes": base_themes(),
        "defaultTheme": "light",
        "pages": [
            {
                "type": "page",
                "root": { "type": "image", "key": "registered_text", "fit": "contain" }
            },
            {
                "type": "page",
                "root": { "type": "image", "key": "os_font_text", "fit": "contain" }
            },
            {
                "type": "page",
                "root": { "type": "image", "key": "blocked_external_images", "fit": "contain" }
            }
        ]
    });

    let pdf_bytes = compile_and_emit_with_images(&spec, &fonts, &images);
    let _ = std::fs::remove_file(&temp_path);

    let parsed = ParsedPdf::parse(&pdf_bytes);
    let pages = parsed.page_ids();
    assert_eq!(pages.len(), 3);

    // Page 1: Registered FontSet font embeds and extracts cleanly!
    let p1_text = parsed.extract_page_text(pages[0]);
    assert!(
        p1_text.contains("Hermetic SVG"),
        "expected registered SVG text extraction, got {p1_text:?}"
    );

    // Page 2: Unregistered host OS fonts MUST NOT resolve from the host OS!
    let p2_text = parsed.extract_page_text(pages[1]);
    assert!(
        p2_text.is_empty(),
        "expected unregistered OS font SVG to extract no text, got {p2_text:?}"
    );

    // Page 3: External file <image href="/etc/hosts"> and real temp PNG path embed ZERO Image XObjects!
    assert_eq!(
        parsed.image_xobject_ids().len(),
        0,
        "external filesystem <image> refs must not embed any Image XObject"
    );
    assert_eq!(parsed.form_xobject_ids().len(), 2); // registered_text + blocked_external_images (os_font_text is empty!)
}

#[test]
fn s10_defensive_image_pdf_emit_failed_paths() {
    use crate::compiler::bind::ImageAssetId;
    use crate::test_support::image_fixtures::make_png_rgb;

    let fonts = default_latin_fonts();
    let mut images = ImageAssets::new();
    images.insert("ok", make_png_rgb(4, 2));

    let spec = json!({
        "defaultPageSize": { "width": 200.0, "height": 100.0 },
        "themes": base_themes(),
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "root": { "type": "image", "key": "ok" }
        }]
    });
    let validated = ingest_json(&serde_json::to_string(&spec).unwrap()).unwrap();
    let bound = bind_document(&validated, &fonts, &images).unwrap();
    let base_layout = layout_document(&bound, &fonts).unwrap().layout;

    // 1. Layout kind mismatch on BoundNode::Image -> PdfEmitFailed.
    let mut bad_kind = base_layout.clone();
    bad_kind.nodes_mut()[0].kind = LaidOutNodeKind::Rule;
    let err = emit_pdf(&bound, &bad_kind, &fonts).unwrap_err();
    assert_eq!(err.code(), ErrorCode::PdfEmitFailed);
    assert!(
        err.to_string()
            .contains("layout kind mismatch for image node")
    );

    // 2. Missing ImageAssetId -> PdfEmitFailed.
    let mut bad_asset = bound.clone();
    if let BoundNode::Image(ref mut img) = bad_asset.nodes_mut()[0].kind {
        img.asset_id = ImageAssetId::new(99);
    }
    let err = emit_pdf(&bad_asset, &base_layout, &fonts).unwrap_err();
    assert_eq!(err.code(), ErrorCode::PdfEmitFailed);
    assert!(err.to_string().contains("missing bound image asset"));

    // 3. Overflowing draw_rect -> PdfEmitFailed without panicking.
    let mut overflow_layout = base_layout;
    overflow_layout.nodes_mut()[0].kind = LaidOutNodeKind::Image {
        draw_rect: Rect::new(
            Pt::new("x", f32::MAX).unwrap(),
            Pt::ZERO,
            Pt::new("w", f32::MAX).unwrap(),
            Pt::new("h", 10.0).unwrap(),
        )
        .unwrap(),
    };
    let err = emit_pdf(&bound, &overflow_layout, &fonts).unwrap_err();
    assert_eq!(err.code(), ErrorCode::PdfEmitFailed);
    assert!(err.to_string().contains("overflows PDF coordinate space"));

    // 4. Page-wide page_bbox accumulation catches sibling raster draws whose individual rects
    // fit in f32 ([-2e38..-1e38] and [1e38..2e38]) but whose page union overflows f32.
    let pair_spec = json!({
        "defaultPageSize": { "width": 200.0, "height": 100.0 },
        "themes": base_themes(),
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "root": {
                "type": "row",
                "children": [
                    { "node": { "type": "box", "width": 50.0, "child": { "type": "image", "key": "ok" } } },
                    { "node": { "type": "box", "width": 50.0, "child": { "type": "image", "key": "ok" } } }
                ]
            }
        }]
    });
    let pair_validated = ingest_json(&serde_json::to_string(&pair_spec).unwrap()).unwrap();
    let pair_bound = bind_document(&pair_validated, &fonts, &images).unwrap();
    let mut pair_layout = layout_document(&pair_bound, &fonts).unwrap().layout;
    let img_node_ids: Vec<_> = pair_bound
        .nodes()
        .iter()
        .filter_map(|n| matches!(n.kind, BoundNode::Image(_)).then_some(n.id))
        .collect();
    assert_eq!(img_node_ids.len(), 2);
    pair_layout.nodes_mut()[img_node_ids[0].as_usize()].kind = LaidOutNodeKind::Image {
        draw_rect: Rect::new(
            Pt::new("x", -2.0e38).unwrap(),
            Pt::ZERO,
            Pt::new("w", 1.0e38).unwrap(),
            Pt::new("h", 10.0).unwrap(),
        )
        .unwrap(),
    };
    pair_layout.nodes_mut()[img_node_ids[1].as_usize()].kind = LaidOutNodeKind::Image {
        draw_rect: Rect::new(
            Pt::new("x", 1.0e38).unwrap(),
            Pt::ZERO,
            Pt::new("w", 1.0e38).unwrap(),
            Pt::new("h", 10.0).unwrap(),
        )
        .unwrap(),
    };
    let err = emit_pdf(&pair_bound, &pair_layout, &fonts).unwrap_err();
    assert_eq!(err.code(), ErrorCode::PdfEmitFailed);
    assert!(
        err.to_string().contains("overflows page bounding box"),
        "expected page_bbox union overflow error, got: {err}"
    );
}

#[cfg(feature = "svg")]
#[test]
fn s10_svg_pass2_intrinsic_guards_pass4_placement_guards_and_scaled_patterns() {
    use crate::test_support::image_fixtures::encode_base64;

    let fonts = default_latin_fonts();
    let nested_wide_svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"><rect width="1e15" height="10" fill="red"/></svg>"##;
    let nested_wide_b64 = encode_base64(nested_wide_svg.as_bytes());
    let nested_in_huge_outer = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="1e30" height="1e30"><image width="10" height="10" href="data:image/svg+xml;base64,{nested_wide_b64}"/></svg>"##
    );
    let nested_in_normal_outer = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100"><image width="10" height="10" href="data:image/svg+xml;base64,{nested_wide_b64}"/></svg>"##
    );

    // 1. Intrinsic extreme SVG geometry, transforms, gradients, and unsupported `<filter>`
    // elements fail fast in Pass 2 (`compile()`) with `InvalidImageAsset` carrying exact `ast_path` & `key`.
    let pass2_repros: Vec<(&str, String)> = vec![
        (
            "wide_rect",
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"><rect x="0" y="0" width="1e38" height="10" fill="red"/></svg>"##.to_owned(),
        ),
        (
            "tiny_viewbox_huge_rect",
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="1e-20" height="1e-20"><rect width="1e30" height="1e30" fill="red"/></svg>"##.to_owned(),
        ),
        (
            "symmetric_huge_rect",
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"><rect x="-1e38" y="-1e38" width="2e38" height="2e38" fill="red"/></svg>"##.to_owned(),
        ),
        ("nested_wide_in_huge_outer", nested_in_huge_outer),
        ("nested_wide_in_normal_outer", nested_in_normal_outer),
        (
            "simple_clip_path_scaled_huge",
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"><defs><clipPath id="c"><rect width="1e38" height="10"/></clipPath></defs><g transform="scale(100)" clip-path="url(#c)"><rect width="10" height="10" fill="red"/></g></svg>"##.to_owned(),
        ),
        (
            "simple_clip_path_scaled_envelope",
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"><defs><clipPath id="c"><rect width="1e8" height="10"/></clipPath></defs><g transform="scale(100)" clip-path="url(#c)"><rect width="10" height="10" fill="red"/></g></svg>"##.to_owned(),
        ),
        (
            "complex_evenodd_clip_path",
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"><defs><clipPath id="c"><rect x="-2e38" y="0" width="10" height="10" clip-rule="evenodd"/><rect x="1e38" y="0" width="10" height="10" clip-rule="evenodd"/></clipPath></defs><g clip-path="url(#c)"><rect width="10" height="10" fill="red"/></g></svg>"##.to_owned(),
        ),
        (
            "mask_extreme_rects",
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"><defs><mask id="m"><rect x="-2e38" y="0" width="10" height="10" fill="white"/><rect x="1e38" y="0" width="10" height="10" fill="white"/></mask></defs><rect width="10" height="10" fill="red" mask="url(#m)"/></svg>"##.to_owned(),
        ),
        (
            "pattern_extreme_rects",
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"><defs><pattern id="p" width="10" height="10" patternUnits="userSpaceOnUse"><rect x="-2e38" y="0" width="10" height="10" fill="red"/><rect x="1e38" y="0" width="10" height="10" fill="blue"/></pattern></defs><rect width="10" height="10" fill="url(#p)"/></svg>"##.to_owned(),
        ),
        (
            "repeating_linear_gradient_huge_svg",
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="1e35" height="1e35"><defs><linearGradient id="g" spreadMethod="repeat" gradientUnits="userSpaceOnUse" x1="0" y1="0" x2="10" y2="0" gradientTransform="scale(1e-5)"><stop offset="0" stop-color="red"/><stop offset="1" stop-color="blue"/></linearGradient></defs><rect width="1e35" height="1e35" fill="url(#g)"/></svg>"##.to_owned(),
        ),
        (
            "repeating_linear_gradient_tiny_scale_bbox_overflow",
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="10000" height="10000"><defs><linearGradient id="g" spreadMethod="repeat" gradientUnits="userSpaceOnUse" x1="0" y1="0" x2="10" y2="0" gradientTransform="scale(1e-6)"><stop offset="0" stop-color="red"/><stop offset="1" stop-color="blue"/></linearGradient></defs><rect width="10000" height="10000" fill="url(#g)"/></svg>"##.to_owned(),
        ),
        (
            "repeating_linear_gradient_inv_tx_overflow_normal_svg",
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100"><defs><linearGradient id="g" spreadMethod="repeat" gradientUnits="userSpaceOnUse" x1="0" y1="0" x2="10" y2="0" gradientTransform="translate(1e5, 0) scale(1e-5)"><stop offset="0" stop-color="red"/><stop offset="1" stop-color="blue"/></linearGradient></defs><rect width="100" height="100" fill="url(#g)"/></svg>"##.to_owned(),
        ),
        (
            "reflecting_radial_gradient_inv_tx_overflow_normal_svg",
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100"><defs><radialGradient id="rg" spreadMethod="reflect" gradientUnits="userSpaceOnUse" cx="5" cy="5" r="5" gradientTransform="translate(1e5, 0) scale(1e-5)"><stop offset="0" stop-color="red"/><stop offset="1" stop-color="blue"/></radialGradient></defs><rect width="100" height="100" fill="url(#rg)"/></svg>"##.to_owned(),
        ),
        (
            "unsupported_svg_gaussian_blur_filter",
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100"><defs><filter id="f"><feGaussianBlur stdDeviation="2"/></filter></defs><rect x="20" y="20" width="60" height="60" fill="red" filter="url(#f)"/></svg>"##.to_owned(),
        ),
        (
            "unsupported_svg_drop_shadow_filter",
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100"><defs><filter id="f"><feDropShadow dx="1" dy="1" stdDeviation="2"/></filter></defs><rect x="20" y="20" width="60" height="60" fill="red" filter="url(#f)"/></svg>"##.to_owned(),
        ),
    ];

    for (name, svg) in pass2_repros {
        let mut images = ImageAssets::new();
        images.insert(name, svg.into_bytes());

        let spec = json!({
            "defaultPageSize": { "width": 200.0, "height": 200.0 },
            "themes": base_themes(),
            "defaultTheme": "light",
            "pages": [{
                "type": "page",
                "root": {
                    "type": "box",
                    "width": 100.0,
                    "height": 100.0,
                    "child": { "type": "image", "key": name, "fit": "cover" }
                }
            }]
        });

        let err = compile(&serde_json::to_string(&spec).unwrap(), &fonts, &images).unwrap_err();
        assert_eq!(
            err.code(),
            ErrorCode::InvalidImageAsset,
            "expected Pass 2 InvalidImageAsset for extreme SVG repro {name}, got {err:?}"
        );
        assert_eq!(err.ast_path(), Some("pages[0].root.child.key"));
    }

    // 2. Pass 4 placement guards catch valid SVGs whose outer placement scale or transformed
    // content_bbox overflows `MAX_SVG_COORD` inside a rounded clipped + semi-transparent box
    // without panicking, including the asset key in the error message.
    let mut placement_images = ImageAssets::new();
    placement_images.insert(
        "scaled_content",
        br##"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="40"><rect x="0" y="0" width="5e8" height="40" fill="#dc2626"/></svg>"##
            .as_slice(),
    );
    placement_images.insert(
        "tiny_valid_vb",
        br##"<svg xmlns="http://www.w3.org/2000/svg" width="1e-5" height="1e-5"><rect width="1e-5" height="1e-5" fill="#2563eb"/></svg>"##
            .as_slice(),
    );

    // 40pt SVG with 5e8 content rect scaled 4x -> 2e9 > 1e9 fails cleanly in Pass 4 with asset key.
    let scaled_spec = json!({
        "defaultPageSize": { "width": 200.0, "height": 200.0 },
        "themes": base_themes(),
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "root": {
                "type": "box",
                "width": 160.0,
                "height": 160.0,
                "radius": 8.0,
                "clip": true,
                "opacity": 0.5,
                "align": "stretch",
                "valign": "stretch",
                "child": { "type": "image", "key": "scaled_content", "fit": "cover" }
            }
        }]
    });
    let err = compile(
        &serde_json::to_string(&scaled_spec).unwrap(),
        &fonts,
        &placement_images,
    )
    .unwrap()
    .emit_pdf()
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::PdfEmitFailed);
    assert!(
        err.to_string().contains("image `scaled_content` (Svg)"),
        "expected asset label in placement PdfEmitFailed, got: {err}"
    );

    // 1e-5 SVG scaled to 20000pt -> sx = 2e9 > 1e9 fails cleanly in Pass 4 with asset key.
    let extreme_scale_spec = json!({
        "defaultPageSize": { "width": 20000.0, "height": 20000.0 },
        "themes": base_themes(),
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "root": { "type": "image", "key": "tiny_valid_vb", "fit": "fill" }
        }]
    });
    let err = compile(
        &serde_json::to_string(&extreme_scale_spec).unwrap(),
        &fonts,
        &placement_images,
    )
    .unwrap()
    .emit_pdf()
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::PdfEmitFailed);
    assert!(
        err.to_string().contains("image `tiny_valid_vb` (Svg)"),
        "expected asset label in scale PdfEmitFailed, got: {err}"
    );

    // 3. Sibling SVGs in a row accumulate page_bbox cleanly; valid + placement-overflow sibling fails cleanly.
    let mut sibling_images = ImageAssets::new();
    sibling_images.insert(
        "left_ok",
        br##"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="40"><rect width="40" height="40" fill="#2563eb"/></svg>"##
            .as_slice(),
    );
    sibling_images.insert(
        "right_ok",
        br##"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="40"><circle cx="20" cy="20" r="18" fill="#16a34a"/></svg>"##
            .as_slice(),
    );
    sibling_images.insert(
        "right_scaled_overflow",
        br##"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="40"><rect x="0" y="0" width="6e8" height="40" fill="#dc2626"/></svg>"##
            .as_slice(),
    );

    let ok_row_spec = json!({
        "defaultPageSize": { "width": 200.0, "height": 100.0 },
        "themes": base_themes(),
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "root": {
                "type": "row",
                "gap": 10.0,
                "children": [
                    { "node": { "type": "box", "width": 40.0, "child": { "type": "image", "key": "left_ok" } } },
                    { "node": { "type": "box", "width": 40.0, "child": { "type": "image", "key": "right_ok" } } }
                ]
            }
        }]
    });
    let ok_pdf = compile_and_emit_with_images(&ok_row_spec, &fonts, &sibling_images);
    assert_eq!(ParsedPdf::parse(&ok_pdf).form_xobject_ids().len(), 2);

    let bad_row_spec = json!({
        "defaultPageSize": { "width": 200.0, "height": 100.0 },
        "themes": base_themes(),
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "root": {
                "type": "row",
                "gap": 10.0,
                "children": [
                    { "node": { "type": "box", "width": 40.0, "child": { "type": "image", "key": "left_ok" } } },
                    { "node": { "type": "box", "width": 100.0, "child": { "type": "image", "key": "right_scaled_overflow" } } }
                ]
            }
        }]
    });
    let bad_row_err = compile(
        &serde_json::to_string(&bad_row_spec).unwrap(),
        &fonts,
        &sibling_images,
    )
    .unwrap()
    .emit_pdf()
    .unwrap_err();
    assert_eq!(bad_row_err.code(), ErrorCode::PdfEmitFailed);
    assert!(
        bad_row_err
            .to_string()
            .contains("image `right_scaled_overflow` (Svg)")
    );

    // 4. Regression: valid scaled `<pattern>` (validated in pattern-local space, not outer_ts)
    // compiles and emits cleanly even at large viewport scale.
    let mut valid_pat_images = ImageAssets::new();
    valid_pat_images.insert(
        "scaled_pattern",
        br##"<svg xmlns="http://www.w3.org/2000/svg" width="1" height="1"><defs><pattern id="p" width="100000" height="100000" patternUnits="userSpaceOnUse" patternTransform="scale(0.00001)"><rect width="100000" height="100000" fill="#2563eb"/></pattern></defs><rect width="1" height="1" fill="url(#p)"/></svg>"##
            .as_slice(),
    );
    let scaled_pat_spec = json!({
        "defaultPageSize": { "width": 20000.0, "height": 20000.0 },
        "themes": base_themes(),
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "root": { "type": "image", "key": "scaled_pattern", "fit": "contain" }
        }]
    });
    let pat_pdf = compile_and_emit_with_images(&scaled_pat_spec, &fonts, &valid_pat_images);
    assert_eq!(ParsedPdf::parse(&pat_pdf).form_xobject_ids().len(), 1);
}

#[cfg(feature = "svg")]
#[test]
fn s10_svg_empty_hidden_emits_zero_forms_and_valid_data_uri_renders() {
    use crate::test_support::image_fixtures::{encode_base64, make_png_rgb};

    let fonts = default_latin_fonts();
    let mut empty_images = ImageAssets::new();
    empty_images.insert(
        "empty_group",
        br##"<svg xmlns="http://www.w3.org/2000/svg" width="80" height="40"><g></g></svg>"##
            .as_slice(),
    );
    empty_images.insert(
        "hidden_rect",
        br##"<svg xmlns="http://www.w3.org/2000/svg" width="80" height="40"><rect width="40" height="40" visibility="hidden" fill="red"/></svg>"##
            .as_slice(),
    );
    empty_images.insert(
        "paintless_rect",
        br##"<svg xmlns="http://www.w3.org/2000/svg" width="80" height="40"><rect width="40" height="40" fill="none" stroke="none"/></svg>"##
            .as_slice(),
    );

    let empty_spec = json!({
        "defaultPageSize": { "width": 300.0, "height": 120.0 },
        "themes": base_themes(),
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "root": {
                "type": "row",
                "gap": 8.0,
                "children": [
                    { "node": { "type": "box", "width": 80.0, "child": { "type": "image", "key": "empty_group" } } },
                    { "node": { "type": "box", "width": 80.0, "child": { "type": "image", "key": "hidden_rect" } } },
                    { "node": { "type": "box", "width": 80.0, "child": { "type": "image", "key": "paintless_rect" } } }
                ]
            }
        }]
    });
    let empty_pdf = compile_and_emit_with_images(&empty_spec, &fonts, &empty_images);
    let parsed_empty = ParsedPdf::parse(&empty_pdf);
    assert_eq!(
        parsed_empty.form_xobject_ids().len(),
        0,
        "empty/hidden/paintless SVGs must emit zero Form XObjects"
    );

    // Valid embedded data:image/png inside SVG compiles and embeds cleanly.
    let valid_png = make_png_rgb(8, 8);
    let mut data_images = ImageAssets::new();
    data_images.insert(
        "data_png_svg",
        format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="60" height="60"><image width="60" height="60" href="data:image/png;base64,{}"/></svg>"##,
            encode_base64(&valid_png)
        )
        .into_bytes(),
    );
    let data_spec = json!({
        "defaultPageSize": { "width": 200.0, "height": 120.0 },
        "themes": base_themes(),
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "root": { "type": "box", "width": 60.0, "child": { "type": "image", "key": "data_png_svg" } }
        }]
    });
    let data_pdf = compile_and_emit_with_images(&data_spec, &fonts, &data_images);
    let parsed_data = ParsedPdf::parse(&data_pdf);
    assert_eq!(parsed_data.form_xobject_ids().len(), 1);
    assert_eq!(parsed_data.image_xobject_ids().len(), 1);
}

#[test]
fn s12_scenario_4_table_pdf_emission_paint_order_borders_fills_links_clip_and_determinism() {
    let fonts = default_latin_fonts();
    let mut themes = base_themes();
    themes["light"]["textStyles"]["tblNum"] = json!({
        "fontRole": "sans",
        "size": 9.0,
        "weight": 400,
        "leading": 12.0,
        "color": "ink",
        "linkColor": "accent",
        "linkUnderline": false,
        "tnum": true
    });
    themes["light"]["textStyles"]["tblHdr"] = json!({
        "fontRole": "sans",
        "size": 9.0,
        "weight": 700,
        "leading": 12.0,
        "color": "bg"
    });
    themes["light"]["tableStyles"] = json!({
        "showcase": {
            "cellPadding": { "top": 4.0, "right": 6.0, "bottom": 4.0, "left": 6.0 },
            "headerPadding": { "top": 5.0, "right": 6.0, "bottom": 5.0, "left": 6.0 },
            "textStyle": "tblNum",
            "headerTextStyle": "tblHdr",
            "baseFill": { "type": "solid", "color": "bg" },
            "headerFill": { "type": "solid", "color": "ink" },
            "stripeFill": { "type": "solid", "color": "surface" },
            "sectionFill": { "type": "solid", "color": "border" },
            "subtotalFill": { "type": "solid", "color": "surface" },
            "totalFill": { "type": "solid", "color": "surface" },
            "topRule": { "type": "solid", "weight": 1.0, "color": "ink" },
            "headerRowRule": { "type": "dashed", "weight": 0.5, "color": "border" },
            "headerBottom": { "type": "solid", "weight": 1.0, "color": "ink" },
            "rowRule": { "type": "dotted", "weight": 0.5, "color": "muted" },
            "subtotalTop": { "type": "double", "weight": 0.5, "gap": 0.0, "color": "ink" },
            "totalBottom": { "type": "double", "weight": 0.5, "gap": 1.5, "color": "ink" },
            "colRule": { "type": "solid", "weight": 0.5, "color": "border" }
        },
        "doubleCol": {
            "cellPadding": { "top": 4.0, "right": 6.0, "bottom": 4.0, "left": 6.0 },
            "textStyle": "tblNum",
            "colRule": { "type": "double", "weight": 0.5, "gap": 1.0, "color": "ink" }
        }
    });

    let page0_table = json!({
        "type": "table",
        "tableStyle": "showcase",
        "label": "main-tbl",
        "columns": [
            { "width": { "type": "pt", "value": 120.0 } },
            { "width": { "type": "fr", "weight": 1.0 }, "align": "end" },
            { "width": { "type": "fr", "weight": 1.0 }, "align": "end" }
        ],
        "headers": [
            {
                "cells": [
                    { "runs": [{ "type": "text", "text": "Line Item" }] },
                    { "colSpan": 2, "align": "center", "runs": [{ "type": "text", "text": "FY24-FY25" }] }
                ]
            },
            {
                "cells": [
                    { "runs": [{ "type": "text", "text": "Segment" }] },
                    { "runs": [{ "type": "text", "text": "FY24" }] },
                    { "runs": [{ "type": "text", "text": "FY25" }] }
                ]
            }
        ],
        "rows": [
            {
                "cells": [
                    {
                        "runs": [{
                            "type": "link",
                            "href": "https://example.com/financials",
                            "runs": [{ "type": "text", "text": "North America Core Software Revenue" }]
                        }]
                    },
                    {
                        "fill": {
                            "type": "linearGradient",
                            "start": { "x": 0.0, "y": 0.0 },
                            "end": { "x": 1.0, "y": 0.0 },
                            "stops": [
                                { "offset": 0.0, "color": "bg" },
                                { "offset": 1.0, "color": "surface" }
                            ]
                        },
                        "runs": [{ "type": "text", "text": "1,111.00" }]
                    },
                    {
                        "runs": [{
                            "type": "link",
                            "href": "#notes",
                            "runs": [{ "type": "text", "text": "8,888.00" }]
                        }]
                    }
                ]
            },
            {
                "cells": [
                    { "runs": [{ "type": "text", "text": "Services" }] },
                    { "runs": [{ "type": "text", "text": "222.00" }] },
                    { "runs": [{ "type": "text", "text": "333.00" }] }
                ]
            },
            {
                "kind": "section",
                "cells": [
                    { "colSpan": 3, "runs": [{ "type": "text", "text": "Summary Section" }] }
                ]
            },
            {
                "kind": "subtotal",
                "cells": [
                    { "runs": [{ "type": "text", "text": "Subtotal" }] },
                    { "runs": [{ "type": "text", "text": "1,333.00" }] },
                    { "runs": [{ "type": "text", "text": "9,221.00" }] }
                ]
            },
            {
                "kind": "total",
                "cells": [
                    { "runs": [{ "type": "text", "text": "Total" }] },
                    { "runs": [{ "type": "text", "text": "1,333.00" }] },
                    { "runs": [{ "type": "text", "text": "9,221.00" }] }
                ]
            }
        ]
    });

    let page1_table = json!({
        "type": "table",
        "tableStyle": "doubleCol",
        "columns": [
            { "width": { "type": "fr", "weight": 1.0 } },
            { "width": { "type": "fr", "weight": 1.0 } }
        ],
        "rows": [{
            "cells": [
                {
                    "runs": [{
                        "type": "link",
                        "href": "#tables",
                        "runs": [{ "type": "text", "text": "Back" }]
                    }]
                },
                { "runs": [{ "type": "text", "text": "Note 1" }] }
            ]
        }]
    });

    let spec = json!({
        "defaultPageSize": { "width": 500.0, "height": 500.0 },
        "themes": themes,
        "defaultTheme": "light",
        "pages": [
            {
                "type": "page",
                "id": "tables",
                "root": {
                    "type": "box",
                    "padding": { "top": 20.0, "right": 20.0, "bottom": 20.0, "left": 20.0 },
                    "align": "start",
                    "valign": "start",
                    "child": {
                        "type": "box",
                        "width": 300.0,
                        "align": "stretch",
                        "child": page0_table
                    }
                }
            },
            {
                "type": "page",
                "id": "notes",
                "size": { "width": 300.0, "height": 200.0 },
                "root": {
                    "type": "box",
                    "padding": { "top": 16.0, "right": 16.0, "bottom": 16.0, "left": 16.0 },
                    "align": "start",
                    "valign": "start",
                    "child": {
                        "type": "box",
                        "width": 180.0,
                        "height": 60.0,
                        "radius": 8.0,
                        "clip": true,
                        "align": "stretch",
                        "stroke": {
                            "top": { "weight": 0.5, "color": "ink" },
                            "right": { "weight": 0.5, "color": "ink" },
                            "bottom": { "weight": 0.5, "color": "ink" },
                            "left": { "weight": 0.5, "color": "ink" }
                        },
                        "child": page1_table
                    }
                }
            }
        ]
    });

    // Bit-for-bit determinism across fresh compiles.
    let pdf_a = compile_and_emit(&spec, &fonts);
    let pdf_b = compile_and_emit(&spec, &fonts);
    assert_eq!(pdf_a, pdf_b);

    // Inspect exact layout coordinates to cross-check PDF stream coordinates.
    let validated = ingest_json(&serde_json::to_string(&spec).unwrap()).unwrap();
    let bound = bind_document(&validated, &fonts, &ImageAssets::new()).unwrap();
    let layout_out = layout_document(&bound, &fonts).unwrap();
    assert!(layout_out.diagnostics.is_empty());
    let tbl_id = bound
        .nodes()
        .iter()
        .find(|n| n.label.as_deref() == Some("main-tbl"))
        .unwrap()
        .id;
    let tbl_node = layout_out.layout.node(tbl_id).unwrap();
    let LaidOutNodeKind::Table(lo_tbl) = &tbl_node.kind else {
        panic!("expected LaidOutNodeKind::Table");
    };
    let tx = tbl_node.rect.x().get();
    let ty = tbl_node.rect.y().get();
    assert_approx(tx, 20.0, 0.001, "table x");
    assert_approx(ty, 20.0, 0.001, "table y");

    let parsed = ParsedPdf::parse(&pdf_a);
    let pages = parsed.page_ids();
    assert_eq!(pages.len(), 2);

    // 1. Verify cell-local LinearGradient shading coordinates match row 2 cell 1's exact rect.
    let grad_cell = &lo_tbl.rows[2].cells[1];
    let gx1 = tx + grad_cell.rect.x().get();
    let gy1 = ty + grad_cell.rect.y().get();
    let gx2 = gx1 + grad_cell.rect.width().get();
    let has_cell_gradient = parsed.objects.values().any(|obj| {
        if extract_usize(&obj.dict, "ShadingType") != Some(2) {
            return false;
        }
        let coords = extract_f32_array(&obj.dict, "Coords");
        coords.len() == 4
            && (coords[0] - gx1).abs() < 0.05
            && (coords[1] - gy1).abs() < 0.05
            && (coords[2] - gx2).abs() < 0.05
            && (coords[3] - gy1).abs() < 0.05
    });
    assert!(
        has_cell_gradient,
        "expected cell-local /ShadingType 2 gradient at ({gx1}, {gy1}) -> ({gx2}, {gy1})"
    );

    // 2. Verify strict 4-layer paint order in page 0 content stream:
    //    cell fills (`f`) -> vertical colRule (`S`, x1 == x2) -> horizontal rules (`S`, y1 == y2) -> text (`BT`).
    let stream0 = parsed.page_content_stream(pages[0]);
    let tokens0 = tokenize_content_stream(stream0.as_bytes());
    let mut fill_indices = Vec::new();
    let mut vert_stroke_indices = Vec::new();
    let mut horiz_stroke_indices = Vec::new();
    let mut first_bt_index = None;
    let mut ops_buf: Vec<StreamToken> = Vec::new();
    let mut path_pts: Vec<(char, f32, f32)> = Vec::new();
    for (tok_idx, tok) in tokens0.iter().enumerate() {
        match tok {
            StreamToken::Op(op) => {
                match op.as_str() {
                    "m" if ops_buf.len() >= 2 => {
                        if let (StreamToken::Number(x), StreamToken::Number(y)) =
                            (&ops_buf[ops_buf.len() - 2], &ops_buf[ops_buf.len() - 1])
                        {
                            path_pts.push(('m', *x, *y));
                        }
                    }
                    "l" if ops_buf.len() >= 2 => {
                        if let (StreamToken::Number(x), StreamToken::Number(y)) =
                            (&ops_buf[ops_buf.len() - 2], &ops_buf[ops_buf.len() - 1])
                        {
                            path_pts.push(('l', *x, *y));
                        }
                    }
                    "S" => {
                        if path_pts.len() == 2 && path_pts[0].0 == 'm' && path_pts[1].0 == 'l' {
                            let (_, x1, y1) = path_pts[0];
                            let (_, x2, y2) = path_pts[1];
                            if (x1 - x2).abs() < 0.001 && (y1 - y2).abs() > 0.01 {
                                vert_stroke_indices.push(tok_idx);
                            } else if (y1 - y2).abs() < 0.001 && (x1 - x2).abs() > 0.01 {
                                horiz_stroke_indices.push(tok_idx);
                            }
                        }
                        path_pts.clear();
                    }
                    "f" | "f*" => {
                        fill_indices.push(tok_idx);
                        path_pts.clear();
                    }
                    "sh" => {
                        fill_indices.push(tok_idx);
                    }
                    "BT" if first_bt_index.is_none() => {
                        first_bt_index = Some(tok_idx);
                    }
                    "n" | "B" | "B*" => path_pts.clear(),
                    _ => {}
                }
                ops_buf.clear();
            }
            other => ops_buf.push(other.clone()),
        }
    }
    let last_fill = *fill_indices.last().expect("expected cell fill ops");
    let first_vert = *vert_stroke_indices
        .first()
        .expect("expected vertical colRule strokes");
    let last_vert = *vert_stroke_indices.last().unwrap();
    let first_horiz = *horiz_stroke_indices
        .first()
        .expect("expected horizontal rule strokes");
    let last_horiz = *horiz_stroke_indices.last().unwrap();
    let first_bt = first_bt_index.expect("expected text BT op");
    assert!(
        last_fill < first_vert,
        "all cell fills ({last_fill}) must paint before vertical colRules ({first_vert})"
    );
    assert!(
        last_vert < first_horiz,
        "all vertical colRules ({last_vert}) must paint before horizontal rules ({first_horiz})"
    );
    assert!(
        last_horiz < first_bt,
        "all horizontal rules ({last_horiz}) must paint before cell text ({first_bt})"
    );

    // 3. Verify exact dash arrays (`[4w 2w]`, `[w 2w]`), Double two-line coordinates (`gap == 0` and `gap == 1.5`),
    //    and segmented vertical colRule skipping `colSpan > 1` rows.
    let segs0 = extract_page_stroked_segments(&parsed, pages[0]);

    // Dashed headerRowRule (`weight = 0.5` -> `[2.0, 1.0]`, phase `0.0`).
    let dashed_seg = segs0
        .iter()
        .find(|s| {
            (s.y1 - s.y2).abs() < 0.001
                && (s.x2 - s.x1 - 300.0).abs() < 0.05
                && s.dash.as_ref().is_some_and(|(arr, phase)| {
                    arr.len() == 2
                        && (arr[0] - 2.0).abs() < 0.001
                        && (arr[1] - 1.0).abs() < 0.001
                        && phase.abs() < 0.001
                })
        })
        .expect("expected dashed headerRowRule with [4w 2w] = [2.0 1.0]");
    assert_approx(dashed_seg.line_width, 0.5, 0.001, "dashed weight");

    // Dotted rowRule (`weight = 0.5` -> `[0.5, 1.0]`, phase `0.0`).
    let dotted_seg = segs0
        .iter()
        .find(|s| {
            (s.y1 - s.y2).abs() < 0.001
                && (s.x2 - s.x1 - 300.0).abs() < 0.05
                && s.dash.as_ref().is_some_and(|(arr, phase)| {
                    arr.len() == 2
                        && (arr[0] - 0.5).abs() < 0.001
                        && (arr[1] - 1.0).abs() < 0.001
                        && phase.abs() < 0.001
                })
        })
        .expect("expected dotted rowRule with [w 2w] = [0.5 1.0]");
    assert_approx(dotted_seg.line_width, 0.5, 0.001, "dotted weight");

    // Double subtotalTop (`gap == 0.0`, `weight == 0.5`): two solid strokes at `origin + 0.25` and `origin + 0.75`.
    let sub_rule = lo_tbl
        .horizontal_rules
        .iter()
        .find(|r| r.boundary_index == 5)
        .expect("expected subtotalTop boundary 5");
    let sub_origin = ty + sub_rule.y.get();
    for (idx, expected_y) in [sub_origin + 0.25, sub_origin + 0.75]
        .into_iter()
        .enumerate()
    {
        assert!(
            segs0.iter().any(|s| {
                (s.y1 - expected_y).abs() < 0.005
                    && (s.y2 - expected_y).abs() < 0.005
                    && (s.x1 - tx).abs() < 0.01
                    && (s.x2 - (tx + 300.0)).abs() < 0.05
                    && (s.line_width - 0.5).abs() < 0.001
                    && s.dash.is_none()
            }),
            "missing Double(gap=0) line {idx} at y={expected_y}"
        );
    }

    // Double totalBottom (`gap == 1.5`, `weight == 0.5`): two solid strokes at `origin + 0.25` and `origin + 2.25`.
    let tot_rule = lo_tbl
        .horizontal_rules
        .iter()
        .find(|r| r.boundary_index == 7)
        .expect("expected totalBottom boundary 7");
    let tot_origin = ty + tot_rule.y.get();
    for (idx, expected_y) in [tot_origin + 0.25, tot_origin + 2.25]
        .into_iter()
        .enumerate()
    {
        assert!(
            segs0.iter().any(|s| {
                (s.y1 - expected_y).abs() < 0.005
                    && (s.y2 - expected_y).abs() < 0.005
                    && (s.x1 - tx).abs() < 0.01
                    && (s.x2 - (tx + 300.0)).abs() < 0.05
                    && (s.line_width - 0.5).abs() < 0.001
                    && s.dash.is_none()
            }),
            "missing Double(gap=1.5) line {idx} at y={expected_y}"
        );
    }

    // Vertical colRule segmentation: boundary 1 (between col 1 & col 2) is crossed by header 0 (`colSpan: 2`)
    // AND section row 4 (`colSpan: 3`), so it emits 2 separate vertical segments (rows 1..=3 and rows 5..=6).
    let boundary1_x = tx + lo_tbl.col_ends[1].get() + 0.25;
    let boundary1_segs: Vec<_> = segs0
        .iter()
        .filter(|s| (s.x1 - boundary1_x).abs() < 0.01 && (s.x2 - boundary1_x).abs() < 0.01)
        .collect();
    assert_eq!(
        boundary1_segs.len(),
        2,
        "expected boundary 1 colRule split into 2 segments around colSpan>1 rows, got {boundary1_segs:?}"
    );
    // First segment starts at row 1 (header row 1, skipping header row 0's colSpan=2).
    assert_approx(
        boundary1_segs[0].y1,
        ty + lo_tbl.rows[1].y.get(),
        0.01,
        "colRule segment 0 y1",
    );
    assert_approx(
        boundary1_segs[0].y2,
        ty + lo_tbl.rows[3].y.get() + lo_tbl.rows[3].height.get(),
        0.01,
        "colRule segment 0 y2",
    );
    // Second segment starts at row 5 (subtotal, skipping section row 4's colSpan=3).
    assert_approx(
        boundary1_segs[1].y1,
        ty + lo_tbl.rows[5].y.get(),
        0.01,
        "colRule segment 1 y1",
    );
    assert_approx(
        boundary1_segs[1].y2,
        ty + lo_tbl.rows[6].y.get() + lo_tbl.rows[6].height.get(),
        0.01,
        "colRule segment 1 y2",
    );

    // 4. Verify extracted text & multi-line external + internal link annotations on page 0.
    let p0_text = parsed.extract_page_text(pages[0]);
    for expected in [
        "Line Item",
        "FY24-FY25",
        "North America",
        "1,111.00",
        "8,888.00",
        "Total",
    ] {
        assert!(
            p0_text.contains(expected),
            "missing {expected:?} in {p0_text:?}"
        );
    }
    let p0_links = parsed.page_link_annotations(pages[0]);
    let ext_links: Vec<_> = p0_links
        .iter()
        .filter(|a| a.target == ParsedLinkTarget::Uri("https://example.com/financials".to_owned()))
        .collect();
    assert!(
        ext_links.len() >= 2,
        "expected wrapped external table cell link to emit >= 2 per-line URI annotations, got {ext_links:?}"
    );
    assert!(
        p0_links
            .iter()
            .any(|a| a.target == ParsedLinkTarget::NamedDest("notes".to_owned())),
        "expected internal #notes link annotation in table cell, got {p0_links:?}"
    );

    // 5. Verify page 1 rounded clipped box + vertical Double colRule (`gap = 1.0`, two solid vertical lines).
    let segs1 = extract_page_stroked_segments(&parsed, pages[1]);
    let vert1: Vec<_> = segs1
        .iter()
        .filter(|s| (s.x1 - s.x2).abs() < 0.001 && (s.y2 - s.y1).abs() > 1.0)
        .collect();
    assert_eq!(
        vert1.len(),
        2,
        "expected vertical Double colRule to emit 2 solid vertical lines, got {vert1:?}"
    );
    assert_approx(
        (vert1[1].x1 - vert1[0].x1).abs(),
        1.5, // weight (0.5) + gap (1.0)
        0.01,
        "vertical Double colRule center spacing",
    );
    let stream1 = parsed.page_content_stream(pages[1]);
    assert!(
        stream1.contains("W\nn"),
        "expected rounded clip path `W n` around clipped table box"
    );
    let p1_links = parsed.page_link_annotations(pages[1]);
    assert_eq!(p1_links.len(), 1);
    assert_eq!(
        p1_links[0].target,
        ParsedLinkTarget::NamedDest("tables".to_owned())
    );

    // 6. Clipped overflowed table cell links: ClipBounds trims partially visible links and drops fully clipped ones;
    //    simultaneously, `CompiledDocument::emit_pdf()` refuses the hard OVERFLOW via `EmitBlocked`.
    let clip_overflow_spec = json!({
        "defaultPageSize": { "width": 200.0, "height": 200.0 },
        "themes": themes,
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "id": "clipped",
            "root": {
                "type": "box",
                "padding": { "top": 20.0, "right": 0.0, "bottom": 0.0, "left": 20.0 },
                "align": "start",
                "valign": "start",
                "child": {
                    "type": "box",
                    "width": 120.0,
                    "height": 26.0,
                    "radius": 4.0,
                    "clip": true,
                    "align": "stretch",
                    "child": {
                        "type": "table",
                        "tableStyle": "doubleCol",
                        "columns": [{ "width": { "type": "fr", "weight": 1.0 } }],
                        "rows": [
                            {
                                "cells": [{
                                    "runs": [{
                                        "type": "link",
                                        "href": "https://visible.example",
                                        "runs": [{ "type": "text", "text": "Row 1" }]
                                    }]
                                }]
                            },
                            {
                                "cells": [{
                                    "runs": [{
                                        "type": "link",
                                        "href": "https://partially-clipped.example",
                                        "runs": [{ "type": "text", "text": "Row 2" }]
                                    }]
                                }]
                            },
                            {
                                "cells": [{
                                    "runs": [{
                                        "type": "link",
                                        "href": "https://clipped-out.example",
                                        "runs": [{ "type": "text", "text": "Row 3" }]
                                    }]
                                }]
                            }
                        ]
                    }
                }
            }
        }]
    });
    let clip_json = serde_json::to_string(&clip_overflow_spec).unwrap();
    let compiled_overflow = compile(&clip_json, &fonts, &ImageAssets::new()).unwrap();
    assert!(compiled_overflow.has_errors());
    assert!(matches!(
        compiled_overflow.emit_pdf(),
        Err(F10Error::EmitBlocked { error_count }) if error_count == NonZeroUsize::new(1).unwrap()
    ));

    // Direct Pass 4 emit verifies ClipBounds clips row 2's protruding link to `[154..180]` (PDF bottom-up)
    // and completely omits row 3's link outside `[20..46]` top-left.
    let cv = ingest_json(&clip_json).unwrap();
    let cb = bind_document(&cv, &fonts, &ImageAssets::new()).unwrap();
    let cl = layout_document(&cb, &fonts).unwrap();
    let clip_pdf = emit_pdf(&cb, &cl.layout, &fonts).unwrap();
    let clip_parsed = ParsedPdf::parse(&clip_pdf);
    let clip_links = clip_parsed.page_link_annotations(clip_parsed.page_ids()[0]);
    assert_eq!(
        clip_links.len(),
        2,
        "row 1 visible + row 2 partially clipped; row 3 outside clip box must be omitted: {clip_links:?}"
    );
    assert_eq!(
        clip_links[0].target,
        ParsedLinkTarget::Uri("https://visible.example".to_owned())
    );
    assert_eq!(
        clip_links[1].target,
        ParsedLinkTarget::Uri("https://partially-clipped.example".to_owned())
    );
    assert!(clip_links[0].rect[1] >= 153.99 && clip_links[0].rect[3] <= 180.01);
    assert_approx(
        clip_links[1].rect[1],
        154.0,
        0.05,
        "clipped row 2 link bottom",
    );
    assert_approx(clip_links[1].rect[3], 156.0, 0.05, "clipped row 2 link top");
}

#[test]
fn s12_scenario_4_synthetic_table_emit_guards() {
    use crate::compiler::bind::table::BoundTableBorder;
    use crate::compiler::layout::table::LaidOutTable;

    let fonts = default_latin_fonts();
    let mut themes = base_themes();
    themes["light"]["tableStyles"] = json!({
        "fin": {
            "cellPadding": { "top": 4.0, "right": 6.0, "bottom": 4.0, "left": 6.0 },
            "textStyle": "body",
            "baseFill": { "type": "solid", "color": "surface" },
            "topRule": { "type": "solid", "weight": 1.0, "color": "ink" },
            "colRule": { "type": "solid", "weight": 0.5, "color": "border" }
        }
    });

    let tbl_spec = json!({
        "defaultPageSize": { "width": 240.0, "height": 200.0 },
        "themes": themes,
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "root": {
                "type": "table",
                "tableStyle": "fin",
                "columns": [
                    { "width": { "type": "fr", "weight": 1.0 } },
                    { "width": { "type": "fr", "weight": 1.0 } }
                ],
                "rows": [{
                    "cells": [
                        {
                            "runs": [{
                                "type": "link",
                                "href": "https://example.com",
                                "runs": [{ "type": "text", "text": "A" }]
                            }]
                        },
                        { "runs": [{ "type": "text", "text": "B" }] }
                    ]
                }]
            }
        }]
    });
    let tbl_val = ingest_json(&serde_json::to_string(&tbl_spec).unwrap()).unwrap();
    let tbl_bound = bind_document(&tbl_val, &fonts, &ImageAssets::new()).unwrap();
    let tbl_layout = layout_document(&tbl_bound, &fonts).unwrap().layout;

    // 1. BoundNode::Table with mismatched LaidOutNodeKind::Rule -> PdfEmitFailed.
    let mut bad_kind = tbl_layout.clone();
    bad_kind.nodes_mut()[0].kind = LaidOutNodeKind::Rule;
    let err = emit_pdf(&tbl_bound, &bad_kind, &fonts).unwrap_err();
    assert_eq!(err.code(), ErrorCode::PdfEmitFailed);
    assert!(
        err.to_string()
            .contains("layout kind mismatch for table node")
    );

    // 2. BoundNode::Text with mismatched LaidOutNodeKind::Table -> PdfEmitFailed.
    let text_spec = json!({
        "defaultPageSize": { "width": 200.0, "height": 200.0 },
        "themes": themes,
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "root": {
                "type": "text",
                "textStyle": "body",
                "runs": [{ "type": "text", "text": "Hi" }]
            }
        }]
    });
    let text_val = ingest_json(&serde_json::to_string(&text_spec).unwrap()).unwrap();
    let text_bound = bind_document(&text_val, &fonts, &ImageAssets::new()).unwrap();
    let mut text_bad = layout_document(&text_bound, &fonts).unwrap().layout;
    text_bad.nodes_mut()[0].kind = LaidOutNodeKind::Table(LaidOutTable {
        col_starts: Vec::new(),
        col_ends: Vec::new(),
        tracks_total_width: Pt::ZERO,
        rows: Vec::new(),
        horizontal_rules: Vec::new(),
        vertical_rules: Vec::new(),
    });
    let err = emit_pdf(&text_bound, &text_bad, &fonts).unwrap_err();
    assert_eq!(err.code(), ErrorCode::PdfEmitFailed);
    assert!(
        err.to_string()
            .contains("layout kind mismatch for text node")
    );

    // 3. Table row count mismatch -> PdfEmitFailed.
    let mut bad_rows = tbl_layout.clone();
    let LaidOutNodeKind::Table(ref mut lo) = bad_rows.nodes_mut()[0].kind else {
        panic!("expected table");
    };
    lo.rows.clear();
    let err = emit_pdf(&tbl_bound, &bad_rows, &fonts).unwrap_err();
    assert_eq!(err.code(), ErrorCode::PdfEmitFailed);
    assert!(err.to_string().contains("table row count mismatch"));

    // 4. Table row cell count mismatch -> PdfEmitFailed.
    let mut bad_cells = tbl_layout.clone();
    let LaidOutNodeKind::Table(ref mut lo) = bad_cells.nodes_mut()[0].kind else {
        panic!("expected table");
    };
    lo.rows[0].cells.pop();
    let err = emit_pdf(&tbl_bound, &bad_cells, &fonts).unwrap_err();
    assert_eq!(err.code(), ErrorCode::PdfEmitFailed);
    assert!(err.to_string().contains("table row 0 cell count mismatch"));

    // 5. Cell fill rect overflows PDF coordinate space -> PdfEmitFailed without panicking.
    let mut bad_cell_rect = tbl_layout.clone();
    let LaidOutNodeKind::Table(ref mut lo) = bad_cell_rect.nodes_mut()[0].kind else {
        panic!("expected table");
    };
    lo.rows[0].cells[0].rect = Rect::new(
        Pt::new("x", f32::MAX).unwrap(),
        Pt::ZERO,
        Pt::new("w", f32::MAX).unwrap(),
        Pt::new("h", 10.0).unwrap(),
    )
    .unwrap();
    let err = emit_pdf(&tbl_bound, &bad_cell_rect, &fonts).unwrap_err();
    assert_eq!(err.code(), ErrorCode::PdfEmitFailed);
    assert!(err.to_string().contains("table cell fill rect"));

    // 6. Vertical border band overflows PDF coordinate space -> PdfEmitFailed.
    let mut bad_vrule = tbl_layout.clone();
    let LaidOutNodeKind::Table(ref mut lo) = bad_vrule.nodes_mut()[0].kind else {
        panic!("expected table");
    };
    lo.vertical_rules[0].y_end = Pt::new("y", f32::MAX).unwrap();
    let err = emit_pdf(&tbl_bound, &bad_vrule, &fonts).unwrap_err();
    assert_eq!(err.code(), ErrorCode::PdfEmitFailed);
    assert!(err.to_string().contains("table vertical border band"));

    // 7. Horizontal border band overflows PDF coordinate space -> PdfEmitFailed.
    let mut bad_hrule = tbl_layout.clone();
    let LaidOutNodeKind::Table(ref mut lo) = bad_hrule.nodes_mut()[0].kind else {
        panic!("expected table");
    };
    lo.horizontal_rules[0].width = Pt::new("w", f32::MAX).unwrap();
    let err = emit_pdf(&tbl_bound, &bad_hrule, &fonts).unwrap_err();
    assert_eq!(err.code(), ErrorCode::PdfEmitFailed);
    assert!(err.to_string().contains("table horizontal border band"));

    // 8. Dashed table border weight overflow (`4 * w` overflows f32) -> PdfEmitFailed.
    let mut bad_dash = tbl_layout.clone();
    let LaidOutNodeKind::Table(ref mut lo) = bad_dash.nodes_mut()[0].kind else {
        panic!("expected table");
    };
    lo.horizontal_rules[0].border = BoundTableBorder::Dashed {
        weight: Pt::positive("w", 1.0e38).unwrap(),
        color: crate::spec::Rgba {
            r: 0,
            g: 0,
            b: 0,
            a: 255,
        },
    };
    let err = emit_pdf(&tbl_bound, &bad_dash, &fonts).unwrap_err();
    assert_eq!(err.code(), ErrorCode::PdfEmitFailed);

    // 9. Table origin near f32::MAX overflows page bounding box -> PdfEmitFailed.
    let mut bad_origin = tbl_layout.clone();
    bad_origin.nodes_mut()[0].rect = Rect::new(
        Pt::new("x", f32::MAX).unwrap(),
        Pt::ZERO,
        Pt::new("w", 100.0).unwrap(),
        Pt::new("h", 40.0).unwrap(),
    )
    .unwrap();
    let err = emit_pdf(&tbl_bound, &bad_origin, &fonts).unwrap_err();
    assert_eq!(err.code(), ErrorCode::PdfEmitFailed);
    assert!(
        err.to_string().contains("overflows page bounding box"),
        "unexpected error for bad_origin: {err}"
    );

    // 9b. Table cell text origin overflows f32 (`f32::MAX` + `f32::MAX`) -> PdfEmitFailed.
    let mut bad_text_origin = tbl_layout.clone();
    bad_text_origin.nodes_mut()[0].rect = Rect::new(
        Pt::new("x", f32::MAX).unwrap(),
        Pt::ZERO,
        Pt::new("w", 100.0).unwrap(),
        Pt::new("h", 40.0).unwrap(),
    )
    .unwrap();
    let mut no_fill_bound = tbl_bound.clone();
    if let BoundNode::Table(ref mut bt) = no_fill_bound.nodes_mut()[0].kind {
        for row in &mut bt.rows {
            for cell in &mut row.cells {
                cell.fill = None;
            }
        }
    }
    let LaidOutNodeKind::Table(ref mut lo) = bad_text_origin.nodes_mut()[0].kind else {
        panic!("expected table");
    };
    lo.horizontal_rules.clear();
    lo.vertical_rules.clear();
    lo.rows[0].cells[0].text_origin.x = Pt::new("x", f32::MAX).unwrap();
    let err = emit_pdf(&no_fill_bound, &bad_text_origin, &fonts).unwrap_err();
    assert_eq!(err.code(), ErrorCode::PdfEmitFailed);
    assert!(
        err.to_string().contains("table cell text origin"),
        "unexpected error for bad_text_origin: {err}"
    );

    // 10. Out-of-bounds cell glyph run_index -> PdfEmitFailed.
    let mut bad_run = tbl_layout.clone();
    let LaidOutNodeKind::Table(ref mut lo) = bad_run.nodes_mut()[0].kind else {
        panic!("expected table");
    };
    lo.rows[0].cells[0].paragraph.lines[0].glyph_runs[0].run_index = 99;
    let err = emit_pdf(&tbl_bound, &bad_run, &fonts).unwrap_err();
    assert_eq!(err.code(), ErrorCode::PdfEmitFailed);
    assert!(err.to_string().contains("out of bounds"));

    // 11. Out-of-bounds cell link_index -> PdfEmitFailed.
    let mut bad_link = tbl_layout;
    let LaidOutNodeKind::Table(ref mut lo) = bad_link.nodes_mut()[0].kind else {
        panic!("expected table");
    };
    lo.rows[0].cells[0].paragraph.lines[0].link_spans[0].link_index = 99;
    let err = emit_pdf(&tbl_bound, &bad_link, &fonts).unwrap_err();
    assert_eq!(err.code(), ErrorCode::PdfEmitFailed);
    assert!(err.to_string().contains("link index"));
}

// ---------------------------------------------------------------------------
// S14: Debug X-Ray PDF (`emit_debug_pdf`) unit tests
// ---------------------------------------------------------------------------

fn build_renamed_face(source: &[u8], family: &str, subfamily: &str, postscript: &str) -> Vec<u8> {
    let (version, mut tables) = read_sfnt_tables(source);
    tables.retain(|(tag, _)| tag != b"name");
    tables.push((
        *b"name",
        build_utf16_name_table(family, subfamily, postscript),
    ));
    build_sfnt(version, tables)
}

fn stream_has_rgb_op(tokens: &[StreamToken], r_u8: u8, g_u8: u8, b_u8: u8, op_name: &str) -> bool {
    let er = f32::from(r_u8) / 255.0;
    let eg = f32::from(g_u8) / 255.0;
    let eb = f32::from(b_u8) / 255.0;
    tokens.windows(4).any(|w| {
        matches!(
            w,
            [
                StreamToken::Number(r),
                StreamToken::Number(g),
                StreamToken::Number(b),
                StreamToken::Op(op)
            ] if (*r - er).abs() < 0.005
                && (*g - eg).abs() < 0.005
                && (*b - eb).abs() < 0.005
                && op == op_name
        )
    })
}

fn count_rgb_op(tokens: &[StreamToken], r_u8: u8, g_u8: u8, b_u8: u8, op_name: &str) -> usize {
    let er = f32::from(r_u8) / 255.0;
    let eg = f32::from(g_u8) / 255.0;
    let eb = f32::from(b_u8) / 255.0;
    tokens
        .windows(4)
        .filter(|w| {
            matches!(
                w,
                [
                    StreamToken::Number(r),
                    StreamToken::Number(g),
                    StreamToken::Number(b),
                    StreamToken::Op(op)
                ] if (*r - er).abs() < 0.005
                    && (*g - eg).abs() < 0.005
                    && (*b - eb).abs() < 0.005
                    && op == op_name
            )
        })
        .count()
}

fn stream_has_bt(tokens: &[StreamToken]) -> bool {
    tokens
        .iter()
        .any(|t| matches!(t, StreamToken::Op(op) if op == "BT"))
}

fn s14_themes() -> Value {
    json!({
        "light": {
            "colors": {
                "bg": "#ffffff",
                "surface": "#f3f4f6",
                "ink": "#111827",
                "muted": "#6b7280",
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
            "tableStyles": {
                "financial": {
                    "cellPadding": { "top": 4.0, "right": 6.0, "bottom": 4.0, "left": 6.0 },
                    "textStyle": "body",
                    "headerTextStyle": "body",
                    "headerBottom": { "type": "solid", "weight": 1.0, "color": "ink" },
                    "rowRule": { "type": "solid", "weight": 0.5, "color": "border" }
                }
            }
        }
    })
}

#[test]
fn s14_metric_font_selection_uses_glyph_advances_and_deterministic_ranking() {
    use crate::text::TextShaper;

    // Empty FontSet -> None.
    let empty = FontSet::new();
    assert_eq!(
        select_debug_font_stack(&empty, &TextShaper::new(&empty)),
        None
    );

    // CJK-only FontSet (missing printable ASCII) -> None.
    let mut cjk_only = FontSet::new();
    cjk_only.register(build_synthetic_cjk_font()).unwrap();
    assert_eq!(
        select_debug_font_stack(&cjk_only, &TextShaper::new(&cjk_only)),
        None
    );

    // Bundled Latin fonts -> picks IBM Plex Mono first, remaining bundled families as fallbacks.
    let bundled = default_latin_fonts();
    let stack = select_debug_font_stack(&bundled, &TextShaper::new(&bundled)).unwrap();
    assert_eq!(
        stack,
        vec!["IBM Plex Mono", "Instrument Sans", "Newsreader 16pt"]
    );

    // Anti-string-heuristic falsification:
    // Register proportional Instrument Sans renamed to "Acme Mono" FIRST,
    // and monospace IBM Plex Mono renamed to "Zebra Proportional" SECOND.
    // Metric probe MUST pick "Zebra Proportional" because its glyph advances are uniform!
    let mut renamed = FontSet::new();
    renamed
        .register(build_renamed_face(
            DEFAULT_LATIN_FONTS[0].bytes,
            "Acme Mono",
            "Regular",
            "AcmeMono-Regular",
        ))
        .unwrap();
    renamed
        .register(build_renamed_face(
            DEFAULT_LATIN_FONTS[6].bytes,
            "Zebra Proportional",
            "Regular",
            "ZebraProportional-Regular",
        ))
        .unwrap();
    let stack = select_debug_font_stack(&renamed, &TextShaper::new(&renamed)).unwrap();
    assert_eq!(stack, vec!["Zebra Proportional", "Acme Mono"]);

    // Tie-breakers when no monospace is present:
    // Normal slant beats Italic-only; weight closer to 400 beats farther from 400;
    // registration order breaks exact ties.
    let mut ranking = FontSet::new();
    ranking
        .register(build_renamed_face(
            DEFAULT_LATIN_FONTS[1].bytes, // 400 Italic
            "ItalicOnly",
            "Italic",
            "ItalicOnly-Italic",
        ))
        .unwrap();
    ranking
        .register(build_renamed_face(
            DEFAULT_LATIN_FONTS[4].bytes, // 700 Normal (diff 300)
            "BoldNormal",
            "Bold",
            "BoldNormal-Bold",
        ))
        .unwrap();
    ranking
        .register(build_renamed_face(
            DEFAULT_LATIN_FONTS[2].bytes, // 500 Normal (diff 100)
            "MediumNormal",
            "Medium",
            "MediumNormal-Medium",
        ))
        .unwrap();
    ranking
        .register(build_renamed_face(
            DEFAULT_LATIN_FONTS[2].bytes, // 500 Normal (same metrics, later registration)
            "MediumLater",
            "Medium",
            "MediumLater-Medium",
        ))
        .unwrap();
    ranking.register(build_synthetic_cjk_font()).unwrap();
    let stack = select_debug_font_stack(&ranking, &TextShaper::new(&ranking)).unwrap();
    assert_eq!(
        stack,
        vec![
            "MediumNormal",
            "ItalicOnly",
            "BoldNormal",
            "MediumLater",
            "Test CJK",
        ]
    );
}

#[test]
fn s14_scenario_1_overflow_gating_pasteboard_mediabox_and_extreme_clamping() {
    let fonts = default_latin_fonts();
    let images = ImageAssets::new();
    let spec = json!({
        "metadata": { "title": "Overflow Audit" },
        "defaultPageSize": { "width": 240.0, "height": 100.0 },
        "themes": s14_themes(),
        "defaultTheme": "light",
        "pages": [
            {
                "type": "page",
                "id": "spill-v",
                "root": {
                    "type": "stack",
                    "label": "tall-stack",
                    "children": [
                        { "node": { "type": "box", "width": 180.0, "height": 60.0 } },
                        { "node": { "type": "box", "width": 180.0, "height": 56.0 } }
                    ]
                }
            },
            {
                "type": "page",
                "id": "spill-extreme",
                "root": {
                    "type": "stack",
                    "label": "extreme-stack",
                    "children": [
                        { "node": { "type": "box", "width": 200.0, "height": 400.0 } }
                    ]
                }
            },
            {
                "type": "page",
                "id": "spill-h",
                "root": {
                    "type": "row",
                    "label": "wide-row",
                    "children": [
                        { "node": { "type": "box", "width": 150.0, "height": 30.0 } },
                        { "node": { "type": "box", "width": 104.0, "height": 30.0 } }
                    ]
                }
            }
        ]
    });

    let raw = serde_json::to_string(&spec).unwrap();
    let compiled = compile(&raw, &fonts, &images).unwrap();
    assert!(compiled.has_errors());
    assert_eq!(
        compiled.emit_pdf().unwrap_err().code(),
        ErrorCode::EmitBlocked
    );

    let debug_bytes = compiled
        .emit_debug_pdf(&DebugPdfOptions::default())
        .unwrap();
    assert!(debug_bytes.starts_with(b"%PDF-1.7"));
    assert!(debug_bytes.trim_ascii_end().ends_with(b"%%EOF"));

    let parsed = ParsedPdf::parse(&debug_bytes);
    let pages = parsed.page_ids();
    assert_eq!(pages.len(), 3);
    for &pid in &pages {
        assert_eq!(parsed.page_media_box(pid), [0.0, 0.0, 288.0, 160.0]);
    }

    // Page 1: +16pt v spill onto bottom pasteboard.
    let p1_text = parsed.extract_page_text(pages[0]);
    assert!(
        p1_text.contains("Page 1 (spill-v) | 240x100pt | light | 1 error: OVERFLOW"),
        "unexpected p1 header: {p1_text}"
    );
    assert!(
        p1_text.contains("tall-stack: !OVERFLOW +16pt v"),
        "expected vertical overflow badge, got: {p1_text}"
    );
    let p1_tokens = tokenize_content_stream(parsed.page_content_stream(pages[0]).as_bytes());
    // Pasteboard #E8ECF1, error header #991B1B, overflow fill #EF4444, overflow stroke #DC2626.
    assert!(stream_has_rgb_op(&p1_tokens, 0xE8, 0xEC, 0xF1, "rg"));
    assert!(stream_has_rgb_op(&p1_tokens, 0x99, 0x1B, 0x1B, "rg"));
    assert!(stream_has_rgb_op(&p1_tokens, 0xEF, 0x44, 0x44, "rg"));
    assert!(stream_has_rgb_op(&p1_tokens, 0xDC, 0x26, 0x26, "RG"));

    // Page 2: extreme +300pt v spill clamps cleanly inside pasteboard.
    let p2_text = parsed.extract_page_text(pages[1]);
    assert!(
        p2_text.contains("extreme-stack: !OVERFLOW +300pt v"),
        "expected clamped +300pt v badge, got: {p2_text}"
    );

    // Page 3: +14pt h spill onto right pasteboard.
    let p3_text = parsed.extract_page_text(pages[2]);
    assert!(
        p3_text.contains("wide-row: !OVERFLOW +14pt h"),
        "expected horizontal overflow badge, got: {p3_text}"
    );
}

#[test]
fn s14_scenario_2_all_pass3_failure_modes_crosshairs_and_advisory_warnings() {
    let fonts = default_latin_fonts();
    let mut images = ImageAssets::new();
    images.insert(
        "px",
        crate::test_support::image_fixtures::make_png_rgb(4, 4),
    );

    let spec = json!({
        "defaultPageSize": { "width": 360.0, "height": 260.0 },
        "themes": s14_themes(),
        "defaultTheme": "light",
        "pages": [
            {
                "type": "page",
                "id": "unbounded",
                "root": {
                    "type": "stack",
                    "children": [
                        {
                            "node": {
                                "type": "layer",
                                "label": "collapsed-layer",
                                "children": []
                            }
                        },
                        {
                            "node": {
                                "type": "row",
                                "children": [
                                    {
                                        "node": {
                                            "type": "image",
                                            "label": "unbounded-img",
                                            "key": "px"
                                        }
                                    }
                                ]
                            }
                        },
                        {
                            "node": {
                                "type": "stack",
                                "label": "unbounded-flex-stack",
                                "children": [
                                    {
                                        "size": { "type": "flex", "weight": 1.0 },
                                        "node": { "type": "box", "width": 80.0, "height": 20.0 }
                                    }
                                ]
                            }
                        }
                    ]
                }
            },
            {
                "type": "page",
                "id": "grid-errs",
                "root": {
                    "type": "grid",
                    "columns": [
                        { "type": "pt", "value": 100.0 },
                        { "type": "pt", "value": 100.0 }
                    ],
                    "rows": [{ "type": "pt", "value": 40.0 }],
                    "children": [
                        {
                            "col": 0,
                            "row": 0,
                            "node": { "type": "box", "label": "first", "width": 60.0, "height": 20.0 }
                        },
                        {
                            "col": 0,
                            "row": 0,
                            "node": { "type": "box", "label": "collider", "width": 60.0, "height": 20.0 }
                        },
                        {
                            "col": 5,
                            "row": 0,
                            "node": { "type": "box", "label": "oob-box", "width": 40.0, "height": 20.0 }
                        },
                        {
                            "col": 6,
                            "row": 0,
                            "node": { "type": "box", "label": "oob-zero" }
                        }
                    ]
                }
            },
            {
                "type": "page",
                "id": "glyph-list-layer-table",
                "root": {
                    "type": "stack",
                    "gap": 4.0,
                    "children": [
                        {
                            "node": {
                                "type": "text",
                                "label": "cjk-text",
                                "textStyle": "body",
                                "runs": [{ "type": "text", "text": "Hi 中文" }]
                            }
                        },
                        {
                            "node": {
                                "type": "list",
                                "label": "narrow-list",
                                "textStyle": "body",
                                "marker": { "type": "number", "start": 100, "suffix": "." },
                                "indent": 2.0,
                                "subIndent": 8.0,
                                "items": [
                                    { "runs": [{ "type": "text", "text": "Item 中文" }] }
                                ]
                            }
                        },
                        {
                            "node": {
                                "type": "box",
                                "width": 100.0,
                                "height": 40.0,
                                "child": {
                                    "type": "layer",
                                    "label": "tight-layer",
                                    "children": [
                                        {
                                            "inset": { "top": 25.0, "right": 60.0, "bottom": 25.0, "left": 60.0 },
                                            "node": { "type": "box", "width": 10.0, "height": 10.0 }
                                        }
                                    ]
                                }
                            }
                        },
                        {
                            "node": {
                                "type": "box",
                                "width": 80.0,
                                "height": 40.0,
                                "child": {
                                    "type": "table",
                                    "label": "tight-table",
                                    "tableStyle": "financial",
                                    "columns": [{ "width": { "type": "pt", "value": 100.0 } }],
                                    "rows": [
                                        { "cells": [{ "runs": [{ "type": "text", "text": "Cell 中文" }] }] }
                                    ]
                                }
                            }
                        }
                    ]
                }
            }
        ]
    });

    let compiled = compile(&serde_json::to_string(&spec).unwrap(), &fonts, &images).unwrap();
    assert!(compiled.has_errors());
    assert_eq!(
        compiled.emit_pdf().unwrap_err().code(),
        ErrorCode::EmitBlocked
    );

    let debug_bytes = compiled
        .emit_debug_pdf(&DebugPdfOptions::default())
        .unwrap();
    let parsed = ParsedPdf::parse(&debug_bytes);
    let pages = parsed.page_ids();
    assert_eq!(pages.len(), 3);

    // Page 1: UNBOUNDED_SIZE including 0x0pt crosshair geometry (#D97706 1.25pt arms + filled diamond).
    let p1_text = parsed.extract_page_text(pages[0]);
    assert!(p1_text.contains("UNBOUNDED_SIZE"), "got: {p1_text}");
    assert!(
        p1_text.contains("collapsed-layer: !UNBOUNDED_SIZE"),
        "got: {p1_text}"
    );
    assert!(
        p1_text.contains("unbounded-img: !UNBOUNDED_SIZE"),
        "got: {p1_text}"
    );
    assert!(
        p1_text.contains("unbounded-flex-stack: !UNBOUNDED_SIZE"),
        "got: {p1_text}"
    );
    let p1_segments = extract_page_stroked_segments(&parsed, pages[0]);
    let crosshair_arms: Vec<&StrokedSegment> = p1_segments
        .iter()
        .filter(|s| {
            let len = ((s.x2 - s.x1).powi(2) + (s.y2 - s.y1).powi(2)).sqrt();
            (s.line_width - 1.25).abs() < 0.01 && (len - 16.0).abs() < 0.05 && s.dash.is_none()
        })
        .collect();
    assert!(
        crosshair_arms.len() >= 4,
        "expected >= 4 16pt (2x8pt) crosshair arms for collapsed layer & image, got {}",
        crosshair_arms.len()
    );
    let p1_tokens = tokenize_content_stream(parsed.page_content_stream(pages[0]).as_bytes());
    assert!(stream_has_rgb_op(&p1_tokens, 0xD9, 0x77, 0x06, "rg")); // filled amber diamond
    assert!(stream_has_rgb_op(&p1_tokens, 0xD9, 0x77, 0x06, "RG")); // amber crosshair / dashed border

    // Page 2: GRID_COLLISION + GRID_OUT_OF_BOUNDS (both positive-area dashed border and zero-area crosshair).
    let p2_text = parsed.extract_page_text(pages[1]);
    assert!(p2_text.contains("GRID_COLLISION"), "got: {p2_text}");
    assert!(p2_text.contains("GRID_OUT_OF_BOUNDS"), "got: {p2_text}");
    assert!(
        p2_text.contains("collider: !GRID_COLLISION"),
        "got: {p2_text}"
    );
    assert!(
        p2_text.contains("oob-box: !GRID_OUT_OF_BOUNDS"),
        "got: {p2_text}"
    );
    assert!(
        p2_text.contains("oob-zero: !GRID_OUT_OF_BOUNDS"),
        "got: {p2_text}"
    );
    let p2_tokens = tokenize_content_stream(parsed.page_content_stream(pages[1]).as_bytes());
    assert!(stream_has_rgb_op(&p2_tokens, 0xE1, 0x1D, 0x48, "rg")); // collision fill / oob-zero diamond
    assert!(stream_has_rgb_op(&p2_tokens, 0xE1, 0x1D, 0x48, "RG")); // collision / oob border

    // Page 3: MISSING_GLYPH (text/list/table), list marker-gutter OVERFLOW, layer inset OVERFLOW, table OVERFLOW.
    let p3_text = parsed.extract_page_text_allowing_notdef(pages[2]);
    assert!(
        p3_text.contains("cjk-text: !MISSING_GLYPH"),
        "got: {p3_text}"
    );
    assert!(p3_text.contains("narrow-list: !OVERFLOW"), "got: {p3_text}");
    assert!(p3_text.contains("!MISSING_GLYPH"), "got: {p3_text}");
    assert!(p3_text.contains("tight-layer: !OVERFLOW"), "got: {p3_text}");
    assert!(p3_text.contains("tight-table: !OVERFLOW"), "got: {p3_text}");

    // Synthetic ChartTooSmall + ChartLabelCollision (advisory Warning) coverage.
    let clean_spec = json!({
        "defaultPageSize": { "width": 300.0, "height": 180.0 },
        "themes": s14_themes(),
        "defaultTheme": "light",
        "pages": [
            {
                "type": "page",
                "id": "warn-only",
                "root": { "type": "box", "label": "chart-warn", "width": 120.0, "height": 80.0 }
            },
            {
                "type": "page",
                "id": "err-and-warn",
                "root": { "type": "box", "label": "chart-small", "width": 120.0, "height": 80.0 }
            }
        ]
    });
    let validated = ingest_json(&serde_json::to_string(&clean_spec).unwrap()).unwrap();
    let bound = bind_document(&validated, &fonts, &ImageAssets::new()).unwrap();
    let layout_out = layout_document(&bound, &fonts).unwrap();
    let synthetic_diags = vec![
        Diagnostic {
            code: DiagnosticCode::ChartLabelCollision,
            severity: Severity::Warning,
            page: NonZeroU32::new(1),
            page_id: Some("warn-only".to_owned()),
            node_id: Some(NodeId::new(0)),
            ast_path: Some("pages[0].root".to_owned()),
            label: Some("chart-warn".to_owned()),
            ancestor_label: None,
            message: "chart labels collide".to_owned(),
        },
        Diagnostic {
            code: DiagnosticCode::ChartTooSmall,
            severity: Severity::Error,
            page: NonZeroU32::new(2),
            page_id: Some("err-and-warn".to_owned()),
            node_id: Some(NodeId::new(1)),
            ast_path: Some("pages[1].root".to_owned()),
            label: Some("chart-small".to_owned()),
            ancestor_label: None,
            message: "chart below threshold".to_owned(),
        },
        Diagnostic {
            code: DiagnosticCode::ChartLabelCollision,
            severity: Severity::Warning,
            page: NonZeroU32::new(2),
            page_id: Some("err-and-warn".to_owned()),
            node_id: Some(NodeId::new(1)),
            ast_path: Some("pages[1].root".to_owned()),
            label: Some("chart-small".to_owned()),
            ancestor_label: None,
            message: "chart labels collide".to_owned(),
        },
    ];
    let synthetic_compiled =
        CompiledDocument::new(bound, layout_out.layout, synthetic_diags, fonts);
    let syn_pdf = synthetic_compiled
        .emit_debug_pdf(&DebugPdfOptions::default())
        .unwrap();
    let syn_parsed = ParsedPdf::parse(&syn_pdf);
    let syn_pages = syn_parsed.page_ids();
    let syn_p1_text = syn_parsed.extract_page_text(syn_pages[0]);
    assert!(
        syn_p1_text.contains("1 warning: CHART_LABEL_COLLISION"),
        "got: {syn_p1_text}"
    );
    assert!(
        syn_p1_text.contains("chart-warn: !CHART_LABEL_COLLISION"),
        "got: {syn_p1_text}"
    );
    // Warning-only page keeps dark slate header (#0F172A), NOT error red (#991B1B).
    let syn_p1_tokens =
        tokenize_content_stream(syn_parsed.page_content_stream(syn_pages[0]).as_bytes());
    assert!(stream_has_rgb_op(&syn_p1_tokens, 0x0F, 0x17, 0x2A, "rg"));
    assert!(!stream_has_rgb_op(&syn_p1_tokens, 0x99, 0x1B, 0x1B, "rg"));

    let syn_p2_text = syn_parsed.extract_page_text(syn_pages[1]);
    assert!(
        syn_p2_text.contains("1 error, 1 warning: CHART_TOO_SMALL, CHART_LABEL_COLLISION"),
        "got: {syn_p2_text}"
    );
    assert!(
        syn_p2_text.contains("chart-small: !CHART_TOO_SMALL, !CHART_LABEL_C..."),
        "expected 48-char truncated diagnostic pill, got: {syn_p2_text}"
    );
    let syn_p2_tokens =
        tokenize_content_stream(syn_parsed.page_content_stream(syn_pages[1]).as_bytes());
    assert!(stream_has_rgb_op(&syn_p2_tokens, 0x99, 0x1B, 0x1B, "rg"));
}

#[test]
fn s14_scenario_3_clean_containers_grid_tracks_slack_and_collapsed_vs_expanded() {
    let fonts = default_latin_fonts();
    let images = ImageAssets::new();
    let spec = json!({
        "defaultPageSize": { "width": 500.0, "height": 400.0 },
        "themes": s14_themes(),
        "defaultTheme": "light",
        "pages": [
            {
                "type": "page",
                "id": "flex-slide",
                "root": {
                    "type": "box",
                    "padding": { "top": 20.0, "right": 20.0, "bottom": 20.0, "left": 20.0 },
                    "align": "stretch",
                    "valign": "stretch",
                    "child": {
                        "type": "stack",
                        "label": "slide-body",
                        "align": "stretch",
                        "children": [
                            {
                                "node": {
                                    "type": "box",
                                    "label": "header",
                                    "height": 30.0,
                                    "padding": { "top": 4.0, "right": 8.0, "bottom": 4.0, "left": 8.0 },
                                    "child": {
                                        "type": "text",
                                        "textStyle": "heading",
                                        "runs": [{ "type": "text", "text": "Header" }]
                                    }
                                }
                            },
                            {
                                "size": { "type": "flex", "weight": 1.0 },
                                "node": { "type": "box" }
                            },
                            {
                                "node": {
                                    "type": "box",
                                    "label": "footer",
                                    "height": 20.0,
                                    "child": {
                                        "type": "text",
                                        "textStyle": "body",
                                        "runs": [{ "type": "text", "text": "Footer" }]
                                    }
                                }
                            }
                        ]
                    }
                }
            },
            {
                "type": "page",
                "id": "grid-and-slack",
                "root": {
                    "type": "box",
                    "padding": { "top": 16.0, "right": 16.0, "bottom": 16.0, "left": 16.0 },
                    "child": {
                        "type": "stack",
                        "label": "content-stack",
                        "gap": 12.0,
                        "children": [
                            {
                                "node": {
                                    "type": "grid",
                                    "label": "explicit-grid",
                                    "columns": [
                                        { "type": "fr", "weight": 1.0 },
                                        { "type": "fr", "weight": 1.0 }
                                    ],
                                    "rows": [
                                        { "type": "pt", "value": 40.0 },
                                        { "type": "pt", "value": 40.0 }
                                    ],
                                    "colGap": 8.0,
                                    "rowGap": 6.0,
                                    "children": [
                                        { "node": { "type": "text", "textStyle": "body", "runs": [{ "type": "text", "text": "A" }] } },
                                        { "node": { "type": "text", "textStyle": "body", "runs": [{ "type": "text", "text": "B" }] } }
                                    ]
                                }
                            },
                            {
                                "node": {
                                    "type": "grid",
                                    "label": "sparse-grid",
                                    "columns": [{ "type": "pt", "value": 120.0 }, { "type": "pt", "value": 120.0 }],
                                    "rowGap": 6.0,
                                    "children": [
                                        { "col": 0, "row": 0, "node": { "type": "box", "width": 60.0, "height": 20.0 } },
                                        { "col": 1, "row": 5, "node": { "type": "box", "width": 60.0, "height": 20.0 } }
                                    ]
                                }
                            }
                        ]
                    }
                }
            }
        ]
    });

    let compiled = compile(&serde_json::to_string(&spec).unwrap(), &fonts, &images).unwrap();
    assert!(!compiled.has_errors());
    let normal_pdf_before = compiled.emit_pdf().unwrap();
    let md = compiled
        .to_markdown(
            crate::MarkdownView::Layout,
            &crate::MarkdownOptions::default(),
        )
        .unwrap();
    assert!(
        md.contains("slack: +310pt v"),
        "expected +310pt v in md:\n{md}"
    );
    assert!(
        md.contains("slack: +200pt v"),
        "expected +200pt v in md:\n{md}"
    );

    let collapsed_bytes = compiled
        .emit_debug_pdf(&DebugPdfOptions::default())
        .unwrap();
    let expanded_bytes = compiled
        .emit_debug_pdf(&DebugPdfOptions {
            pages: None,
            wrappers: WrapperDisplay::Expanded,
        })
        .unwrap();

    // `emit_pdf()` remains bit-for-bit identical after `emit_debug_pdf()`.
    assert_eq!(normal_pdf_before, compiled.emit_pdf().unwrap());

    let collapsed_pdf = ParsedPdf::parse(&collapsed_bytes);
    let expanded_pdf = ParsedPdf::parse(&expanded_bytes);
    let c_pages = collapsed_pdf.page_ids();
    let e_pages = expanded_pdf.page_ids();
    assert_eq!(c_pages.len(), 2);
    assert_eq!(e_pages.len(), 2);

    // Page 1: header + flex(1) spacer (+310pt slack) + footer.
    let c_p1_text = collapsed_pdf.extract_page_text(c_pages[0]);
    assert!(
        c_p1_text.contains("Page 1 (flex-slide) | 500x400pt | light | OK"),
        "got: {c_p1_text}"
    );
    assert!(c_p1_text.contains("stack (slide-body)"), "got: {c_p1_text}");
    assert!(c_p1_text.contains("box (header)"), "got: {c_p1_text}");
    assert!(c_p1_text.contains("box (footer)"), "got: {c_p1_text}");
    assert!(c_p1_text.contains("slack +310pt"), "got: {c_p1_text}");

    // Page 2: explicit + sparse grids + bottom slack (+200pt).
    let c_p2_text = collapsed_pdf.extract_page_text(c_pages[1]);
    assert!(
        c_p2_text.contains("Page 2 (grid-and-slack) | 500x400pt | light | OK"),
        "got: {c_p2_text}"
    );
    assert!(
        c_p2_text.contains("grid (explicit-grid)"),
        "got: {c_p2_text}"
    );
    assert!(c_p2_text.contains("grid (sparse-grid)"), "got: {c_p2_text}");
    assert!(c_p2_text.contains("slack +200pt"), "got: {c_p2_text}");

    // Expanded outlines unlabeled single-child wrapper boxes and unlabeled leaves, so it emits
    // strictly more `#4F46E5` indigo box strokes and `#64748B` leaf strokes than Collapsed.
    let c_p1_tokens =
        tokenize_content_stream(collapsed_pdf.page_content_stream(c_pages[0]).as_bytes());
    let e_p1_tokens =
        tokenize_content_stream(expanded_pdf.page_content_stream(e_pages[0]).as_bytes());
    assert!(stream_has_rgb_op(&c_p1_tokens, 0x0F, 0x17, 0x2A, "rg"));
    assert!(stream_has_rgb_op(&c_p1_tokens, 0x06, 0xB6, 0xD4, "rg")); // cyan slack fill
    assert!(
        count_rgb_op(&e_p1_tokens, 0x4F, 0x46, 0xE5, "RG")
            > count_rgb_op(&c_p1_tokens, 0x4F, 0x46, 0xE5, "RG"),
        "Expanded mode must outline collapsed wrapper boxes"
    );
    assert!(
        count_rgb_op(&e_p1_tokens, 0x64, 0x74, 0x8B, "RG")
            > count_rgb_op(&c_p1_tokens, 0x64, 0x74, 0x8B, "RG"),
        "Expanded mode must outline unlabeled leaf nodes"
    );
}

#[test]
fn s14_scenario_4_page_filtering_remapped_links_outlines_labels_and_selector_errors() {
    let fonts = default_latin_fonts();
    let images = ImageAssets::new();
    let spec = json!({
        "defaultPageSize": { "width": 400.0, "height": 300.0 },
        "themes": s14_themes(),
        "defaultTheme": "light",
        "pages": [
            {
                "type": "page",
                "id": "p1",
                "size": { "width": 400.0, "height": 300.0 },
                "pageNumber": "A-1",
                "bookmark": "Intro",
                "root": {
                    "type": "text",
                    "textStyle": "body",
                    "runs": [
                        { "type": "link", "href": "https://example.com", "runs": [{ "type": "text", "text": "Ext" }] },
                        { "type": "text", "text": " " },
                        { "type": "link", "href": "#p2", "runs": [{ "type": "text", "text": "ToP2" }] },
                        { "type": "text", "text": " " },
                        { "type": "link", "href": "#p3", "runs": [{ "type": "text", "text": "ToP3" }] }
                    ]
                }
            },
            {
                "type": "page",
                "id": "p2",
                "size": { "width": 500.0, "height": 600.0 },
                "bookmark": "Middle",
                "root": {
                    "type": "text",
                    "textStyle": "body",
                    "runs": [{ "type": "text", "text": "Excluded middle page" }]
                }
            },
            {
                "type": "page",
                "id": "p3",
                "size": { "width": 600.0, "height": 400.0 },
                "pageNumber": "C-9",
                "bookmark": "End",
                "root": {
                    "type": "text",
                    "textStyle": "body",
                    "runs": [
                        { "type": "link", "href": "#p1", "runs": [{ "type": "text", "text": "BackToP1" }] }
                    ]
                }
            }
        ]
    });

    let compiled = compile(&serde_json::to_string(&spec).unwrap(), &fonts, &images).unwrap();
    let normal_pdf = ParsedPdf::parse(&compiled.emit_pdf().unwrap());
    let normal_pages = normal_pdf.page_ids();
    let normal_p1_links = normal_pdf.page_link_annotations(normal_pages[0]);
    let normal_p3_links = normal_pdf.page_link_annotations(normal_pages[2]);
    assert_eq!(normal_p1_links.len(), 3);
    assert_eq!(normal_p3_links.len(), 1);

    // Deduplicated ascending selection: [Id("p3"), Number(1), Id("p3")] -> [Page 1, Page 3].
    let filtered_bytes = compiled
        .emit_debug_pdf(&DebugPdfOptions {
            pages: Some(vec![
                PageSelector::Id("p3".to_owned()),
                PageSelector::Number(NonZeroU32::new(1).unwrap()),
                PageSelector::Id("p3".to_owned()),
            ]),
            wrappers: WrapperDisplay::Collapsed,
        })
        .unwrap();
    let parsed = ParsedPdf::parse(&filtered_bytes);
    let pages = parsed.page_ids();
    assert_eq!(pages.len(), 2);
    assert_eq!(parsed.page_media_box(pages[0]), [0.0, 0.0, 448.0, 360.0]);
    assert_eq!(parsed.page_media_box(pages[1]), [0.0, 0.0, 648.0, 460.0]);

    assert_eq!(
        parsed.page_labels(),
        Some(vec![(0, "A-1".to_owned()), (1, "C-9".to_owned())])
    );

    // Outlines strictly for selected pages at remapped emitted indices 0..2.
    let outlines = parsed.outlines().expect("expected /Outlines");
    assert_eq!(outlines.len(), 2);
    assert_eq!(outlines[0].title, "Intro");
    assert_eq!(outlines[0].dest.page_obj_id, pages[0]);
    assert_eq!(outlines[1].title, "End");
    assert_eq!(outlines[1].dest.page_obj_id, pages[1]);

    // Named destinations strictly for selected pages at remapped emitted indices 0..2.
    let dests = parsed.named_destinations().expect("expected /Names /Dests");
    assert_eq!(dests.len(), 2);
    assert_eq!(dests[0].name, "p1");
    assert_eq!(dests[0].dest.page_obj_id, pages[0]);
    assert_eq!(dests[1].name, "p3");
    assert_eq!(dests[1].dest.page_obj_id, pages[1]);

    // Link annotations on Page 1: `#p2` omitted; external & `#p3` preserved and translated by
    // (+PASTEBOARD_LEFT, +PASTEBOARD_BOTTOM) in PDF bottom-left space (== (+24, +36) top-left).
    let dbg_p1_links = parsed.page_link_annotations(pages[0]);
    assert_eq!(dbg_p1_links.len(), 2);
    assert_eq!(
        dbg_p1_links[0].target,
        ParsedLinkTarget::Uri("https://example.com".to_owned())
    );
    assert_eq!(
        dbg_p1_links[1].target,
        ParsedLinkTarget::NamedDest("p3".to_owned())
    );
    for (dbg, orig) in [
        (&dbg_p1_links[0], &normal_p1_links[0]),
        (&dbg_p1_links[1], &normal_p1_links[2]),
    ] {
        assert_approx(dbg.rect[0], orig.rect[0] + PASTEBOARD_LEFT, 0.05, "link x0");
        assert_approx(
            dbg.rect[1],
            orig.rect[1] + PASTEBOARD_BOTTOM,
            0.05,
            "link y0",
        );
        assert_approx(dbg.rect[2], orig.rect[2] + PASTEBOARD_LEFT, 0.05, "link x1");
        assert_approx(
            dbg.rect[3],
            orig.rect[3] + PASTEBOARD_BOTTOM,
            0.05,
            "link y1",
        );
    }

    let dbg_p3_links = parsed.page_link_annotations(pages[1]);
    assert_eq!(dbg_p3_links.len(), 1);
    assert_eq!(
        dbg_p3_links[0].target,
        ParsedLinkTarget::NamedDest("p1".to_owned())
    );
    assert_approx(
        dbg_p3_links[0].rect[0],
        normal_p3_links[0].rect[0] + PASTEBOARD_LEFT,
        0.05,
        "p3 link x0",
    );
    assert_approx(
        dbg_p3_links[0].rect[1],
        normal_p3_links[0].rect[1] + PASTEBOARD_BOTTOM,
        0.05,
        "p3 link y0",
    );

    // Invalid / empty selectors fail fast with InvalidPageSelector.
    for bad in [
        vec![],
        vec![PageSelector::Number(NonZeroU32::new(4).unwrap())],
        vec![PageSelector::Id(String::new())],
        vec![PageSelector::Id("missing-id".to_owned())],
    ] {
        let err = compiled
            .emit_debug_pdf(&DebugPdfOptions {
                pages: Some(bad),
                wrappers: WrapperDisplay::Collapsed,
            })
            .unwrap_err();
        assert_eq!(err.code(), ErrorCode::InvalidPageSelector);
    }
}

#[test]
fn s14_scenario_5_fallback_unicode_and_fontless_degradation() {
    // (a) Proportional-only + synthetic CJK font: falls back cleanly so non-ASCII Page.id & label extract.
    let mut prop_cjk = FontSet::new();
    prop_cjk.register(DEFAULT_LATIN_FONTS[0].bytes).unwrap();
    prop_cjk.register(build_synthetic_cjk_font()).unwrap();

    let spec_cjk = json!({
        "defaultPageSize": { "width": 320.0, "height": 180.0 },
        "themes": {
            "light": {
                "colors": { "ink": "#111827" },
                "fonts": { "sans": ["Instrument Sans", "Test CJK"] },
                "textStyles": {
                    "body": { "fontRole": "sans", "size": 10.0, "weight": 400, "leading": 14.0, "color": "ink" }
                },
                "tableStyles": {}
            }
        },
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "id": "中文",
            "root": {
                "type": "box",
                "label": "测试",
                "width": 140.0,
                "height": 60.0,
                "child": {
                    "type": "text",
                    "textStyle": "body",
                    "runs": [{ "type": "text", "text": "Hello" }]
                }
            }
        }]
    });
    let compiled_cjk = compile(
        &serde_json::to_string(&spec_cjk).unwrap(),
        &prop_cjk,
        &ImageAssets::new(),
    )
    .unwrap();
    let pdf_cjk = ParsedPdf::parse(
        &compiled_cjk
            .emit_debug_pdf(&DebugPdfOptions::default())
            .unwrap(),
    );
    let p_cjk = pdf_cjk.page_ids()[0];
    let text_cjk = pdf_cjk.extract_page_text(p_cjk);
    assert!(
        text_cjk.contains("Page 1 (中文)"),
        "expected non-ASCII Page.id via fallback stack, got: {text_cjk}"
    );
    assert!(
        text_cjk.contains("box (测试)"),
        "expected non-ASCII label via fallback stack, got: {text_cjk}"
    );

    // (b) Pure box/rule document compiled with empty FontSet::new() -> geometry-only debug PDF with zero BT ops.
    let empty_fonts = FontSet::new();
    let spec_fontless = json!({
        "defaultPageSize": { "width": 200.0, "height": 120.0 },
        "themes": {
            "minimal": {
                "colors": { "ink": "#111827", "accent": "#2563eb" },
                "fonts": {},
                "textStyles": {},
                "tableStyles": {}
            }
        },
        "defaultTheme": "minimal",
        "pages": [{
            "type": "page",
            "id": "no-fonts",
            "root": {
                "type": "stack",
                "children": [
                    { "node": { "type": "box", "label": "bar", "width": 240.0, "height": 30.0, "fill": { "type": "solid", "color": "accent" } } },
                    { "node": { "type": "rule", "direction": "horizontal", "weight": 1.0, "color": "ink" } }
                ]
            }
        }]
    });
    let compiled_fontless = compile(
        &serde_json::to_string(&spec_fontless).unwrap(),
        &empty_fonts,
        &ImageAssets::new(),
    )
    .unwrap();
    assert!(compiled_fontless.has_errors());
    assert_eq!(
        compiled_fontless.emit_pdf().unwrap_err().code(),
        ErrorCode::EmitBlocked
    );
    let fontless_bytes = compiled_fontless
        .emit_debug_pdf(&DebugPdfOptions::default())
        .unwrap();
    let parsed_fontless = ParsedPdf::parse(&fontless_bytes);
    let pid = parsed_fontless.page_ids()[0];
    assert_eq!(
        parsed_fontless.page_media_box(pid),
        [0.0, 0.0, 248.0, 180.0]
    );
    let tokens = tokenize_content_stream(parsed_fontless.page_content_stream(pid).as_bytes());
    assert!(
        !stream_has_bt(&tokens),
        "fontless debug PDF must emit zero BT text operators"
    );
    assert!(stream_has_rgb_op(&tokens, 0xE8, 0xEC, 0xF1, "rg")); // pasteboard
    assert!(stream_has_rgb_op(&tokens, 0x99, 0x1B, 0x1B, "rg")); // error header bar
    assert!(stream_has_rgb_op(&tokens, 0x33, 0x41, 0x55, "RG")); // trim frame
    assert!(stream_has_rgb_op(&tokens, 0xDC, 0x26, 0x26, "RG")); // overflow border
}

#[cfg(feature = "svg")]
#[test]
fn s14_debug_pdf_renders_svg_image_with_pasteboard_offset() {
    let fonts = default_latin_fonts();
    let mut images = ImageAssets::new();
    let svg = br##"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="20" viewBox="0 0 40 20"><rect x="0" y="0" width="40" height="20" fill="#2563eb"/></svg>"##;
    images.insert("logo", svg.as_slice());

    let spec = json!({
        "defaultPageSize": { "width": 200.0, "height": 120.0 },
        "themes": s14_themes(),
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "id": "svg-page",
            "root": {
                "type": "box",
                "width": 80.0,
                "height": 40.0,
                "child": {
                    "type": "image",
                    "label": "vector-logo",
                    "key": "logo"
                }
            }
        }]
    });
    let compiled = compile(&serde_json::to_string(&spec).unwrap(), &fonts, &images).unwrap();
    let bytes = compiled
        .emit_debug_pdf(&DebugPdfOptions::default())
        .unwrap();
    let parsed = ParsedPdf::parse(&bytes);
    let pid = parsed.page_ids()[0];
    assert_eq!(parsed.page_media_box(pid), [0.0, 0.0, 248.0, 180.0]);
    assert!(
        !parsed.form_xobject_ids().is_empty(),
        "expected SVG Form XObject in debug PDF"
    );
    assert!(
        parsed
            .extract_page_text(pid)
            .contains("image (vector-logo)")
    );
}

#[test]
fn s14_defensive_debug_emit_guards_non_finite_and_mismatched_pages() {
    let fonts = default_latin_fonts();
    let spec = json!({
        "defaultPageSize": { "width": 200.0, "height": 100.0 },
        "themes": s14_themes(),
        "defaultTheme": "light",
        "pages": [{ "type": "page" }]
    });
    let validated = ingest_json(&serde_json::to_string(&spec).unwrap()).unwrap();
    let bound = bind_document(&validated, &fonts, &ImageAssets::new()).unwrap();
    let layout_out = layout_document(&bound, &fonts).unwrap();

    // Huge page dimensions where page_w + 48 overflows f32 -> PdfEmitFailed (no panic).
    let mut huge_layout = layout_out.layout.clone();
    huge_layout.pages[0].size = Size::new(
        Pt::positive("w", f32::MAX).unwrap(),
        Pt::positive("h", 100.0).unwrap(),
    )
    .unwrap();
    let err = emit_debug_pdf(
        &bound,
        &huge_layout,
        &[],
        &fonts,
        &DebugPdfOptions::default(),
    )
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::PdfEmitFailed);

    // Mismatched page count -> PdfEmitFailed.
    let mut empty_layout = layout_out.layout;
    empty_layout.pages.clear();
    let err = emit_debug_pdf(
        &bound,
        &empty_layout,
        &[],
        &fonts,
        &DebugPdfOptions::default(),
    )
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::PdfEmitFailed);
}

fn extract_cyan_fill_rects(parsed: &ParsedPdf, page_id: u32) -> Vec<[f32; 4]> {
    let tokens = tokenize_content_stream(parsed.page_content_stream(page_id).as_bytes());
    let mut cyan_fill_rects: Vec<[f32; 4]> = Vec::new();
    let mut in_cyan = false;
    let mut path_pts: Vec<(f32, f32)> = Vec::new();
    let mut operands: Vec<StreamToken> = Vec::new();
    for tok in &tokens {
        match tok {
            StreamToken::Op(op) => {
                match op.as_str() {
                    "rg" if operands.len() >= 3 => {
                        let base = operands.len() - 3;
                        if let (
                            StreamToken::Number(r),
                            StreamToken::Number(g),
                            StreamToken::Number(b),
                        ) = (&operands[base], &operands[base + 1], &operands[base + 2])
                        {
                            in_cyan = (*r - 6.0 / 255.0).abs() < 0.005
                                && (*g - 182.0 / 255.0).abs() < 0.005
                                && (*b - 212.0 / 255.0).abs() < 0.005;
                        }
                    }
                    "m" | "l" if operands.len() >= 2 => {
                        let base = operands.len() - 2;
                        if let (StreamToken::Number(x), StreamToken::Number(y)) =
                            (&operands[base], &operands[base + 1])
                        {
                            path_pts.push((*x, *y));
                        }
                    }
                    "f" | "f*" => {
                        if in_cyan && !path_pts.is_empty() {
                            let min_x = path_pts.iter().map(|p| p.0).fold(f32::INFINITY, f32::min);
                            let min_y = path_pts.iter().map(|p| p.1).fold(f32::INFINITY, f32::min);
                            let max_x = path_pts
                                .iter()
                                .map(|p| p.0)
                                .fold(f32::NEG_INFINITY, f32::max);
                            let max_y = path_pts
                                .iter()
                                .map(|p| p.1)
                                .fold(f32::NEG_INFINITY, f32::max);
                            cyan_fill_rects.push([min_x, min_y, max_x - min_x, max_y - min_y]);
                        }
                        path_pts.clear();
                    }
                    "S" | "s" | "n" | "B" | "B*" | "q" | "Q" => {
                        path_pts.clear();
                    }
                    _ => {}
                }
                operands.clear();
            }
            other => operands.push(other.clone()),
        }
    }
    cyan_fill_rects
}

#[test]
fn s14_pill_nudging_non_overlapping_slack_and_mono_font_embedding() {
    let fonts = default_latin_fonts();
    let images = ImageAssets::new();

    // Document with two colliding labeled boxes at identical (0, 0) in a layer (forcing pill nudging)
    // plus a slide with header + flex(1) spacer + footer using ONLY Instrument Sans in slide content
    // so IBM Plex Mono appears in the debug PDF strictly via metric-based debug font selection.
    let spec = json!({
        "defaultPageSize": { "width": 400.0, "height": 300.0 },
        "themes": s14_themes(),
        "defaultTheme": "light",
        "pages": [
            {
                "type": "page",
                "id": "nudge",
                "root": {
                    "type": "layer",
                    "children": [
                        {
                            "inset": { "top": 20.0, "right": 0.0, "bottom": 0.0, "left": 20.0 },
                            "node": { "type": "box", "label": "card-a", "width": 80.0, "height": 40.0 }
                        },
                        {
                            "inset": { "top": 20.0, "right": 0.0, "bottom": 0.0, "left": 20.0 },
                            "node": { "type": "box", "label": "card-b", "width": 80.0, "height": 40.0 }
                        }
                    ]
                }
            },
            {
                "type": "page",
                "id": "no-footer-overlap",
                "root": {
                    "type": "stack",
                    "align": "stretch",
                    "children": [
                        { "node": { "type": "box", "label": "hdr", "height": 40.0 } },
                        { "size": { "type": "flex", "weight": 1.0 }, "node": { "type": "box" } },
                        {
                            "node": {
                                "type": "box",
                                "label": "ftr",
                                "height": 40.0,
                                "child": {
                                    "type": "text",
                                    "textStyle": "body",
                                    "runs": [{ "type": "text", "text": "Footer Copy" }]
                                }
                            }
                        }
                    ]
                }
            }
        ]
    });

    let compiled = compile(&serde_json::to_string(&spec).unwrap(), &fonts, &images).unwrap();
    let bytes = compiled
        .emit_debug_pdf(&DebugPdfOptions::default())
        .unwrap();
    let parsed = ParsedPdf::parse(&bytes);
    let pages = parsed.page_ids();

    // Verify IBM Plex Mono is actually embedded in PDF FontDescriptor (metric selection, not Instrument Sans).
    let has_plex_mono = parsed
        .objects
        .values()
        .any(|obj| obj.dict.contains("IBMPlexMono"));
    assert!(
        has_plex_mono,
        "expected IBM Plex Mono FontDescriptor in debug PDF"
    );

    // Page 1: both overlapping cards extract cleanly and their pill text matrices have distinct Y positions.
    let p1_text = parsed.extract_page_text(pages[0]);
    assert!(p1_text.contains("box (card-a)"), "got: {p1_text}");
    assert!(p1_text.contains("box (card-b)"), "got: {p1_text}");
    let p1_matrices = extract_page_text_matrices(&parsed, pages[0]);
    let pill_ys: Vec<f32> = p1_matrices
        .iter()
        .filter(|&&(size, _, _)| (size - 6.5).abs() < 0.05)
        .map(|&(_, _, y)| y)
        .collect();
    assert_eq!(pill_ys.len(), 2, "expected 2 label pills, got {pill_ys:?}");
    assert!(
        (pill_ys[0] - pill_ys[1]).abs() >= 10.0,
        "expected vertical nudging to separate colliding pills by >= pill_h, got {pill_ys:?}"
    );

    // Page 2: inspect filled cyan (#06B6D4) rect in page-local coordinates (under translate(24, 36)):
    // header is y=0..40, spacer is y=40..260 (height 220), footer is y=260..300.
    // Cyan slack fill must occupy y=40..260 and NEVER extend into footer y=260..300!
    let p2_text = parsed.extract_page_text(pages[1]);
    assert!(p2_text.contains("slack +220pt"), "got: {p2_text}");
    let cyan_fill_rects = extract_cyan_fill_rects(&parsed, pages[1]);

    // Page 2: inspect filled cyan (#06B6D4) rects in page-local coordinates:
    // header is y=0..40, spacer is y=40..260 (220pt), footer box is y=260..300 containing
    // 14pt "Footer Copy" at y=260..274 with 26pt inner slack below it at y=274..300.
    // Neither cyan slack rect may overlap "Footer Copy" (y=260..274) or each other!
    assert_eq!(
        cyan_fill_rects.len(),
        2,
        "expected stack spacer slack + footer inner slack (zero overlap), got {cyan_fill_rects:?}"
    );
    let [sx, sy, sw, sh] = cyan_fill_rects[0];
    assert_approx(sx, 0.0, 0.05, "spacer cyan x");
    assert_approx(sy, 40.0, 0.05, "spacer cyan y (starts below header)");
    assert_approx(sw, 400.0, 0.05, "spacer cyan w");
    assert_approx(
        sh,
        220.0,
        0.05,
        "spacer cyan h (stops above footer at y=260)",
    );

    let [fx, fy, fw, fh] = cyan_fill_rects[1];
    assert_approx(fx, 0.0, 0.05, "footer inner slack x");
    assert_approx(
        fy,
        274.0,
        0.05,
        "footer inner slack y (starts below 14pt footer text)",
    );
    assert_approx(fw, 400.0, 0.05, "footer inner slack w");
    assert_approx(fh, 26.0, 0.05, "footer inner slack h");
    assert!(p2_text.contains("slack +26pt"), "got: {p2_text}");
}

#[test]
fn s14_non_start_aligned_unsized_box_slack_stays_inside_owning_slot() {
    let fonts = default_latin_fonts();
    let images = ImageAssets::new();

    // Case 1: grid(2x200pt, 2x100pt, align: end, valign: end) with labeled unsized box(padding: 5) in [0, 0],
    // plus a second labeled unsized box(padding: 5, maxWidth: 100) in [1, 0].
    let grid_labeled_spec = json!({
        "defaultPageSize": { "width": 400.0, "height": 200.0 },
        "themes": s14_themes(),
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "id": "grid-labeled",
            "root": {
                "type": "grid",
                "columns": [
                    { "type": "pt", "value": 200.0 },
                    { "type": "pt", "value": 200.0 }
                ],
                "rows": [
                    { "type": "pt", "value": 100.0 },
                    { "type": "pt", "value": 100.0 }
                ],
                "align": "end",
                "valign": "end",
                "children": [
                    {
                        "col": 0,
                        "row": 0,
                        "node": {
                            "type": "box",
                            "label": "cell-box",
                            "padding": { "top": 5.0, "right": 5.0, "bottom": 5.0, "left": 5.0 },
                            "child": { "type": "box", "width": 40.0, "height": 20.0 }
                        }
                    },
                    {
                        "col": 1,
                        "row": 0,
                        "node": {
                            "type": "box",
                            "label": "capped-box",
                            "maxWidth": 100.0,
                            "padding": { "top": 5.0, "right": 5.0, "bottom": 5.0, "left": 5.0 },
                            "child": { "type": "box", "width": 40.0, "height": 20.0 }
                        }
                    }
                ]
            }
        }]
    });
    let compiled_1 = compile(
        &serde_json::to_string(&grid_labeled_spec).unwrap(),
        &fonts,
        &images,
    )
    .unwrap();
    let pdf_1 = ParsedPdf::parse(
        &compiled_1
            .emit_debug_pdf(&DebugPdfOptions::default())
            .unwrap(),
    );
    let rects_1 = extract_cyan_fill_rects(&pdf_1, pdf_1.page_ids()[0]);
    assert_eq!(rects_1.len(), 2, "got: {rects_1:?}");
    // Cell [0, 0] is [0..200] x [0..100], padding 5 -> inner avail [5..195] x [5..95], child at y=75..95.
    assert_approx(rects_1[0][0], 5.0, 0.05, "case1 cell0 x");
    assert_approx(rects_1[0][1], 5.0, 0.05, "case1 cell0 y");
    assert_approx(rects_1[0][2], 190.0, 0.05, "case1 cell0 w");
    assert_approx(rects_1[0][3], 70.0, 0.05, "case1 cell0 h");
    assert!(rects_1[0][0] + rects_1[0][2] <= 200.0);
    assert!(rects_1[0][1] + rects_1[0][3] <= 75.01);
    // Cell [1, 0] is [200..400] x [0..100], maxWidth 100, padding 5 -> avail w=90 clamped to [305..395] x [5..75].
    assert_approx(rects_1[1][0], 305.0, 0.05, "case1 cell1 capped x");
    assert_approx(rects_1[1][1], 5.0, 0.05, "case1 cell1 capped y");
    assert_approx(rects_1[1][2], 90.0, 0.05, "case1 cell1 capped w");
    assert_approx(rects_1[1][3], 70.0, 0.05, "case1 cell1 capped h");
    assert!(rects_1[1][0] >= 200.0 && rects_1[1][0] + rects_1[1][2] <= 400.0);
    assert!(rects_1[1][1] + rects_1[1][3] <= 75.01);

    // Case 2: grid(2x200pt, 2x100pt, align: end, valign: end) with unlabeled box(padding: 5) -> stack
    // under both Collapsed and Expanded.
    let grid_unlabeled_spec = json!({
        "defaultPageSize": { "width": 400.0, "height": 200.0 },
        "themes": s14_themes(),
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "id": "grid-unlabeled",
            "root": {
                "type": "grid",
                "columns": [
                    { "type": "pt", "value": 200.0 },
                    { "type": "pt", "value": 200.0 }
                ],
                "rows": [
                    { "type": "pt", "value": 100.0 },
                    { "type": "pt", "value": 100.0 }
                ],
                "align": "end",
                "valign": "end",
                "children": [
                    {
                        "col": 0,
                        "row": 0,
                        "node": {
                            "type": "box",
                            "padding": { "top": 5.0, "right": 5.0, "bottom": 5.0, "left": 5.0 },
                            "child": {
                                "type": "stack",
                                "children": [
                                    { "node": { "type": "box", "width": 80.0, "height": 20.0 } }
                                ]
                            }
                        }
                    }
                ]
            }
        }]
    });
    let compiled_2 = compile(
        &serde_json::to_string(&grid_unlabeled_spec).unwrap(),
        &fonts,
        &images,
    )
    .unwrap();
    for (wrappers, expected) in [
        (WrapperDisplay::Collapsed, [115.0, 5.0, 80.0, 70.0]),
        (WrapperDisplay::Expanded, [5.0, 5.0, 190.0, 70.0]),
    ] {
        let pdf_2 = ParsedPdf::parse(
            &compiled_2
                .emit_debug_pdf(&DebugPdfOptions {
                    pages: None,
                    wrappers,
                })
                .unwrap(),
        );
        let rects_2 = extract_cyan_fill_rects(&pdf_2, pdf_2.page_ids()[0]);
        assert_eq!(rects_2.len(), 1, "wrappers={wrappers:?}, got {rects_2:?}");
        assert_approx(rects_2[0][0], expected[0], 0.05, "case2 x");
        assert_approx(rects_2[0][1], expected[1], 0.05, "case2 y");
        assert_approx(rects_2[0][2], expected[2], 0.05, "case2 w");
        assert_approx(rects_2[0][3], expected[3], 0.05, "case2 h");
        // Strictly inside cell [0, 0] ([0..200] x [0..100]) and strictly above stack (y=75..95).
        assert!(rects_2[0][0] >= 0.0 && rects_2[0][0] + rects_2[0][2] <= 200.0);
        assert!(rects_2[0][1] >= 0.0 && rects_2[0][1] + rects_2[0][3] <= 75.01);
        let text_2 = pdf_2.extract_page_text(pdf_2.page_ids()[0]);
        assert!(text_2.contains("slack +70pt"), "got: {text_2}");
    }

    // Case 3: nested box(height: 200, valign: end) -> unlabeled box(padding: 10) -> stack(60x20)
    // on a 300x300 page under both Collapsed and Expanded.
    let nested_end_spec = json!({
        "defaultPageSize": { "width": 300.0, "height": 300.0 },
        "themes": s14_themes(),
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "id": "nested-end",
            "root": {
                "type": "box",
                "height": 200.0,
                "valign": "end",
                "child": {
                    "type": "box",
                    "padding": { "top": 10.0, "right": 10.0, "bottom": 10.0, "left": 10.0 },
                    "child": {
                        "type": "stack",
                        "children": [
                            { "node": { "type": "box", "width": 60.0, "height": 20.0 } }
                        ]
                    }
                }
            }
        }]
    });
    let compiled_3 = compile(
        &serde_json::to_string(&nested_end_spec).unwrap(),
        &fonts,
        &images,
    )
    .unwrap();
    for (wrappers, expected) in [
        (WrapperDisplay::Collapsed, [10.0, 10.0, 60.0, 160.0]),
        (WrapperDisplay::Expanded, [0.0, 0.0, 300.0, 160.0]),
    ] {
        let pdf_3 = ParsedPdf::parse(
            &compiled_3
                .emit_debug_pdf(&DebugPdfOptions {
                    pages: None,
                    wrappers,
                })
                .unwrap(),
        );
        let rects_3 = extract_cyan_fill_rects(&pdf_3, pdf_3.page_ids()[0]);
        assert_eq!(rects_3.len(), 1, "wrappers={wrappers:?}, got {rects_3:?}");
        assert_approx(rects_3[0][0], expected[0], 0.05, "case3 x");
        assert_approx(rects_3[0][1], expected[1], 0.05, "case3 y");
        assert_approx(rects_3[0][2], expected[2], 0.05, "case3 w");
        assert_approx(rects_3[0][3], expected[3], 0.05, "case3 h");
        // Strictly inside outer box height [0..200] and never overlapping child at y=160..200 / stack at y=170..190.
        assert!(rects_3[0][1] >= 0.0 && rects_3[0][1] + rects_3[0][3] <= 200.0);
        let text_3 = pdf_3.extract_page_text(pdf_3.page_ids()[0]);
        assert!(text_3.contains("slack +160pt"), "got: {text_3}");
    }
}

#[test]
fn s14_multi_diagnostic_red_border_precedence_and_overflowing_grid_guide_symmetry() {
    let fonts = default_latin_fonts();
    let images = ImageAssets::new();

    // Page 1: list triggering both non-geometric OVERFLOW (marker exceeds indent) and MISSING_GLYPH.
    // The red OVERFLOW border (#DC2626) must not be painted beneath the amber MISSING_GLYPH border (#D97706).
    // Page 2: horizontally overflowing grid inside a 160x80 box (3x80pt cols, 2x40pt rows).
    // Page 3: vertically overflowing grid inside a 160x50 box (2x80pt cols, 3x40pt rows).
    let spec = json!({
        "defaultPageSize": { "width": 300.0, "height": 200.0 },
        "themes": s14_themes(),
        "defaultTheme": "light",
        "pages": [
            {
                "type": "page",
                "id": "multi-diag",
                "root": {
                    "type": "list",
                    "label": "narrow-cjk-list",
                    "textStyle": "body",
                    "marker": { "type": "number", "start": 100, "suffix": "." },
                    "indent": 2.0,
                    "subIndent": 8.0,
                    "items": [{ "runs": [{ "type": "text", "text": "Item 中文" }] }]
                }
            },
            {
                "type": "page",
                "id": "grid-over-h",
                "root": {
                    "type": "box",
                    "width": 160.0,
                    "height": 80.0,
                    "child": {
                        "type": "grid",
                        "columns": [
                            { "type": "pt", "value": 80.0 },
                            { "type": "pt", "value": 80.0 },
                            { "type": "pt", "value": 80.0 }
                        ],
                        "rows": [
                            { "type": "pt", "value": 40.0 },
                            { "type": "pt", "value": 40.0 }
                        ],
                        "children": []
                    }
                }
            },
            {
                "type": "page",
                "id": "grid-over-v",
                "root": {
                    "type": "box",
                    "width": 160.0,
                    "height": 50.0,
                    "child": {
                        "type": "grid",
                        "columns": [
                            { "type": "pt", "value": 80.0 },
                            { "type": "pt", "value": 80.0 }
                        ],
                        "rows": [
                            { "type": "pt", "value": 40.0 },
                            { "type": "pt", "value": 40.0 },
                            { "type": "pt", "value": 40.0 }
                        ],
                        "children": []
                    }
                }
            }
        ]
    });

    let compiled = compile(&serde_json::to_string(&spec).unwrap(), &fonts, &images).unwrap();
    let bytes = compiled
        .emit_debug_pdf(&DebugPdfOptions::default())
        .unwrap();
    let parsed = ParsedPdf::parse(&bytes);
    let pages = parsed.page_ids();
    assert_eq!(pages.len(), 3);

    // Page 1: find last token index of red (#DC2626) vs amber (#D97706) stroke RGB ops.
    let p1_tokens = tokenize_content_stream(parsed.page_content_stream(pages[0]).as_bytes());
    let last_rg_pos = |r_u8: u8, g_u8: u8, b_u8: u8| -> Option<usize> {
        let er = f32::from(r_u8) / 255.0;
        let eg = f32::from(g_u8) / 255.0;
        let eb = f32::from(b_u8) / 255.0;
        p1_tokens.windows(4).rposition(|w| {
            matches!(
                w,
                [
                    StreamToken::Number(r),
                    StreamToken::Number(g),
                    StreamToken::Number(b),
                    StreamToken::Op(op)
                ] if (*r - er).abs() < 0.005
                    && (*g - eg).abs() < 0.005
                    && (*b - eb).abs() < 0.005
                    && op == "RG"
            )
        })
    };
    let last_red = last_rg_pos(0xDC, 0x26, 0x26).expect("expected red OVERFLOW border stroke");
    if let Some(last_amber) = last_rg_pos(0xD9, 0x77, 0x06) {
        assert!(
            last_red > last_amber,
            "red OVERFLOW border (pos {last_red}) must paint above amber MISSING_GLYPH border (pos {last_amber})"
        );
    }

    // Page 2: horizontal row guide (0.4pt dashed) must stop at outer.right() == 160pt, not extend to 240pt.
    let p2_guides: Vec<StrokedSegment> = extract_page_stroked_segments(&parsed, pages[1])
        .into_iter()
        .filter(|s| (s.line_width - 0.4).abs() < 0.01 && s.dash.is_some())
        .collect();
    assert!(
        !p2_guides.is_empty(),
        "expected interior grid track guides on page 2"
    );
    for seg in &p2_guides {
        assert!(
            seg.x1 >= -0.05 && seg.x2 <= 160.05 && seg.y1 >= -0.05 && seg.y2 <= 80.05,
            "page 2 grid guide exceeded outer 160x80 bounds: {seg:?}"
        );
    }

    // Page 3: vertical column guide (0.4pt dashed) must stop at outer.bottom() == 50pt, not extend to 120pt.
    let p3_guides: Vec<StrokedSegment> = extract_page_stroked_segments(&parsed, pages[2])
        .into_iter()
        .filter(|s| (s.line_width - 0.4).abs() < 0.01 && s.dash.is_some())
        .collect();
    assert!(
        !p3_guides.is_empty(),
        "expected interior grid track guides on page 3"
    );
    for seg in &p3_guides {
        assert!(
            seg.x1 >= -0.05 && seg.x2 <= 160.05 && seg.y1 >= -0.05 && seg.y2 <= 50.05,
            "page 3 grid guide exceeded outer 160x50 bounds: {seg:?}"
        );
    }
}

fn s20_chart_themes(include_cjk: bool) -> Value {
    let mut themes = base_themes();
    let role = if include_cjk {
        themes["light"]["fonts"]["cjk"] = json!(["Instrument Sans", "Test CJK"]);
        "cjk"
    } else {
        "sans"
    };
    themes["light"]["chart"] = json!({
        "fontRole": role,
        "series": ["accent", "#10b981", "#f59e0b"],
        "actualColor": "accent",
        "forecastColor": "#93c5fd",
        "positiveColor": "#166534",
        "negativeColor": "#991b1b",
        "mutedBarColor": "#a1a1a1",
        "axisColor": "border",
        "gridColor": "#e2e8f0",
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
    let dark_fonts = if include_cjk {
        json!({
            "sans": ["Instrument Sans"],
            "cjk": ["Instrument Sans", "Test CJK"]
        })
    } else {
        json!({ "sans": ["Instrument Sans"] })
    };
    themes["dark"] = json!({
        "colors": {
            "bg": "#0f172a",
            "surface": "#1e293b",
            "ink": "#f8fafc",
            "muted": "#94a3b8",
            "accent": "#38bdf8",
            "border": "#334155"
        },
        "fonts": dark_fonts,
        "textStyles": {
            "body": {
                "fontRole": "sans",
                "size": 10.0,
                "weight": 400,
                "leading": 14.0,
                "color": "ink"
            }
        },
        "tableStyles": {},
        "chart": {
            "fontRole": role,
            "series": ["accent", "#34d399"],
            "actualColor": "accent",
            "forecastColor": "#818cf8",
            "positiveColor": "#4ade80",
            "negativeColor": "#f87171",
            "mutedBarColor": "#737373",
            "axisColor": "border",
            "gridColor": "#1e293b",
            "labelColor": "ink",
            "mutedLabelColor": "muted",
            "forecastZoneFill": "#1e293b99",
            "legendCardFill": "#0f172ae6",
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
        }
    });
    themes
}

#[test]
fn s20_scenario_6_multi_page_light_dark_cjk_tnum_clipped_bars_and_determinism() {
    let mut fonts = default_latin_fonts();
    fonts.register(build_synthetic_cjk_font()).unwrap();
    let images = ImageAssets::new();

    let spec = json!({
        "metadata": { "title": "S20 Light & Dark Charts" },
        "defaultPageSize": { "width": 460.0, "height": 280.0 },
        "themes": s20_chart_themes(true),
        "defaultTheme": "light",
        "pages": [
            {
                "type": "page",
                "id": "light-chart",
                "root": {
                    "type": "box",
                    "padding": { "top": 12.0, "right": 12.0, "bottom": 12.0, "left": 12.0 },
                    "child": {
                        "type": "chart",
                        "label": "light-rev",
                        "spec": {
                            "type": "timelineBars",
                            "categories": ["FY22", "FY23", "FY24E", "FY25E"],
                            "values": [120.0, -35.0, 180.0, 215.0],
                            "forecastStart": 2,
                            "axisLabel": "Revenue ($M)",
                            "valueFmt": "${:.0f}M"
                        }
                    }
                }
            },
            {
                "type": "page",
                "id": "dark-cjk-chart",
                "theme": "dark",
                "root": {
                    "type": "box",
                    "fill": { "type": "solid", "color": "bg" },
                    "padding": { "top": 12.0, "right": 12.0, "bottom": 12.0, "left": 12.0 },
                    "child": {
                        "type": "chart",
                        "label": "dark-cjk",
                        "spec": {
                            "type": "timelineBars",
                            "categories": ["中文", "测试"],
                            "values": [60.0, 150.0],
                            "forecastStart": 1,
                            "actualLabel": "中文",
                            "forecastLabel": "测试",
                            "axisLabel": "中文",
                            "valueFmt": "{:.0f}",
                            "yLim": { "min": 0.0, "max": 100.0 },
                            "legendLoc": "upperLeft"
                        }
                    }
                }
            }
        ]
    });

    let raw = serde_json::to_string(&spec).unwrap();
    let compiled_a = compile(&raw, &fonts, &images).unwrap();
    let compiled_b = compile(&raw, &fonts, &images).unwrap();
    assert!(
        compiled_a.diagnostics().is_empty(),
        "expected zero diagnostics on valid multi-page light/dark/CJK charts, got {:?}",
        compiled_a.diagnostics()
    );

    let pdf_a = compiled_a.emit_pdf().unwrap();
    let pdf_b = compiled_b.emit_pdf().unwrap();
    assert_eq!(
        pdf_a, pdf_b,
        "chart PDF emission must be bit-for-bit deterministic"
    );
    assert!(
        pdf_a.starts_with(b"%PDF-1.7"),
        "expected valid PDF 1.7 header"
    );

    let parsed = ParsedPdf::parse(&pdf_a);
    let pages = parsed.page_ids();
    assert_eq!(pages.len(), 2);

    // Page 1 (light): ASCII categories, value labels, ticks, axis label, and auto Actual/Forecast legend.
    let p1_text = parsed.extract_page_text(pages[0]);
    for expected in [
        "FY22",
        "FY25E",
        "$120M",
        "-$35M",
        "$215M",
        "Actual",
        "Forecast",
        "Revenue ($M)",
    ] {
        assert!(
            p1_text.contains(expected),
            "expected `{expected}` in page 1 extracted text: {p1_text:?}"
        );
    }

    // Page 2 (dark + CJK + clipped bars under yLim): CJK strings and clipped bar value label recover cleanly.
    let p2_text = parsed.extract_page_text(pages[1]);
    for expected in ["中文", "测试", "60", "150", "100"] {
        assert!(
            p2_text.contains(expected),
            "expected `{expected}` in page 2 extracted text: {p2_text:?}"
        );
    }
    // Clipped plot_box bars must emit PDF clipping path (`W`) on both pages.
    let p2_tokens = tokenize_content_stream(parsed.page_content_stream(pages[1]).as_bytes());
    assert!(
        p2_tokens
            .iter()
            .any(|tok| matches!(tok, StreamToken::Op(op) if op == "W")),
        "expected ClipRect (`W`) operator in page 2 chart content stream"
    );
}

#[test]
fn s20_scenario_6_all_seven_chart_primitives_and_pdf_emit_failed_guards() {
    use crate::charts::{
        ChartPrimitive, ChartScene, ChartStroke, ChartText, ChartTextAnchor, ChartTextBaseline,
        ChartViewport, PathCommand,
    };
    use crate::spec::{Rgba, StrokeStyle};

    let fonts = default_latin_fonts();
    let images = ImageAssets::new();
    let themes = s20_chart_themes(false);

    let base_spec = json!({
        "defaultPageSize": { "width": 300.0, "height": 200.0 },
        "themes": themes,
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "root": {
                "type": "chart",
                "spec": {
                    "type": "timelineBars",
                    "categories": ["Q1"],
                    "values": [10.0],
                    "legendLoc": "none"
                }
            }
        }]
    });
    let validated = ingest_json(&serde_json::to_string(&base_spec).unwrap()).unwrap();
    let bound = bind_document(&validated, &fonts, &images).unwrap();
    let out = layout_document(&bound, &fonts).unwrap();

    let pt = |v: f32| Pt::new("test", v).unwrap();
    let pt_pos = |v: f32| Pt::positive("test", v).unwrap();
    let pt_nn = |v: f32| Pt::non_negative("test", v).unwrap();
    let p = |x: f32, y: f32| Point { x: pt(x), y: pt(y) };
    let rgb = |r: u8, g: u8, b: u8| Rgba { r, g, b, a: 255 };
    let stroke = |style: StrokeStyle, w: f32, c: Rgba| ChartStroke {
        width: pt_pos(w),
        color: c,
        style,
    };
    let vp = ChartViewport::new(pt_pos(300.0), pt_pos(200.0)).unwrap();

    // Synthetic scene exercising all 7 ChartPrimitive variants, dashed/dotted strokes, all 5 PathCommands,
    // and all 3 ChartTextAnchor x 3 ChartTextBaseline variants + tnum + italic + zero-alpha skip.
    let all_primitives_scene = ChartScene {
        viewport: vp,
        plot_box: Rect::new(pt(20.0), pt(20.0), pt_nn(260.0), pt_nn(160.0)).unwrap(),
        font_families: vec!["Instrument Sans".to_owned()],
        compact_mode: ChartCompactMode::Regular,
        clip_state: ChartClipState::Unclipped,
        primitives: vec![
            ChartPrimitive::Rect {
                rect: Rect::new(pt(24.0), pt(24.0), pt_nn(40.0), pt_nn(24.0)).unwrap(),
                fill: Some(rgb(37, 99, 235)),
                stroke: Some(stroke(StrokeStyle::Dashed, 1.0, rgb(15, 23, 42))),
                radius: pt_nn(4.0),
            },
            ChartPrimitive::Line {
                start: p(24.0, 60.0),
                end: p(120.0, 60.0),
                stroke: stroke(StrokeStyle::Solid, 1.0, rgb(100, 116, 139)),
            },
            ChartPrimitive::Line {
                start: p(24.0, 68.0),
                end: p(120.0, 68.0),
                stroke: stroke(StrokeStyle::Dashed, 0.75, rgb(100, 116, 139)),
            },
            ChartPrimitive::Line {
                start: p(24.0, 76.0),
                end: p(120.0, 76.0),
                stroke: stroke(StrokeStyle::Dotted, 0.75, rgb(100, 116, 139)),
            },
            ChartPrimitive::Path {
                commands: vec![
                    PathCommand::MoveTo(p(140.0, 30.0)),
                    PathCommand::LineTo(p(180.0, 30.0)),
                    PathCommand::QuadTo {
                        ctrl: p(200.0, 45.0),
                        to: p(180.0, 60.0),
                    },
                    PathCommand::CubicTo {
                        ctrl1: p(170.0, 75.0),
                        ctrl2: p(150.0, 75.0),
                        to: p(140.0, 60.0),
                    },
                    PathCommand::Close,
                ],
                fill: Some(Rgba {
                    r: 16,
                    g: 185,
                    b: 129,
                    a: 128,
                }),
                stroke: Some(stroke(StrokeStyle::Solid, 0.75, rgb(15, 23, 42))),
            },
            ChartPrimitive::Polygon {
                points: vec![p(210.0, 30.0), p(250.0, 30.0), p(230.0, 65.0)],
                fill: Some(rgb(245, 158, 11)),
                stroke: Some(stroke(StrokeStyle::Solid, 0.5, rgb(15, 23, 42))),
            },
            // Degenerate polygon (< 3 vertices) must be ignored cleanly.
            ChartPrimitive::Polygon {
                points: vec![p(10.0, 10.0), p(20.0, 20.0)],
                fill: Some(rgb(245, 158, 11)),
                stroke: None,
            },
            ChartPrimitive::Circle {
                center: p(230.0, 95.0),
                radius: pt_pos(8.0),
                fill: Some(rgb(239, 68, 68)),
                stroke: Some(stroke(StrokeStyle::Dotted, 0.75, rgb(15, 23, 42))),
            },
            ChartPrimitive::ClipRect {
                rect: Rect::new(pt(20.0), pt(110.0), pt_nn(120.0), pt_nn(60.0)).unwrap(),
                children: vec![
                    ChartPrimitive::Rect {
                        rect: Rect::new(pt(10.0), pt(105.0), pt_nn(140.0), pt_nn(70.0)).unwrap(),
                        fill: Some(Rgba {
                            r: 226,
                            g: 232,
                            b: 240,
                            a: 180,
                        }),
                        stroke: None,
                        radius: Pt::ZERO,
                    },
                    ChartPrimitive::Text(ChartText {
                        content: "ClippedTxt".to_owned(),
                        position: p(30.0, 140.0),
                        size: pt_pos(9.0),
                        weight: 500,
                        italic: false,
                        color: rgb(15, 23, 42),
                        anchor: ChartTextAnchor::Start,
                        baseline: ChartTextBaseline::Alphabetic,
                        tnum: true,
                    }),
                ],
            },
            ChartPrimitive::Text(ChartText {
                content: "StartAlpha".to_owned(),
                position: p(150.0, 125.0),
                size: pt_pos(9.0),
                weight: 400,
                italic: false,
                color: rgb(15, 23, 42),
                anchor: ChartTextAnchor::Start,
                baseline: ChartTextBaseline::Alphabetic,
                tnum: false,
            }),
            ChartPrimitive::Text(ChartText {
                content: "MidCap 123".to_owned(),
                position: p(210.0, 145.0),
                size: pt_pos(9.0),
                weight: 600,
                italic: true,
                color: rgb(15, 23, 42),
                anchor: ChartTextAnchor::Middle,
                baseline: ChartTextBaseline::CapCenter,
                tnum: true,
            }),
            ChartPrimitive::Text(ChartText {
                content: "EndHang".to_owned(),
                position: p(275.0, 160.0),
                size: pt_pos(9.0),
                weight: 400,
                italic: false,
                color: rgb(15, 23, 42),
                anchor: ChartTextAnchor::End,
                baseline: ChartTextBaseline::Hanging,
                tnum: false,
            }),
            // Transparent text renders cleanly (parity with Node::Text transparent color).
            ChartPrimitive::Text(ChartText {
                content: "ClearTxt".to_owned(),
                position: p(50.0, 50.0),
                size: pt_pos(9.0),
                weight: 400,
                italic: false,
                color: Rgba {
                    r: 0,
                    g: 0,
                    b: 0,
                    a: 0,
                },
                anchor: ChartTextAnchor::Start,
                baseline: ChartTextBaseline::Alphabetic,
                tnum: false,
            }),
        ],
    };

    let mut custom_layout = out.layout.clone();
    custom_layout.nodes_mut()[0].kind = LaidOutNodeKind::Chart(Box::new(all_primitives_scene));
    let pdf_1 = emit_pdf(&bound, &custom_layout, &fonts).unwrap();
    let pdf_2 = emit_pdf(&bound, &custom_layout, &fonts).unwrap();
    assert_eq!(pdf_1, pdf_2);
    assert!(pdf_1.starts_with(b"%PDF-1.7"));

    let parsed = ParsedPdf::parse(&pdf_1);
    let page0 = parsed.page_ids()[0];
    let text = parsed.extract_page_text(page0);
    for expected in [
        "ClippedTxt",
        "StartAlpha",
        "MidCap 123",
        "EndHang",
        "ClearTxt",
    ] {
        assert!(text.contains(expected), "expected `{expected}` in {text:?}");
    }

    // 4(c): Verify exact `[4w, 2w]` (Dashed) and `[w, 2w]` (Dotted) PDF `d` dash arrays on lines & shapes.
    let segs = extract_page_stroked_segments(&parsed, page0);
    let solid_line = segs
        .iter()
        .find(|s| (s.y1 - 60.0).abs() < 0.05 && (s.y2 - 60.0).abs() < 0.05)
        .expect("expected Solid Line segment at y=60");
    assert_approx(solid_line.x1, 24.0, 0.05, "solid line x1");
    assert_approx(solid_line.x2, 120.0, 0.05, "solid line x2");
    assert_approx(solid_line.line_width, 1.0, 0.01, "solid line width");
    assert_eq!(solid_line.dash, None, "Solid line must have no dash array");

    let dashed_line = segs
        .iter()
        .find(|s| (s.y1 - 68.0).abs() < 0.05 && (s.y2 - 68.0).abs() < 0.05)
        .expect("expected Dashed Line segment at y=68");
    assert_approx(dashed_line.line_width, 0.75, 0.01, "dashed line width");
    let (dashed_arr, dashed_phase) = dashed_line
        .dash
        .as_ref()
        .expect("Dashed line must set PDF `d` dash array");
    assert_eq!(dashed_arr.len(), 2);
    assert_approx(dashed_arr[0], 4.0 * 0.75, 0.01, "Dashed on = 4w");
    assert_approx(dashed_arr[1], 2.0 * 0.75, 0.01, "Dashed off = 2w");
    assert_approx(*dashed_phase, 0.0, 0.01, "Dashed phase");

    let dotted_line = segs
        .iter()
        .find(|s| (s.y1 - 76.0).abs() < 0.05 && (s.y2 - 76.0).abs() < 0.05)
        .expect("expected Dotted Line segment at y=76");
    assert_approx(dotted_line.line_width, 0.75, 0.01, "dotted line width");
    let (dotted_arr, dotted_phase) = dotted_line
        .dash
        .as_ref()
        .expect("Dotted line must set PDF `d` dash array");
    assert_eq!(dotted_arr.len(), 2);
    assert_approx(dotted_arr[0], 0.75, 0.01, "Dotted on = w");
    assert_approx(dotted_arr[1], 2.0 * 0.75, 0.01, "Dotted off = 2w");
    assert_approx(*dotted_phase, 0.0, 0.01, "Dotted phase");

    // 4(d): Parse every filled/stroked path in the stream to verify Rect, Path (QuadTo/CubicTo),
    // Polygon (3 vertices), Circle, and ClipRect individually by color, path ops, and geometry.
    #[derive(Debug)]
    struct EmittedPath {
        paint_op: String,
        rgb: [f32; 3],
        dash: Option<DashPattern>,
        ops: Vec<String>,
        pts: Vec<(f32, f32)>,
    }
    let parse_paths = |stream: &str| -> Vec<EmittedPath> {
        let mut out = Vec::new();
        let mut fill_rgb = [0.0_f32; 3];
        let mut stroke_rgb = [0.0_f32; 3];
        let mut cur_dash: Option<DashPattern> = None;
        let mut state_stack: Vec<([f32; 3], [f32; 3], Option<DashPattern>)> = Vec::new();
        let mut cur_ops: Vec<String> = Vec::new();
        let mut cur_pts: Vec<(f32, f32)> = Vec::new();
        let mut operands: Vec<StreamToken> = Vec::new();
        for tok in tokenize_content_stream(stream.as_bytes()) {
            match tok {
                StreamToken::Op(op) => {
                    match op.as_str() {
                        "q" => state_stack.push((fill_rgb, stroke_rgb, cur_dash.clone())),
                        "Q" => {
                            if let Some((f, s, d)) = state_stack.pop() {
                                fill_rgb = f;
                                stroke_rgb = s;
                                cur_dash = d;
                            }
                            cur_ops.clear();
                            cur_pts.clear();
                        }
                        "rg" if operands.len() >= 3 => {
                            let b = operands.len() - 3;
                            if let (
                                StreamToken::Number(r),
                                StreamToken::Number(g),
                                StreamToken::Number(bl),
                            ) = (&operands[b], &operands[b + 1], &operands[b + 2])
                            {
                                fill_rgb = [*r, *g, *bl];
                            }
                        }
                        "RG" if operands.len() >= 3 => {
                            let b = operands.len() - 3;
                            if let (
                                StreamToken::Number(r),
                                StreamToken::Number(g),
                                StreamToken::Number(bl),
                            ) = (&operands[b], &operands[b + 1], &operands[b + 2])
                            {
                                stroke_rgb = [*r, *g, *bl];
                            }
                        }
                        "d" if operands.len() >= 3 => {
                            if let Some(StreamToken::Number(phase)) = operands.last() {
                                let arr: Vec<f32> = operands[..operands.len() - 1]
                                    .iter()
                                    .filter_map(|t| match t {
                                        StreamToken::Number(n) => Some(*n),
                                        _ => None,
                                    })
                                    .collect();
                                cur_dash = Some((arr, *phase));
                            }
                        }
                        "m" | "l" if operands.len() >= 2 => {
                            let b = operands.len() - 2;
                            if let (StreamToken::Number(x), StreamToken::Number(y)) =
                                (&operands[b], &operands[b + 1])
                            {
                                cur_ops.push(op);
                                cur_pts.push((*x, *y));
                            }
                        }
                        "c" if operands.len() >= 6 => {
                            let b = operands.len() - 6;
                            if let (StreamToken::Number(x), StreamToken::Number(y)) =
                                (&operands[b + 4], &operands[b + 5])
                            {
                                cur_ops.push(op);
                                cur_pts.push((*x, *y));
                            }
                        }
                        "h" => cur_ops.push(op),
                        "f" | "f*" | "S" | "s" | "B" | "B*" => {
                            let rgb = if op == "S" || op == "s" {
                                stroke_rgb
                            } else {
                                fill_rgb
                            };
                            out.push(EmittedPath {
                                paint_op: op,
                                rgb,
                                dash: cur_dash.clone(),
                                ops: std::mem::take(&mut cur_ops),
                                pts: std::mem::take(&mut cur_pts),
                            });
                        }
                        "n" => {
                            cur_ops.clear();
                            cur_pts.clear();
                        }
                        _ => {}
                    }
                    operands.clear();
                }
                other => operands.push(other),
            }
        }
        out
    };
    let matches_rgb = |c: [f32; 3], r: u8, g: u8, b: u8| -> bool {
        (c[0] - f32::from(r) / 255.0).abs() < 0.005
            && (c[1] - f32::from(g) / 255.0).abs() < 0.005
            && (c[2] - f32::from(b) / 255.0).abs() < 0.005
    };
    let path_bbox = |pts: &[(f32, f32)]| -> (f32, f32, f32, f32) {
        let min_x = pts.iter().map(|p| p.0).fold(f32::INFINITY, f32::min);
        let min_y = pts.iter().map(|p| p.1).fold(f32::INFINITY, f32::min);
        let max_x = pts.iter().map(|p| p.0).fold(f32::NEG_INFINITY, f32::max);
        let max_y = pts.iter().map(|p| p.1).fold(f32::NEG_INFINITY, f32::max);
        (min_x, min_y, max_x - min_x, max_y - min_y)
    };

    let page0_stream = parsed.page_content_stream(page0);
    let paths = parse_paths(&page0_stream);

    // Rect (24, 24, 40x24, r=4, fill RGB 37,99,235 + dashed stroke w=1.0 -> [4.0, 2.0]):
    let rect_fill = paths
        .iter()
        .find(|p| p.paint_op == "f" && matches_rgb(p.rgb, 37, 99, 235))
        .expect("expected Rect fill path");
    assert_eq!(
        rect_fill.ops.iter().filter(|o| *o == "c").count(),
        4,
        "rounded Rect must emit 4 cubic corner curves"
    );
    let (rx, ry, rw, rh) = path_bbox(&rect_fill.pts);
    assert_approx(rx, 24.0, 0.05, "Rect x");
    assert_approx(ry, 24.0, 0.05, "Rect y");
    assert_approx(rw, 40.0, 0.05, "Rect w");
    assert_approx(rh, 24.0, 0.05, "Rect h");
    let rect_stroke = paths
        .iter()
        .find(|p| {
            p.paint_op == "S"
                && p.ops.iter().filter(|o| *o == "c").count() == 4
                && p.dash.as_ref().is_some_and(|(a, _)| {
                    a.len() == 2 && (a[0] - 4.0).abs() < 0.05 && (a[1] - 2.0).abs() < 0.05
                })
        })
        .expect("expected rounded Rect dashed [4, 2] stroke");
    assert_eq!(rect_stroke.pts, rect_fill.pts);

    // Path (MoveTo, LineTo, QuadTo, CubicTo, Close; fill RGB 16,185,129):
    let path_fill = paths
        .iter()
        .find(|p| p.paint_op == "f" && matches_rgb(p.rgb, 16, 185, 129))
        .expect("expected ChartPrimitive::Path fill");
    assert!(
        path_fill.ops.iter().filter(|o| *o == "c").count() >= 2,
        "Path with QuadTo + CubicTo must emit >= 2 curve segments, got {:?}",
        path_fill.ops
    );
    assert!(
        path_fill.ops.iter().any(|o| o == "h"),
        "Path must close with `h`"
    );
    assert_approx(path_fill.pts[0].0, 140.0, 0.05, "Path MoveTo x");
    assert_approx(path_fill.pts[0].1, 30.0, 0.05, "Path MoveTo y");
    assert_approx(path_fill.pts[1].0, 180.0, 0.05, "Path LineTo x");
    assert_approx(path_fill.pts[1].1, 30.0, 0.05, "Path LineTo y");

    // Polygon (3 vertices; fill RGB 245,158,11): exactly 1 fill + 1 stroke, and the 2-vertex polygon emits NONE.
    let poly_fills: Vec<&EmittedPath> = paths
        .iter()
        .filter(|p| p.paint_op == "f" && matches_rgb(p.rgb, 245, 158, 11))
        .collect();
    assert_eq!(
        poly_fills.len(),
        1,
        "only the 3-vertex polygon must be painted (2-vertex polygon must emit zero draws)"
    );
    assert_eq!(
        poly_fills[0].pts,
        vec![(210.0, 30.0), (250.0, 30.0), (230.0, 65.0)]
    );
    assert!(poly_fills[0].ops.iter().any(|o| o == "h"));

    // Circle (center 230, 95, r=8; fill RGB 239,68,68): 4 cubic arcs spanning [222..238] x [87..103].
    let circle_fill = paths
        .iter()
        .find(|p| p.paint_op == "f" && matches_rgb(p.rgb, 239, 68, 68))
        .expect("expected Circle fill path");
    assert_eq!(circle_fill.ops.iter().filter(|o| *o == "c").count(), 4);
    let (cx0, cy0, cw, ch) = path_bbox(&circle_fill.pts);
    assert_approx(cx0, 222.0, 0.05, "Circle left");
    assert_approx(cy0, 87.0, 0.05, "Circle top");
    assert_approx(cw, 16.0, 0.05, "Circle diameter w");
    assert_approx(ch, 16.0, 0.05, "Circle diameter h");

    let tokens = tokenize_content_stream(page0_stream.as_bytes());
    assert!(
        tokens
            .iter()
            .any(|t| matches!(t, StreamToken::Op(op) if op == "W")),
        "expected ClipRect (`W`) operator"
    );

    // Blocker 3: Standalone < 3-vertex polygons (0, 1, 2 vertices, filled + stroked) emit ZERO PDF draw ops.
    let mut degen_layout = out.layout.clone();
    degen_layout.nodes_mut()[0].kind = LaidOutNodeKind::Chart(Box::new(ChartScene {
        viewport: vp,
        plot_box: Rect::new(pt(10.0), pt(10.0), pt_nn(100.0), pt_nn(100.0)).unwrap(),
        font_families: vec!["Instrument Sans".to_owned()],
        compact_mode: ChartCompactMode::Regular,
        clip_state: ChartClipState::Unclipped,
        primitives: vec![
            ChartPrimitive::Polygon {
                points: vec![],
                fill: Some(rgb(245, 158, 11)),
                stroke: Some(stroke(StrokeStyle::Solid, 1.0, rgb(15, 23, 42))),
            },
            ChartPrimitive::Polygon {
                points: vec![p(10.0, 10.0)],
                fill: Some(rgb(245, 158, 11)),
                stroke: Some(stroke(StrokeStyle::Solid, 1.0, rgb(15, 23, 42))),
            },
            ChartPrimitive::Polygon {
                points: vec![p(10.0, 10.0), p(40.0, 40.0)],
                fill: Some(rgb(245, 158, 11)),
                stroke: Some(stroke(StrokeStyle::Solid, 1.0, rgb(15, 23, 42))),
            },
        ],
    }));
    let degen_pdf = emit_pdf(&bound, &degen_layout, &fonts).unwrap();
    let degen_parsed = ParsedPdf::parse(&degen_pdf);
    let degen_paths = parse_paths(&degen_parsed.page_content_stream(degen_parsed.page_ids()[0]));
    assert!(
        degen_paths.is_empty(),
        "polygons with < 3 vertices must emit zero PDF draw commands, got {degen_paths:?}"
    );

    // 4(a) & 4(b): Verify exact PDF `Tm` X/Y coordinates for:
    // - `'tnum' 1` equal glyph advances for "111" vs "888" vs strictly unequal advances under `tnum: false`;
    // - `Start`/`Middle`/`End` horizontal anchoring and `Alphabetic`/`CapCenter`/`Hanging` baselines matching `resolve_baseline_y`.
    let shaper = crate::text::TextShaper::new(&fonts);
    let families = ["Instrument Sans"];
    let prop_style = crate::text::TextMeasureStyle {
        families: &families,
        size: pt_pos(10.0),
        weight: 400,
        italic: false,
        letter_spacing: Pt::ZERO,
        tnum: false,
    };
    let measured_hg_w = crate::text::FontMeasurer::measure_text(&shaper, "Hg123", &prop_style)
        .width
        .get();
    let cap_h = crate::text::FontMeasurer::cap_height_pt(&shaper, &prop_style);
    assert!(cap_h.get() > 4.0, "expected positive cap_height");

    let text_geometry_scene = ChartScene {
        viewport: vp,
        plot_box: Rect::new(pt(10.0), pt(10.0), pt_nn(280.0), pt_nn(180.0)).unwrap(),
        font_families: vec!["Instrument Sans".to_owned()],
        compact_mode: ChartCompactMode::Regular,
        clip_state: ChartClipState::Unclipped,
        primitives: vec![
            // [0, 1]: tnum: true ("111" vs "888", End-anchored at x=200) -> identical `tm_x` (equal advance).
            ChartPrimitive::Text(ChartText {
                content: "111".to_owned(),
                position: p(200.0, 25.0),
                size: pt_pos(10.0),
                weight: 400,
                italic: false,
                color: rgb(15, 23, 42),
                anchor: ChartTextAnchor::End,
                baseline: ChartTextBaseline::Alphabetic,
                tnum: true,
            }),
            ChartPrimitive::Text(ChartText {
                content: "888".to_owned(),
                position: p(200.0, 40.0),
                size: pt_pos(10.0),
                weight: 400,
                italic: false,
                color: rgb(15, 23, 42),
                anchor: ChartTextAnchor::End,
                baseline: ChartTextBaseline::Alphabetic,
                tnum: true,
            }),
            // [2, 3]: tnum: false ("111" vs "888", End-anchored at x=200) -> unequal `tm_x` ("111" narrower).
            ChartPrimitive::Text(ChartText {
                content: "111".to_owned(),
                position: p(200.0, 55.0),
                size: pt_pos(10.0),
                weight: 400,
                italic: false,
                color: rgb(15, 23, 42),
                anchor: ChartTextAnchor::End,
                baseline: ChartTextBaseline::Alphabetic,
                tnum: false,
            }),
            ChartPrimitive::Text(ChartText {
                content: "888".to_owned(),
                position: p(200.0, 70.0),
                size: pt_pos(10.0),
                weight: 400,
                italic: false,
                color: rgb(15, 23, 42),
                anchor: ChartTextAnchor::End,
                baseline: ChartTextBaseline::Alphabetic,
                tnum: false,
            }),
            // [4, 5, 6]: Start / Middle / End at identical (150.0, 95.0), Alphabetic.
            ChartPrimitive::Text(ChartText {
                content: "Hg123".to_owned(),
                position: p(150.0, 95.0),
                size: pt_pos(10.0),
                weight: 400,
                italic: false,
                color: rgb(15, 23, 42),
                anchor: ChartTextAnchor::Start,
                baseline: ChartTextBaseline::Alphabetic,
                tnum: false,
            }),
            ChartPrimitive::Text(ChartText {
                content: "Hg123".to_owned(),
                position: p(150.0, 95.0),
                size: pt_pos(10.0),
                weight: 400,
                italic: false,
                color: rgb(15, 23, 42),
                anchor: ChartTextAnchor::Middle,
                baseline: ChartTextBaseline::Alphabetic,
                tnum: false,
            }),
            ChartPrimitive::Text(ChartText {
                content: "Hg123".to_owned(),
                position: p(150.0, 95.0),
                size: pt_pos(10.0),
                weight: 400,
                italic: false,
                color: rgb(15, 23, 42),
                anchor: ChartTextAnchor::End,
                baseline: ChartTextBaseline::Alphabetic,
                tnum: false,
            }),
            // [7, 8, 9]: Alphabetic / CapCenter / Hanging at identical (40.0, 140.0), Start.
            ChartPrimitive::Text(ChartText {
                content: "Hg123".to_owned(),
                position: p(40.0, 140.0),
                size: pt_pos(10.0),
                weight: 400,
                italic: false,
                color: rgb(15, 23, 42),
                anchor: ChartTextAnchor::Start,
                baseline: ChartTextBaseline::Alphabetic,
                tnum: false,
            }),
            ChartPrimitive::Text(ChartText {
                content: "Hg123".to_owned(),
                position: p(40.0, 140.0),
                size: pt_pos(10.0),
                weight: 400,
                italic: false,
                color: rgb(15, 23, 42),
                anchor: ChartTextAnchor::Start,
                baseline: ChartTextBaseline::CapCenter,
                tnum: false,
            }),
            ChartPrimitive::Text(ChartText {
                content: "Hg123".to_owned(),
                position: p(40.0, 140.0),
                size: pt_pos(10.0),
                weight: 400,
                italic: false,
                color: rgb(15, 23, 42),
                anchor: ChartTextAnchor::Start,
                baseline: ChartTextBaseline::Hanging,
                tnum: false,
            }),
        ],
    };
    let mut text_geo_layout = out.layout.clone();
    text_geo_layout.nodes_mut()[0].kind = LaidOutNodeKind::Chart(Box::new(text_geometry_scene));
    let text_geo_pdf = emit_pdf(&bound, &text_geo_layout, &fonts).unwrap();
    let text_geo_parsed = ParsedPdf::parse(&text_geo_pdf);
    let tms = extract_page_text_matrices(&text_geo_parsed, text_geo_parsed.page_ids()[0]);
    assert_eq!(tms.len(), 10, "expected 10 text matrices, got {tms:?}");

    // (a) `'tnum' 1` advance equality vs proportional inequality in emitted PDF:
    assert_approx(
        tms[0].1,
        tms[1].1,
        0.005,
        "tnum=true '111' vs '888' End Tm x",
    );
    assert!(
        tms[2].1 - tms[3].1 > 0.5,
        "tnum=false '111' ({}) must be strictly narrower than '888' ({})",
        tms[2].1,
        tms[3].1
    );
    assert!(
        tms[2].1 - tms[0].1 > 0.5,
        "tnum=true '111' ({}) must have strictly wider tabular advance than tnum=false '111' ({})",
        tms[0].1,
        tms[2].1
    );

    // (b) Anchor X offsets (`End < Middle < Start`) and baseline Y offsets (`resolve_baseline_y`):
    assert_approx(tms[4].1, 150.0, 0.01, "Start anchor Tm x");
    assert_approx(
        tms[5].1,
        150.0 - 0.5 * measured_hg_w,
        0.01,
        "Middle anchor Tm x",
    );
    assert_approx(tms[6].1, 150.0 - measured_hg_w, 0.01, "End anchor Tm x");
    assert!(tms[6].1 < tms[5].1 && tms[5].1 < tms[4].1);

    let y_alpha =
        crate::charts::resolve_baseline_y(pt(140.0), cap_h, ChartTextBaseline::Alphabetic).get();
    let y_cap =
        crate::charts::resolve_baseline_y(pt(140.0), cap_h, ChartTextBaseline::CapCenter).get();
    let y_hang =
        crate::charts::resolve_baseline_y(pt(140.0), cap_h, ChartTextBaseline::Hanging).get();
    assert_approx(tms[7].2, y_alpha, 0.01, "Alphabetic baseline Tm y");
    assert_approx(tms[8].2, y_cap, 0.01, "CapCenter baseline Tm y");
    assert_approx(tms[9].2, y_hang, 0.01, "Hanging baseline Tm y");
    assert!(tms[7].2 < tms[8].2 && tms[8].2 < tms[9].2);

    // Defensive `PdfEmitFailed` guards:
    // 1. Layout kind mismatch (`BoundNode::Chart` vs `LaidOutNodeKind::Rule`).
    let mut bad_kind = out.layout.clone();
    bad_kind.nodes_mut()[0].kind = LaidOutNodeKind::Rule;
    let err = emit_pdf(&bound, &bad_kind, &fonts).unwrap_err();
    assert_eq!(err.code(), ErrorCode::PdfEmitFailed);

    // 2. Coordinate-overflow (`f32::MAX`) on each primitive variant — including a valid `ClipRect`
    // containing an overflowing child (4(e)) — fails cleanly with `PdfEmitFailed` and balanced clip pop.
    let overflow_cases: Vec<ChartPrimitive> = vec![
        ChartPrimitive::Rect {
            rect: Rect::new(pt(f32::MAX), pt(10.0), pt_nn(10.0), pt_nn(10.0)).unwrap(),
            fill: Some(rgb(0, 0, 0)),
            stroke: None,
            radius: Pt::ZERO,
        },
        ChartPrimitive::Line {
            start: p(f32::MAX, 10.0),
            end: p(f32::MAX, 20.0),
            stroke: stroke(StrokeStyle::Solid, 1.0, rgb(0, 0, 0)),
        },
        ChartPrimitive::Line {
            start: p(10.0, 10.0),
            end: p(20.0, 10.0),
            stroke: stroke(StrokeStyle::Dashed, f32::MAX, rgb(0, 0, 0)),
        },
        ChartPrimitive::Path {
            commands: vec![
                PathCommand::MoveTo(p(f32::MAX, 10.0)),
                PathCommand::LineTo(p(f32::MAX, 20.0)),
            ],
            fill: None,
            stroke: Some(stroke(StrokeStyle::Solid, 1.0, rgb(0, 0, 0))),
        },
        ChartPrimitive::Polygon {
            points: vec![p(-f32::MAX, 0.0), p(f32::MAX, 0.0), p(10.0, 10.0)],
            fill: Some(rgb(0, 0, 0)),
            stroke: None,
        },
        ChartPrimitive::Circle {
            center: p(f32::MAX, 10.0),
            radius: pt_pos(5.0),
            fill: Some(rgb(0, 0, 0)),
            stroke: None,
        },
        ChartPrimitive::ClipRect {
            rect: Rect::new(pt(f32::MAX), pt(10.0), pt_nn(20.0), pt_nn(20.0)).unwrap(),
            children: vec![ChartPrimitive::Line {
                start: p(0.0, 0.0),
                end: p(5.0, 5.0),
                stroke: stroke(StrokeStyle::Solid, 1.0, rgb(0, 0, 0)),
            }],
        },
        // 4(e): Valid ClipRect pushing clip state whose child overflows — must pop cleanly & return PdfEmitFailed.
        ChartPrimitive::ClipRect {
            rect: Rect::new(pt(20.0), pt(20.0), pt_nn(100.0), pt_nn(100.0)).unwrap(),
            children: vec![ChartPrimitive::Line {
                start: p(f32::MAX, 10.0),
                end: p(f32::MAX, 20.0),
                stroke: stroke(StrokeStyle::Solid, 1.0, rgb(0, 0, 0)),
            }],
        },
        ChartPrimitive::Text(ChartText {
            content: "Overflow".to_owned(),
            position: p(f32::MAX, 20.0),
            size: pt_pos(9.0),
            weight: 400,
            italic: false,
            color: rgb(0, 0, 0),
            anchor: ChartTextAnchor::Start,
            baseline: ChartTextBaseline::Alphabetic,
            tnum: false,
        }),
    ];
    for (idx, prim) in overflow_cases.into_iter().enumerate() {
        let mut overflow_layout = out.layout.clone();
        overflow_layout.nodes_mut()[0].kind = LaidOutNodeKind::Chart(Box::new(ChartScene {
            viewport: vp,
            plot_box: Rect::new(pt(10.0), pt(10.0), pt_nn(100.0), pt_nn(100.0)).unwrap(),
            font_families: vec!["Instrument Sans".to_owned()],
            compact_mode: ChartCompactMode::Regular,
            clip_state: ChartClipState::Unclipped,
            primitives: vec![prim],
        }));
        let err = emit_pdf(&bound, &overflow_layout, &fonts)
            .expect_err(&format!("overflow case {idx} must return PdfEmitFailed"));
        assert_eq!(
            err.code(),
            ErrorCode::PdfEmitFailed,
            "overflow case {idx} must return PdfEmitFailed"
        );
    }
}

#[test]
fn s20_regression_extreme_out_of_range_values_under_explicit_ylim_emit_cleanly() {
    let fonts = default_latin_fonts();
    let images = ImageAssets::new();
    let spec = json!({
        "defaultPageSize": { "width": 400.0, "height": 300.0 },
        "themes": s20_chart_themes(false),
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "id": "extreme-ylim",
            "root": {
                "type": "chart",
                "label": "clipped-extreme",
                "spec": {
                    "type": "timelineBars",
                    "categories": ["High", "Low"],
                    "values": [1e36, -1e36],
                    "yLim": { "min": 0.0, "max": 1.0 },
                    "showValues": false,
                    "legendLoc": "none"
                }
            }
        }]
    });

    let raw = serde_json::to_string(&spec).unwrap();
    let compiled = compile(&raw, &fonts, &images).unwrap();
    assert!(
        compiled.diagnostics().is_empty(),
        "expected 0 diagnostics, got {:?}",
        compiled.diagnostics()
    );

    let pdf_a = compiled.emit_pdf().unwrap();
    let pdf_b = compiled.emit_pdf().unwrap();
    assert_eq!(pdf_a, pdf_b);
    let parsed_pdf = ParsedPdf::parse(&pdf_a);
    let p0_tokens = tokenize_content_stream(
        parsed_pdf
            .page_content_stream(parsed_pdf.page_ids()[0])
            .as_bytes(),
    );
    assert!(
        p0_tokens
            .iter()
            .any(|t| matches!(t, StreamToken::Op(op) if op == "W")),
        "expected ClipRect (`W`) clipping extreme out-of-range bars"
    );

    let dbg_a = compiled
        .emit_debug_pdf(&DebugPdfOptions::default())
        .unwrap();
    let dbg_b = compiled
        .emit_debug_pdf(&DebugPdfOptions::default())
        .unwrap();
    assert_eq!(dbg_a, dbg_b);
    let parsed_dbg = ParsedPdf::parse(&dbg_a);
    assert_eq!(parsed_dbg.page_ids().len(), 1);
}

#[test]
fn s20_scenario_7_debug_pdf_chart_plot_box_overlays_and_diagnostic_highlights() {
    let fonts = default_latin_fonts();
    let images = ImageAssets::new();
    let themes = s20_chart_themes(false);

    // 1. Valid chart doc placed inside padded box at (20, 30) so plotBox translation is strictly non-zero.
    let valid_spec = json!({
        "metadata": { "title": "Valid Debug Chart" },
        "defaultPageSize": { "width": 440.0, "height": 280.0 },
        "themes": themes.clone(),
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "id": "valid",
            "root": {
                "type": "box",
                "padding": { "top": 30.0, "right": 20.0, "bottom": 10.0, "left": 20.0 },
                "child": {
                    "type": "chart",
                    "label": "valid-rev",
                    "spec": {
                        "type": "timelineBars",
                        "categories": ["FY22", "FY23", "FY24E"],
                        "values": [100.0, 140.0, 180.0],
                        "forecastStart": 2
                    }
                }
            }
        }]
    });
    let validated_valid = ingest_json(&serde_json::to_string(&valid_spec).unwrap()).unwrap();
    let bound_valid = bind_document(&validated_valid, &fonts, &images).unwrap();
    let laid_out_valid = layout_document(&bound_valid, &fonts).unwrap();
    let chart_node = laid_out_valid.layout.node(NodeId::new(1)).unwrap();
    let LaidOutNodeKind::Chart(ref chart_scene) = chart_node.kind else {
        panic!("expected LaidOutNodeKind::Chart at node 1");
    };
    let expected_px = chart_node.rect.x().get() + chart_scene.plot_box.x().get();
    let expected_py = chart_node.rect.y().get() + chart_scene.plot_box.y().get();
    let expected_pw = chart_scene.plot_box.width().get();
    let expected_ph = chart_scene.plot_box.height().get();
    assert!(
        expected_px > 20.0 && expected_py > 30.0,
        "expected non-zero translated plotBox origin inside padded box"
    );

    let compiled_valid = compile(
        &serde_json::to_string(&valid_spec).unwrap(),
        &fonts,
        &images,
    )
    .unwrap();
    assert!(compiled_valid.diagnostics().is_empty());
    let dbg_valid_a = compiled_valid
        .emit_debug_pdf(&DebugPdfOptions::default())
        .unwrap();
    let dbg_valid_b = compiled_valid
        .emit_debug_pdf(&DebugPdfOptions::default())
        .unwrap();
    assert_eq!(dbg_valid_a, dbg_valid_b);

    let parsed_valid = ParsedPdf::parse(&dbg_valid_a);
    let valid_page = parsed_valid.page_ids()[0];
    let valid_tokens =
        tokenize_content_stream(parsed_valid.page_content_stream(valid_page).as_bytes());
    // Verify teal `COLOR_CHART_PLOT_BOX` (#0D9488) dashed stroke AND translated plotBox rect coordinates
    // in page-local top-left space (emitted as `m`/`l` path segments stroked with `S`).
    let tr = 13.0_f32 / 255.0;
    let tg = 148.0_f32 / 255.0;
    let tb = 136.0_f32 / 255.0;
    let mut teal_stroke_active = false;
    let mut path_pts: Vec<(f32, f32)> = Vec::new();
    let mut found_translated_plot_box = false;
    let mut operands: Vec<StreamToken> = Vec::new();
    for tok in valid_tokens {
        match tok {
            StreamToken::Op(op) => {
                match op.as_str() {
                    "RG" if operands.len() >= 3 => {
                        let base = operands.len() - 3;
                        if let (
                            StreamToken::Number(r),
                            StreamToken::Number(g),
                            StreamToken::Number(b),
                        ) = (&operands[base], &operands[base + 1], &operands[base + 2])
                        {
                            teal_stroke_active = (*r - tr).abs() < 0.005
                                && (*g - tg).abs() < 0.005
                                && (*b - tb).abs() < 0.005;
                        }
                    }
                    "m" | "l" if operands.len() >= 2 => {
                        let base = operands.len() - 2;
                        if let (StreamToken::Number(x), StreamToken::Number(y)) =
                            (&operands[base], &operands[base + 1])
                        {
                            path_pts.push((*x, *y));
                        }
                    }
                    "S" | "s" => {
                        if teal_stroke_active && path_pts.len() >= 4 {
                            let min_x = path_pts.iter().map(|p| p.0).fold(f32::INFINITY, f32::min);
                            let min_y = path_pts.iter().map(|p| p.1).fold(f32::INFINITY, f32::min);
                            let max_x = path_pts
                                .iter()
                                .map(|p| p.0)
                                .fold(f32::NEG_INFINITY, f32::max);
                            let max_y = path_pts
                                .iter()
                                .map(|p| p.1)
                                .fold(f32::NEG_INFINITY, f32::max);
                            if (min_x - expected_px).abs() < 0.1
                                && (min_y - expected_py).abs() < 0.1
                                && ((max_x - min_x) - expected_pw).abs() < 0.1
                                && ((max_y - min_y) - expected_ph).abs() < 0.1
                            {
                                found_translated_plot_box = true;
                            }
                        }
                        path_pts.clear();
                    }
                    "f" | "f*" | "n" | "B" | "B*" | "q" => {
                        path_pts.clear();
                    }
                    "Q" => {
                        teal_stroke_active = false;
                        path_pts.clear();
                    }
                    _ => {}
                }
                operands.clear();
            }
            other => operands.push(other),
        }
    }
    assert!(
        found_translated_plot_box,
        "expected teal (#0D9488) translated plotBox rect ({expected_px}, {expected_py}, {expected_pw}x{expected_ph}) in debug PDF"
    );

    // 2. Failing chart doc (`CHART_TOO_SMALL`, `CHART_LABEL_COLLISION`, `UNBOUNDED_SIZE`):
    // emit_pdf is blocked, while emit_debug_pdf succeeds deterministically with diagnostic highlights/pills.
    let failing_spec = json!({
        "metadata": { "title": "Failing Debug Charts" },
        "defaultPageSize": { "width": 400.0, "height": 260.0 },
        "themes": themes,
        "defaultTheme": "light",
        "pages": [
            {
                "type": "page",
                "id": "too-small",
                "root": {
                    "type": "box",
                    "width": 95.0,
                    "height": 65.0,
                    "child": {
                        "type": "chart",
                        "label": "tiny-chart",
                        "spec": {
                            "type": "timelineBars",
                            "categories": ["FY22", "FY23"],
                            "values": [100.0, 140.0]
                        }
                    }
                }
            },
            {
                "type": "page",
                "id": "collision",
                "root": {
                    "type": "box",
                    "width": 180.0,
                    "height": 160.0,
                    "child": {
                        "type": "chart",
                        "label": "crowded-chart",
                        "spec": {
                            "type": "timelineBars",
                            "categories": ["A", "B", "C", "D", "E", "F", "G", "H"],
                            "values": [123456.0, 123456.0, 123456.0, 123456.0, 123456.0, 123456.0, 123456.0, 123456.0],
                            "valueFmt": "${:,.2f}",
                            "legendLoc": "none"
                        }
                    }
                }
            },
            {
                "type": "page",
                "id": "unbounded",
                "root": {
                    "type": "stack",
                    "children": [{
                        "node": {
                            "type": "chart",
                            "label": "unbounded-chart",
                            "spec": {
                                "type": "timelineBars",
                                "categories": ["Q1", "Q2"],
                                "values": [10.0, 20.0]
                            }
                        }
                    }]
                }
            }
        ]
    });
    let compiled_fail = compile(
        &serde_json::to_string(&failing_spec).unwrap(),
        &fonts,
        &images,
    )
    .unwrap();
    assert!(matches!(
        compiled_fail.emit_pdf(),
        Err(F10Error::EmitBlocked { error_count }) if error_count.get() == 3
    ));
    let dbg_fail_a = compiled_fail
        .emit_debug_pdf(&DebugPdfOptions::default())
        .unwrap();
    let dbg_fail_b = compiled_fail
        .emit_debug_pdf(&DebugPdfOptions::default())
        .unwrap();
    assert_eq!(dbg_fail_a, dbg_fail_b);

    let parsed_fail = ParsedPdf::parse(&dbg_fail_a);
    let fail_pages = parsed_fail.page_ids();
    assert_eq!(fail_pages.len(), 3);
    assert!(
        parsed_fail
            .extract_page_text(fail_pages[0])
            .contains("CHART_TOO_SMALL")
    );
    assert!(
        parsed_fail
            .extract_page_text(fail_pages[1])
            .contains("CHART_LABEL_COLLISION")
    );
    assert!(
        parsed_fail
            .extract_page_text(fail_pages[2])
            .contains("UNBOUNDED_SIZE")
    );
}

#[test]
fn s21_scenario_7_end_to_end_multi_scenario_lines_marks_light_dark_cjk_markdown_debug_and_pdf() {
    use crate::{MarkdownOptions, MarkdownView};

    let mut fonts = default_latin_fonts();
    fonts.register(build_synthetic_cjk_font()).unwrap();
    let images = ImageAssets::new();

    // 1. Clean 3-page document:
    //    - Page 1 (light): `multiScenarioLines` with branching Historical/Bull/Base/Bear, clustered
    //      PAV endpoint labels, forecast zone, `referenceLine`, and `callout`.
    //    - Page 2 (dark): `timelineBars` with `referenceLine` and `callout` marks.
    //    - Page 3 (dark + CJK): `multiScenarioLines` with CJK series, categories, and marks.
    let clean_spec = json!({
        "metadata": { "title": "S21 Multi-Scenario & Marks" },
        "defaultPageSize": { "width": 500.0, "height": 300.0 },
        "themes": s20_chart_themes(true),
        "defaultTheme": "light",
        "pages": [
            {
                "type": "page",
                "id": "light-scenarios",
                "root": {
                    "type": "box",
                    "padding": { "top": 12.0, "right": 12.0, "bottom": 12.0, "left": 12.0 },
                    "child": {
                        "type": "chart",
                        "label": "scenario-lines",
                        "spec": {
                            "type": "multiScenarioLines",
                            "categories": ["FY22", "FY23", "FY24", "FY25E", "FY26E"],
                            "series": [
                                {
                                    "name": "Historical",
                                    "values": [80.0, 92.0, 100.0, null, null],
                                    "color": "ink"
                                },
                                {
                                    "name": "Bull",
                                    "values": [null, null, 100.0, 128.0, 152.0],
                                    "color": "#10b981",
                                    "lineStyle": "dashed",
                                    "marker": "triangleUp"
                                },
                                {
                                    "name": "Base",
                                    "values": [null, null, 100.0, 118.0, 150.5],
                                    "color": "accent"
                                },
                                {
                                    "name": "Bear",
                                    "values": [null, null, 100.0, 94.0, 88.0],
                                    "color": "#ef4444",
                                    "lineStyle": "dotted",
                                    "marker": "diamond"
                                }
                            ],
                            "forecastStart": 3,
                            "axisLabel": "Revenue ($M)",
                            "valueFmt": "${:.1f}M",
                            "marks": [
                                {
                                    "type": "referenceLine",
                                    "value": 165.0,
                                    "label": "Target $165M",
                                    "color": "#64748b",
                                    "lineStyle": "dashed"
                                },
                                {
                                    "type": "callout",
                                    "categoryIndex": 3,
                                    "value": 128.0,
                                    "text": "Launch",
                                    "color": "#10b981"
                                }
                            ]
                        }
                    }
                }
            },
            {
                "type": "page",
                "id": "dark-bars-marks",
                "theme": "dark",
                "root": {
                    "type": "box",
                    "fill": { "type": "solid", "color": "bg" },
                    "padding": { "top": 12.0, "right": 12.0, "bottom": 12.0, "left": 12.0 },
                    "child": {
                        "type": "chart",
                        "label": "marked-bars",
                        "spec": {
                            "type": "timelineBars",
                            "categories": ["Q1", "Q2", "Q3", "Q4E"],
                            "values": [40.0, 55.0, 62.0, 78.0],
                            "forecastStart": 3,
                            "axisLabel": "EBITDA ($M)",
                            "valueFmt": "${:.0f}M",
                            "legendLoc": "upperLeft",
                            "marks": [
                                {
                                    "type": "referenceLine",
                                    "value": 100.0,
                                    "label": "Plan $100M"
                                },
                                {
                                    "type": "callout",
                                    "categoryIndex": 1,
                                    "value": 55.0,
                                    "text": "Inflection"
                                }
                            ]
                        }
                    }
                }
            },
            {
                "type": "page",
                "id": "dark-cjk-lines",
                "theme": "dark",
                "root": {
                    "type": "box",
                    "fill": { "type": "solid", "color": "bg" },
                    "padding": { "top": 12.0, "right": 12.0, "bottom": 12.0, "left": 12.0 },
                    "child": {
                        "type": "chart",
                        "label": "cjk-lines",
                        "spec": {
                            "type": "multiScenarioLines",
                            "categories": ["中文", "测试"],
                            "series": [
                                {
                                    "name": "中文",
                                    "values": [40.0, 80.0]
                                }
                            ],
                            "valueFmt": "{:.0f}",
                            "marks": [
                                {
                                    "type": "referenceLine",
                                    "value": 100.0,
                                    "label": "测试"
                                },
                                {
                                    "type": "callout",
                                    "categoryIndex": 0,
                                    "value": 40.0,
                                    "text": "中文"
                                }
                            ]
                        }
                    }
                }
            }
        ]
    });

    let raw_clean = serde_json::to_string(&clean_spec).unwrap();
    let compiled_a = compile(&raw_clean, &fonts, &images).unwrap();
    let compiled_b = compile(&raw_clean, &fonts, &images).unwrap();
    assert!(
        compiled_a.diagnostics().is_empty(),
        "expected 0 diagnostics on valid S21 multi-page doc, got {:?}",
        compiled_a.diagnostics()
    );

    // Markdown audit reports `multiScenarioLines | plotBox: ...` and `timelineBars | plotBox: ...`.
    let md = compiled_a
        .to_markdown(MarkdownView::Layout, &MarkdownOptions::default())
        .unwrap();
    assert!(
        md.contains("multiScenarioLines | plotBox:"),
        "expected `multiScenarioLines | plotBox:` in layout markdown:\n{md}"
    );
    assert!(
        md.contains("timelineBars | plotBox:"),
        "expected `timelineBars | plotBox:` in layout markdown:\n{md}"
    );

    // Deterministic bit-for-bit identical valid PDF output with extracted label text.
    let pdf_a = compiled_a.emit_pdf().unwrap();
    let pdf_b = compiled_b.emit_pdf().unwrap();
    assert_eq!(pdf_a, pdf_b, "S21 PDF output must be bit-for-bit identical");
    assert!(pdf_a.starts_with(b"%PDF-1.7"));

    let parsed = ParsedPdf::parse(&pdf_a);
    let pages = parsed.page_ids();
    assert_eq!(pages.len(), 3);

    let p0_text = parsed.extract_page_text(pages[0]);
    for expected in [
        "FY22",
        "FY26E",
        "Historical",
        "Bull $152.0M",
        "Base $150.5M",
        "Bear $88.0M",
        "Target $165M",
        "Launch",
        "Revenue ($M)",
    ] {
        assert!(
            p0_text.contains(expected),
            "expected `{expected}` in page 1 text: {p0_text:?}"
        );
    }

    let p1_text = parsed.extract_page_text(pages[1]);
    for expected in [
        "Q1",
        "Q4E",
        "$78M",
        "Plan $100M",
        "Inflection",
        "EBITDA ($M)",
    ] {
        assert!(
            p1_text.contains(expected),
            "expected `{expected}` in page 2 text: {p1_text:?}"
        );
    }

    let p2_text = parsed.extract_page_text(pages[2]);
    for expected in ["中文", "测试", "80", "100"] {
        assert!(
            p2_text.contains(expected),
            "expected `{expected}` in page 3 CJK text: {p2_text:?}"
        );
    }

    // Debug PDF emits deterministically on clean doc.
    let dbg_clean_a = compiled_a
        .emit_debug_pdf(&DebugPdfOptions::default())
        .unwrap();
    let dbg_clean_b = compiled_b
        .emit_debug_pdf(&DebugPdfOptions::default())
        .unwrap();
    assert_eq!(dbg_clean_a, dbg_clean_b);

    // 2. Failing doc: Page 1 has `CHART_LABEL_COLLISION` (overcrowded endpoint labels on short chart),
    //    Page 2 has `MISSING_GLYPH` inside mark/series labels under Latin-only fonts.
    //    `emit_pdf()` blocks with `EmitBlocked`, while `emit_debug_pdf()` renders cleanly.
    let latin_only = default_latin_fonts();
    let failing_spec = json!({
        "metadata": { "title": "S21 Failing Diagnostics" },
        "defaultPageSize": { "width": 380.0, "height": 220.0 },
        "themes": s20_chart_themes(false),
        "defaultTheme": "light",
        "pages": [
            {
                "type": "page",
                "id": "line-collision",
                "root": {
                    "type": "box",
                    "width": 340.0,
                    "height": 92.0,
                    "child": {
                        "type": "chart",
                        "label": "crowded-lines",
                        "spec": {
                            "type": "multiScenarioLines",
                            "categories": ["Q1", "Q2"],
                            "series": [
                                { "name": "S1", "values": [50.0, 50.1] },
                                { "name": "S2", "values": [50.0, 50.2] },
                                { "name": "S3", "values": [50.0, 50.3] },
                                { "name": "S4", "values": [50.0, 50.4] },
                                { "name": "S5", "values": [50.0, 50.5] },
                                { "name": "S6", "values": [50.0, 50.6] },
                                { "name": "S7", "values": [50.0, 50.7] },
                                { "name": "S8", "values": [50.0, 50.8] },
                                { "name": "S9", "values": [50.0, 50.9] }
                            ]
                        }
                    }
                }
            },
            {
                "type": "page",
                "id": "mark-missing-glyph",
                "root": {
                    "type": "chart",
                    "label": "missing-glyph-chart",
                    "spec": {
                        "type": "multiScenarioLines",
                        "categories": ["Q1", "Q2"],
                        "series": [
                            { "name": "乐观", "values": [10.0, 20.0] }
                        ],
                        "marks": [
                            { "type": "referenceLine", "value": 25.0, "label": "目标" },
                            { "type": "callout", "categoryIndex": 0, "value": 10.0, "text": "峰值" }
                        ]
                    }
                }
            }
        ]
    });

    let compiled_fail = compile(
        &serde_json::to_string(&failing_spec).unwrap(),
        &latin_only,
        &images,
    )
    .unwrap();
    let diags = compiled_fail.diagnostics();
    assert!(
        diags
            .iter()
            .any(|d| d.code == DiagnosticCode::ChartLabelCollision
                && d.page == std::num::NonZeroU32::new(1)),
        "expected CHART_LABEL_COLLISION on page 1, got {diags:?}"
    );
    assert!(
        diags
            .iter()
            .any(|d| d.code == DiagnosticCode::MissingGlyph
                && d.page == std::num::NonZeroU32::new(2)),
        "expected lifted MISSING_GLYPH on page 2 from series/mark labels, got {diags:?}"
    );
    assert!(matches!(
        compiled_fail.emit_pdf(),
        Err(F10Error::EmitBlocked { error_count }) if error_count.get() >= 2
    ));

    let dbg_fail_a = compiled_fail
        .emit_debug_pdf(&DebugPdfOptions::default())
        .unwrap();
    let dbg_fail_b = compiled_fail
        .emit_debug_pdf(&DebugPdfOptions::default())
        .unwrap();
    assert_eq!(dbg_fail_a, dbg_fail_b);
    let parsed_dbg = ParsedPdf::parse(&dbg_fail_a);
    let dbg_pages = parsed_dbg.page_ids();
    assert_eq!(dbg_pages.len(), 2);
    assert!(
        parsed_dbg
            .extract_page_text(dbg_pages[0])
            .contains("CHART_LABEL_COLLISION")
    );
    assert!(
        parsed_dbg
            .extract_page_text_allowing_notdef(dbg_pages[1])
            .contains("MISSING_GLYPH")
    );
}

#[test]
fn debug_pdf_overflow_f64_parity_and_painted_childless_box_slack_pill() {
    let fonts = default_latin_fonts();
    let images = ImageAssets::new();
    let spec = json!({
        "defaultPageSize": { "width": 400.0, "height": 160.0 },
        "themes": {
            "light": {
                "colors": { "ink": "#111111", "bg": "#ffffff", "accent": "#2563eb" },
                "fonts": { "sans": ["Instrument Sans"], "mono": ["IBM Plex Mono"] },
                "textStyles": {
                    "tight": {
                        "fontRole": "sans",
                        "size": 10.0,
                        "weight": 400,
                        "leading": 14.75,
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
                "id": "p-ov",
                "root": {
                    "type": "box",
                    "width": 200.0,
                    "height": 32.8,
                    "child": {
                        "type": "text",
                        "label": "err-text-v-overflow",
                        "textStyle": "tight",
                        "runs": [{ "type": "text", "text": "L1\nL2\nL3\nL4\nL5\nL6\nL7" }]
                    }
                }
            },
            {
                "type": "page",
                "id": "p-bar",
                "root": {
                    "type": "box",
                    "width": 338.0,
                    "height": 20.0,
                    "align": "stretch",
                    "valign": "stretch",
                    "child": {
                        "type": "row",
                        "label": "bar-strip",
                        "valign": "stretch",
                        "children": [
                            {
                                "size": { "type": "flex", "weight": 58.0 },
                                "node": {
                                    "type": "box",
                                    "fill": { "type": "solid", "color": "accent" }
                                }
                            },
                            {
                                "size": { "type": "flex", "weight": 42.0 },
                                "node": { "type": "box" }
                            }
                        ]
                    }
                }
            }
        ]
    });

    let compiled = compile(&serde_json::to_string(&spec).unwrap(), &fonts, &images).unwrap();
    assert_eq!(
        compiled.diagnostics()[0].message,
        "vertical overflow by +70.5pt (~5 lines)"
    );

    let debug_bytes = compiled
        .emit_debug_pdf(&DebugPdfOptions::default())
        .unwrap();
    let parsed = ParsedPdf::parse(&debug_bytes);
    let pages = parsed.page_ids();
    assert_eq!(pages.len(), 2);

    let p1_text = parsed.extract_page_text(pages[0]);
    assert!(
        p1_text.contains("!OVERFLOW +70.5pt v"),
        "expected !OVERFLOW +70.5pt v pill on page 1, got: {p1_text}"
    );

    // 338 * 42 / 100 = 141.96 -> +142pt (not +338pt!).
    let p2_text = parsed.extract_page_text(pages[1]);
    assert!(
        p2_text.contains("slack +142pt"),
        "expected slack +142pt pill for partial-fill bar strip, got: {p2_text}"
    );
    assert!(
        !p2_text.contains("slack +338pt"),
        "must not count painted childless box as empty slack (+338pt), got: {p2_text}"
    );
}

#[test]
fn debug_pdf_does_not_duplicate_ancestor_label_pill_on_unlabeled_overflowing_child() {
    let fonts = default_latin_fonts();
    let images = ImageAssets::new();
    let spec = json!({
        "defaultPageSize": { "width": 320.0, "height": 140.0 },
        "themes": {
            "light": {
                "colors": { "ink": "#111111", "bg": "#ffffff", "border": "#cccccc" },
                "fonts": { "sans": ["Instrument Sans"], "mono": ["IBM Plex Mono"] },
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
        "pages": [{
            "type": "page",
            "id": "p-anc",
            "root": {
                "type": "box",
                "label": "exec-risks-mod",
                "width": 160.0,
                "height": 24.0,
                "child": {
                    "type": "box",
                    "child": {
                        "type": "stack",
                        "children": [
                            { "node": { "type": "box", "height": 50.0 } }
                        ]
                    }
                }
            }
        }]
    });

    let compiled = compile(&serde_json::to_string(&spec).unwrap(), &fonts, &images).unwrap();
    let stack_diag = compiled
        .diagnostics()
        .iter()
        .find(|d| d.ast_path.as_deref() == Some("pages[0].root.child.child"))
        .expect("expected overflowing inner stack diagnostic");
    assert_eq!(stack_diag.label, None);
    assert_eq!(stack_diag.ancestor_label.as_deref(), Some("exec-risks-mod"));

    let debug_bytes = compiled
        .emit_debug_pdf(&DebugPdfOptions::default())
        .unwrap();
    let parsed = ParsedPdf::parse(&debug_bytes);
    let page_text = parsed.extract_page_text(parsed.page_ids()[0]);
    assert_eq!(
        page_text.matches("exec-risks-mod").count(),
        1,
        "ancestor label pill must appear exactly once (no duplicate body pill), got: {page_text}"
    );
}

#[test]
fn stacked_timeline_bars_scenario_8_light_dark_cjk_markdown_deterministic_pdf_and_debug() {
    use crate::{MarkdownOptions, MarkdownView};

    let mut fonts = default_latin_fonts();
    fonts.register(build_synthetic_cjk_font()).unwrap();
    let images = ImageAssets::new();

    let spec = json!({
        "metadata": { "title": "Stacked Timeline Bars E2E" },
        "defaultPageSize": { "width": 500.0, "height": 300.0 },
        "themes": s20_chart_themes(true),
        "defaultTheme": "light",
        "pages": [
            {
                "type": "page",
                "id": "light-stacked",
                "root": {
                    "type": "box",
                    "padding": { "top": 12.0, "right": 12.0, "bottom": 12.0, "left": 12.0 },
                    "child": {
                        "type": "chart",
                        "label": "light-mix",
                        "spec": {
                            "type": "stackedTimelineBars",
                            "categories": ["FY22", "FY23", "FY24E", "FY25E"],
                            "series": [
                                { "name": "Core", "values": [40.0, 50.0, 60.0, 75.0], "color": "accent" },
                                { "name": "Cloud", "values": [20.0, 30.0, 45.0, 60.0] },
                                { "name": "Rebates", "values": [-5.0, -8.0, 0.0, -10.0] }
                            ],
                            "forecastStart": 2,
                            "axisLabel": "Revenue ($M)",
                            "valueFmt": "${:.0f}M",
                            "marks": [
                                { "type": "referenceLine", "value": 120.0, "label": "Target", "lineStyle": "dashed" },
                                { "type": "callout", "categoryIndex": 3, "value": 135.0, "text": "Peak" }
                            ]
                        }
                    }
                }
            },
            {
                "type": "page",
                "id": "dark-stacked",
                "theme": "dark",
                "root": {
                    "type": "box",
                    "fill": { "type": "solid", "color": "bg" },
                    "padding": { "top": 12.0, "right": 12.0, "bottom": 12.0, "left": 12.0 },
                    "child": {
                        "type": "chart",
                        "label": "dark-cjk-mix",
                        "spec": {
                            "type": "stackedTimelineBars",
                            "categories": ["中文", "测试"],
                            "series": [
                                { "name": "中文", "values": [35.0, 55.0] },
                                { "name": "测试", "values": [15.0, -10.0] }
                            ],
                            "valueFmt": "{:.0f}"
                        }
                    }
                }
            }
        ]
    });

    let raw = serde_json::to_string(&spec).unwrap();
    let compiled_a = compile(&raw, &fonts, &images).unwrap();
    let compiled_b = compile(&raw, &fonts, &images).unwrap();
    assert!(
        compiled_a.diagnostics().is_empty(),
        "unexpected diagnostics: {:?}",
        compiled_a.diagnostics()
    );

    let md = compiled_a
        .to_markdown(MarkdownView::Layout, &MarkdownOptions::default())
        .unwrap();
    assert_eq!(md.matches("| stackedTimelineBars | plotBox:").count(), 2);

    let pdf_a = compiled_a.emit_pdf().unwrap();
    let pdf_b = compiled_b.emit_pdf().unwrap();
    assert_eq!(pdf_a, pdf_b, "repeated emit_pdf() must be byte-identical");
    assert!(pdf_a.starts_with(b"%PDF-1.7"));

    let parsed = ParsedPdf::parse(&pdf_a);
    let pages = parsed.page_ids();
    assert_eq!(pages.len(), 2);
    let p0_text = parsed.extract_page_text(pages[0]);
    for expected in [
        "Core", "Cloud", "Rebates", "$55M", "$72M", "$105M", "$125M", "Target", "Peak",
    ] {
        assert!(
            p0_text.contains(expected),
            "missing `{expected}` in page 1: {p0_text:?}"
        );
    }
    let p1_text = parsed.extract_page_text(pages[1]);
    for expected in ["中文", "测试", "50", "45"] {
        assert!(
            p1_text.contains(expected),
            "missing `{expected}` in page 2: {p1_text:?}"
        );
    }

    let dbg_a = compiled_a
        .emit_debug_pdf(&DebugPdfOptions::default())
        .unwrap();
    let dbg_b = compiled_b
        .emit_debug_pdf(&DebugPdfOptions::default())
        .unwrap();
    assert_eq!(dbg_a, dbg_b);
    assert!(dbg_a.starts_with(b"%PDF-1.7"));
}

#[test]
fn grouped_bars_scenario_9_light_dark_cjk_markdown_deterministic_pdf_and_debug() {
    use crate::{MarkdownOptions, MarkdownView};

    let mut fonts = default_latin_fonts();
    fonts.register(build_synthetic_cjk_font()).unwrap();
    let images = ImageAssets::new();

    let spec = json!({
        "metadata": { "title": "Grouped Bars E2E" },
        "defaultPageSize": { "width": 520.0, "height": 300.0 },
        "themes": s20_chart_themes(true),
        "defaultTheme": "light",
        "pages": [
            {
                "type": "page",
                "id": "light-grouped",
                "root": {
                    "type": "box",
                    "padding": { "top": 12.0, "right": 12.0, "bottom": 12.0, "left": 12.0 },
                    "child": {
                        "type": "chart",
                        "label": "light-cluster",
                        "spec": {
                            "type": "groupedBars",
                            "categories": ["North", "South", "EMEA"],
                            "series": [
                                { "name": "FY23", "values": [40.0, 50.0, 62.0], "color": "accent" },
                                { "name": "FY24", "values": [48.0, -12.0, 78.0] }
                            ],
                            "axisLabel": "Revenue ($M)",
                            "valueFmt": "${:.0f}M",
                            "marks": [
                                { "type": "referenceLine", "value": 70.0, "label": "Target", "lineStyle": "dashed" },
                                { "type": "callout", "categoryIndex": 2, "value": 78.0, "text": "Leader" }
                            ]
                        }
                    }
                }
            },
            {
                "type": "page",
                "id": "dark-grouped",
                "theme": "dark",
                "root": {
                    "type": "box",
                    "fill": { "type": "solid", "color": "bg" },
                    "padding": { "top": 12.0, "right": 12.0, "bottom": 12.0, "left": 12.0 },
                    "child": {
                        "type": "chart",
                        "label": "dark-cjk",
                        "spec": {
                            "type": "groupedBars",
                            "categories": ["中文", "测试"],
                            "series": [
                                { "name": "中文", "values": [35.0, 55.0] },
                                { "name": "测试", "values": [15.0, -10.0] }
                            ],
                            "valueFmt": "{:.0f}"
                        }
                    }
                }
            }
        ]
    });

    let raw = serde_json::to_string(&spec).unwrap();
    let compiled_a = compile(&raw, &fonts, &images).unwrap();
    let compiled_b = compile(&raw, &fonts, &images).unwrap();
    assert!(
        compiled_a.diagnostics().is_empty(),
        "unexpected diagnostics: {:?}",
        compiled_a.diagnostics()
    );

    let md = compiled_a
        .to_markdown(MarkdownView::Layout, &MarkdownOptions::default())
        .unwrap();
    assert_eq!(md.matches("| groupedBars | plotBox:").count(), 2);

    let pdf_a = compiled_a.emit_pdf().unwrap();
    let pdf_b = compiled_b.emit_pdf().unwrap();
    assert_eq!(pdf_a, pdf_b, "repeated emit_pdf() must be byte-identical");
    assert!(pdf_a.starts_with(b"%PDF-1.7"));

    let parsed = ParsedPdf::parse(&pdf_a);
    let pages = parsed.page_ids();
    assert_eq!(pages.len(), 2);
    let p0_text = parsed.extract_page_text(pages[0]);
    for expected in [
        "FY23", "FY24", "$40M", "$48M", "$50M", "-$12M", "$62M", "$78M", "Target", "Leader",
    ] {
        assert!(
            p0_text.contains(expected),
            "missing `{expected}` in page 1: {p0_text:?}"
        );
    }
    let p1_text = parsed.extract_page_text(pages[1]);
    for expected in ["中文", "测试", "35", "15", "55", "-10"] {
        assert!(
            p1_text.contains(expected),
            "missing `{expected}` in page 2: {p1_text:?}"
        );
    }

    let dbg_a = compiled_a
        .emit_debug_pdf(&DebugPdfOptions::default())
        .unwrap();
    let dbg_b = compiled_b
        .emit_debug_pdf(&DebugPdfOptions::default())
        .unwrap();
    assert_eq!(dbg_a, dbg_b);
    assert!(dbg_a.starts_with(b"%PDF-1.7"));
}

#[test]
fn c02_scenario_8_variance_bridge_scoped_theme_markdown_deterministic_pdf_and_dotted_connectors() {
    use crate::{MarkdownOptions, MarkdownView};

    let fonts = default_latin_fonts();
    let images = ImageAssets::new();

    let spec = json!({
        "metadata": { "title": "Variance Bridge E2E" },
        "defaultPageSize": { "width": 520.0, "height": 300.0 },
        "themes": s20_chart_themes(false),
        "defaultTheme": "light",
        "pages": [
            {
                "type": "page",
                "id": "light-bridge",
                "root": {
                    "type": "box",
                    "padding": { "top": 12.0, "right": 12.0, "bottom": 12.0, "left": 12.0 },
                    "child": {
                        "type": "chart",
                        "label": "vb-light",
                        "spec": {
                            "type": "varianceBridge",
                            "steps": [
                                { "label": "FY25", "kind": "total", "value": 100.0 },
                                { "label": "Vol", "kind": "delta", "value": 30.0 },
                                { "label": "Mix", "kind": "delta", "value": -12.0 },
                                { "label": "FY26", "kind": "total", "value": 118.0 }
                            ],
                            "axisLabel": "EBITDA ($M)",
                            "valueFmt": "${:,.0f}M",
                            "legendLoc": "top",
                            "totalLabel": "Totals",
                            "positiveLabel": "Gains",
                            "negativeLabel": "Drags",
                            "marks": [
                                { "type": "referenceLine", "value": 110.0, "label": "Plan", "lineStyle": "dashed" }
                            ]
                        }
                    }
                }
            },
            {
                "type": "page",
                "id": "scoped-dark-bridge",
                "root": {
                    "type": "box",
                    "theme": "dark",
                    "fill": { "type": "solid", "color": "bg" },
                    "padding": { "top": 12.0, "right": 12.0, "bottom": 12.0, "left": 12.0 },
                    "child": {
                        "type": "chart",
                        "label": "vb-dark-scoped",
                        "spec": {
                            "type": "varianceBridge",
                            "steps": [
                                { "label": "Base", "kind": "total", "value": 80.0 },
                                { "label": "FX", "kind": "delta", "value": -15.0 },
                                { "label": "Price", "kind": "delta", "value": 25.0 },
                                { "label": "End", "kind": "total", "value": 90.0 }
                            ],
                            "totalColor": "accent",
                            "valueFmt": "${:,.0f}M"
                        }
                    }
                }
            }
        ]
    });

    let raw = serde_json::to_string(&spec).unwrap();
    let compiled_a = compile(&raw, &fonts, &images).unwrap();
    let compiled_b = compile(&raw, &fonts, &images).unwrap();
    assert!(
        compiled_a.diagnostics().is_empty(),
        "unexpected diagnostics: {:?}",
        compiled_a.diagnostics()
    );

    let md = compiled_a
        .to_markdown(MarkdownView::Layout, &MarkdownOptions::default())
        .unwrap();
    assert_eq!(md.matches("| varianceBridge | plotBox: ").count(), 2);

    let pdf_a = compiled_a.emit_pdf().unwrap();
    let pdf_b = compiled_b.emit_pdf().unwrap();
    assert_eq!(pdf_a, pdf_b, "repeated emit_pdf() must be byte-identical");
    assert!(pdf_a.starts_with(b"%PDF-1.7"));

    let parsed = ParsedPdf::parse(&pdf_a);
    let pages = parsed.page_ids();
    assert_eq!(pages.len(), 2);

    let p0_text = parsed.extract_page_text(pages[0]);
    for expected in [
        "FY25", "Vol", "Mix", "FY26", "$100M", "+$30M", "-$12M", "$118M", "Totals", "Gains",
        "Drags", "Plan",
    ] {
        assert!(
            p0_text.contains(expected),
            "missing `{expected}` in page 1: {p0_text:?}"
        );
    }

    // Exactly 3 horizontal dotted 0.5pt connector strokes (`[w 2w] = [0.5, 1.0]`, phase `0.0`) appear on each emitted page.
    let count_dotted_connectors = |page_id| -> usize {
        extract_page_stroked_segments(&parsed, page_id)
            .into_iter()
            .filter(|s| {
                (s.y1 - s.y2).abs() < 0.001
                    && (s.x2 - s.x1).abs() > 1.0
                    && (s.line_width - 0.5).abs() < 0.001
                    && s.dash.as_ref().is_some_and(|(arr, phase)| {
                        arr.len() == 2
                            && (arr[0] - 0.5).abs() < 0.001
                            && (arr[1] - 1.0).abs() < 0.001
                            && phase.abs() < 0.001
                    })
            })
            .count()
    };
    assert_eq!(
        count_dotted_connectors(pages[0]),
        3,
        "expected 3 horizontal dotted 0.5pt connector strokes on page 1"
    );
    assert_eq!(
        count_dotted_connectors(pages[1]),
        3,
        "expected 3 horizontal dotted 0.5pt connector strokes on page 2"
    );
    let p1_text = parsed.extract_page_text(pages[1]);
    for expected in [
        "Base", "FX", "Price", "End", "$80M", "-$15M", "+$25M", "$90M",
    ] {
        assert!(
            p1_text.contains(expected),
            "missing `{expected}` in page 2: {p1_text:?}"
        );
    }
}
