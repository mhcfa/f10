//! Public API integration tests for `CompiledDocument::emit_pptx` (Increment 1 Scenarios 1–12 & Increment 2 Scenarios 1–6).

#[cfg(feature = "pptx")]
#[path = "common/font_fixtures.rs"]
mod font_fixtures;
#[cfg(feature = "pptx")]
#[path = "common/pptx_inspector.rs"]
mod pptx_inspector;

use f10_core::FontSet;
use f10_fonts::DEFAULT_LATIN_FONTS;
use serde_json::{Value, json};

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

fn minimal_themes() -> Value {
    json!({
        "light": {
            "colors": {
                "bg": "#ffffff",
                "surface": "#f3f4f6",
                "ink": "#111827",
                "accent": "#2563eb",
                "muted": "#64748b",
                "translucent": "#11223380"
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
                "tight": {
                    "fontRole": "sans",
                    "size": 10.0,
                    "weight": 400,
                    "leading": 8.0,
                    "color": "ink"
                },
                "generous": {
                    "fontRole": "sans",
                    "size": 10.0,
                    "weight": 400,
                    "leading": 24.0,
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

#[cfg(not(feature = "pptx"))]
#[test]
fn scenario_1_disabled_pptx_feature_fails_fast_before_options_and_emit_blocked() {
    use f10_core::{ErrorCode, ImageAssets, PptxOptions, compile};
    use indexmap::IndexMap;

    let fonts = default_latin_fonts();
    let images = ImageAssets::new();

    // Valid document fails fast with `PptxEmitFailed`.
    let spec = json!({
        "defaultPageSize": { "width": 960.0, "height": 540.0 },
        "themes": minimal_themes(),
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "root": {
                "type": "text",
                "textStyle": "body",
                "runs": [{ "type": "text", "text": "Hello PPTX" }]
            }
        }]
    });
    let compiled = compile(&to_json(&spec), &fonts, &images).unwrap();
    let err = compiled.emit_pptx(&PptxOptions::default()).unwrap_err();
    assert_eq!(err.code(), ErrorCode::PptxEmitFailed);
    assert_eq!(err.ast_path(), None);

    // Even with invalid options + Pass 3 errors, feature-disabled check fires first.
    let overflow_spec = json!({
        "defaultPageSize": { "width": 960.0, "height": 540.0 },
        "themes": minimal_themes(),
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "root": {
                "type": "box",
                "width": 20.0,
                "height": 20.0,
                "child": { "type": "box", "width": 50.0, "height": 50.0 }
            }
        }]
    });
    let compiled_err = compile(&to_json(&overflow_spec), &fonts, &images).unwrap();
    assert!(compiled_err.has_errors());
    let mut bad_map = IndexMap::new();
    bad_map.insert("".to_owned(), "Arial".to_owned());
    let disabled_err = compiled_err
        .emit_pptx(&PptxOptions { font_map: bad_map })
        .unwrap_err();
    assert_eq!(disabled_err.code(), ErrorCode::PptxEmitFailed);
    assert_eq!(disabled_err.ast_path(), None);
}

#[cfg(feature = "pptx")]
mod enabled {
    use std::io::Cursor;

    use f10_core::{
        CompiledDocument, EmitTarget, ErrorCode, F10Error, FontSet, ImageAssets, PptxOptions,
        compile,
    };
    use f10_fonts::DEFAULT_LATIN_FONTS;
    use indexmap::IndexMap;
    use serde_json::{Value, json};

    use super::{default_latin_fonts, minimal_themes, to_json};
    use crate::font_fixtures::{
        StaticTtfSpec, VariableAxisSpec, VariableTtfSpec, build_format4_cmap, build_renamed_font,
        build_sfnt, build_static_ttf, build_synthetic_cjk_font, build_utf16_name_table,
        build_variable_cff2_otf, build_variable_ttf, pack_ttc, read_sfnt_tables,
        strip_variation_tables,
    };
    use crate::pptx_inspector::{ParsedPptx, XmlElement};

    fn compile_ok(spec: &Value, fonts: &FontSet, images: &ImageAssets) -> CompiledDocument {
        match compile(&to_json(spec), fonts, images) {
            Ok(doc) => doc,
            Err(err) => panic!("expected compile success, got {err}"),
        }
    }

    fn emit_and_parse(doc: &CompiledDocument, options: &PptxOptions) -> (Vec<u8>, ParsedPptx) {
        let bytes = match doc.emit_pptx(options) {
            Ok(b) => b,
            Err(err) => panic!("expected emit_pptx success, got {err}"),
        };
        let parsed = match ParsedPptx::parse_and_validate(&bytes) {
            Ok(p) => p,
            Err(err) => panic!("OOXML structural validation failed: {err}"),
        };
        (bytes, parsed)
    }

    fn build_synthetic_arabic_font() -> Vec<u8> {
        let (version, mut tables) = read_sfnt_tables(DEFAULT_LATIN_FONTS[2].bytes);
        strip_variation_tables(&mut tables);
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

    fn make_1x1_png() -> Vec<u8> {
        let mut out = Vec::new();
        let mut encoder = png::Encoder::new(Cursor::new(&mut out), 1, 1);
        encoder.set_color(png::ColorType::Rgb);
        encoder.set_depth(png::BitDepth::Eight);
        let Ok(mut writer) = encoder.write_header() else {
            panic!("png header write failed");
        };
        if let Err(err) = writer.write_image_data(&[255, 0, 0]) {
            panic!("png data write failed: {err}");
        }
        drop(writer);
        out
    }

    fn shape_body_pr(shape: &XmlElement) -> &XmlElement {
        match shape.child("p:txBody").and_then(|b| b.child("a:bodyPr")) {
            Some(pr) => pr,
            None => panic!("expected p:txBody/a:bodyPr on shape"),
        }
    }

    #[test]
    fn scenario_1_precondition_gating_and_error_surface() {
        let fonts = default_latin_fonts();
        let images = ImageAssets::new();

        // Document with 2 Pass 3 errors (horizontal + vertical overflow).
        let err_spec = json!({
            "defaultPageSize": { "width": 960.0, "height": 540.0 },
            "themes": minimal_themes(),
            "defaultTheme": "light",
            "pages": [{
                "type": "page",
                "root": {
                    "type": "box",
                    "width": 20.0,
                    "height": 20.0,
                    "child": { "type": "box", "width": 50.0, "height": 50.0 }
                }
            }]
        });
        let err_doc = compile_ok(&err_spec, &fonts, &images);
        assert_eq!(err_doc.summary().error_count, 2);

        // Precondition 2 (`INVALID_PPTX_OPTIONS`) MUST fire BEFORE precondition 3 (`EMIT_BLOCKED`).
        let invalid_maps: Vec<Vec<(&str, &str)>> = vec![
            vec![("", "Arial")],
            vec![("   ", "Arial")],
            vec![("Instrument Sans", "")],
            vec![("Instrument Sans", " \t ")],
            vec![("Bad\0Key", "Arial")],
            vec![("Instrument Sans", "Bad\nVal")],
            vec![("Bad\u{FFFE}Key", "Arial")],
            vec![("Instrument Sans", "Bad\u{FFFF}Val")],
            vec![("Instrument Sans", "Arial"), ("instrument sans", "Calibri")],
        ];
        for pairs in invalid_maps {
            let mut font_map = IndexMap::new();
            for (k, v) in pairs {
                font_map.insert(k.to_owned(), v.to_owned());
            }
            let err = err_doc.emit_pptx(&PptxOptions { font_map }).unwrap_err();
            assert_eq!(err.code(), ErrorCode::InvalidPptxOptions);
            assert_eq!(err.ast_path(), None);
        }

        // Precondition 3: valid options on errored doc -> `EmitBlocked { target: Pptx }`
        // and `emit_pdf` preserves exact `EmitTarget::Pdf` message.
        let pptx_blocked = err_doc.emit_pptx(&PptxOptions::default()).unwrap_err();
        assert_eq!(pptx_blocked.code(), ErrorCode::EmitBlocked);
        assert_eq!(pptx_blocked.ast_path(), None);
        assert_eq!(
            pptx_blocked.to_string(),
            "cannot emit PPTX: document has 2 hard layout errors"
        );
        assert!(matches!(
            pptx_blocked,
            F10Error::EmitBlocked {
                target: EmitTarget::Pptx,
                error_count
            } if error_count.get() == 2
        ));

        let pdf_blocked = err_doc.emit_pdf().unwrap_err();
        assert_eq!(pdf_blocked.code(), ErrorCode::EmitBlocked);
        assert_eq!(
            pdf_blocked.to_string(),
            "cannot emit PDF: document has 2 hard layout errors"
        );
        assert!(matches!(
            pdf_blocked,
            F10Error::EmitBlocked {
                target: EmitTarget::Pdf,
                error_count
            } if error_count.get() == 2
        ));

        // Precondition 5: mixed page sizes -> `PptxEmitFailed` naming 1-based mismatching page & sizes.
        let mixed_spec = json!({
            "defaultPageSize": { "width": 960.0, "height": 540.0 },
            "themes": minimal_themes(),
            "defaultTheme": "light",
            "pages": [
                { "type": "page", "root": { "type": "text", "textStyle": "body", "runs": [{ "type": "text", "text": "P1" }] } },
                { "type": "page", "root": { "type": "text", "textStyle": "body", "runs": [{ "type": "text", "text": "P2" }] } },
                {
                    "type": "page",
                    "size": { "width": 612.0, "height": 792.0 },
                    "root": { "type": "text", "textStyle": "body", "runs": [{ "type": "text", "text": "P3" }] }
                }
            ]
        });
        let mixed_doc = compile_ok(&mixed_spec, &fonts, &images);
        let mixed_err = mixed_doc.emit_pptx(&PptxOptions::default()).unwrap_err();
        assert_eq!(mixed_err.code(), ErrorCode::PptxEmitFailed);
        assert_eq!(mixed_err.ast_path(), None);
        let mixed_msg = mixed_err.to_string();
        assert!(mixed_msg.contains("page 3"), "msg={mixed_msg}");
        assert!(mixed_msg.contains("960pt x 540pt"), "msg={mixed_msg}");
        assert!(mixed_msg.contains("612pt x 792pt"), "msg={mixed_msg}");

        // Precondition 6: slide dimensions outside `72pt..=4032pt` fail fast; boundaries succeed.
        for (w, h) in [
            (71.0, 200.0),
            (200.0, 71.0),
            (4033.0, 200.0),
            (200.0, 4033.0),
        ] {
            let bad_size_spec = json!({
                "defaultPageSize": { "width": w, "height": h },
                "themes": minimal_themes(),
                "defaultTheme": "light",
                "pages": [{ "type": "page" }]
            });
            let bad_doc = compile_ok(&bad_size_spec, &fonts, &images);
            let err = bad_doc.emit_pptx(&PptxOptions::default()).unwrap_err();
            assert_eq!(err.code(), ErrorCode::PptxEmitFailed);
            assert_eq!(err.ast_path(), None);
        }

        for (w, h) in [(72.0, 72.0), (4032.0, 4032.0)] {
            let ok_spec = json!({
                "defaultPageSize": { "width": w, "height": h },
                "themes": minimal_themes(),
                "defaultTheme": "light",
                "pages": [{ "type": "page" }]
            });
            let ok_doc = compile_ok(&ok_spec, &fonts, &images);
            let (_, parsed) = emit_and_parse(&ok_doc, &PptxOptions::default());
            assert_eq!(parsed.slide_shapes(1).unwrap().len(), 0);
        }
    }

    #[test]
    fn scenario_2_zip_integrity_determinism_and_font_face_types() {
        let fonts = default_latin_fonts();
        let images = ImageAssets::new();
        let spec = json!({
            "defaultPageSize": { "width": 960.0, "height": 540.0 },
            "themes": minimal_themes(),
            "defaultTheme": "light",
            "pages": [
                {
                    "type": "page",
                    "root": {
                        "type": "text",
                        "textStyle": "body",
                        "runs": [{ "type": "text", "text": "Determinism check slide 1" }]
                    }
                },
                {
                    "type": "page",
                    "root": {
                        "type": "text",
                        "textStyle": "body",
                        "runs": [{ "type": "text", "text": "Determinism check slide 2" }]
                    }
                }
            ]
        });

        let doc_a = compile_ok(&spec, &fonts, &images);
        let (bytes_a1, parsed) = emit_and_parse(&doc_a, &PptxOptions::default());
        let (bytes_a2, _) = emit_and_parse(&doc_a, &PptxOptions::default());
        assert_eq!(bytes_a1, bytes_a2);

        // Register extra unused static, renamed, TTC, variable TTF, and variable CFF2 OTF fonts:
        // output bytes must remain bit-for-bit identical.
        let mut extra_fonts = default_latin_fonts();
        let renamed_a = build_renamed_font("Unused Alpha", "UnusedAlpha-Regular");
        let renamed_b = build_static_ttf(&StaticTtfSpec {
            base_bytes: DEFAULT_LATIN_FONTS[0].bytes,
            rename: Some(("Unused Beta", "Regular", "UnusedBeta-Regular")),
            os2_weight: Some(400),
        });
        let ttc = pack_ttc(&[&renamed_a, &renamed_b]);
        let var_ttf = build_variable_ttf(&VariableTtfSpec {
            base_bytes: DEFAULT_LATIN_FONTS[0].bytes,
            family: "Unused VarTTF",
            postscript: "UnusedVarTTF-Regular",
            os2_weight: Some(400),
            axes: &[VariableAxisSpec {
                tag: *b"wght",
                min: 100.0,
                default: 400.0,
                max: 900.0,
            }],
            wght_advance_delta: 40,
            wght_outline_dx: 10,
            slant_shear_dx: 0,
            mvar_cpht_delta: None,
        });
        let var_cff2 = build_variable_cff2_otf("Unused VarCFF2", "UnusedVarCFF2-Regular");
        extra_fonts.register(ttc).unwrap();
        extra_fonts.register(var_ttf).unwrap();
        extra_fonts.register(var_cff2).unwrap();

        let doc_b = compile_ok(&spec, &extra_fonts, &images);
        let (bytes_b, _) = emit_and_parse(&doc_b, &PptxOptions::default());
        assert_eq!(bytes_a1, bytes_b);

        // Verify ZIP entries use Deflate (method 8) and non-zero CRC32 on every XML part.
        for entry in parsed.entries() {
            assert_eq!(entry.method, 8, "entry `{}`", entry.name);
            assert_ne!(entry.crc32, 0, "entry `{}`", entry.name);
        }

        // Also confirm TTC face_index=1 resolves `face_family` properly when actively used.
        let ttc_spec = json!({
            "defaultPageSize": { "width": 960.0, "height": 540.0 },
            "themes": {
                "t": {
                    "colors": { "ink": "#111827" },
                    "fonts": { "ttcSecond": ["Unused Beta"] },
                    "textStyles": {
                        "body": { "fontRole": "ttcSecond", "size": 12.0, "weight": 400, "leading": 16.0, "color": "ink" }
                    },
                    "tableStyles": {}
                }
            },
            "defaultTheme": "t",
            "pages": [{
                "type": "page",
                "root": {
                    "type": "text",
                    "textStyle": "body",
                    "runs": [{ "type": "text", "text": "TTC face 1" }]
                }
            }]
        });
        let ttc_doc = compile_ok(&ttc_spec, &extra_fonts, &images);
        let (_, ttc_parsed) = emit_and_parse(&ttc_doc, &PptxOptions::default());
        let slide1 = ttc_parsed.slide(1).unwrap();
        let latins = slide1.descendants_named("a:latin");
        assert!(
            latins
                .iter()
                .any(|el| el.attr("typeface") == Some("Unused Beta"))
        );
    }

    #[test]
    fn scenario_3_opc_skeleton_metadata_and_token_independent_theme_seeding() {
        let fonts = default_latin_fonts();
        let images = ImageAssets::new();
        let spec = json!({
            "metadata": {
                "title": "Q4 Board Deck",
                "author": "Finance Team",
                "subject": "Quarterly Performance",
                "keywords": ["finance", "", "board"]
            },
            "defaultPageSize": { "width": 960.0, "height": 540.0 },
            "themes": {
                "custom": {
                    "colors": {
                        "c0": "#010203",
                        "c1": "#102030",
                        "c2": "#405060",
                        "c3": "#708090",
                        "c4": "#aa00bb"
                    },
                    "fonts": {
                        "f0": ["Instrument Sans"],
                        "f1": ["JetBrains Mono"]
                    },
                    "textStyles": {
                        "t0": {
                            "fontRole": "f0",
                            "size": 12.0,
                            "weight": 400,
                            "leading": 16.0,
                            "color": "c0",
                            "linkColor": "c4"
                        }
                    },
                    "tableStyles": {},
                    "chart": {
                        "fontRole": "f0",
                        "series": ["#112233", "#445566"],
                        "actualColor": "c0",
                        "forecastColor": "c1",
                        "positiveColor": "c2",
                        "negativeColor": "c3",
                        "mutedBarColor": "c3",
                        "axisColor": "c0",
                        "gridColor": "c2",
                        "labelColor": "c0",
                        "mutedLabelColor": "c2",
                        "forecastZoneFill": "c1",
                        "legendCardFill": "c1",
                        "legendCardBorder": "c2",
                        "calloutFill": "c1",
                        "referenceLineColor": "c0",
                        "markerHaloColor": "c1",
                        "compactThresholds": { "narrowWidth": 200.0, "shortHeight": 120.0 },
                        "minPlotSize": { "width": 40.0, "height": 30.0 },
                        "typography": {
                            "regular": { "tickSize": 8.0, "axisLabelSize": 9.0, "valueSize": 9.0, "legendSize": 8.0 },
                            "compact": { "tickSize": 7.0, "axisLabelSize": 8.0, "valueSize": 8.0, "legendSize": 7.0 }
                        }
                    }
                }
            },
            "defaultTheme": "custom",
            "pages": [
                { "type": "page", "root": { "type": "text", "textStyle": "t0", "runs": [{ "type": "text", "text": "Slide 1" }] } },
                { "type": "page", "root": { "type": "text", "textStyle": "t0", "runs": [{ "type": "text", "text": "Slide 2" }] } }
            ]
        });

        let mut font_map = IndexMap::new();
        font_map.insert("Instrument Sans".to_owned(), "Calibri".to_owned());
        font_map.insert("JetBrains Mono".to_owned(), "Consolas".to_owned());

        let doc = compile_ok(&spec, &fonts, &images);
        let (_, parsed) = emit_and_parse(&doc, &PptxOptions { font_map });

        // Exact fixed archive part order (no presProps, viewProps, tableStyles).
        assert_eq!(
            parsed.entry_names(),
            vec![
                "[Content_Types].xml",
                "_rels/.rels",
                "docProps/core.xml",
                "docProps/app.xml",
                "ppt/presentation.xml",
                "ppt/_rels/presentation.xml.rels",
                "ppt/theme/theme1.xml",
                "ppt/slideMasters/slideMaster1.xml",
                "ppt/slideMasters/_rels/slideMaster1.xml.rels",
                "ppt/slideLayouts/slideLayout1.xml",
                "ppt/slideLayouts/_rels/slideLayout1.xml.rels",
                "ppt/slides/slide1.xml",
                "ppt/slides/_rels/slide1.xml.rels",
                "ppt/slides/slide2.xml",
                "ppt/slides/_rels/slide2.xml.rels",
            ]
        );

        // Metadata without wall-clock dcterms timestamps.
        let core = parsed.xml("docProps/core.xml").unwrap();
        assert_eq!(
            core.child("dc:title").unwrap().text_content(),
            "Q4 Board Deck"
        );
        assert_eq!(
            core.child("dc:creator").unwrap().text_content(),
            "Finance Team"
        );
        assert_eq!(
            core.child("dc:subject").unwrap().text_content(),
            "Quarterly Performance"
        );
        assert_eq!(
            core.child("cp:keywords").unwrap().text_content(),
            "finance, board"
        );
        assert!(core.descendants_named("dcterms:created").is_empty());
        assert!(core.descendants_named("dcterms:modified").is_empty());

        // App props: `f10` and exact slide count.
        let app = parsed.xml("docProps/app.xml").unwrap();
        assert_eq!(app.child("Slides").unwrap().text_content(), "2");
        assert_eq!(app.child("Application").unwrap().text_content(), "f10");

        // Presentation dimensions, notesSz, defaultTextStyle, ID floors.
        let pres = parsed.xml("ppt/presentation.xml").unwrap();
        let sld_sz = pres.child("p:sldSz").unwrap();
        assert_eq!(sld_sz.attr("cx"), Some("12192000"));
        assert_eq!(sld_sz.attr("cy"), Some("6858000"));
        assert_eq!(sld_sz.attr("type"), None);
        assert!(pres.child("p:notesSz").is_some());
        assert!(pres.child("p:defaultTextStyle").is_some());
        let sld_ids = pres.descendants_named("p:sldId");
        assert_eq!(sld_ids.len(), 2);
        assert_eq!(sld_ids[0].attr("id"), Some("256"));
        assert_eq!(sld_ids[1].attr("id"), Some("257"));

        // Slide master carries white background and txStyles.
        let master = parsed.xml("ppt/slideMasters/slideMaster1.xml").unwrap();
        let bg_clr = master
            .child("p:cSld")
            .unwrap()
            .child("p:bg")
            .unwrap()
            .descendants_named("a:srgbClr")[0];
        assert_eq!(bg_clr.attr("val"), Some("FFFFFF"));
        assert!(master.child("p:txStyles").is_some());

        // Theme seeding: chart.series first, then colors.values(), hlink from linkColor, mapped fonts.
        let theme = parsed.xml("ppt/theme/theme1.xml").unwrap();
        let clr_scheme = theme
            .child("a:themeElements")
            .unwrap()
            .child("a:clrScheme")
            .unwrap();
        let slot_val = |name: &str| -> String {
            clr_scheme
                .child(name)
                .unwrap()
                .child("a:srgbClr")
                .unwrap()
                .attr("val")
                .unwrap()
                .to_owned()
        };
        assert_eq!(slot_val("a:dk1"), "000000");
        assert_eq!(slot_val("a:lt1"), "FFFFFF");
        assert_eq!(slot_val("a:dk2"), "1F2937");
        assert_eq!(slot_val("a:lt2"), "F3F4F6");
        assert_eq!(slot_val("a:accent1"), "112233");
        assert_eq!(slot_val("a:accent2"), "445566");
        assert_eq!(slot_val("a:accent3"), "010203");
        assert_eq!(slot_val("a:accent4"), "102030");
        assert_eq!(slot_val("a:accent5"), "405060");
        assert_eq!(slot_val("a:accent6"), "708090");
        assert_eq!(slot_val("a:hlink"), "AA00BB");
        assert_eq!(slot_val("a:folHlink"), "AA00BB");

        let font_scheme = theme
            .child("a:themeElements")
            .unwrap()
            .child("a:fontScheme")
            .unwrap();
        assert_eq!(
            font_scheme
                .child("a:majorFont")
                .unwrap()
                .child("a:latin")
                .unwrap()
                .attr("typeface"),
            Some("Calibri")
        );
        assert_eq!(
            font_scheme
                .child("a:minorFont")
                .unwrap()
                .child("a:latin")
                .unwrap()
                .attr("typeface"),
            Some("Consolas")
        );

        // Theme without linkColor falls back hlink -> accent1.
        let no_link_spec = json!({
            "defaultPageSize": { "width": 960.0, "height": 540.0 },
            "themes": {
                "minimal": {
                    "colors": { "only": "#abcdef" },
                    "fonts": { "only": ["Instrument Sans"] },
                    "textStyles": {
                        "body": { "fontRole": "only", "size": 12.0, "weight": 400, "leading": 16.0, "color": "only" }
                    },
                    "tableStyles": {}
                }
            },
            "defaultTheme": "minimal",
            "pages": [{ "type": "page" }]
        });
        let no_link_doc = compile_ok(&no_link_spec, &fonts, &images);
        let (_, no_link_parsed) = emit_and_parse(&no_link_doc, &PptxOptions::default());
        let no_link_clr = no_link_parsed
            .xml("ppt/theme/theme1.xml")
            .unwrap()
            .child("a:themeElements")
            .unwrap()
            .child("a:clrScheme")
            .unwrap();
        assert_eq!(
            no_link_clr
                .child("a:hlink")
                .unwrap()
                .child("a:srgbClr")
                .unwrap()
                .attr("val"),
            Some("ABCDEF")
        );
    }

    #[test]
    fn scenario_4_xml_escaping_across_text_metadata_and_urls() {
        let fonts = default_latin_fonts();
        let images = ImageAssets::new();
        let tricky = "A & B < C > \"D\" 'E'";
        let tricky_url = "https://example.com/search?q=a&b=2&tag=x";
        let spec = json!({
            "metadata": {
                "title": tricky,
                "author": tricky,
                "subject": tricky,
                "keywords": [tricky]
            },
            "defaultPageSize": { "width": 960.0, "height": 540.0 },
            "themes": minimal_themes(),
            "defaultTheme": "light",
            "pages": [{
                "type": "page",
                "root": {
                    "type": "text",
                    "textStyle": "body",
                    "runs": [
                        { "type": "text", "text": tricky },
                        { "type": "link", "href": tricky_url, "runs": [{ "type": "text", "text": " <link & \"go\"> " }] }
                    ]
                }
            }]
        });

        let doc = compile_ok(&spec, &fonts, &images);
        let (_, parsed) = emit_and_parse(&doc, &PptxOptions::default());
        assert_eq!(
            parsed
                .xml("docProps/core.xml")
                .unwrap()
                .child("dc:title")
                .unwrap()
                .text_content(),
            tricky
        );
        let slide1 = parsed.slide(1).unwrap();
        let texts: Vec<String> = slide1
            .descendants_named("a:t")
            .into_iter()
            .map(XmlElement::text_content)
            .collect();
        assert_eq!(
            texts,
            vec![tricky.to_owned(), " <link & \"go\"> ".to_owned()]
        );
        let rels = parsed.slide_rels(1).unwrap();
        let ext_rel = rels
            .children_named("Relationship")
            .into_iter()
            .find(|r| r.attr("TargetMode") == Some("External"))
            .unwrap();
        assert_eq!(ext_rel.attr("Target"), Some(tricky_url));
    }

    #[test]
    fn scenario_5_backgrounds_linear_gradients_and_nested_opacity() {
        let fonts = default_latin_fonts();
        let images = ImageAssets::new();
        let spec = json!({
            "defaultPageSize": { "width": 960.0, "height": 540.0 },
            "themes": minimal_themes(),
            "defaultTheme": "light",
            "pages": [
                // Slide 1: omitted fill -> no `<p:bg>`.
                { "type": "page" },
                // Slide 2: solid slide fill.
                { "type": "page", "fill": { "type": "solid", "color": "#112233" } },
                // Slide 3: horizontal, vertical, diagonal, and inset linear gradients.
                {
                    "type": "page",
                    "root": {
                        "type": "stack",
                        "children": [
                            {
                                "node": {
                                    "type": "box",
                                    "width": 100.0,
                                    "height": 40.0,
                                    "fill": {
                                        "type": "linearGradient",
                                        "start": { "x": 0.0, "y": 0.0 },
                                        "end": { "x": 1.0, "y": 0.0 },
                                        "stops": [
                                            { "offset": 0.0, "color": "#111111" },
                                            { "offset": 1.0, "color": "#eeeeee" }
                                        ]
                                    }
                                }
                            },
                            {
                                "node": {
                                    "type": "box",
                                    "width": 100.0,
                                    "height": 40.0,
                                    "fill": {
                                        "type": "linearGradient",
                                        "start": { "x": 0.0, "y": 0.0 },
                                        "end": { "x": 0.0, "y": 1.0 },
                                        "stops": [
                                            { "offset": 0.0, "color": "#111111" },
                                            { "offset": 1.0, "color": "#eeeeee" }
                                        ]
                                    }
                                }
                            },
                            {
                                "node": {
                                    "type": "box",
                                    "width": 100.0,
                                    "height": 100.0,
                                    "fill": {
                                        "type": "linearGradient",
                                        "start": { "x": 0.0, "y": 0.0 },
                                        "end": { "x": 1.0, "y": 1.0 },
                                        "stops": [
                                            { "offset": 0.0, "color": "#111111" },
                                            { "offset": 1.0, "color": "#eeeeee" }
                                        ]
                                    }
                                }
                            },
                            {
                                "node": {
                                    "type": "box",
                                    "width": 200.0,
                                    "height": 40.0,
                                    "fill": {
                                        "type": "linearGradient",
                                        "start": { "x": 0.2, "y": 0.0 },
                                        "end": { "x": 0.8, "y": 0.0 },
                                        "stops": [
                                            { "offset": 0.0, "color": "#aa0000" },
                                            { "offset": 1.0, "color": "#0000aa" }
                                        ]
                                    }
                                }
                            }
                        ]
                    }
                },
                // Slide 4: nested opacity propagation (0.5 * 0.5 = 0.25) into fill, stroke, and text.
                {
                    "type": "page",
                    "root": {
                        "type": "box",
                        "opacity": 0.5,
                        "child": {
                            "type": "box",
                            "opacity": 0.5,
                            "child": {
                                "type": "box",
                                "width": 200.0,
                                "height": 60.0,
                                "padding": { "top": 8.0, "right": 8.0, "bottom": 8.0, "left": 8.0 },
                                "fill": { "type": "solid", "color": "#11223380" },
                                "stroke": {
                                    "top": { "weight": 2.0, "color": "#ff0000" },
                                    "right": { "weight": 2.0, "color": "#ff0000" },
                                    "bottom": { "weight": 2.0, "color": "#ff0000" },
                                    "left": { "weight": 2.0, "color": "#ff0000" }
                                },
                                "child": {
                                    "type": "text",
                                    "textStyle": "body",
                                    "runs": [{ "type": "text", "text": "Faded" }]
                                }
                            }
                        }
                    }
                }
            ]
        });

        let doc = compile_ok(&spec, &fonts, &images);
        let (_, parsed) = emit_and_parse(&doc, &PptxOptions::default());

        // Slide 1: omitted fill -> no `<p:bg>`.
        assert!(
            parsed
                .slide(1)
                .unwrap()
                .child("p:cSld")
                .unwrap()
                .child("p:bg")
                .is_none()
        );

        // Slide 2: solid `<p:bg>`.
        let bg2 = parsed
            .slide(2)
            .unwrap()
            .child("p:cSld")
            .unwrap()
            .child("p:bg")
            .unwrap();
        assert_eq!(
            bg2.descendants_named("a:srgbClr")[0].attr("val"),
            Some("112233")
        );

        // Slide 3: 4 box shapes (horizontal, vertical, diagonal, inset).
        let s3_shapes = parsed.slide_shapes(3).unwrap();
        assert_eq!(s3_shapes.len(), 4);
        for (idx, expected_ang) in [(0, "0"), (1, "5400000"), (2, "2700000"), (3, "0")] {
            let grad = s3_shapes[idx]
                .child("p:spPr")
                .unwrap()
                .child("a:gradFill")
                .unwrap();
            let lin = grad.child("a:lin").unwrap();
            assert_eq!(lin.attr("ang"), Some(expected_ang));
            assert_eq!(lin.attr("scaled"), Some("0"));
        }
        let inset_stops = s3_shapes[3]
            .child("p:spPr")
            .unwrap()
            .child("a:gradFill")
            .unwrap()
            .child("a:gsLst")
            .unwrap()
            .children_named("a:gs");
        let inset_positions: Vec<Option<&str>> =
            inset_stops.iter().map(|s| s.attr("pos")).collect();
        assert_eq!(
            inset_positions,
            vec![Some("0"), Some("20000"), Some("80000"), Some("100000")]
        );

        // Slide 4: nested opacity 0.25 multiplies fill (0x80/255 * 0.25 = 12549), stroke (25000), text (25000).
        let s4_shapes = parsed.slide_shapes(4).unwrap();
        assert_eq!(s4_shapes.len(), 1);
        let sp_pr = s4_shapes[0].child("p:spPr").unwrap();
        let fill_alpha = sp_pr
            .child("a:solidFill")
            .unwrap()
            .descendants_named("a:alpha")[0]
            .attr("val");
        assert_eq!(fill_alpha, Some("12549"));
        let stroke_alpha = sp_pr.child("a:ln").unwrap().descendants_named("a:alpha")[0].attr("val");
        assert_eq!(stroke_alpha, Some("25000"));
        let text_alpha = s4_shapes[0]
            .child("p:txBody")
            .unwrap()
            .descendants_named("a:r")[0]
            .descendants_named("a:alpha")[0]
            .attr("val");
        assert_eq!(text_alpha, Some("25000"));
    }

    #[test]
    fn scenario_6_flat_containers_boxes_strokes_and_rules() {
        let fonts = default_latin_fonts();
        let images = ImageAssets::new();
        let spec = json!({
            "defaultPageSize": { "width": 960.0, "height": 540.0 },
            "themes": minimal_themes(),
            "defaultTheme": "light",
            "pages": [{
                "type": "page",
                "root": {
                    "type": "stack",
                    "gap": 8.0,
                    "children": [
                        {
                            "node": {
                                "type": "row",
                                "gap": 8.0,
                                "children": [
                                    // Uniform solid stroke box wrapping a stack (non-merged -> background <p:sp> before child).
                                    {
                                        "node": {
                                            "type": "box",
                                            "width": 120.0,
                                            "height": 40.0,
                                            "fill": { "type": "solid", "color": "surface" },
                                            "stroke": {
                                                "top": { "weight": 2.0, "color": "ink", "style": "solid" },
                                                "right": { "weight": 2.0, "color": "ink", "style": "solid" },
                                                "bottom": { "weight": 2.0, "color": "ink", "style": "solid" },
                                                "left": { "weight": 2.0, "color": "ink", "style": "solid" }
                                            },
                                            "child": {
                                                "type": "stack",
                                                "children": [{
                                                    "node": {
                                                        "type": "text",
                                                        "textStyle": "body",
                                                        "runs": [{ "type": "text", "text": "Inside" }]
                                                    }
                                                }]
                                            }
                                        }
                                    },
                                    // Uniform dashed stroke leaf.
                                    {
                                        "node": {
                                            "type": "box",
                                            "width": 60.0,
                                            "height": 40.0,
                                            "stroke": {
                                                "top": { "weight": 1.0, "color": "accent", "style": "dashed" },
                                                "right": { "weight": 1.0, "color": "accent", "style": "dashed" },
                                                "bottom": { "weight": 1.0, "color": "accent", "style": "dashed" },
                                                "left": { "weight": 1.0, "color": "accent", "style": "dashed" }
                                            }
                                        }
                                    },
                                    // Uniform dotted stroke leaf.
                                    {
                                        "node": {
                                            "type": "box",
                                            "width": 60.0,
                                            "height": 40.0,
                                            "stroke": {
                                                "top": { "weight": 1.0, "color": "accent", "style": "dotted" },
                                                "right": { "weight": 1.0, "color": "accent", "style": "dotted" },
                                                "bottom": { "weight": 1.0, "color": "accent", "style": "dotted" },
                                                "left": { "weight": 1.0, "color": "accent", "style": "dotted" }
                                            }
                                        }
                                    }
                                ]
                            }
                        },
                        // PerSide stroke (all 4 sides distinct weights/colors) inside a grid.
                        {
                            "node": {
                                "type": "grid",
                                "columns": [{ "type": "pt", "value": 200.0 }],
                                "children": [{
                                    "node": {
                                        "type": "box",
                                        "width": 200.0,
                                        "height": 30.0,
                                        "fill": { "type": "solid", "color": "surface" },
                                        "stroke": {
                                            "top": { "weight": 2.0, "color": "ink" },
                                            "right": { "weight": 1.0, "color": "muted" },
                                            "bottom": { "weight": 3.0, "color": "ink" },
                                            "left": { "weight": 4.0, "color": "accent", "style": "dashed" }
                                        },
                                        "child": {
                                            "type": "text",
                                            "textStyle": "body",
                                            "runs": [{ "type": "text", "text": "PerSide child" }]
                                        }
                                    }
                                }]
                            }
                        },
                        // Layer with horizontal & vertical rules.
                        {
                            "node": {
                                "type": "box",
                                "width": 200.0,
                                "height": 50.0,
                                "child": {
                                    "type": "layer",
                                    "children": [
                                        {
                                            "align": "stretch",
                                            "valign": "start",
                                            "node": {
                                                "type": "rule",
                                                "direction": "horizontal",
                                                "weight": 2.0,
                                                "color": "ink",
                                                "style": "dashed"
                                            }
                                        },
                                        {
                                            "align": "start",
                                            "valign": "stretch",
                                            "node": {
                                                "type": "rule",
                                                "direction": "vertical",
                                                "weight": 1.5,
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

        let doc = compile_ok(&spec, &fonts, &images);
        let (_, parsed) = emit_and_parse(&doc, &PptxOptions::default());
        let slide1 = parsed.slide(1).unwrap();
        assert!(slide1.descendants_named("p:grpSp").is_empty());

        let shapes = parsed.slide_shapes(1).unwrap();
        assert_eq!(shapes.len(), 12);

        let ln0 = shapes[0].child("p:spPr").unwrap().child("a:ln").unwrap();
        assert_eq!(ln0.attr("algn"), Some("in"));
        assert_eq!(ln0.attr("cap"), Some("flat"));
        assert_eq!(ln0.child("a:prstDash").unwrap().attr("val"), Some("solid"));
        assert_eq!(shapes[1].text_content(), "Inside");

        assert_eq!(
            shapes[2]
                .child("p:spPr")
                .unwrap()
                .child("a:ln")
                .unwrap()
                .child("a:prstDash")
                .unwrap()
                .attr("val"),
            Some("dash")
        );
        assert_eq!(
            shapes[3]
                .child("p:spPr")
                .unwrap()
                .child("a:ln")
                .unwrap()
                .child("a:prstDash")
                .unwrap()
                .attr("val"),
            Some("sysDot")
        );

        assert_eq!(shapes[4].name, "p:sp");
        assert_eq!(shapes[5].text_content(), "PerSide child");
        // 4 PerSide edge connectors: top (6), right (7), bottom (8), left (9).
        for shape in &shapes[6..=9] {
            assert_eq!(shape.name, "p:cxnSp");
        }
        let top_ext = shapes[6]
            .child("p:spPr")
            .unwrap()
            .child("a:xfrm")
            .unwrap()
            .child("a:ext")
            .unwrap();
        assert_eq!(top_ext.attr("cy"), Some("0"));
        let right_off = shapes[7]
            .child("p:spPr")
            .unwrap()
            .child("a:xfrm")
            .unwrap()
            .child("a:off")
            .unwrap();
        // right stroke weight = 1pt -> centerline x = (200 - 0.5) * 12700 = 2_533_650 EMU.
        assert_eq!(right_off.attr("x"), Some("2533650"));
        let bottom_ext = shapes[8]
            .child("p:spPr")
            .unwrap()
            .child("a:xfrm")
            .unwrap()
            .child("a:ext")
            .unwrap();
        assert_eq!(bottom_ext.attr("cy"), Some("0"));
        let left_off = shapes[9]
            .child("p:spPr")
            .unwrap()
            .child("a:xfrm")
            .unwrap()
            .child("a:off")
            .unwrap();
        assert_eq!(left_off.attr("x"), Some("25400"));

        assert_eq!(shapes[10].name, "p:cxnSp");
        assert_eq!(
            shapes[10]
                .child("p:spPr")
                .unwrap()
                .child("a:xfrm")
                .unwrap()
                .child("a:ext")
                .unwrap()
                .attr("cy"),
            Some("0")
        );
        assert_eq!(
            shapes[10]
                .child("p:spPr")
                .unwrap()
                .child("a:ln")
                .unwrap()
                .child("a:prstDash")
                .unwrap()
                .attr("val"),
            Some("dash")
        );
        assert_eq!(shapes[11].name, "p:cxnSp");
        assert_eq!(
            shapes[11]
                .child("p:spPr")
                .unwrap()
                .child("a:xfrm")
                .unwrap()
                .child("a:ext")
                .unwrap()
                .attr("cx"),
            Some("0")
        );
        assert_eq!(
            shapes[11]
                .child("p:spPr")
                .unwrap()
                .child("a:ln")
                .unwrap()
                .child("a:prstDash")
                .unwrap()
                .attr("val"),
            Some("sysDot")
        );
    }

    #[test]
    fn scenario_7_box_text_merge_eligible_and_ineligible_guardrails() {
        let fonts = default_latin_fonts();
        let images = ImageAssets::new();

        let eligible_spec = json!({
            "defaultPageSize": { "width": 960.0, "height": 540.0 },
            "themes": minimal_themes(),
            "defaultTheme": "light",
            "pages": [
                {
                    "type": "page",
                    "root": {
                        "type": "box",
                        "width": 200.0,
                        "height": 60.0,
                        "padding": { "top": 6.0, "right": 6.0, "bottom": 6.0, "left": 6.0 },
                        "fill": { "type": "solid", "color": "surface" },
                        "stroke": {
                            "top": { "weight": 2.0, "color": "ink" },
                            "right": { "weight": 2.0, "color": "ink" },
                            "bottom": { "weight": 2.0, "color": "ink" },
                            "left": { "weight": 2.0, "color": "ink" }
                        },
                        "align": "start",
                        "valign": "start",
                        "child": {
                            "type": "text",
                            "textStyle": "generous",
                            "align": "start",
                            "runs": [{ "type": "text", "text": "Rect card" }]
                        }
                    }
                },
                {
                    "type": "page",
                    "root": {
                        "type": "box",
                        "width": 200.0,
                        "height": 60.0,
                        "radius": 10.0,
                        "padding": { "top": 10.0, "right": 10.0, "bottom": 10.0, "left": 10.0 },
                        "fill": { "type": "solid", "color": "surface" },
                        "align": "start",
                        "valign": "start",
                        "child": {
                            "type": "text",
                            "textStyle": "tight",
                            "align": "start",
                            "runs": [{ "type": "text", "text": "Rounded card" }]
                        }
                    }
                },
                {
                    "type": "page",
                    "root": {
                        "type": "box",
                        "width": 100.0,
                        "height": 28.0,
                        "radius": 14.0,
                        "padding": { "top": 2.0, "right": 2.0, "bottom": 2.0, "left": 2.0 },
                        "fill": { "type": "solid", "color": "accent" },
                        "align": "center",
                        "valign": "center",
                        "child": {
                            "type": "text",
                            "textStyle": "body",
                            "align": "center",
                            "runs": [{ "type": "text", "text": "PILL" }]
                        }
                    }
                }
            ]
        });
        let eligible_doc = compile_ok(&eligible_spec, &fonts, &images);
        let (_, eligible_parsed) = emit_and_parse(&eligible_doc, &PptxOptions::default());

        let s1 = eligible_parsed.slide_shapes(1).unwrap();
        assert_eq!(s1.len(), 1);
        let bp1 = shape_body_pr(s1[0]);
        assert_eq!(bp1.attr("anchor"), Some("t"));
        assert_eq!(bp1.attr("lIns"), Some("101600"));
        assert!(bp1.attr("tIns").unwrap().parse::<i64>().unwrap() > 101_600);

        let s2 = eligible_parsed.slide_shapes(2).unwrap();
        assert_eq!(s2.len(), 1);
        let bp2 = shape_body_pr(s2[0]);
        let expected_rr_ins =
            ((10.0 - 10.0 * (1.0 - std::f64::consts::FRAC_1_SQRT_2)) * 12_700.0).round() as i64;
        assert_eq!(bp2.attr("lIns"), Some(expected_rr_ins.to_string().as_str()));

        let s3 = eligible_parsed.slide_shapes(3).unwrap();
        assert_eq!(s3.len(), 1);
        let bp3 = shape_body_pr(s3[0]);
        assert_eq!(bp3.attr("anchor"), Some("ctr"));
        assert_eq!(bp3.attr("lIns"), Some("0"));
        assert_eq!(bp3.attr("rIns"), Some("0"));
        assert_eq!(bp3.attr("tIns"), Some("0"));
        assert_eq!(bp3.attr("bIns"), Some("0"));

        let ineligible_spec = json!({
            "defaultPageSize": { "width": 960.0, "height": 540.0 },
            "themes": minimal_themes(),
            "defaultTheme": "light",
            "pages": [
                {
                    "type": "page",
                    "root": {
                        "type": "box",
                        "width": 200.0,
                        "height": 40.0,
                        "fill": { "type": "solid", "color": "surface" },
                        "stroke": { "bottom": { "weight": 1.0, "color": "ink" } },
                        "child": {
                            "type": "text",
                            "textStyle": "body",
                            "runs": [{ "type": "text", "text": "PerSide" }]
                        }
                    }
                },
                {
                    "type": "page",
                    "root": {
                        "type": "box",
                        "width": 200.0,
                        "height": 40.0,
                        "fill": { "type": "solid", "color": "surface" },
                        "align": "start",
                        "child": {
                            "type": "text",
                            "textStyle": "body",
                            "align": "end",
                            "runs": [{ "type": "text", "text": "Mismatch" }]
                        }
                    }
                },
                {
                    "type": "page",
                    "root": {
                        "type": "row",
                        "children": [{
                            "node": {
                                "type": "stack",
                                "align": "stretch",
                                "children": [
                                    { "node": { "type": "box", "width": 300.0, "height": 10.0 } },
                                    {
                                        "node": {
                                            "type": "box",
                                            "fill": { "type": "solid", "color": "surface" },
                                            "align": "stretch",
                                            "child": {
                                                "type": "text",
                                                "textStyle": "body",
                                                "align": "end",
                                                "runs": [{ "type": "text", "text": "Short" }]
                                            }
                                        }
                                    }
                                ]
                            }
                        }]
                    }
                },
                {
                    "type": "page",
                    "root": {
                        "type": "box",
                        "width": 200.0,
                        "height": 40.0,
                        "radius": 12.0,
                        "padding": { "top": 1.0, "right": 1.0, "bottom": 1.0, "left": 1.0 },
                        "fill": { "type": "solid", "color": "surface" },
                        "align": "start",
                        "valign": "start",
                        "child": {
                            "type": "text",
                            "textStyle": "body",
                            "align": "start",
                            "runs": [{ "type": "text", "text": "Too tight" }]
                        }
                    }
                },
                {
                    "type": "page",
                    "root": {
                        "type": "box",
                        "width": 200.0,
                        "height": 60.0,
                        "radius": 20.0,
                        "padding": { "top": 2.0, "right": 2.0, "bottom": 2.0, "left": 2.0 },
                        "fill": { "type": "solid", "color": "surface" },
                        "align": "center",
                        "valign": "center",
                        "child": {
                            "type": "text",
                            "textStyle": "body",
                            "align": "center",
                            "runs": [{ "type": "text", "text": "Line 1\nLine 2" }]
                        }
                    }
                }
            ]
        });
        let inel_doc = compile_ok(&ineligible_spec, &fonts, &images);
        let (_, inel_parsed) = emit_and_parse(&inel_doc, &PptxOptions::default());

        assert_eq!(inel_parsed.slide_shapes(1).unwrap().len(), 3);
        assert_eq!(inel_parsed.slide_shapes(2).unwrap().len(), 2);
        assert_eq!(inel_parsed.slide_shapes(3).unwrap().len(), 2);
        assert_eq!(inel_parsed.slide_shapes(4).unwrap().len(), 2);
        assert_eq!(inel_parsed.slide_shapes(5).unwrap().len(), 2);
    }

    #[test]
    fn scenario_8_text_typography_half_leading_newlines_superscripts_and_anti_wrap() {
        let fonts = default_latin_fonts();
        let images = ImageAssets::new();
        // Measure exact shaped width of `"Status Badge"` (body 10pt) so the merged roundRect pill
        // has raw `box.w` slack >= 4pt and padding-only inner slack >= 4pt, while effective slack
        // `box.w - (lIns + hidden) - (rIns + hidden) - paragraph.width` is strictly < 4pt.
        let measure_spec = json!({
            "defaultPageSize": { "width": 960.0, "height": 540.0 },
            "themes": minimal_themes(),
            "defaultTheme": "light",
            "pages": [{
                "type": "page",
                "root": {
                    "type": "stack",
                    "children": [{
                        "node": {
                            "type": "text",
                            "textStyle": "body",
                            "runs": [{ "type": "text", "text": "Status Badge" }]
                        }
                    }]
                }
            }]
        });
        let measure_doc = compile_ok(&measure_spec, &fonts, &images);
        let (_, measure_parsed) = emit_and_parse(&measure_doc, &PptxOptions::default());
        let pill_text_cx_emu: f64 = measure_parsed.slide_shapes(1).unwrap()[0]
            .child("p:spPr")
            .unwrap()
            .child("a:xfrm")
            .unwrap()
            .child("a:ext")
            .unwrap()
            .attr("cx")
            .unwrap()
            .parse()
            .unwrap();
        let pill_text_w_pt = pill_text_cx_emu / 12_700.0;
        let pill_h = 40.0_f64;
        let pill_radius = 20.0_f64;
        let pill_pad_x = 2.0_f64;
        let pill_w = ((pill_text_w_pt + 10.0) * 100.0).round() / 100.0;
        let pill_hidden = pill_radius * (1.0 - std::f64::consts::FRAC_1_SQRT_2);
        assert!(
            pill_w > pill_h,
            "pill width ({pill_w}) must exceed height ({pill_h}) so clamped radius == 20pt"
        );
        assert!(
            pill_w - pill_text_w_pt >= 4.0,
            "raw box.w slack must be >= 4pt"
        );
        assert!(
            pill_w - 2.0 * pill_pad_x - pill_text_w_pt >= 4.0,
            "padding-only inner slack must be >= 4pt"
        );
        assert!(
            pill_w - 2.0 * pill_hidden - pill_text_w_pt < 4.0,
            "effective roundRect text slack accounting for hidden corner insets must be < 4pt"
        );

        let spec = json!({
            "defaultPageSize": { "width": 960.0, "height": 540.0 },
            "themes": minimal_themes(),
            "defaultTheme": "light",
            "pages": [
                {
                    "type": "page",
                    "root": {
                        "type": "stack",
                        "gap": 8.0,
                        "children": [
                            { "node": { "type": "text", "textStyle": "body", "runs": [] } },
                            {
                                "node": {
                                    "type": "box",
                                    "width": 400.0,
                                    "align": "stretch",
                                    "child": {
                                        "type": "text",
                                        "textStyle": "body",
                                        "runs": [
                                            { "type": "span", "style": { "weight": 400 }, "runs": [{ "type": "text", "text": "w400" }] },
                                            { "type": "span", "style": { "weight": 500 }, "runs": [{ "type": "text", "text": "w500" }] },
                                            { "type": "span", "style": { "weight": 600 }, "runs": [{ "type": "text", "text": "w600" }] },
                                            {
                                                "type": "link",
                                                "href": "https://example.com",
                                                "runs": [{
                                                    "type": "span",
                                                    "style": { "weight": 700, "italic": true, "letterSpacing": 1.5 },
                                                    "runs": [{ "type": "text", "text": "w700" }]
                                                }]
                                            },
                                            { "type": "sup", "runs": [{ "type": "text", "text": "1" }] },
                                            { "type": "text", "text": "\n\nThird" }
                                        ]
                                    }
                                }
                            },
                            {
                                "node": {
                                    "type": "text",
                                    "textStyle": "tight",
                                    "runs": [{ "type": "text", "text": "Tight KPI" }]
                                }
                            },
                            {
                                "node": {
                                    "type": "box",
                                    "width": 300.0,
                                    "align": "stretch",
                                    "child": {
                                        "type": "text",
                                        "textStyle": "generous",
                                        "runs": [{ "type": "text", "text": "Wide single line" }]
                                    }
                                }
                            },
                            {
                                "node": {
                                    "type": "text",
                                    "textStyle": "body",
                                    "runs": [{ "type": "text", "text": "Line A\nLine B" }]
                                }
                            }
                        ]
                    }
                },
                {
                    "type": "page",
                    "root": {
                        "type": "stack",
                        "gap": 8.0,
                        "children": [
                            // Merged narrow single-line rect box -> text (slack == 0 < 4pt => wrap="none").
                            {
                                "node": {
                                    "type": "box",
                                    "fill": { "type": "solid", "color": "surface" },
                                    "padding": { "top": 4.0, "right": 8.0, "bottom": 4.0, "left": 8.0 },
                                    "align": "start",
                                    "child": {
                                        "type": "text",
                                        "textStyle": "body",
                                        "runs": [{ "type": "text", "text": "Narrow Rect" }]
                                    }
                                }
                            },
                            // Merged narrow single-line roundRect pill where raw box.w slack >= 4pt,
                            // but `box.w - (lIns + hidden) - (rIns + hidden)` slack < 4pt => wrap="none".
                            {
                                "node": {
                                    "type": "box",
                                    "width": pill_w,
                                    "height": pill_h,
                                    "radius": pill_radius,
                                    "fill": { "type": "solid", "color": "surface" },
                                    "padding": { "top": 0.0, "right": pill_pad_x, "bottom": 0.0, "left": pill_pad_x },
                                    "align": "center",
                                    "valign": "center",
                                    "child": {
                                        "type": "text",
                                        "textStyle": "body",
                                        "align": "center",
                                        "runs": [{ "type": "text", "text": "Status Badge" }]
                                    }
                                }
                            },
                            // Merged wide single-line box -> text (slack >> 4pt => wrap="square").
                            {
                                "node": {
                                    "type": "box",
                                    "width": 300.0,
                                    "fill": { "type": "solid", "color": "surface" },
                                    "padding": { "top": 4.0, "right": 8.0, "bottom": 4.0, "left": 8.0 },
                                    "align": "stretch",
                                    "child": {
                                        "type": "text",
                                        "textStyle": "body",
                                        "runs": [{ "type": "text", "text": "Wide Merged" }]
                                    }
                                }
                            },
                            // Merged narrow multi-line box -> text (slack == 0 < 4pt, 2 lines => wrap="square").
                            {
                                "node": {
                                    "type": "box",
                                    "fill": { "type": "solid", "color": "surface" },
                                    "padding": { "top": 4.0, "right": 8.0, "bottom": 4.0, "left": 8.0 },
                                    "align": "start",
                                    "child": {
                                        "type": "text",
                                        "textStyle": "body",
                                        "runs": [{ "type": "text", "text": "Narrow Line 1\nNarrow Line 2" }]
                                    }
                                }
                            }
                        ]
                    }
                }
            ]
        });

        let doc = compile_ok(&spec, &fonts, &images);
        let (_, parsed) = emit_and_parse(&doc, &PptxOptions::default());
        let shapes = parsed.slide_shapes(1).unwrap();
        assert_eq!(shapes.len(), 4);

        let paras = shapes[0].child("p:txBody").unwrap().children_named("a:p");
        assert_eq!(paras.len(), 3);
        for p in &paras {
            let end_rpr = p.child("a:endParaRPr").unwrap();
            assert_eq!(end_rpr.attr("sz"), Some("1000"));
        }
        assert!(paras[1].children_named("a:r").is_empty());

        let runs = paras[0].children_named("a:r");
        assert_eq!(runs.len(), 5);
        assert_eq!(runs[0].child("a:rPr").unwrap().attr("b"), Some("0"));
        assert_eq!(runs[1].child("a:rPr").unwrap().attr("b"), Some("0"));
        assert_eq!(runs[2].child("a:rPr").unwrap().attr("b"), Some("1"));
        let r3_pr = runs[3].child("a:rPr").unwrap();
        assert_eq!(r3_pr.attr("b"), Some("1"));
        assert_eq!(r3_pr.attr("i"), Some("1"));
        assert_eq!(r3_pr.attr("u"), Some("sng"));
        assert_eq!(r3_pr.attr("spc"), Some("150"));
        let sup_pr = runs[4].child("a:rPr").unwrap();
        assert_eq!(sup_pr.attr("sz"), Some("1000"));
        assert_eq!(sup_pr.attr("baseline"), Some("35000"));

        let bp1 = shape_body_pr(shapes[1]);
        assert_eq!(bp1.attr("lIns"), Some("0"));
        assert_eq!(bp1.attr("rIns"), Some("0"));
        assert_eq!(bp1.attr("bIns"), Some("0"));
        assert_eq!(bp1.attr("tIns"), Some("0"));
        assert_eq!(bp1.attr("wrap"), Some("none"));
        assert!(bp1.child("a:noAutofit").is_some());

        let bp2 = shape_body_pr(shapes[2]);
        assert!(bp2.attr("tIns").unwrap().parse::<i64>().unwrap() > 0);
        assert_eq!(bp2.attr("wrap"), Some("square"));

        assert_eq!(shape_body_pr(shapes[3]).attr("wrap"), Some("square"));

        // Slide 2: merged `box -> text` anti-wrap assertions (all 4 boxes merged into 1 <p:sp> each).
        let merged_shapes = parsed.slide_shapes(2).unwrap();
        assert_eq!(merged_shapes.len(), 4);
        for shape in &merged_shapes {
            assert_eq!(
                shape
                    .child("p:nvSpPr")
                    .unwrap()
                    .child("p:cNvSpPr")
                    .unwrap()
                    .attr("txBox"),
                None,
                "expected merged box->text shape without txBox=\"1\""
            );
            assert!(
                shape
                    .child("p:spPr")
                    .unwrap()
                    .child("a:solidFill")
                    .is_some()
            );
        }

        // 0: narrow single-line merged rect box -> text => wrap="none".
        assert_eq!(
            merged_shapes[0]
                .child("p:spPr")
                .unwrap()
                .child("a:prstGeom")
                .unwrap()
                .attr("prst"),
            Some("rect")
        );
        assert_eq!(shape_body_pr(merged_shapes[0]).attr("wrap"), Some("none"));

        // 1: narrow single-line merged roundRect pill => wrap="none" because hidden corner insets
        //    push effective slack below 4pt even though raw box.w slack >= 4pt.
        assert_eq!(
            merged_shapes[1]
                .child("p:spPr")
                .unwrap()
                .child("a:prstGeom")
                .unwrap()
                .attr("prst"),
            Some("roundRect")
        );
        let pill_bp = shape_body_pr(merged_shapes[1]);
        assert_eq!(pill_bp.attr("lIns"), Some("0"));
        assert_eq!(pill_bp.attr("rIns"), Some("0"));
        assert_eq!(pill_bp.attr("anchor"), Some("ctr"));
        assert_eq!(pill_bp.attr("wrap"), Some("none"));

        // 2: wide single-line merged box -> text => wrap="square".
        assert_eq!(shape_body_pr(merged_shapes[2]).attr("wrap"), Some("square"));

        // 3: narrow multi-line merged box -> text => wrap="square" with 2 paragraphs.
        assert_eq!(
            merged_shapes[3]
                .child("p:txBody")
                .unwrap()
                .children_named("a:p")
                .len(),
            2
        );
        assert_eq!(shape_body_pr(merged_shapes[3]).attr("wrap"), Some("square"));
    }

    #[test]
    fn scenario_9_multilingual_scripts_rtl_and_case_insensitive_font_map() {
        let mut fonts = default_latin_fonts();
        fonts.register(build_synthetic_cjk_font()).unwrap();
        fonts.register(build_synthetic_arabic_font()).unwrap();
        let images = ImageAssets::new();

        let spec = json!({
            "defaultPageSize": { "width": 960.0, "height": 540.0 },
            "themes": {
                "multi": {
                    "colors": { "ink": "#111827" },
                    "fonts": {
                        "arabicFirst": ["Test Arabic", "Instrument Sans"],
                        "latinCjk": ["Instrument Sans", "Test CJK"]
                    },
                    "textStyles": {
                        "rtl": { "fontRole": "arabicFirst", "size": 12.0, "weight": 400, "leading": 16.0, "color": "ink" },
                        "cjk": { "fontRole": "latinCjk", "size": 12.0, "weight": 400, "leading": 16.0, "color": "ink" }
                    },
                    "tableStyles": {}
                }
            },
            "defaultTheme": "multi",
            "pages": [{
                "type": "page",
                "root": {
                    "type": "stack",
                    "gap": 8.0,
                    "children": [
                        {
                            "node": {
                                "type": "box",
                                "width": 300.0,
                                "align": "stretch",
                                "child": {
                                    "type": "text",
                                    "textStyle": "rtl",
                                    "align": "start",
                                    "runs": [{ "type": "text", "text": "\u{0627}\u{0628}\u{062A} ABC" }]
                                }
                            }
                        },
                        {
                            "node": {
                                "type": "box",
                                "width": 300.0,
                                "align": "stretch",
                                "child": {
                                    "type": "text",
                                    "textStyle": "rtl",
                                    "align": "end",
                                    "runs": [{ "type": "text", "text": "\u{0627}\u{0628}\u{062A}" }]
                                }
                            }
                        },
                        {
                            "node": {
                                "type": "text",
                                "textStyle": "cjk",
                                "runs": [{ "type": "text", "text": "Hello \u{4E2D}\u{6587}" }]
                            }
                        }
                    ]
                }
            }]
        });

        let mut font_map = IndexMap::new();
        font_map.insert("instrument sans".to_owned(), "Arial".to_owned());
        font_map.insert("test cjk".to_owned(), "Microsoft YaHei".to_owned());
        font_map.insert("TEST ARABIC".to_owned(), "Tahoma".to_owned());

        let doc = compile_ok(&spec, &fonts, &images);
        let (_, parsed) = emit_and_parse(&doc, &PptxOptions { font_map });
        let shapes = parsed.slide_shapes(1).unwrap();
        assert_eq!(shapes.len(), 3);

        let p0 = shapes[0].child("p:txBody").unwrap().child("a:p").unwrap();
        let ppr0 = p0.child("a:pPr").unwrap();
        assert_eq!(ppr0.attr("rtl"), Some("1"));
        assert_eq!(ppr0.attr("algn"), Some("r"));
        let r0 = p0.child("a:r").unwrap();
        assert_eq!(
            r0.child("a:t").unwrap().text_content(),
            "\u{0627}\u{0628}\u{062A} ABC"
        );
        let rpr0 = r0.child("a:rPr").unwrap();
        assert_eq!(
            rpr0.child("a:latin").unwrap().attr("typeface"),
            Some("Arial")
        );
        assert_eq!(rpr0.child("a:cs").unwrap().attr("typeface"), Some("Tahoma"));
        assert_eq!(rpr0.child("a:ea").unwrap().attr("typeface"), Some("Tahoma"));

        let p1 = shapes[1].child("p:txBody").unwrap().child("a:p").unwrap();
        assert_eq!(p1.child("a:pPr").unwrap().attr("rtl"), Some("1"));
        assert_eq!(p1.child("a:pPr").unwrap().attr("algn"), Some("l"));
        let rpr1 = p1.child("a:r").unwrap().child("a:rPr").unwrap();
        assert_eq!(
            rpr1.child("a:latin").unwrap().attr("typeface"),
            Some("Tahoma")
        );
        assert_eq!(rpr1.child("a:cs").unwrap().attr("typeface"), Some("Tahoma"));

        let p2 = shapes[2].child("p:txBody").unwrap().child("a:p").unwrap();
        assert_eq!(p2.child("a:pPr").unwrap().attr("rtl"), None);
        let rpr2 = p2.child("a:r").unwrap().child("a:rPr").unwrap();
        assert_eq!(
            rpr2.child("a:latin").unwrap().attr("typeface"),
            Some("Arial")
        );
        assert_eq!(
            rpr2.child("a:ea").unwrap().attr("typeface"),
            Some("Microsoft YaHei")
        );
        assert_eq!(rpr2.child("a:cs").unwrap().attr("typeface"), Some("Arial"));
    }

    #[test]
    fn scenario_10_lists_bullets_autonum_newlines_and_prefix_fallbacks() {
        let fonts = default_latin_fonts();
        let images = ImageAssets::new();

        let mut deep_item = json!({ "runs": [{ "type": "text", "text": "Depth 9" }] });
        for d in (0..9).rev() {
            deep_item = json!({
                "runs": [{ "type": "text", "text": format!("Depth {d}") }],
                "children": [deep_item]
            });
        }

        let spec = json!({
            "defaultPageSize": { "width": 960.0, "height": 540.0 },
            "themes": minimal_themes(),
            "defaultTheme": "light",
            "pages": [
                {
                    "type": "page",
                    "root": {
                        "type": "stack",
                        "gap": 6.0,
                        "children": [
                            {
                                "node": {
                                    "type": "list",
                                    "textStyle": "body",
                                    "marker": { "type": "disc", "size": 4.0 },
                                    "markerColor": "accent",
                                    "indent": 14.0,
                                    "subIndent": 12.0,
                                    "items": []
                                }
                            },
                            {
                                "node": {
                                    "type": "list",
                                    "textStyle": "body",
                                    "marker": { "type": "disc", "size": 4.0 },
                                    "markerColor": "accent",
                                    "indent": 14.0,
                                    "subIndent": 12.0,
                                    "itemGap": 4.0,
                                    "items": [
                                        {
                                            "runs": [{ "type": "text", "text": "First\nSecond line" }],
                                            "children": [{
                                                "runs": [{ "type": "text", "text": "Nested child" }]
                                            }]
                                        },
                                        { "runs": [{ "type": "text", "text": "Last item" }] }
                                    ]
                                }
                            },
                            {
                                "node": {
                                    "type": "list",
                                    "textStyle": "body",
                                    "marker": { "type": "square", "size": 5.0 },
                                    "markerColor": "ink",
                                    "indent": 14.0,
                                    "subIndent": 12.0,
                                    "items": [{ "runs": [{ "type": "text", "text": "Sq" }] }]
                                }
                            },
                            {
                                "node": {
                                    "type": "list",
                                    "textStyle": "generous",
                                    "marker": { "type": "dash", "width": 6.0, "thickness": 1.0 },
                                    "markerColor": "muted",
                                    "indent": 14.0,
                                    "subIndent": 12.0,
                                    "items": [
                                        { "runs": [] },
                                        { "runs": [{ "type": "text", "text": "Da" }] }
                                    ]
                                }
                            }
                        ]
                    }
                },
                {
                    "type": "page",
                    "root": {
                        "type": "stack",
                        "gap": 6.0,
                        "children": [
                            {
                                "node": {
                                    "type": "list",
                                    "textStyle": "body",
                                    "marker": { "type": "number", "start": 1, "suffix": "." },
                                    "indent": 20.0,
                                    "subIndent": 12.0,
                                    "items": [
                                        { "runs": [{ "type": "text", "text": "One" }] },
                                        { "runs": [{ "type": "text", "text": "Two" }] }
                                    ]
                                }
                            },
                            {
                                "node": {
                                    "type": "list",
                                    "textStyle": "body",
                                    "marker": { "type": "number", "start": 5, "suffix": ")" },
                                    "indent": 20.0,
                                    "subIndent": 12.0,
                                    "items": [
                                        { "runs": [{ "type": "text", "text": "Five" }] },
                                        { "runs": [{ "type": "text", "text": "Six" }] }
                                    ]
                                }
                            },
                            {
                                "node": {
                                    "type": "list",
                                    "textStyle": "body",
                                    "marker": { "type": "number", "start": 3, "suffix": ":" },
                                    "indent": 24.0,
                                    "subIndent": 12.0,
                                    "items": [
                                        { "runs": [{ "type": "text", "text": "Alpha" }] },
                                        { "runs": [{ "type": "text", "text": "Beta" }] }
                                    ]
                                }
                            },
                            {
                                "node": {
                                    "type": "list",
                                    "textStyle": "body",
                                    "marker": { "type": "number", "start": 40000, "suffix": "." },
                                    "indent": 48.0,
                                    "subIndent": 12.0,
                                    "items": [
                                        { "runs": [{ "type": "text", "text": "High start" }] },
                                        { "runs": [{ "type": "text", "text": "Next high" }] }
                                    ]
                                }
                            },
                            {
                                "node": {
                                    "type": "list",
                                    "textStyle": "body",
                                    "marker": { "type": "number", "start": 1, "suffix": "." },
                                    "indent": 16.0,
                                    "subIndent": 10.0,
                                    "items": [deep_item]
                                }
                            }
                        ]
                    }
                }
            ]
        });

        let mut font_map = IndexMap::new();
        font_map.insert("Instrument Sans".to_owned(), "Calibri".to_owned());

        let doc = compile_ok(&spec, &fonts, &images);
        let (_, parsed) = emit_and_parse(&doc, &PptxOptions { font_map });

        let s1 = parsed.slide_shapes(1).unwrap();
        assert_eq!(s1.len(), 3);

        let disc_paras = s1[0].child("p:txBody").unwrap().children_named("a:p");
        assert_eq!(disc_paras.len(), 3);
        assert_eq!(disc_paras[0].children_named("a:br").len(), 1);
        assert_eq!(disc_paras[0].child("a:pPr").unwrap().attr("lvl"), Some("0"));
        assert_eq!(
            disc_paras[0].child("a:pPr").unwrap().attr("marL"),
            Some("177800")
        );
        assert_eq!(
            disc_paras[0].child("a:pPr").unwrap().attr("indent"),
            Some("-177800")
        );
        assert_eq!(
            disc_paras[0]
                .child("a:pPr")
                .unwrap()
                .child("a:spcAft")
                .unwrap()
                .child("a:spcPts")
                .unwrap()
                .attr("val"),
            Some("400")
        );
        assert_eq!(
            disc_paras[0]
                .child("a:pPr")
                .unwrap()
                .child("a:buSzPts")
                .unwrap()
                .attr("val"),
            Some("1200")
        );
        assert_eq!(
            disc_paras[0]
                .child("a:pPr")
                .unwrap()
                .child("a:buFont")
                .unwrap()
                .attr("typeface"),
            Some("Arial")
        );
        assert_eq!(
            disc_paras[0]
                .child("a:pPr")
                .unwrap()
                .child("a:buChar")
                .unwrap()
                .attr("char"),
            Some("\u{2022}")
        );
        assert_eq!(disc_paras[1].child("a:pPr").unwrap().attr("lvl"), Some("1"));
        assert_eq!(
            disc_paras[1].child("a:pPr").unwrap().attr("marL"),
            Some("330200")
        );
        assert_eq!(
            disc_paras[2]
                .child("a:pPr")
                .unwrap()
                .child("a:spcAft")
                .unwrap()
                .child("a:spcPts")
                .unwrap()
                .attr("val"),
            Some("0")
        );

        let sq_ppr = s1[1]
            .child("p:txBody")
            .unwrap()
            .child("a:p")
            .unwrap()
            .child("a:pPr")
            .unwrap();
        assert_eq!(sq_ppr.child("a:buSzPts").unwrap().attr("val"), Some("1600"));
        assert_eq!(
            sq_ppr.child("a:buChar").unwrap().attr("char"),
            Some("\u{25AA}")
        );

        // Dash: 1.75 * 6pt = 1050, `–`; first item is empty so `tIns` comes from first non-empty generous item (`> 0`).
        let da_bp = shape_body_pr(s1[2]);
        assert!(da_bp.attr("tIns").unwrap().parse::<i64>().unwrap() > 0);
        let da_ppr = s1[2]
            .child("p:txBody")
            .unwrap()
            .child("a:p")
            .unwrap()
            .child("a:pPr")
            .unwrap();
        assert_eq!(da_ppr.child("a:buSzPts").unwrap().attr("val"), Some("1050"));
        assert_eq!(
            da_ppr.child("a:buChar").unwrap().attr("char"),
            Some("\u{2013}")
        );

        let s2 = parsed.slide_shapes(2).unwrap();
        assert_eq!(s2.len(), 5);

        let n0_ppr = s2[0]
            .child("p:txBody")
            .unwrap()
            .child("a:p")
            .unwrap()
            .child("a:pPr")
            .unwrap();
        assert_eq!(
            n0_ppr.child("a:buFont").unwrap().attr("typeface"),
            Some("Calibri")
        );
        let n0_auto = n0_ppr.child("a:buAutoNum").unwrap();
        assert_eq!(n0_auto.attr("type"), Some("arabicPeriod"));
        assert_eq!(n0_auto.attr("startAt"), None);

        let n1_paras = s2[1].child("p:txBody").unwrap().children_named("a:p");
        assert_eq!(n1_paras.len(), 2);
        for p in &n1_paras {
            let auto = p.child("a:pPr").unwrap().child("a:buAutoNum").unwrap();
            assert_eq!(auto.attr("type"), Some("arabicParenR"));
            assert_eq!(auto.attr("startAt"), Some("5"));
        }

        let fb_colon = s2[2].child("p:txBody").unwrap().children_named("a:p");
        assert!(
            fb_colon[0]
                .child("a:pPr")
                .unwrap()
                .child("a:buNone")
                .is_some()
        );
        assert_eq!(
            fb_colon[0].children_named("a:r")[0]
                .child("a:t")
                .unwrap()
                .text_content(),
            "3:\t"
        );
        assert_eq!(
            fb_colon[1].children_named("a:r")[0]
                .child("a:t")
                .unwrap()
                .text_content(),
            "4:\t"
        );

        let fb_start = s2[3].child("p:txBody").unwrap().children_named("a:p");
        assert!(
            fb_start[0]
                .child("a:pPr")
                .unwrap()
                .child("a:buNone")
                .is_some()
        );
        assert_eq!(
            fb_start[0].children_named("a:r")[0]
                .child("a:t")
                .unwrap()
                .text_content(),
            "40000.\t"
        );
        assert_eq!(
            fb_start[1].children_named("a:r")[0]
                .child("a:t")
                .unwrap()
                .text_content(),
            "40001.\t"
        );

        let fb_deep = s2[4].child("p:txBody").unwrap().children_named("a:p");
        assert_eq!(fb_deep.len(), 10);
        assert!(
            fb_deep[9]
                .child("a:pPr")
                .unwrap()
                .child("a:buNone")
                .is_some()
        );
        assert_eq!(fb_deep[9].child("a:pPr").unwrap().attr("lvl"), Some("8"));
        assert_eq!(
            fb_deep[9].children_named("a:r")[0]
                .child("a:t")
                .unwrap()
                .text_content(),
            "1.\t"
        );
    }

    #[test]
    fn scenario_11_hyperlinks_deduplication_internal_jump_and_hlink_clr() {
        let fonts = default_latin_fonts();
        let images = ImageAssets::new();
        let spec = json!({
            "defaultPageSize": { "width": 960.0, "height": 540.0 },
            "themes": minimal_themes(),
            "defaultTheme": "light",
            "pages": [
                {
                    "type": "page",
                    "id": "home",
                    "root": {
                        "type": "stack",
                        "gap": 8.0,
                        "children": [
                            {
                                "node": {
                                    "type": "text",
                                    "textStyle": "body",
                                    "runs": [
                                        { "type": "link", "href": "https://example.com/a?x=1&y=2", "runs": [{ "type": "text", "text": "Web 1" }] },
                                        { "type": "text", "text": " | " },
                                        { "type": "link", "href": "mailto:ops@example.com", "runs": [{ "type": "text", "text": "Mail" }] },
                                        { "type": "text", "text": " | " },
                                        { "type": "link", "href": "#appendix", "runs": [{ "type": "text", "text": "Jump 1" }] }
                                    ]
                                }
                            },
                            {
                                "node": {
                                    "type": "list",
                                    "textStyle": "body",
                                    "marker": { "type": "disc", "size": 4.0 },
                                    "markerColor": "ink",
                                    "indent": 14.0,
                                    "subIndent": 12.0,
                                    "items": [
                                        {
                                            "runs": [
                                                { "type": "link", "href": "https://example.com/a?x=1&y=2", "runs": [{ "type": "text", "text": "Web 2" }] }
                                            ]
                                        },
                                        {
                                            "runs": [
                                                { "type": "link", "href": "#appendix", "runs": [{ "type": "text", "text": "Jump 2" }] }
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
                    "id": "appendix",
                    "root": {
                        "type": "text",
                        "textStyle": "body",
                        "runs": [{ "type": "text", "text": "Appendix target" }]
                    }
                }
            ]
        });

        let doc = compile_ok(&spec, &fonts, &images);
        let (_, parsed) = emit_and_parse(&doc, &PptxOptions::default());

        let rels1 = parsed.slide_rels(1).unwrap().children_named("Relationship");
        assert_eq!(rels1.len(), 4);
        assert_eq!(rels1[0].attr("Id"), Some("rId1"));
        assert_eq!(rels1[1].attr("Id"), Some("rId2"));
        assert_eq!(
            rels1[1].attr("Target"),
            Some("https://example.com/a?x=1&y=2")
        );
        assert_eq!(rels1[1].attr("TargetMode"), Some("External"));
        assert_eq!(rels1[2].attr("Id"), Some("rId3"));
        assert_eq!(rels1[2].attr("Target"), Some("mailto:ops@example.com"));
        assert_eq!(rels1[2].attr("TargetMode"), Some("External"));
        assert_eq!(rels1[3].attr("Id"), Some("rId4"));
        assert_eq!(rels1[3].attr("Target"), Some("slide2.xml"));
        assert_eq!(rels1[3].attr("TargetMode"), None);

        let clicks = parsed.slide(1).unwrap().descendants_named("a:hlinkClick");
        assert_eq!(clicks.len(), 5);
        assert_eq!(clicks[0].attr("r:id"), Some("rId2"));
        assert_eq!(clicks[0].attr("action"), None);
        assert_eq!(clicks[1].attr("r:id"), Some("rId3"));
        assert_eq!(clicks[2].attr("r:id"), Some("rId4"));
        assert_eq!(clicks[2].attr("action"), Some("ppaction://hlinksldjump"));
        assert_eq!(clicks[3].attr("r:id"), Some("rId2"));
        assert_eq!(clicks[4].attr("r:id"), Some("rId4"));
        assert_eq!(clicks[4].attr("action"), Some("ppaction://hlinksldjump"));

        for click in &clicks {
            let ext = click.child("a:extLst").unwrap().child("a:ext").unwrap();
            assert_eq!(
                ext.attr("uri"),
                Some("{A12FA001-AC4F-418D-AE19-62706E023703}")
            );
            let hlink_clr = ext.child("ahyp:hlinkClr").unwrap();
            assert_eq!(hlink_clr.attr("val"), Some("tx"));
        }
    }

    #[test]
    fn newline_only_link_in_list_item_emits_zero_hyperlink_relationships() {
        let fonts = default_latin_fonts();
        let images = ImageAssets::new();
        let spec = json!({
            "defaultPageSize": { "width": 960.0, "height": 540.0 },
            "themes": minimal_themes(),
            "defaultTheme": "light",
            "pages": [{
                "type": "page",
                "root": {
                    "type": "stack",
                    "gap": 8.0,
                    "children": [
                        {
                            "node": {
                                "type": "list",
                                "textStyle": "body",
                                "marker": { "type": "disc", "size": 4.0 },
                                "markerColor": "ink",
                                "indent": 14.0,
                                "subIndent": 12.0,
                                "items": [
                                    {
                                        "runs": [
                                            { "type": "text", "text": "Before" },
                                            {
                                                "type": "link",
                                                "href": "https://example.com/orphan-single",
                                                "runs": [{ "type": "text", "text": "\n" }]
                                            },
                                            { "type": "text", "text": "After" }
                                        ]
                                    },
                                    {
                                        "runs": [
                                            {
                                                "type": "link",
                                                "href": "https://example.com/orphan-double",
                                                "runs": [{ "type": "text", "text": "\n\n" }]
                                            }
                                        ]
                                    }
                                ]
                            }
                        },
                        {
                            "node": {
                                "type": "text",
                                "textStyle": "body",
                                "runs": [
                                    { "type": "text", "text": "A" },
                                    {
                                        "type": "link",
                                        "href": "https://example.com/orphan-text",
                                        "runs": [{ "type": "text", "text": "\n" }]
                                    },
                                    { "type": "text", "text": "B" }
                                ]
                            }
                        }
                    ]
                }
            }]
        });

        let doc = compile_ok(&spec, &fonts, &images);
        let (_, parsed) = emit_and_parse(&doc, &PptxOptions::default());

        // Only `rId1` (slideLayout1.xml) must exist; zero orphaned hyperlink relationships.
        let rels = parsed.slide_rels(1).unwrap().children_named("Relationship");
        assert_eq!(rels.len(), 1);
        assert_eq!(rels[0].attr("Id"), Some("rId1"));
        assert_eq!(
            rels[0].attr("Target"),
            Some("../slideLayouts/slideLayout1.xml")
        );

        // Zero `<a:hlinkClick>` elements emitted, while `<a:br>` line breaks are preserved.
        assert!(
            parsed
                .slide(1)
                .unwrap()
                .descendants_named("a:hlinkClick")
                .is_empty()
        );
        let list_paras = parsed.slide_shapes(1).unwrap()[0]
            .child("p:txBody")
            .unwrap()
            .children_named("a:p");
        assert_eq!(list_paras.len(), 2);
        assert_eq!(list_paras[0].children_named("a:br").len(), 1);
        assert_eq!(list_paras[1].children_named("a:br").len(), 2);
    }

    #[test]
    fn scenario_12_unimplemented_image_and_chart_fail_fast() {
        let fonts = default_latin_fonts();
        let mut images = ImageAssets::new();
        images.insert("dot", make_1x1_png());

        let image_spec = json!({
            "defaultPageSize": { "width": 960.0, "height": 540.0 },
            "themes": minimal_themes(),
            "defaultTheme": "light",
            "pages": [{
                "type": "page",
                "root": {
                    "type": "box",
                    "width": 50.0,
                    "height": 50.0,
                    "child": { "type": "image", "key": "dot", "fit": "contain" }
                }
            }]
        });
        let image_doc = compile_ok(&image_spec, &fonts, &images);
        assert!(!image_doc.has_errors());
        let image_err = image_doc.emit_pptx(&PptxOptions::default()).unwrap_err();
        assert_eq!(image_err.code(), ErrorCode::PptxEmitFailed);
        assert_eq!(image_err.ast_path(), None);
        assert!(image_err.to_string().contains("image"));

        let chart_spec = json!({
            "defaultPageSize": { "width": 960.0, "height": 540.0 },
            "themes": {
                "light": {
                    "colors": { "ink": "#111827", "bg": "#ffffff", "muted": "#64748b", "accent": "#2563eb" },
                    "fonts": { "sans": ["Instrument Sans"] },
                    "textStyles": {
                        "body": { "fontRole": "sans", "size": 10.0, "weight": 400, "leading": 14.0, "color": "ink" }
                    },
                    "tableStyles": {},
                    "chart": {
                        "fontRole": "sans",
                        "series": ["#2563eb"],
                        "actualColor": "accent",
                        "forecastColor": "muted",
                        "positiveColor": "accent",
                        "negativeColor": "ink",
                        "mutedBarColor": "muted",
                        "axisColor": "ink",
                        "gridColor": "muted",
                        "labelColor": "ink",
                        "mutedLabelColor": "muted",
                        "forecastZoneFill": "bg",
                        "legendCardFill": "bg",
                        "legendCardBorder": "muted",
                        "calloutFill": "bg",
                        "referenceLineColor": "ink",
                        "markerHaloColor": "bg",
                        "compactThresholds": { "narrowWidth": 200.0, "shortHeight": 120.0 },
                        "minPlotSize": { "width": 40.0, "height": 30.0 },
                        "typography": {
                            "regular": { "tickSize": 8.0, "axisLabelSize": 9.0, "valueSize": 9.0, "legendSize": 8.0 },
                            "compact": { "tickSize": 7.0, "axisLabelSize": 8.0, "valueSize": 8.0, "legendSize": 7.0 }
                        }
                    }
                }
            },
            "defaultTheme": "light",
            "pages": [{
                "type": "page",
                "root": {
                    "type": "box",
                    "width": 300.0,
                    "height": 200.0,
                    "child": {
                        "type": "chart",
                        "spec": {
                            "type": "timelineBars",
                            "categories": ["Q1", "Q2"],
                            "values": [10.0, 20.0]
                        }
                    }
                }
            }]
        });
        let chart_doc = compile_ok(&chart_spec, &fonts, &images);
        assert!(!chart_doc.has_errors());
        let chart_err = chart_doc.emit_pptx(&PptxOptions::default()).unwrap_err();
        assert_eq!(chart_err.code(), ErrorCode::PptxEmitFailed);
        assert_eq!(chart_err.ast_path(), None);
        assert!(chart_err.to_string().contains("chart"));
    }

    #[test]
    fn inc2_scenario_1_painted_bounds_graphic_frame_and_header_only_table() {
        let fonts = default_latin_fonts();
        let images = ImageAssets::new();
        let spec = json!({
            "defaultPageSize": { "width": 960.0, "height": 540.0 },
            "themes": {
                "light": {
                    "colors": { "ink": "#111827", "rule": "#cbd5e1" },
                    "fonts": { "sans": ["Instrument Sans"] },
                    "textStyles": {
                        "body": { "fontRole": "sans", "size": 10.0, "weight": 400, "leading": 14.0, "color": "ink" }
                    },
                    "tableStyles": {
                        "plain": {
                            "textStyle": "body",
                            "cellPadding": { "top": 4.0, "right": 6.0, "bottom": 4.0, "left": 6.0 }
                        },
                        "headerOnly": {
                            "textStyle": "body",
                            "cellPadding": { "top": 4.0, "right": 6.0, "bottom": 4.0, "left": 6.0 },
                            "topRule": { "type": "solid", "weight": 1.0, "color": "ink" },
                            "headerBottom": { "type": "solid", "weight": 1.5, "color": "ink" },
                            "colRule": { "type": "solid", "weight": 0.5, "color": "rule" }
                        }
                    }
                }
            },
            "defaultTheme": "light",
            "pages": [
                {
                    "type": "page",
                    "root": {
                        "type": "box",
                        "width": 480.0,
                        "height": 220.0,
                        "padding": { "top": 12.0, "right": 12.0, "bottom": 12.0, "left": 24.0 },
                        "align": "stretch",
                        "valign": "stretch",
                        "child": {
                            "type": "table",
                            "tableStyle": "plain",
                            "columns": [
                                { "width": { "type": "pt", "value": 90.0 } },
                                { "width": { "type": "auto" } }
                            ],
                            "headers": [{
                                "cells": [
                                    { "runs": [{ "type": "text", "text": "Item" }] },
                                    { "runs": [{ "type": "text", "text": "Val" }] }
                                ]
                            }],
                            "rows": [{
                                "kind": "data",
                                "cells": [
                                    { "runs": [{ "type": "text", "text": "Alpha" }] },
                                    { "runs": [{ "type": "text", "text": "42" }] }
                                ]
                            }]
                        }
                    }
                },
                {
                    "type": "page",
                    "root": {
                        "type": "table",
                        "tableStyle": "headerOnly",
                        "columns": [
                            { "width": { "type": "pt", "value": 80.0 } },
                            { "width": { "type": "pt", "value": 120.0 } }
                        ],
                        "headers": [{
                            "cells": [
                                { "runs": [{ "type": "text", "text": "Col A" }] },
                                { "runs": [{ "type": "text", "text": "Col B" }] }
                            ]
                        }],
                        "rows": []
                    }
                }
            ]
        });

        let doc = compile_ok(&spec, &fonts, &images);
        assert!(!doc.has_errors());
        let (_, parsed) = emit_and_parse(&doc, &PptxOptions::default());

        // Slide 1: non-fr table inside wider stretched box uses `(tracks_total_width, content_size.height())`.
        let frames_s1 = parsed.slide_graphic_frames(1).unwrap();
        assert_eq!(frames_s1.len(), 1);
        let gf = frames_s1[0];
        let nv = gf.child("p:nvGraphicFramePr").unwrap();
        let cnv = nv.child("p:cNvPr").unwrap();
        assert_eq!(cnv.attr("id"), Some("2"));
        assert_eq!(cnv.attr("name"), Some("Table 2"));
        let locks = nv
            .child("p:cNvGraphicFramePr")
            .unwrap()
            .child("a:graphicFrameLocks")
            .unwrap();
        assert_eq!(locks.attr("noGrp"), Some("1"));
        let graphic_data = gf
            .child("a:graphic")
            .unwrap()
            .child("a:graphicData")
            .unwrap();
        assert_eq!(
            graphic_data.attr("uri"),
            Some("http://schemas.openxmlformats.org/drawingml/2006/table")
        );

        let (x, y, cx, cy) = gf.graphic_frame_xfrm().unwrap();
        assert_eq!(x, 24 * 12_700);
        assert_eq!(y, 12 * 12_700);
        // Inner stretched box is 444pt x 196pt; table painted tracks must be strictly smaller.
        assert!(cx > 90 * 12_700);
        assert!(cx < 444 * 12_700);
        assert_eq!(cy, 44 * 12_700);

        let tbl1 = gf.graphic_frame_table().unwrap();
        let tbl_pr1 = tbl1.child("a:tblPr").unwrap();
        assert!(tbl_pr1.child_elements().is_empty());
        assert!(tbl1.descendants_named("a:tableStyleId").is_empty());
        let col_ws1 = tbl1.table_grid_col_widths().unwrap();
        assert_eq!(col_ws1.len(), 2);
        assert_eq!(col_ws1[0], 90 * 12_700);
        assert_eq!(col_ws1.iter().sum::<i64>(), cx);
        let row_hs1 = tbl1.table_row_heights().unwrap();
        assert_eq!(row_hs1, vec![22 * 12_700, 22 * 12_700]);
        assert_eq!(row_hs1.iter().sum::<i64>(), cy);
        // Borderless table emits explicit `<a:noFill/>` on every edge of every cell.
        for r in 0..2 {
            for c in 0..2 {
                let cell = tbl1.table_cell(r, c).unwrap();
                for tag in ["a:lnL", "a:lnR", "a:lnT", "a:lnB"] {
                    assert!(
                        cell.cell_border(tag).unwrap().child("a:noFill").is_some(),
                        "expected {tag} noFill on borderless table cell ({r}, {c})"
                    );
                }
            }
        }

        // Slide 2: header-only table (`rows: []`) emits valid 1-row `<a:tbl>` with exact track pitches.
        let frames_s2 = parsed.slide_graphic_frames(2).unwrap();
        assert_eq!(frames_s2.len(), 1);
        let (x2, y2, cx2, cy2) = frames_s2[0].graphic_frame_xfrm().unwrap();
        assert_eq!((x2, y2), (0, 0));
        // tracks_total_width = 80 + 0.5 + 120 = 200.5pt; height = 1.0 + 22.0 + 1.5 = 24.5pt.
        assert_eq!(cx2, 2_546_350);
        assert_eq!(cy2, 311_150);
        let tbl2 = parsed.slide_tables(2).unwrap()[0];
        assert!(tbl2.descendants_named("a:tableStyleId").is_empty());
        let col_ws2 = tbl2.table_grid_col_widths().unwrap();
        assert_eq!(col_ws2, vec![1_019_175, 1_527_175]);
        assert_eq!(col_ws2.iter().sum::<i64>(), cx2);
        let row_hs2 = tbl2.table_row_heights().unwrap();
        assert_eq!(row_hs2, vec![311_150]);
        assert_eq!(row_hs2.iter().sum::<i64>(), cy2);
    }

    #[test]
    fn inc2_scenario_2_border_band_reconciliation_four_styles_and_f32_col_rule() {
        let fonts = default_latin_fonts();
        let images = ImageAssets::new();
        let spec = json!({
            "defaultPageSize": { "width": 960.0, "height": 540.0 },
            "themes": {
                "light": {
                    "colors": {
                        "ink": "#111827",
                        "muted": "#64748b",
                        "accent": "#2563eb",
                        "rule": "#cbd5e1"
                    },
                    "fonts": { "sans": ["Instrument Sans"] },
                    "textStyles": {
                        "body": { "fontRole": "sans", "size": 10.0, "weight": 400, "leading": 14.0, "color": "ink" },
                        "compact12": { "fontRole": "sans", "size": 9.0, "weight": 400, "leading": 12.0, "color": "ink" }
                    },
                    "tableStyles": {
                        "financial": {
                            "textStyle": "body",
                            "cellPadding": { "top": 4.0, "right": 6.0, "bottom": 4.0, "left": 6.0 },
                            "topRule": { "type": "solid", "weight": 1.5, "color": "ink" },
                            "headerBottom": { "type": "solid", "weight": 1.0, "color": "ink" },
                            "rowRule": { "type": "dotted", "weight": 0.5, "color": "muted" },
                            "subtotalTop": { "type": "dashed", "weight": 0.75, "color": "accent" },
                            "bottomRule": { "type": "double", "weight": 0.5, "gap": 1.0, "color": "ink" },
                            "colRule": { "type": "solid", "weight": 1.0, "color": "rule" }
                        },
                        "ulpTricky": {
                            "textStyle": "compact12",
                            "cellPadding": { "top": 1.65, "right": 4.0, "bottom": 1.65, "left": 4.0 },
                            "topRule": { "type": "solid", "weight": 0.7, "color": "ink" },
                            "colRule": { "type": "solid", "weight": 0.5, "color": "rule" }
                        }
                    }
                }
            },
            "defaultTheme": "light",
            "pages": [
                {
                    "type": "page",
                    "root": {
                        "type": "table",
                        "tableStyle": "financial",
                        "columns": [
                            { "width": { "type": "pt", "value": 100.0 } },
                            { "width": { "type": "pt", "value": 80.0 } },
                            { "width": { "type": "pt", "value": 80.0 } }
                        ],
                        "headers": [{
                            "cells": [
                                { "runs": [{ "type": "text", "text": "Metric" }] },
                                { "runs": [{ "type": "text", "text": "FY24" }] },
                                { "runs": [{ "type": "text", "text": "FY25" }] }
                            ]
                        }],
                        "rows": [
                            {
                                "kind": "data",
                                "cells": [
                                    { "runs": [{ "type": "text", "text": "Revenue" }] },
                                    { "runs": [{ "type": "text", "text": "100" }] },
                                    { "runs": [{ "type": "text", "text": "120" }] }
                                ]
                            },
                            {
                                "kind": "data",
                                "cells": [
                                    { "runs": [{ "type": "text", "text": "COGS" }] },
                                    { "runs": [{ "type": "text", "text": "40" }] },
                                    { "runs": [{ "type": "text", "text": "48" }] }
                                ]
                            },
                            {
                                "kind": "subtotal",
                                "cells": [
                                    { "runs": [{ "type": "text", "text": "Gross Profit" }] },
                                    { "runs": [{ "type": "text", "text": "60" }] },
                                    { "runs": [{ "type": "text", "text": "72" }] }
                                ]
                            }
                        ]
                    }
                },
                {
                    "type": "page",
                    "root": {
                        "type": "table",
                        "tableStyle": "ulpTricky",
                        "columns": [
                            { "width": { "type": "pt", "value": 100.0 } },
                            { "width": { "type": "pt", "value": 100.0 } }
                        ],
                        "rows": [{
                            "kind": "data",
                            "cells": [
                                { "runs": [{ "type": "text", "text": "A" }] },
                                { "runs": [{ "type": "text", "text": "B" }] }
                            ]
                        }]
                    }
                }
            ]
        });

        let doc = compile_ok(&spec, &fonts, &images);
        assert!(!doc.has_errors());
        let (_, parsed) = emit_and_parse(&doc, &PptxOptions::default());

        // Slide 1: exact border-band-reconciled grid pitches and single-owner border matrix.
        let gf = parsed.slide_graphic_frames(1).unwrap()[0];
        let (_, _, cx, cy) = gf.graphic_frame_xfrm().unwrap();
        // Width: 100 + 1 + 80 + 1 + 80 = 262pt = 3_327_400 EMU.
        assert_eq!(cx, 3_327_400);
        // Height: 1.5 + 22 + 1.0 + 22 + 0.5 + 22 + 0.75 + 22 + 2.0 = 93.75pt = 1_190_625 EMU.
        assert_eq!(cy, 1_190_625);

        let tbl = gf.graphic_frame_table().unwrap();
        let col_ws = tbl.table_grid_col_widths().unwrap();
        assert_eq!(col_ws, vec![1_276_350, 1_028_700, 1_022_350]);
        assert_eq!(col_ws.iter().sum::<i64>(), cx);

        let row_hs = tbl.table_row_heights().unwrap();
        assert_eq!(row_hs, vec![304_800, 288_925, 287_338, 309_562]);
        assert_eq!(row_hs.iter().sum::<i64>(), cy);

        let assert_no_fill = |ln: &XmlElement| {
            assert_eq!(ln.attr("w"), None);
            assert!(ln.child("a:noFill").is_some());
            assert!(ln.child("a:solidFill").is_none());
        };
        let assert_stroke = |ln: &XmlElement,
                             expected_w: &str,
                             expected_dash: &str,
                             expected_hex: &str,
                             expected_cmpd: Option<&str>| {
            assert_eq!(ln.attr("w"), Some(expected_w));
            assert_eq!(ln.attr("cap"), Some("flat"));
            assert_eq!(ln.attr("cmpd"), expected_cmpd);
            assert_eq!(
                ln.child("a:solidFill")
                    .unwrap()
                    .child("a:srgbClr")
                    .unwrap()
                    .attr("val"),
                Some(expected_hex)
            );
            assert_eq!(
                ln.child("a:prstDash").unwrap().attr("val"),
                Some(expected_dash)
            );
        };

        for r in 0..4 {
            for c in 0..3 {
                let cell = tbl.table_cell(r, c).unwrap();
                let tc_pr = cell.cell_tc_pr().unwrap();
                let child_names: Vec<&str> = tc_pr
                    .child_elements()
                    .into_iter()
                    .map(|el| el.name.as_str())
                    .collect();
                assert_eq!(
                    child_names,
                    vec!["a:lnL", "a:lnR", "a:lnT", "a:lnB", "a:noFill"]
                );

                // Every lnL is noFill; interior cols 0..2 own colRule via lnR; outer right col 2 is noFill.
                assert_no_fill(cell.cell_border("a:lnL").unwrap());
                if c < 2 {
                    assert_stroke(
                        cell.cell_border("a:lnR").unwrap(),
                        "12700",
                        "solid",
                        "CBD5E1",
                        None,
                    );
                } else {
                    assert_no_fill(cell.cell_border("a:lnR").unwrap());
                }

                // Every row emits its top boundary `horiz_borders[r]` on lnT (and its bottom
                // boundary `horiz_borders[r + 1]` on lnB) so shared interior borders never vanish
                // under `hMerge="1"` cells in PowerPoint (which deduplicates identical adjacent edges).
                let ln_t = cell.cell_border("a:lnT").unwrap();
                match r {
                    0 => assert_stroke(ln_t, "19050", "solid", "111827", None),
                    1 => assert_stroke(ln_t, "12700", "solid", "111827", None),
                    2 => assert_stroke(ln_t, "6350", "sysDot", "64748B", None),
                    3 => assert_stroke(ln_t, "9525", "dash", "2563EB", None),
                    _ => unreachable!(),
                }

                // Every row emits its bottom boundary: headerBottom (Solid), rowRule (Dotted),
                // subtotalTop (Dashed), bottomRule (Double).
                let ln_b = cell.cell_border("a:lnB").unwrap();
                match r {
                    0 => assert_stroke(ln_b, "12700", "solid", "111827", None),
                    1 => assert_stroke(ln_b, "6350", "sysDot", "64748B", None),
                    2 => assert_stroke(ln_b, "9525", "dash", "2563EB", None),
                    3 => assert_stroke(ln_b, "25400", "solid", "111827", Some("dbl")),
                    _ => unreachable!(),
                }
            }
        }

        // Slide 2: `f32`-tricky `topRule = 0.7pt` + `row_h = 15.3pt` (`row_y + row_h > vrule.y_end`)
        // still preserves `colRule` on col 0's `<a:lnR>`.
        let tbl_ulp = parsed.slide_tables(2).unwrap()[0];
        let c0 = tbl_ulp.table_cell(0, 0).unwrap();
        let c1 = tbl_ulp.table_cell(0, 1).unwrap();
        assert_stroke(
            c0.cell_border("a:lnR").unwrap(),
            "6350",
            "solid",
            "CBD5E1",
            None,
        );
        assert_no_fill(c1.cell_border("a:lnL").unwrap());
        assert_no_fill(c1.cell_border("a:lnR").unwrap());
    }

    #[test]
    fn inc2_scenario_3_multi_headers_gridspan_hmerge_and_adjacent_col_rule() {
        let fonts = default_latin_fonts();
        let images = ImageAssets::new();
        let spec = json!({
            "defaultPageSize": { "width": 960.0, "height": 540.0 },
            "themes": {
                "light": {
                    "colors": { "ink": "#111827", "rule": "#cbd5e1", "hdr": "#e2e8f0" },
                    "fonts": { "sans": ["Instrument Sans"] },
                    "textStyles": {
                        "body": { "fontRole": "sans", "size": 9.0, "weight": 400, "leading": 12.0, "color": "ink" }
                    },
                    "tableStyles": {
                        "grouped": {
                            "textStyle": "body",
                            "cellPadding": { "top": 3.0, "right": 5.0, "bottom": 3.0, "left": 5.0 },
                            "headerFill": { "type": "solid", "color": "hdr" },
                            "topRule": { "type": "solid", "weight": 1.0, "color": "ink" },
                            "headerRowRule": { "type": "solid", "weight": 0.5, "color": "rule" },
                            "headerBottom": { "type": "solid", "weight": 1.5, "color": "ink" },
                            "rowRule": { "type": "dotted", "weight": 0.5, "color": "rule" },
                            "bottomRule": { "type": "solid", "weight": 1.0, "color": "ink" },
                            "colRule": { "type": "solid", "weight": 0.75, "color": "rule" }
                        }
                    }
                }
            },
            "defaultTheme": "light",
            "pages": [{
                "type": "page",
                "root": {
                    "type": "table",
                    "tableStyle": "grouped",
                    "columns": [
                        { "width": { "type": "pt", "value": 100.0 } },
                        { "width": { "type": "pt", "value": 80.0 } },
                        { "width": { "type": "pt", "value": 80.0 } },
                        { "width": { "type": "pt", "value": 80.0 } }
                    ],
                    "headers": [
                        {
                            "cells": [
                                { "colSpan": 2, "runs": [{ "type": "text", "text": "Actuals" }] },
                                { "colSpan": 2, "runs": [{ "type": "text", "text": "Forecast" }] }
                            ]
                        },
                        {
                            "cells": [
                                { "runs": [{ "type": "text", "text": "Q1" }] },
                                { "runs": [{ "type": "text", "text": "Q2" }] },
                                { "runs": [{ "type": "text", "text": "Q3" }] },
                                { "runs": [{ "type": "text", "text": "Q4" }] }
                            ]
                        }
                    ],
                    "rows": [
                        {
                            "kind": "data",
                            "cells": [
                                { "colSpan": 3, "runs": [{ "type": "text", "text": "Interior 3-col span" }] },
                                { "runs": [{ "type": "text", "text": "100" }] }
                            ]
                        },
                        {
                            "kind": "data",
                            "cells": [
                                { "runs": [{ "type": "text", "text": "Summary" }] },
                                { "colSpan": 3, "runs": [{ "type": "text", "text": "Trailing 3-col span" }] }
                            ]
                        }
                    ]
                }
            }]
        });

        let doc = compile_ok(&spec, &fonts, &images);
        assert!(!doc.has_errors());
        let (_, parsed) = emit_and_parse(&doc, &PptxOptions::default());
        let tbl = parsed.slide_tables(1).unwrap()[0];
        assert_eq!(tbl.table_rows().len(), 4);

        // Row 0: adjacent `gridSpan="2"` spans.
        let r0c0 = tbl.table_cell(0, 0).unwrap();
        let r0c1 = tbl.table_cell(0, 1).unwrap();
        let r0c2 = tbl.table_cell(0, 2).unwrap();
        let r0c3 = tbl.table_cell(0, 3).unwrap();
        assert_eq!(r0c0.attr("gridSpan"), Some("2"));
        assert_eq!(r0c0.attr("hMerge"), None);
        assert!(
            r0c0.cell_border("a:lnL")
                .unwrap()
                .child("a:noFill")
                .is_some()
        );
        assert_eq!(r0c0.cell_border("a:lnR").unwrap().attr("w"), Some("9525"));
        assert_eq!(r0c0.cell_border("a:lnT").unwrap().attr("w"), Some("12700"));
        assert_eq!(r0c0.cell_border("a:lnB").unwrap().attr("w"), Some("6350"));

        assert_eq!(r0c1.attr("gridSpan"), None);
        assert_eq!(r0c1.attr("hMerge"), Some("1"));
        assert!(
            r0c1.cell_border("a:lnL")
                .unwrap()
                .child("a:noFill")
                .is_some()
        );
        assert!(
            r0c1.cell_border("a:lnR")
                .unwrap()
                .child("a:noFill")
                .is_some()
        );
        assert_eq!(r0c1.cell_border("a:lnT").unwrap().attr("w"), Some("12700"));
        assert_eq!(r0c1.cell_border("a:lnB").unwrap().attr("w"), Some("6350"));
        assert!(r0c1.cell_tc_pr().unwrap().child("a:noFill").is_some());
        for margin in ["marL", "marR", "marT", "marB"] {
            assert!(r0c1.cell_tc_pr().unwrap().attr(margin).is_some());
        }
        assert_eq!(
            r0c1.descendants_named("a:endParaRPr")[0].attr("sz"),
            Some("900")
        );

        // Second adjacent span ends at outer right edge -> `lnR = noFill`.
        assert_eq!(r0c2.attr("gridSpan"), Some("2"));
        assert!(
            r0c2.cell_border("a:lnL")
                .unwrap()
                .child("a:noFill")
                .is_some()
        );
        assert!(
            r0c2.cell_border("a:lnR")
                .unwrap()
                .child("a:noFill")
                .is_some()
        );
        assert_eq!(r0c3.attr("hMerge"), Some("1"));
        assert!(
            r0c3.cell_border("a:lnL")
                .unwrap()
                .child("a:noFill")
                .is_some()
        );
        assert!(
            r0c3.cell_border("a:lnR")
                .unwrap()
                .child("a:noFill")
                .is_some()
        );
        assert_eq!(r0c3.cell_border("a:lnT").unwrap().attr("w"), Some("12700"));
        assert_eq!(r0c3.cell_border("a:lnB").unwrap().attr("w"), Some("6350"));

        // Row 1 (second header row): `headerRowRule` on `lnT` (preserving border beneath row 0's
        // `hMerge="1"` cells), `headerBottom` on `lnB`, and all 3 interior vertical boundaries active.
        for c in 0..4 {
            let cell = tbl.table_cell(1, c).unwrap();
            assert_eq!(cell.cell_border("a:lnT").unwrap().attr("w"), Some("6350"));
            assert_eq!(cell.cell_border("a:lnB").unwrap().attr("w"), Some("19050"));
            if c < 3 {
                assert_eq!(cell.cell_border("a:lnR").unwrap().attr("w"), Some("9525"));
            } else {
                assert!(
                    cell.cell_border("a:lnR")
                        .unwrap()
                        .child("a:noFill")
                        .is_some()
                );
            }
        }

        // Row 2: interior `gridSpan="3"` owns boundary `2 | 3` via `lnR`; anchor and trailing
        // `hMerge` cells carry matching `headerBottom` (`lnT`) and `rowRule` (`lnB`).
        let r2c0 = tbl.table_cell(2, 0).unwrap();
        assert_eq!(r2c0.attr("gridSpan"), Some("3"));
        assert_eq!(r2c0.cell_border("a:lnR").unwrap().attr("w"), Some("9525"));
        assert_eq!(r2c0.cell_border("a:lnT").unwrap().attr("w"), Some("19050"));
        assert_eq!(r2c0.cell_border("a:lnB").unwrap().attr("w"), Some("6350"));
        for c in [1, 2] {
            let merged = tbl.table_cell(2, c).unwrap();
            assert_eq!(merged.attr("hMerge"), Some("1"));
            assert!(
                merged
                    .cell_border("a:lnL")
                    .unwrap()
                    .child("a:noFill")
                    .is_some()
            );
            assert!(
                merged
                    .cell_border("a:lnR")
                    .unwrap()
                    .child("a:noFill")
                    .is_some()
            );
            assert_eq!(
                merged.cell_border("a:lnT").unwrap().attr("w"),
                Some("19050")
            );
            assert_eq!(merged.cell_border("a:lnB").unwrap().attr("w"), Some("6350"));
            assert_eq!(
                merged.descendants_named("a:endParaRPr")[0].attr("sz"),
                Some("900")
            );
        }

        // Row 3: single cell owns boundary `0 | 1`; trailing `gridSpan="3"` ends at outer edge
        // (`lnR = noFill`); all cells emit `rowRule` on `lnT` (preserving border under row 2's
        // `hMerge="1"` cells) and `bottomRule` on `lnB`.
        let r3c0 = tbl.table_cell(3, 0).unwrap();
        assert_eq!(r3c0.cell_border("a:lnR").unwrap().attr("w"), Some("9525"));
        assert_eq!(r3c0.cell_border("a:lnT").unwrap().attr("w"), Some("6350"));
        assert_eq!(r3c0.cell_border("a:lnB").unwrap().attr("w"), Some("12700"));
        let r3c1 = tbl.table_cell(3, 1).unwrap();
        assert_eq!(r3c1.attr("gridSpan"), Some("3"));
        assert!(
            r3c1.cell_border("a:lnR")
                .unwrap()
                .child("a:noFill")
                .is_some()
        );
        assert_eq!(r3c1.cell_border("a:lnT").unwrap().attr("w"), Some("6350"));
        assert_eq!(r3c1.cell_border("a:lnB").unwrap().attr("w"), Some("12700"));
        for c in [2, 3] {
            let merged = tbl.table_cell(3, c).unwrap();
            assert_eq!(merged.attr("hMerge"), Some("1"));
            assert_eq!(merged.cell_border("a:lnT").unwrap().attr("w"), Some("6350"));
            assert_eq!(
                merged.cell_border("a:lnB").unwrap().attr("w"),
                Some("12700")
            );
        }
    }

    #[test]
    fn inc2_scenario_4_compact_rows_empty_cells_indent_valign_and_newlines() {
        let fonts = default_latin_fonts();
        let images = ImageAssets::new();
        let spec = json!({
            "defaultPageSize": { "width": 960.0, "height": 540.0 },
            "themes": {
                "light": {
                    "colors": { "ink": "#111827" },
                    "fonts": { "sans": ["Instrument Sans"] },
                    "textStyles": {
                        "compact8": {
                            "fontRole": "sans",
                            "size": 8.0,
                            "weight": 400,
                            "leading": 16.0,
                            "color": "ink"
                        }
                    },
                    "tableStyles": {
                        "compact": {
                            "textStyle": "compact8",
                            "cellPadding": { "top": 2.0, "right": 4.0, "bottom": 2.0, "left": 6.0 }
                        }
                    }
                }
            },
            "defaultTheme": "light",
            "pages": [{
                "type": "page",
                "root": {
                    "type": "table",
                    "tableStyle": "compact",
                    "columns": [
                        { "width": { "type": "pt", "value": 140.0 } },
                        { "width": { "type": "pt", "value": 80.0 } },
                        { "width": { "type": "pt", "value": 80.0 } }
                    ],
                    "rows": [
                        {
                            "kind": "data",
                            "cells": [
                                { "valign": "start", "runs": [{ "type": "text", "text": "Top aligned" }] },
                                { "valign": "center", "runs": [] },
                                { "valign": "end", "runs": [{ "type": "text", "text": "Line 1\nLine 2\nLine 3" }] }
                            ]
                        },
                        {
                            "kind": "data",
                            "cells": [
                                { "colSpan": 2, "indent": 12.0, "valign": "start", "runs": [{ "type": "text", "text": "Sub-item" }] },
                                { "valign": "center", "runs": [{ "type": "text", "text": "99" }] }
                            ]
                        }
                    ]
                }
            }]
        });

        let doc = compile_ok(&spec, &fonts, &images);
        assert!(!doc.has_errors());
        let (_, parsed) = emit_and_parse(&doc, &PptxOptions::default());
        let tbl = parsed.slide_tables(1).unwrap()[0];

        // Every cell (including empty & hMerge="1") carries explicit margins and `<a:endParaRPr sz="800"/>`,
        // and `marT` is strictly `padding.top = 2pt` (25_400 EMU) — NEVER inflated by `top_half_leading`.
        for r in 0..2 {
            for c in 0..3 {
                let cell = tbl.table_cell(r, c).unwrap();
                let tc_pr = cell.cell_tc_pr().unwrap();
                assert_eq!(tc_pr.attr("marR"), Some("50800"));
                assert_eq!(tc_pr.attr("marT"), Some("25400"));
                assert_eq!(tc_pr.attr("marB"), Some("25400"));
                let end_rprs = cell.descendants_named("a:endParaRPr");
                assert!(!end_rprs.is_empty());
                for rpr in end_rprs {
                    assert_eq!(rpr.attr("sz"), Some("800"));
                }
            }
        }

        // `valign` mapping: start -> t, center -> ctr, end -> b.
        assert_eq!(
            tbl.table_cell(0, 0)
                .unwrap()
                .cell_tc_pr()
                .unwrap()
                .attr("anchor"),
            Some("t")
        );
        assert_eq!(
            tbl.table_cell(0, 1)
                .unwrap()
                .cell_tc_pr()
                .unwrap()
                .attr("anchor"),
            Some("ctr")
        );
        assert_eq!(
            tbl.table_cell(0, 2)
                .unwrap()
                .cell_tc_pr()
                .unwrap()
                .attr("anchor"),
            Some("b")
        );

        // Empty cell (0, 1) has 1 `<a:p>`, zero `<a:r>`, and explicit `<a:endParaRPr sz="800"/>`.
        let empty_cell = tbl.table_cell(0, 1).unwrap();
        let empty_paras = empty_cell.child("a:txBody").unwrap().children_named("a:p");
        assert_eq!(empty_paras.len(), 1);
        assert!(empty_paras[0].children_named("a:r").is_empty());
        assert_eq!(
            empty_paras[0].child("a:endParaRPr").unwrap().attr("sz"),
            Some("800")
        );

        // Embedded `\n` splits into 3 `<a:p>` elements, each with explicit `<a:endParaRPr sz="800"/>`.
        let multiline_cell = tbl.table_cell(0, 2).unwrap();
        let multi_paras = multiline_cell
            .child("a:txBody")
            .unwrap()
            .children_named("a:p");
        assert_eq!(multi_paras.len(), 3);
        let texts: Vec<String> = multi_paras.iter().map(|p| p.text_content()).collect();
        assert_eq!(texts, vec!["Line 1", "Line 2", "Line 3"]);
        for p in &multi_paras {
            assert_eq!(p.child("a:endParaRPr").unwrap().attr("sz"), Some("800"));
        }

        // `indent` adds to anchor `marL = (6 + 12) * 12_700 = 228_600`, while trailing `hMerge="1"` uses `padding.left = 76_200`.
        assert_eq!(
            tbl.table_cell(1, 0)
                .unwrap()
                .cell_tc_pr()
                .unwrap()
                .attr("marL"),
            Some("228600")
        );
        assert_eq!(tbl.table_cell(1, 1).unwrap().attr("hMerge"), Some("1"));
        assert_eq!(
            tbl.table_cell(1, 1)
                .unwrap()
                .cell_tc_pr()
                .unwrap()
                .attr("marL"),
            Some("76200")
        );
    }

    #[test]
    fn inc2_scenario_5_fills_gradients_opacity_links_multilingual_rtl_and_determinism() {
        let mut fonts = default_latin_fonts();
        fonts.register(build_synthetic_cjk_font()).unwrap();
        fonts.register(build_synthetic_arabic_font()).unwrap();
        let images = ImageAssets::new();

        let themes = json!({
            "light": {
                "colors": {
                    "ink": "#111827",
                    "accent": "#2563eb",
                    "hdr": "#1e3a8a",
                    "stripe": "#f3f4f6",
                    "col": "#fef9c3",
                    "rowTint": "#fee2e2"
                },
                "fonts": {
                    "sans": ["Instrument Sans"],
                    "cjk": ["Instrument Sans", "Test CJK"],
                    "rtl": ["Instrument Sans", "Test Arabic"]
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
                    "cjkBody": {
                        "fontRole": "cjk",
                        "size": 10.0,
                        "weight": 400,
                        "leading": 14.0,
                        "color": "ink"
                    },
                    "rtlBody": {
                        "fontRole": "rtl",
                        "size": 10.0,
                        "weight": 400,
                        "leading": 14.0,
                        "color": "ink"
                    }
                },
                "tableStyles": {
                    "rich": {
                        "textStyle": "body",
                        "cellPadding": { "top": 4.0, "right": 6.0, "bottom": 4.0, "left": 6.0 },
                        "headerFill": { "type": "solid", "color": "hdr" },
                        "stripeFill": { "type": "solid", "color": "stripe" },
                        "topRule": { "type": "solid", "weight": 1.0, "color": "ink" }
                    }
                }
            }
        });
        let table_node = json!({
            "type": "table",
            "tableStyle": "rich",
            "columns": [
                { "width": { "type": "pt", "value": 150.0 } },
                { "width": { "type": "pt", "value": 140.0 }, "fill": { "type": "solid", "color": "col" } },
                { "width": { "type": "pt", "value": 140.0 } }
            ],
            "headers": [{
                "cells": [
                    { "runs": [{ "type": "text", "text": "Header" }] },
                    {
                        "fill": {
                            "type": "linearGradient",
                            "start": { "x": 0.0, "y": 0.0 },
                            "end": { "x": 1.0, "y": 1.0 },
                            "stops": [
                                { "offset": 0.0, "color": "#111111" },
                                { "offset": 1.0, "color": "#eeeeee" }
                            ]
                        },
                        "runs": [{ "type": "text", "text": "Gradient" }]
                    },
                    {
                        "fill": { "type": "none" },
                        "runs": [{ "type": "text", "text": "Cleared" }]
                    }
                ]
            }],
            "rows": [
                {
                    "kind": "data",
                    "cells": [
                        {
                            "runs": [
                                {
                                    "type": "link",
                                    "href": "https://example.com/shared",
                                    "runs": [{ "type": "text", "text": "Dedup ext" }]
                                },
                                { "type": "text", "text": " " },
                                {
                                    "type": "link",
                                    "href": "https://example.com/table-only",
                                    "runs": [{ "type": "text", "text": "Unique ext" }]
                                }
                            ]
                        },
                        {
                            "runs": [{
                                "type": "link",
                                "href": "#p2",
                                "runs": [{ "type": "text", "text": "Dedup int" }]
                            }]
                        },
                        {
                            "textStyle": "cjkBody",
                            "runs": [{ "type": "text", "text": "\u{4E2D}\u{6587}" }]
                        }
                    ]
                },
                {
                    "kind": "data",
                    "cells": [
                        {
                            "textStyle": "rtlBody",
                            "align": "start",
                            "indent": 10.0,
                            "runs": [{ "type": "text", "text": "\u{0627}\u{0628}\u{062A}" }]
                        },
                        { "runs": [{ "type": "text", "text": "Col fill wins" }] },
                        { "runs": [{ "type": "text", "text": "Striped" }] }
                    ]
                },
                {
                    "kind": "data",
                    "fill": { "type": "solid", "color": "rowTint" },
                    "cells": [
                        { "runs": [{ "type": "text", "text": "Row fill" }] },
                        { "fill": { "type": "none" }, "runs": [{ "type": "text", "text": "Clear col conflict" }] },
                        { "runs": [{ "type": "text", "text": "Row fill 2" }] }
                    ]
                }
            ]
        });
        let spec = json!({
            "defaultPageSize": { "width": 960.0, "height": 540.0 },
            "themes": themes,
            "defaultTheme": "light",
            "pages": [
                {
                    "type": "page",
                    "id": "p1",
                    "root": {
                        "type": "stack",
                        "gap": 10.0,
                        "children": [
                            {
                                "node": {
                                    "type": "text",
                                    "textStyle": "body",
                                    "runs": [
                                        {
                                            "type": "link",
                                            "href": "https://example.com/shared",
                                            "runs": [{ "type": "text", "text": "Slide ext" }]
                                        },
                                        { "type": "text", "text": " " },
                                        {
                                            "type": "link",
                                            "href": "#p2",
                                            "runs": [{ "type": "text", "text": "Slide int" }]
                                        }
                                    ]
                                }
                            },
                            {
                                "node": {
                                    "type": "box",
                                    "opacity": 0.5,
                                    "child": table_node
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
                        "runs": [{ "type": "text", "text": "Target slide 2" }]
                    }
                }
            ]
        });

        let mut font_map = IndexMap::new();
        font_map.insert("Instrument Sans".to_owned(), "Calibri".to_owned());
        font_map.insert("Test CJK".to_owned(), "Microsoft YaHei".to_owned());
        font_map.insert("Test Arabic".to_owned(), "Segoe UI".to_owned());
        let opts = PptxOptions { font_map };

        let doc = compile_ok(&spec, &fonts, &images);
        assert!(!doc.has_errors());
        let (bytes_a, parsed) = emit_and_parse(&doc, &opts);
        let (bytes_b, _) = emit_and_parse(&doc, &opts);
        assert_eq!(bytes_a, bytes_b);

        let tbl = parsed.slide_tables(1).unwrap()[0];

        // Header col 0: solid fill `#1E3A8A` with `inherited_opacity = 0.5` -> `alpha = 50000`.
        let r0c0_fill = tbl
            .table_cell(0, 0)
            .unwrap()
            .cell_tc_pr()
            .unwrap()
            .child("a:solidFill")
            .unwrap()
            .child("a:srgbClr")
            .unwrap();
        assert_eq!(r0c0_fill.attr("val"), Some("1E3A8A"));
        assert_eq!(
            r0c0_fill.child("a:alpha").unwrap().attr("val"),
            Some("50000")
        );

        // Header top border (`topRule`) also gets `inherited_opacity = 0.5`.
        let r0c0_lnt = tbl
            .table_cell(0, 0)
            .unwrap()
            .cell_border("a:lnT")
            .unwrap()
            .child("a:solidFill")
            .unwrap()
            .child("a:srgbClr")
            .unwrap();
        assert_eq!(r0c0_lnt.attr("val"), Some("111827"));
        assert_eq!(
            r0c0_lnt.child("a:alpha").unwrap().attr("val"),
            Some("50000")
        );

        // Header col 1: diagonal cell `linearGradient` projects against 140pt x 22pt cell bounds
        // (`atan2(22, 140)` -> 535_853 in 60_000ths of a degree, NOT 45° / 2_700_000) with `scaled="0"`
        // and stop alphas `50000`.
        let r0c1_grad = tbl
            .table_cell(0, 1)
            .unwrap()
            .cell_tc_pr()
            .unwrap()
            .child("a:gradFill")
            .unwrap();
        let lin = r0c1_grad.child("a:lin").unwrap();
        let expected_ang = ((22.0_f64).atan2(140.0_f64).to_degrees() * 60_000.0)
            .round()
            .to_string();
        assert_eq!(lin.attr("ang"), Some(expected_ang.as_str()));
        assert_eq!(lin.attr("scaled"), Some("0"));
        let stops = r0c1_grad.child("a:gsLst").unwrap().children_named("a:gs");
        assert_eq!(stops.len(), 2);
        assert_eq!(stops[0].attr("pos"), Some("0"));
        assert_eq!(
            stops[0]
                .child("a:srgbClr")
                .unwrap()
                .child("a:alpha")
                .unwrap()
                .attr("val"),
            Some("50000")
        );
        assert_eq!(stops[1].attr("pos"), Some("100000"));
        assert_eq!(
            stops[1]
                .child("a:srgbClr")
                .unwrap()
                .child("a:alpha")
                .unwrap()
                .attr("val"),
            Some("50000")
        );

        // Header col 2 & Row 3 col 1: `clear` (`fill: none`) emits `<a:noFill/>`.
        assert!(
            tbl.table_cell(0, 2)
                .unwrap()
                .cell_tc_pr()
                .unwrap()
                .child("a:noFill")
                .is_some()
        );
        assert!(
            tbl.table_cell(3, 1)
                .unwrap()
                .cell_tc_pr()
                .unwrap()
                .child("a:noFill")
                .is_some()
        );

        // Column fill (`#FEF9C3`), stripe fill (`#F3F4F6`), and row fill (`#FEE2E2`) all carry `alpha="50000"`.
        for ((r, c), expected_hex) in [((1, 1), "FEF9C3"), ((2, 2), "F3F4F6"), ((3, 0), "FEE2E2")] {
            let srgb = tbl
                .table_cell(r, c)
                .unwrap()
                .cell_tc_pr()
                .unwrap()
                .child("a:solidFill")
                .unwrap()
                .child("a:srgbClr")
                .unwrap();
            assert_eq!(srgb.attr("val"), Some(expected_hex));
            assert_eq!(srgb.child("a:alpha").unwrap().attr("val"), Some("50000"));
        }

        // Cell text runs inherit opacity (`alpha="50000"`).
        let text_srgb = tbl.table_cell(0, 0).unwrap().descendants_named("a:rPr")[0]
            .child("a:solidFill")
            .unwrap()
            .child("a:srgbClr")
            .unwrap();
        assert_eq!(
            text_srgb.child("a:alpha").unwrap().attr("val"),
            Some("50000")
        );

        // Per-slide link deduplication across slide text and table cells:
        // rId1=layout, rId2=shared ext, rId3=slide2.xml, rId4=table-only ext.
        let rels = parsed.slide_rels(1).unwrap().children_named("Relationship");
        assert_eq!(rels.len(), 4);
        assert_eq!(rels[1].attr("Id"), Some("rId2"));
        assert_eq!(rels[1].attr("Target"), Some("https://example.com/shared"));
        assert_eq!(rels[2].attr("Id"), Some("rId3"));
        assert_eq!(rels[2].attr("Target"), Some("slide2.xml"));
        assert_eq!(rels[3].attr("Id"), Some("rId4"));
        assert_eq!(
            rels[3].attr("Target"),
            Some("https://example.com/table-only")
        );

        let table_clicks = tbl.descendants_named("a:hlinkClick");
        assert_eq!(table_clicks.len(), 3);
        assert_eq!(table_clicks[0].attr("r:id"), Some("rId2"));
        assert_eq!(table_clicks[0].attr("action"), None);
        assert_eq!(table_clicks[1].attr("r:id"), Some("rId4"));
        assert_eq!(table_clicks[1].attr("action"), None);
        assert_eq!(table_clicks[2].attr("r:id"), Some("rId3"));
        assert_eq!(
            table_clicks[2].attr("action"),
            Some("ppaction://hlinksldjump")
        );
        for click in &table_clicks {
            let hlink_clr = click
                .child("a:extLst")
                .unwrap()
                .child("a:ext")
                .unwrap()
                .child("ahyp:hlinkClr")
                .unwrap();
            assert_eq!(hlink_clr.attr("val"), Some("tx"));
        }

        // CJK cell routes `<a:ea typeface="Microsoft YaHei"/>` via `font_map`.
        let cjk_rpr = tbl.table_cell(1, 2).unwrap().descendants_named("a:rPr")[0];
        assert_eq!(
            cjk_rpr.child("a:ea").unwrap().attr("typeface"),
            Some("Microsoft YaHei")
        );
        assert_eq!(
            cjk_rpr.child("a:latin").unwrap().attr("typeface"),
            Some("Calibri")
        );

        // Arabic RTL cell emits `<a:pPr algn="r" rtl="1">`, `<a:cs typeface="Segoe UI"/>`,
        // and unconditional physical-left `marL = (6 + 10) * 12_700 = 203_200`.
        let rtl_cell = tbl.table_cell(2, 0).unwrap();
        let rtl_ppr = rtl_cell.descendants_named("a:pPr")[0];
        assert_eq!(rtl_ppr.attr("rtl"), Some("1"));
        assert_eq!(rtl_ppr.attr("algn"), Some("r"));
        let rtl_rpr = rtl_cell.descendants_named("a:rPr")[0];
        assert_eq!(
            rtl_rpr.child("a:cs").unwrap().attr("typeface"),
            Some("Segoe UI")
        );
        assert_eq!(rtl_cell.cell_tc_pr().unwrap().attr("marL"), Some("203200"));
    }
}
