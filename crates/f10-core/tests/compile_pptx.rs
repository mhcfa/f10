//! Public API integration tests for `CompiledDocument::emit_pptx` (Increment 1 Scenarios 1–11,
//! Increment 2 Scenarios 1–5, Increment 3 Scenarios 1–8, & Increment 4 Scenarios 1–6).

#[cfg(feature = "pptx")]
#[path = "common/font_fixtures.rs"]
mod font_fixtures;
#[cfg(feature = "pptx")]
#[path = "common/image_fixtures.rs"]
mod image_fixtures;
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
    #[cfg(feature = "svg")]
    use crate::image_fixtures::encode_base64;
    use crate::image_fixtures::{
        JpegColorMode, TiffByteOrder, make_asymmetric_jpeg, make_gif89a_bytes, make_jpeg,
        make_jpeg_with_orientation, make_png_rgb, make_png_rgba, make_svgz, make_webp_rgb,
        make_webp_rgba,
    };
    use crate::pptx_inspector::{ParsedPptx, XmlElement, ZipEntry};

    trait PptxIntegrationExt {
        fn entry_names(&self) -> Vec<&str>;
        fn entries(&self) -> Vec<&ZipEntry>;
        fn entry(&self, name: &str) -> Result<&ZipEntry, String>;
        fn media_entries(&self) -> Vec<&ZipEntry>;
        fn slide_rels(&self, one_based: usize) -> Result<&XmlElement, String>;
        fn slide_graphic_frames(&self, one_based: usize) -> Result<Vec<&XmlElement>, String>;
        fn slide_pictures(&self, one_based: usize) -> Result<Vec<&XmlElement>, String>;
        fn slide_tables(&self, one_based: usize) -> Result<Vec<&XmlElement>, String>;
    }

    impl PptxIntegrationExt for ParsedPptx {
        fn entry_names(&self) -> Vec<&str> {
            self.entries_map().keys().map(String::as_str).collect()
        }

        fn entries(&self) -> Vec<&ZipEntry> {
            self.entries_map().values().collect()
        }

        fn entry(&self, name: &str) -> Result<&ZipEntry, String> {
            self.entries_map()
                .get(name)
                .ok_or_else(|| format!("missing ZIP entry `{name}`"))
        }

        fn media_entries(&self) -> Vec<&ZipEntry> {
            self.entries_map()
                .values()
                .filter(|entry| entry.name.starts_with("ppt/media/"))
                .collect()
        }

        fn slide_rels(&self, one_based: usize) -> Result<&XmlElement, String> {
            self.xml(&format!("ppt/slides/_rels/slide{one_based}.xml.rels"))
        }

        fn slide_graphic_frames(&self, one_based: usize) -> Result<Vec<&XmlElement>, String> {
            Ok(self
                .slide_shapes(one_based)?
                .into_iter()
                .filter(|el| el.name == "p:graphicFrame")
                .collect())
        }

        fn slide_pictures(&self, one_based: usize) -> Result<Vec<&XmlElement>, String> {
            Ok(self
                .slide_shapes(one_based)?
                .into_iter()
                .filter(|el| el.name == "p:pic")
                .collect())
        }

        fn slide_tables(&self, one_based: usize) -> Result<Vec<&XmlElement>, String> {
            self.slide_graphic_frames(one_based)?
                .into_iter()
                .map(XmlTableExt::graphic_frame_table)
                .collect()
        }
    }

    trait XmlTableExt {
        fn graphic_frame_xfrm(&self) -> Result<(i64, i64, i64, i64), String>;
        fn graphic_frame_table(&self) -> Result<&XmlElement, String>;
        fn table_grid_col_widths(&self) -> Result<Vec<i64>, String>;
        fn table_rows(&self) -> Vec<&XmlElement>;
        fn table_row_heights(&self) -> Result<Vec<i64>, String>;
        fn table_cell(&self, row: usize, col: usize) -> Result<&XmlElement, String>;
        fn cell_tc_pr(&self) -> Result<&XmlElement, String>;
        fn cell_border(&self, tag: &str) -> Result<&XmlElement, String>;
    }

    fn parse_i64_xml_attr(el: &XmlElement, attr: &str, ctx: &str) -> Result<i64, String> {
        let raw = el
            .attr(attr)
            .ok_or_else(|| format!("{ctx}: `<{}>` missing `{attr}`", el.name))?;
        raw.parse::<i64>()
            .map_err(|err| format!("{ctx}: `<{}>` invalid `{attr}=\"{raw}\"`: {err}", el.name))
    }

    impl XmlTableExt for XmlElement {
        fn graphic_frame_xfrm(&self) -> Result<(i64, i64, i64, i64), String> {
            let xfrm = self
                .child("p:xfrm")
                .ok_or_else(|| format!("<{}> missing p:xfrm", self.name))?;
            let off = xfrm
                .child("a:off")
                .ok_or_else(|| "p:xfrm missing a:off".to_owned())?;
            let ext = xfrm
                .child("a:ext")
                .ok_or_else(|| "p:xfrm missing a:ext".to_owned())?;
            Ok((
                parse_i64_xml_attr(off, "x", "p:xfrm/a:off")?,
                parse_i64_xml_attr(off, "y", "p:xfrm/a:off")?,
                parse_i64_xml_attr(ext, "cx", "p:xfrm/a:ext")?,
                parse_i64_xml_attr(ext, "cy", "p:xfrm/a:ext")?,
            ))
        }

        fn graphic_frame_table(&self) -> Result<&XmlElement, String> {
            self.child("a:graphic")
                .and_then(|g| g.child("a:graphicData"))
                .and_then(|gd| gd.child("a:tbl"))
                .ok_or_else(|| format!("<{}> missing a:graphic/a:graphicData/a:tbl", self.name))
        }

        fn table_grid_col_widths(&self) -> Result<Vec<i64>, String> {
            let grid = self
                .child("a:tblGrid")
                .ok_or_else(|| "a:tbl missing a:tblGrid".to_owned())?;
            grid.children_named("a:gridCol")
                .into_iter()
                .map(|col| parse_i64_xml_attr(col, "w", "a:gridCol"))
                .collect()
        }

        fn table_rows(&self) -> Vec<&XmlElement> {
            self.children_named("a:tr")
        }

        fn table_row_heights(&self) -> Result<Vec<i64>, String> {
            self.table_rows()
                .into_iter()
                .map(|tr| parse_i64_xml_attr(tr, "h", "a:tr"))
                .collect()
        }

        fn table_cell(&self, row: usize, col: usize) -> Result<&XmlElement, String> {
            let rows = self.table_rows();
            let tr = rows
                .get(row)
                .ok_or_else(|| format!("table row {row} out of bounds for {} rows", rows.len()))?;
            let cells = tr.children_named("a:tc");
            cells.get(col).copied().ok_or_else(|| {
                format!(
                    "table cell ({row}, {col}) out of bounds for {} cells",
                    cells.len()
                )
            })
        }

        fn cell_tc_pr(&self) -> Result<&XmlElement, String> {
            self.child("a:tcPr")
                .ok_or_else(|| "a:tc missing a:tcPr".to_owned())
        }

        fn cell_border(&self, tag: &str) -> Result<&XmlElement, String> {
            self.cell_tc_pr()?
                .child(tag)
                .ok_or_else(|| format!("a:tcPr missing {tag}"))
        }
    }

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

    fn decode_png_bytes(bytes: &[u8]) -> (u32, u32, png::ColorType, Vec<u8>) {
        let mut decoder = png::Decoder::new(Cursor::new(bytes));
        decoder.set_transformations(png::Transformations::EXPAND);
        let mut reader = match decoder.read_info() {
            Ok(r) => r,
            Err(err) => panic!("expected valid PNG header: {err}"),
        };
        let width = reader.info().width;
        let height = reader.info().height;
        let color_type = reader.info().color_type;
        let buf_size = match reader.output_buffer_size() {
            Some(sz) => sz,
            None => panic!("PNG buffer size overflow"),
        };
        let mut buf = vec![0_u8; buf_size];
        let info = match reader.next_frame(&mut buf) {
            Ok(i) => i,
            Err(err) => panic!("expected valid PNG frame: {err}"),
        };
        buf.truncate(info.buffer_size());
        (width, height, color_type, buf)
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
        // Measure exact shaped widths of `"Status Badge"` (body 10pt) and a wide single-line
        // headline so both the roundRect hidden-inset threshold and the proportional 8% slack
        // threshold are tested against exact measured bounds.
        let wide_headline = "Grid-Forming Utility Storage Scaling Inflection Across Core Markets";
        let measure_spec = json!({
            "defaultPageSize": { "width": 960.0, "height": 540.0 },
            "themes": minimal_themes(),
            "defaultTheme": "light",
            "pages": [{
                "type": "page",
                "root": {
                    "type": "stack",
                    "children": [
                        {
                            "node": {
                                "type": "text",
                                "textStyle": "body",
                                "runs": [{ "type": "text", "text": "Status Badge" }]
                            }
                        },
                        {
                            "node": {
                                "type": "text",
                                "textStyle": "body",
                                "runs": [{ "type": "text", "text": wide_headline }]
                            }
                        }
                    ]
                }
            }]
        });
        let measure_doc = compile_ok(&measure_spec, &fonts, &images);
        let (_, measure_parsed) = emit_and_parse(&measure_doc, &PptxOptions::default());
        let measure_shapes = measure_parsed.slide_shapes(1).unwrap();
        let pill_text_cx_emu: f64 = measure_shapes[0]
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
        let wide_headline_cx_emu: f64 = measure_shapes[1]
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
        let pill_threshold = 4.0_f64.max(pill_text_w_pt * 0.08);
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
            pill_w - pill_text_w_pt >= pill_threshold,
            "raw box.w slack must be >= threshold ({pill_threshold})"
        );
        assert!(
            pill_w - 2.0 * pill_pad_x - pill_text_w_pt >= pill_threshold,
            "padding-only inner slack must be >= threshold ({pill_threshold})"
        );
        assert!(
            pill_w - 2.0 * pill_hidden - pill_text_w_pt < pill_threshold,
            "effective roundRect text slack accounting for hidden corner insets must be < threshold ({pill_threshold})"
        );

        let wide_headline_w_pt = wide_headline_cx_emu / 12_700.0;
        let wide_threshold = 4.0_f64.max(wide_headline_w_pt * 0.08);
        assert!(
            wide_threshold > 10.0,
            "wide headline 8% threshold ({wide_threshold}) must exceed 10pt for proportional check"
        );
        let wide_tight_box_w = ((wide_headline_w_pt + 10.0) * 100.0).round() / 100.0;
        let wide_loose_box_w =
            ((wide_headline_w_pt + wide_threshold + 10.0) * 100.0).round() / 100.0;

        let page1 = json!({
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
                    // 3: tight explicit-\n multi-line with zero soft wraps (slack == 0 => wrap="none").
                    {
                        "node": {
                            "type": "text",
                            "textStyle": "body",
                            "runs": [{ "type": "text", "text": "Line A\nLine B" }]
                        }
                    },
                    // 4: wide explicit-\n multi-line with ample slack => wrap="square".
                    {
                        "node": {
                            "type": "box",
                            "width": 300.0,
                            "align": "stretch",
                            "child": {
                                "type": "text",
                                "textStyle": "body",
                                "runs": [{ "type": "text", "text": "Line A\nLine B" }]
                            }
                        }
                    },
                    // 5: soft-wrapped multi-line (0 explicit \n, wraps into 2+ lines) => wrap="square".
                    {
                        "node": {
                            "type": "box",
                            "width": 70.0,
                            "align": "stretch",
                            "child": {
                                "type": "text",
                                "textStyle": "body",
                                "runs": [{ "type": "text", "text": "Alpha Beta Gamma Delta" }]
                            }
                        }
                    },
                    // 6: mixed explicit-\n where paragraph 1 soft-wraps => wrap="square".
                    {
                        "node": {
                            "type": "box",
                            "width": 70.0,
                            "align": "stretch",
                            "child": {
                                "type": "text",
                                "textStyle": "body",
                                "runs": [{ "type": "text", "text": "Alpha Beta Gamma Delta\nShort" }]
                            }
                        }
                    },
                    // 7: wide single-line headline with slack = 10pt (>= 4pt, < 8% ratio) => wrap="none".
                    {
                        "node": {
                            "type": "box",
                            "width": wide_tight_box_w,
                            "align": "stretch",
                            "child": {
                                "type": "text",
                                "textStyle": "body",
                                "runs": [{ "type": "text", "text": wide_headline }]
                            }
                        }
                    },
                    // 8: same wide single-line headline with slack > 8% ratio => wrap="square".
                    {
                        "node": {
                            "type": "box",
                            "width": wide_loose_box_w,
                            "align": "stretch",
                            "child": {
                                "type": "text",
                                "textStyle": "body",
                                "runs": [{ "type": "text", "text": wide_headline }]
                            }
                        }
                    }
                ]
            }
        });
        let page2 = json!({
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
                    // Merged narrow single-line roundRect pill where raw box.w slack >= threshold,
                    // but `box.w - (lIns + hidden) - (rIns + hidden)` slack < threshold => wrap="none".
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
                    // Merged wide single-line box -> text (slack >> threshold => wrap="square").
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
                    // Merged narrow explicit-\n box -> text with zero soft wraps (slack == 0 => wrap="none").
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
                    },
                    // Merged soft-wrapped multi-line box -> text => wrap="square".
                    {
                        "node": {
                            "type": "box",
                            "width": 90.0,
                            "fill": { "type": "solid", "color": "surface" },
                            "padding": { "top": 4.0, "right": 8.0, "bottom": 4.0, "left": 8.0 },
                            "align": "stretch",
                            "child": {
                                "type": "text",
                                "textStyle": "body",
                                "runs": [{ "type": "text", "text": "Alpha Beta Gamma Delta" }]
                            }
                        }
                    }
                ]
            }
        });
        let spec = json!({
            "defaultPageSize": { "width": 960.0, "height": 540.0 },
            "themes": minimal_themes(),
            "defaultTheme": "light",
            "pages": [page1, page2]
        });

        let doc = compile_ok(&spec, &fonts, &images);
        let (_, parsed) = emit_and_parse(&doc, &PptxOptions::default());
        let shapes = parsed.slide_shapes(1).unwrap();
        assert_eq!(shapes.len(), 9);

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

        // 3: tight explicit-\n multi-line without soft wraps => wrap="none".
        assert_eq!(shape_body_pr(shapes[3]).attr("wrap"), Some("none"));
        // 4: wide explicit-\n multi-line with ample slack => wrap="square".
        assert_eq!(shape_body_pr(shapes[4]).attr("wrap"), Some("square"));
        // 5: soft-wrapped multi-line (2+ lines, 0 explicit \n) => wrap="square".
        assert!(
            shapes[5].sp_pr_xfrm().unwrap().3 >= 2 * 14 * 12_700,
            "fixture 5 must actually soft-wrap to >= 2 lines"
        );
        assert_eq!(shape_body_pr(shapes[5]).attr("wrap"), Some("square"));
        // 6: mixed explicit-\n + soft-wrapped paragraph (3+ lines, 1 explicit \n) => wrap="square".
        assert!(
            shapes[6].sp_pr_xfrm().unwrap().3 >= 3 * 14 * 12_700,
            "fixture 6 must actually soft-wrap to >= 3 lines"
        );
        assert_eq!(shape_body_pr(shapes[6]).attr("wrap"), Some("square"));
        // 7: wide single-line headline below 8% proportional threshold => wrap="none".
        assert_eq!(shape_body_pr(shapes[7]).attr("wrap"), Some("none"));
        // 8: wide single-line headline above 8% proportional threshold => wrap="square".
        assert_eq!(shape_body_pr(shapes[8]).attr("wrap"), Some("square"));

        // Slide 2: merged `box -> text` anti-wrap assertions (all 5 boxes merged into 1 <p:sp> each).
        let merged_shapes = parsed.slide_shapes(2).unwrap();
        assert_eq!(merged_shapes.len(), 5);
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
        //    push effective slack below threshold even though raw box.w slack >= threshold.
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

        // 3: narrow explicit-\n merged box -> text with zero soft wraps => wrap="none" with 2 paragraphs.
        assert_eq!(
            merged_shapes[3]
                .child("p:txBody")
                .unwrap()
                .children_named("a:p")
                .len(),
            2
        );
        assert_eq!(shape_body_pr(merged_shapes[3]).attr("wrap"), Some("none"));

        // 4: soft-wrapped merged box -> text (2+ lines + 8pt vertical padding) => wrap="square".
        assert!(
            merged_shapes[4].sp_pr_xfrm().unwrap().3 >= (2 * 14 + 8) * 12_700,
            "merged fixture 4 must actually soft-wrap to >= 2 lines"
        );
        assert_eq!(shape_body_pr(merged_shapes[4]).attr("wrap"), Some("square"));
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

    // -----------------------------------------------------------------------
    // Increment 3 Scenarios 1–8: Images, media deduplication, EXIF, WebP, SVG
    // -----------------------------------------------------------------------

    #[test]
    fn inc3_scenario_1_png_and_exif1_jpeg_passthrough_dedup_order_and_determinism() {
        let fonts = default_latin_fonts();
        let png_bytes = make_png_rgb(20, 10);
        let jpeg_exif1 = make_jpeg_with_orientation(16, 8, TiffByteOrder::Little, 1);

        let mut images_a = ImageAssets::new();
        images_a.insert("logo", png_bytes.clone());
        images_a.insert("photo", jpeg_exif1.clone());
        images_a.insert("unused_png", make_png_rgb(6, 6));

        // Second asset bundle with reversed insertion order + extra unused GIF and JPEG entries.
        let mut images_b = ImageAssets::new();
        images_b.insert("unused_gif", make_gif89a_bytes());
        images_b.insert("unused_jpg", make_jpeg(8, 8));
        images_b.insert("photo", jpeg_exif1.clone());
        images_b.insert("logo", png_bytes.clone());

        let spec = json!({
            "defaultPageSize": { "width": 960.0, "height": 540.0 },
            "themes": minimal_themes(),
            "defaultTheme": "light",
            "pages": [
                {
                    "type": "page",
                    "root": {
                        "type": "row",
                        "gap": 12.0,
                        "children": [
                            {
                                "node": {
                                    "type": "box",
                                    "width": 100.0,
                                    "height": 50.0,
                                    "align": "stretch",
                                    "valign": "stretch",
                                    "child": { "type": "image", "key": "logo", "fit": "contain" }
                                }
                            },
                            {
                                "node": {
                                    "type": "box",
                                    "width": 80.0,
                                    "height": 40.0,
                                    "align": "stretch",
                                    "valign": "stretch",
                                    "child": { "type": "image", "key": "logo", "fit": "contain" }
                                }
                            }
                        ]
                    }
                },
                {
                    "type": "page",
                    "root": {
                        "type": "row",
                        "gap": 12.0,
                        "children": [
                            {
                                "node": {
                                    "type": "box",
                                    "width": 100.0,
                                    "height": 50.0,
                                    "align": "stretch",
                                    "valign": "stretch",
                                    "child": { "type": "image", "key": "logo", "fit": "contain" }
                                }
                            },
                            {
                                "node": {
                                    "type": "box",
                                    "width": 160.0,
                                    "height": 80.0,
                                    "align": "stretch",
                                    "valign": "stretch",
                                    "child": { "type": "image", "key": "photo", "fit": "contain" }
                                }
                            }
                        ]
                    }
                }
            ]
        });

        let doc_a = compile_ok(&spec, &fonts, &images_a);
        let doc_b = compile_ok(&spec, &fonts, &images_b);
        assert!(!doc_a.has_errors());
        assert!(!doc_b.has_errors());

        let (bytes_1, parsed) = emit_and_parse(&doc_a, &PptxOptions::default());
        let (bytes_2, _) = emit_and_parse(&doc_a, &PptxOptions::default());
        let (bytes_b, _) = emit_and_parse(&doc_b, &PptxOptions::default());
        assert_eq!(
            bytes_1, bytes_2,
            "repeated emit_pptx must be bit-for-bit identical"
        );
        assert_eq!(
            bytes_1, bytes_b,
            "unused ImageAssets entries and map order must not affect emitted bytes"
        );

        // Exactly 2 media parts stored verbatim with ZIP method 0 (`Store`), unused asset absent.
        let media = parsed.media_entries();
        assert_eq!(media.len(), 2);
        let img1 = parsed.entry("ppt/media/image1.png").unwrap();
        assert_eq!(img1.method, 0);
        assert_eq!(img1.data, png_bytes);
        let img2 = parsed.entry("ppt/media/image2.jpg").unwrap();
        assert_eq!(img2.method, 0);
        assert_eq!(img2.data, jpeg_exif1);

        // OPC archive order: slideLayout1.xml.rels < media parts < slide1.xml.
        let names = parsed.entry_names();
        let layout_rels_idx = names
            .iter()
            .position(|&n| n == "ppt/slideLayouts/_rels/slideLayout1.xml.rels")
            .unwrap();
        let img1_idx = names
            .iter()
            .position(|&n| n == "ppt/media/image1.png")
            .unwrap();
        let img2_idx = names
            .iter()
            .position(|&n| n == "ppt/media/image2.jpg")
            .unwrap();
        let slide1_idx = names
            .iter()
            .position(|&n| n == "ppt/slides/slide1.xml")
            .unwrap();
        assert!(layout_rels_idx < img1_idx && img1_idx < img2_idx && img2_idx < slide1_idx);

        // Slide 1 deduplicates `../media/image1.png` to a single relationship (`rId2`).
        let slide1_rels = parsed.slide_rels(1).unwrap().children_named("Relationship");
        assert_eq!(slide1_rels.len(), 2);
        assert_eq!(slide1_rels[1].attr("Id"), Some("rId2"));
        assert_eq!(slide1_rels[1].attr("Target"), Some("../media/image1.png"));
        let slide1_pics = parsed.slide_pictures(1).unwrap();
        assert_eq!(slide1_pics.len(), 2);
        for pic in slide1_pics {
            let rid = pic
                .child("p:blipFill")
                .unwrap()
                .child("a:blip")
                .unwrap()
                .attr("r:embed");
            assert_eq!(rid, Some("rId2"));
        }

        // Slide 2 references both `image1.png` and `image2.jpg`.
        let slide2_rels = parsed.slide_rels(2).unwrap().children_named("Relationship");
        assert_eq!(slide2_rels.len(), 3);
        assert_eq!(slide2_rels[1].attr("Target"), Some("../media/image1.png"));
        assert_eq!(slide2_rels[2].attr("Target"), Some("../media/image2.jpg"));

        // `[Content_Types].xml` declares `png` and `jpg` defaults in order, no `svg`.
        let defaults: Vec<(&str, &str)> = parsed
            .xml("[Content_Types].xml")
            .unwrap()
            .children_named("Default")
            .into_iter()
            .map(|d| (d.attr("Extension").unwrap(), d.attr("ContentType").unwrap()))
            .collect();
        assert_eq!(
            defaults,
            vec![
                (
                    "rels",
                    "application/vnd.openxmlformats-package.relationships+xml"
                ),
                ("xml", "application/xml"),
                ("png", "image/png"),
                ("jpg", "image/jpeg"),
            ]
        );
    }

    #[test]
    fn inc3_scenario_2_exif_jpeg_orientation_normalization_and_colorspaces() {
        let fonts = default_latin_fonts();

        let decode_ref_jpeg = |raw: &[u8], is_luma: bool| -> Vec<u8> {
            use zune_jpeg::zune_core::colorspace::ColorSpace;
            use zune_jpeg::zune_core::options::DecoderOptions;

            let out_cs = if is_luma {
                ColorSpace::Luma
            } else {
                ColorSpace::RGB
            };
            let opts = DecoderOptions::default()
                .set_strict_mode(true)
                .jpeg_set_out_colorspace(out_cs);
            let mut dec = zune_jpeg::JpegDecoder::new_with_options(Cursor::new(raw), opts);
            dec.decode().unwrap()
        };

        for mode in JpegColorMode::ALL {
            let is_luma = mode == JpegColorMode::Grayscale;
            let bpp = if is_luma { 1_usize } else { 3_usize };
            let expected_png_color = if is_luma {
                png::ColorType::Grayscale
            } else {
                png::ColorType::Rgb
            };

            let ref_jpeg = make_asymmetric_jpeg(mode, TiffByteOrder::Little, 1);
            let ref_pixels = decode_ref_jpeg(&ref_jpeg, is_luma);
            assert_eq!(ref_pixels.len(), 24 * 16 * bpp);

            // Reference corners from raw 24x16 image: [TL, TR, BL, BR].
            let ref_px = |x: usize, y: usize| -> Vec<u8> {
                let off = (y * 24 + x) * bpp;
                ref_pixels[off..off + bpp].to_vec()
            };
            let raw_tl = ref_px(0, 0);
            let raw_tr = ref_px(23, 0);
            let raw_bl = ref_px(0, 15);
            let raw_br = ref_px(23, 15);

            // Exact corner mapping matching PDF `exif_image_transform` for orientations 2..=8:
            // [displayed TL, displayed TR, displayed BL, displayed BR].
            type OrientationCase<'a> = (u16, (u32, u32), [&'a [u8]; 4]);
            let expected_orientations: [OrientationCase<'_>; 8] = [
                (1, (24, 16), [&raw_tl, &raw_tr, &raw_bl, &raw_br]),
                (2, (24, 16), [&raw_tr, &raw_tl, &raw_br, &raw_bl]),
                (3, (24, 16), [&raw_br, &raw_bl, &raw_tr, &raw_tl]),
                (4, (24, 16), [&raw_bl, &raw_br, &raw_tl, &raw_tr]),
                (5, (16, 24), [&raw_tl, &raw_bl, &raw_tr, &raw_br]),
                (6, (16, 24), [&raw_bl, &raw_tl, &raw_br, &raw_tr]),
                (7, (16, 24), [&raw_br, &raw_tr, &raw_bl, &raw_tl]),
                (8, (16, 24), [&raw_tr, &raw_br, &raw_tl, &raw_bl]),
            ];

            for endian in [TiffByteOrder::Little, TiffByteOrder::Big] {
                for &(ori, (exp_w, exp_h), [exp_tl, exp_tr, exp_bl, exp_br]) in
                    &expected_orientations
                {
                    let jpeg_bytes = make_asymmetric_jpeg(mode, endian, ori);
                    let mut images = ImageAssets::new();
                    images.insert("img", jpeg_bytes.clone());

                    let spec = json!({
                        "defaultPageSize": { "width": 960.0, "height": 540.0 },
                        "themes": minimal_themes(),
                        "defaultTheme": "light",
                        "pages": [{
                            "type": "page",
                            "root": {
                                "type": "box",
                                "width": 120.0,
                                "height": 120.0,
                                "align": "stretch",
                                "valign": "stretch",
                                "child": { "type": "image", "key": "img", "fit": "contain" }
                            }
                        }]
                    });
                    let doc = compile_ok(&spec, &fonts, &images);
                    assert!(!doc.has_errors());
                    let (_, parsed) = emit_and_parse(&doc, &PptxOptions::default());
                    let media = parsed.media_entries();
                    assert_eq!(media.len(), 1);

                    if ori == 1 {
                        assert_eq!(
                            media[0].name, "ppt/media/image1.jpg",
                            "EXIF-1 must pass through as .jpg for {mode:?}/{endian:?}"
                        );
                        assert_eq!(media[0].method, 0);
                        assert_eq!(media[0].data, jpeg_bytes);
                    } else {
                        assert_eq!(
                            media[0].name, "ppt/media/image1.png",
                            "EXIF-{ori} must transcode to .png for {mode:?}/{endian:?}"
                        );
                        assert_eq!(media[0].method, 0);
                        let (pw, ph, color_type, pixels) = decode_png_bytes(&media[0].data);
                        assert_eq!(
                            (pw, ph),
                            (exp_w, exp_h),
                            "dimensions mismatch for {mode:?}/{endian:?}/ori={ori}"
                        );
                        assert_eq!(
                            color_type, expected_png_color,
                            "color type mismatch for {mode:?}/{endian:?}/ori={ori}"
                        );
                        let w_us = pw as usize;
                        let h_us = ph as usize;
                        let sample = |x: usize, y: usize| -> &[u8] {
                            let off = (y * w_us + x) * bpp;
                            &pixels[off..off + bpp]
                        };
                        assert_eq!(
                            sample(0, 0),
                            exp_tl,
                            "TL pixel mismatch for {mode:?}/{endian:?}/ori={ori}"
                        );
                        assert_eq!(
                            sample(w_us - 1, 0),
                            exp_tr,
                            "TR pixel mismatch for {mode:?}/{endian:?}/ori={ori}"
                        );
                        assert_eq!(
                            sample(0, h_us - 1),
                            exp_bl,
                            "BL pixel mismatch for {mode:?}/{endian:?}/ori={ori}"
                        );
                        assert_eq!(
                            sample(w_us - 1, h_us - 1),
                            exp_br,
                            "BR pixel mismatch for {mode:?}/{endian:?}/ori={ori}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn inc3_scenario_3_webp_rgb_and_rgba_transcoding() {
        let fonts = default_latin_fonts();
        let webp_rgb = make_webp_rgb(13, 7);
        let webp_rgba = make_webp_rgba(11, 9);

        // Reference decoded pixels directly from `image_webp`.
        let decode_webp_ref = |bytes: &[u8]| -> Vec<u8> {
            let mut dec = image_webp::WebPDecoder::new(Cursor::new(bytes)).unwrap();
            let mut out = vec![0_u8; dec.output_buffer_size().unwrap()];
            dec.read_image(&mut out).unwrap();
            out
        };
        let ref_rgb = decode_webp_ref(&webp_rgb);
        let ref_rgba = decode_webp_ref(&webp_rgba);

        let mut images = ImageAssets::new();
        images.insert("rgb", webp_rgb);
        images.insert("rgba", webp_rgba);

        let spec = json!({
            "defaultPageSize": { "width": 960.0, "height": 540.0 },
            "themes": minimal_themes(),
            "defaultTheme": "light",
            "pages": [{
                "type": "page",
                "root": {
                    "type": "row",
                    "gap": 10.0,
                    "children": [
                        {
                            "node": {
                                "type": "box",
                                "width": 130.0,
                                "height": 70.0,
                                "align": "stretch",
                                "valign": "stretch",
                                "child": { "type": "image", "key": "rgb", "fit": "contain" }
                            }
                        },
                        {
                            "node": {
                                "type": "box",
                                "width": 110.0,
                                "height": 90.0,
                                "align": "stretch",
                                "valign": "stretch",
                                "child": { "type": "image", "key": "rgba", "fit": "contain" }
                            }
                        }
                    ]
                }
            }]
        });

        let doc = compile_ok(&spec, &fonts, &images);
        assert!(!doc.has_errors());
        let (_, parsed) = emit_and_parse(&doc, &PptxOptions::default());

        let media = parsed.media_entries();
        assert_eq!(media.len(), 2);
        assert_eq!(media[0].name, "ppt/media/image1.png");
        assert_eq!(media[0].method, 0);
        assert_eq!(media[1].name, "ppt/media/image2.png");
        assert_eq!(media[1].method, 0);

        let (w1, h1, ct1, px1) = decode_png_bytes(&media[0].data);
        assert_eq!((w1, h1), (13, 7));
        assert_eq!(ct1, png::ColorType::Rgb);
        assert_eq!(px1, ref_rgb);

        let (w2, h2, ct2, px2) = decode_png_bytes(&media[1].data);
        assert_eq!((w2, h2), (11, 9));
        assert_eq!(ct2, png::ColorType::Rgba);
        assert_eq!(px2, ref_rgba);
        assert_eq!(px2[3], 0);
        assert_eq!(px2[px2.len() - 1], 255);
        assert!(
            px2.as_chunks::<4>()
                .0
                .iter()
                .any(|p| p[3] > 0 && p[3] < 255)
        );
    }

    #[cfg(feature = "svg")]
    #[test]
    fn inc3_scenario_4_pure_vector_svg_svgz_max_placement_and_invisible_zero_area_skip() {
        let fonts = default_latin_fonts();
        let plain_svg_no_bom = r##"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="50"><rect x="0" y="0" width="100" height="50" fill="#2563eb"/><circle cx="50" cy="25" r="18" fill="#ffffff"/></svg>"##;
        let mut bom_svg = b"\xEF\xBB\xBF".to_vec();
        bom_svg.extend_from_slice(plain_svg_no_bom.as_bytes());

        let svgz_plain = r##"<svg xmlns="http://www.w3.org/2000/svg" width="200" height="100"><rect x="0" y="0" width="200" height="100" fill="#0d9488"/></svg>"##;
        let svgz_bytes = make_svgz(svgz_plain);
        assert!(svgz_bytes.starts_with(&[0x1F, 0x8B]));

        let empty_svg =
            br##"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="40"></svg>"##;

        let mut images = ImageAssets::new();
        images.insert("vec_bom", bom_svg);
        images.insert("vec_gz", svgz_bytes);
        images.insert("invisible_svg", empty_svg.as_slice());
        images.insert("zero_png", make_png_rgb(10, 10));

        // Use 1600x900pt slides (within OOXML 4032pt max) so oversized SVGZ (1500x750pt > 1024pt) fits cleanly.
        let spec = json!({
            "defaultPageSize": { "width": 1600.0, "height": 900.0 },
            "themes": minimal_themes(),
            "defaultTheme": "light",
            "pages": [
                {
                    "type": "page",
                    "root": {
                        "type": "row",
                        "gap": 10.0,
                        "children": [
                            {
                                "node": {
                                    "type": "box",
                                    "width": 40.0,
                                    "height": 20.0,
                                    "align": "stretch",
                                    "valign": "stretch",
                                    "child": { "type": "image", "key": "vec_bom", "fit": "contain" }
                                }
                            },
                            {
                                "node": {
                                    "type": "box",
                                    "width": 40.0,
                                    "height": 40.0,
                                    "align": "stretch",
                                    "valign": "stretch",
                                    "child": { "type": "image", "key": "invisible_svg", "fit": "contain" }
                                }
                            },
                            {
                                "node": {
                                    "type": "box",
                                    "width": 0.0,
                                    "height": 20.0,
                                    "align": "stretch",
                                    "valign": "stretch",
                                    "child": { "type": "image", "key": "zero_png", "fit": "fill" }
                                }
                            }
                        ]
                    }
                },
                {
                    "type": "page",
                    "root": {
                        "type": "stack",
                        "gap": 10.0,
                        "children": [
                            {
                                "node": {
                                    "type": "box",
                                    "width": 300.0,
                                    "height": 150.0,
                                    "align": "stretch",
                                    "valign": "stretch",
                                    "child": { "type": "image", "key": "vec_bom", "fit": "contain" }
                                }
                            },
                            {
                                "node": {
                                    "type": "box",
                                    "width": 1500.0,
                                    "height": 740.0,
                                    "align": "stretch",
                                    "valign": "stretch",
                                    "child": { "type": "image", "key": "vec_gz", "fit": "contain" }
                                }
                            }
                        ]
                    }
                }
            ]
        });

        let doc = compile_ok(&spec, &fonts, &images);
        assert!(!doc.has_errors());
        let (_, parsed) = emit_and_parse(&doc, &PptxOptions::default());

        // Slide 1 emits only the 1 visible vector SVG (invisible SVG & zero-area PNG skipped).
        let s1_pics = parsed.slide_pictures(1).unwrap();
        assert_eq!(s1_pics.len(), 1);
        let s2_pics = parsed.slide_pictures(2).unwrap();
        assert_eq!(s2_pics.len(), 2);

        // Exactly 4 media parts: image1.svg + image1_fallback.png + image2.svg + image2_fallback.png.
        let media = parsed.media_entries();
        assert_eq!(media.len(), 4);

        let svg1 = parsed.entry("ppt/media/image1.svg").unwrap();
        assert_eq!(svg1.method, 8, "SVG media must use ZIP Deflate");
        assert!(
            !svg1.data.starts_with(b"\xEF\xBB\xBF"),
            "UTF-8 BOM must be stripped from emitted SVG"
        );
        assert_eq!(svg1.data, plain_svg_no_bom.as_bytes());

        let fb1 = parsed.entry("ppt/media/image1_fallback.png").unwrap();
        assert_eq!(fb1.method, 0, "fallback PNG must use ZIP Store");
        let (fb1_w, fb1_h, _, fb1_px) = decode_png_bytes(&fb1.data);
        assert_eq!(
            (fb1_w, fb1_h),
            (600, 300),
            "reused SVG fallback PNG must use 2x max placement across slides (300x150pt -> 600x300px)"
        );
        assert!(fb1_px.as_chunks::<4>().0.iter().any(|p| p[3] > 0));

        let svg2 = parsed.entry("ppt/media/image2.svg").unwrap();
        assert_eq!(
            svg2.method, 8,
            "SVGZ decompressed to plain SVG must use ZIP Deflate"
        );
        assert!(!svg2.data.starts_with(&[0x1F, 0x8B]));
        assert_eq!(svg2.data, svgz_plain.as_bytes());

        let fb2 = parsed.entry("ppt/media/image2_fallback.png").unwrap();
        assert_eq!(fb2.method, 0);
        let (fb2_w, fb2_h, _, fb2_px) = decode_png_bytes(&fb2.data);
        // Oversized placement (1480x740pt -> 2960x1480 > 2048) clamps max edge to 2048px preserving 2:1 natural aspect.
        assert_eq!((fb2_w, fb2_h), (2048, 1024));
        assert!(fb2_px.as_chunks::<4>().0.iter().any(|p| p[3] > 0));

        // Verify `<a:blip>` -> fallback PNG and `<asvg:svgBlip>` -> SVG wiring on slide 1 & 2.
        let s1_blip = s1_pics[0]
            .child("p:blipFill")
            .unwrap()
            .child("a:blip")
            .unwrap();
        let s1_svg_blip = s1_blip.descendants_named("asvg:svgBlip");
        assert_eq!(s1_svg_blip.len(), 1);
        let s1_rels = parsed.slide_rels(1).unwrap().children_named("Relationship");
        let find_target = |rels: &[&XmlElement], rid: &str| -> String {
            rels.iter()
                .find(|r| r.attr("Id") == Some(rid))
                .unwrap()
                .attr("Target")
                .unwrap()
                .to_owned()
        };
        assert_eq!(
            find_target(&s1_rels, s1_blip.attr("r:embed").unwrap()),
            "../media/image1_fallback.png"
        );
        assert_eq!(
            find_target(&s1_rels, s1_svg_blip[0].attr("r:embed").unwrap()),
            "../media/image1.svg"
        );

        // `[Content_Types].xml` declares `png` and `svg` defaults (no `jpg`).
        let ct_exts: Vec<&str> = parsed
            .xml("[Content_Types].xml")
            .unwrap()
            .children_named("Default")
            .into_iter()
            .map(|d| d.attr("Extension").unwrap())
            .collect();
        assert_eq!(ct_exts, vec!["rels", "xml", "png", "svg"]);
    }

    #[cfg(feature = "svg")]
    #[test]
    fn inc3_scenario_5_hermetic_svg_raster_fallback_for_text_webp_and_nested_svg() {
        let fonts = default_latin_fonts();
        let webp_b64 = encode_base64(&make_webp_rgb(8, 8));
        let nested_pure_b64 = encode_base64(
            br##"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="40"><circle cx="20" cy="20" r="14" fill="#0d9488"/></svg>"##,
        );
        let nested_text_b64 = encode_base64(
            br##"<svg xmlns="http://www.w3.org/2000/svg" width="80" height="30"><text x="4" y="22" font-family="Instrument Sans" font-size="18" fill="#111827">NEST</text></svg>"##,
        );
        let nested_webp_b64 = encode_base64(
            format!(
                r##"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="40"><image width="40" height="40" href="data:image/webp;base64,{webp_b64}"/></svg>"##
            )
            .as_bytes(),
        );

        let cases: [(&str, String); 9] = [
            (
                "text_direct",
                r##"<svg xmlns="http://www.w3.org/2000/svg" width="80" height="30"><text x="4" y="22" font-family="Instrument Sans" font-size="18" fill="#111827">TEXT</text></svg>"##
                    .to_owned(),
            ),
            (
                "text_mask",
                r##"<svg xmlns="http://www.w3.org/2000/svg" width="80" height="30"><defs><mask id="m"><text x="4" y="22" font-family="Instrument Sans" font-size="18" fill="white">MASK</text></mask></defs><rect width="80" height="30" fill="#2563eb" mask="url(#m)"/></svg>"##
                    .to_owned(),
            ),
            (
                "text_clip",
                r##"<svg xmlns="http://www.w3.org/2000/svg" width="80" height="30"><defs><clipPath id="c"><text x="4" y="22" font-family="Instrument Sans" font-size="18">CLIP</text></clipPath></defs><rect width="80" height="30" fill="#2563eb" clip-path="url(#c)"/></svg>"##
                    .to_owned(),
            ),
            (
                "text_pattern",
                r##"<svg xmlns="http://www.w3.org/2000/svg" width="80" height="30"><defs><pattern id="p" width="40" height="30" patternUnits="userSpaceOnUse"><text x="2" y="22" font-family="Instrument Sans" font-size="18" fill="#111827">PAT</text></pattern></defs><rect width="80" height="30" fill="url(#p)"/></svg>"##
                    .to_owned(),
            ),
            (
                "text_nested",
                format!(
                    r##"<svg xmlns="http://www.w3.org/2000/svg" width="80" height="30"><image width="80" height="30" href="data:image/svg+xml;base64,{nested_text_b64}"/></svg>"##
                ),
            ),
            (
                "webp_direct",
                format!(
                    r##"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="40"><image width="40" height="40" href="data:image/webp;base64,{webp_b64}"/></svg>"##
                ),
            ),
            (
                "webp_pattern",
                format!(
                    r##"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="40"><defs><pattern id="p" width="16" height="16" patternUnits="userSpaceOnUse"><image width="16" height="16" href="data:image/webp;base64,{webp_b64}"/></pattern></defs><rect width="40" height="40" fill="url(#p)"/></svg>"##
                ),
            ),
            (
                "webp_nested",
                format!(
                    r##"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="40"><image width="40" height="40" href="data:image/svg+xml;base64,{nested_webp_b64}"/></svg>"##
                ),
            ),
            (
                "pure_nested_svg",
                format!(
                    r##"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="40"><image width="40" height="40" href="data:image/svg+xml;base64,{nested_pure_b64}"/></svg>"##
                ),
            ),
        ];

        let mut images = ImageAssets::new();
        let mut children = Vec::new();
        for (key, svg) in &cases {
            images.insert(*key, svg.as_bytes().to_vec());
            children.push(json!({
                "node": {
                    "type": "box",
                    "width": 80.0,
                    "height": 40.0,
                    "align": "stretch",
                    "valign": "stretch",
                    "child": { "type": "image", "key": key, "fit": "contain" }
                }
            }));
        }

        let spec = json!({
            "defaultPageSize": { "width": 960.0, "height": 540.0 },
            "themes": minimal_themes(),
            "defaultTheme": "light",
            "pages": [{
                "type": "page",
                "root": {
                    "type": "row",
                    "gap": 8.0,
                    "children": children
                }
            }]
        });

        let doc = compile_ok(&spec, &fonts, &images);
        assert!(!doc.has_errors());
        let (_, parsed) = emit_and_parse(&doc, &PptxOptions::default());

        assert_eq!(parsed.slide_pictures(1).unwrap().len(), 9);
        assert!(
            parsed
                .slide(1)
                .unwrap()
                .descendants_named("asvg:svgBlip")
                .is_empty(),
            "raster-fallback SVGs must emit zero <asvg:svgBlip> elements"
        );

        let media = parsed.media_entries();
        assert_eq!(media.len(), 9);
        for (idx, entry) in media.iter().enumerate() {
            let expected_name = format!("ppt/media/image{}.png", idx + 1);
            assert_eq!(entry.name, expected_name);
            assert_eq!(entry.method, 0, "{expected_name} must use ZIP Store");
            let (pw, ph, ct, pixels) = decode_png_bytes(&entry.data);
            assert!(pw > 0 && ph > 0);
            assert_eq!(ct, png::ColorType::Rgba);
            assert!(
                pixels.as_chunks::<4>().0.iter().any(|px| px[3] > 0),
                "{expected_name} ({}) must contain non-transparent rendered pixels",
                cases[idx].0
            );
        }

        let ct_exts: Vec<&str> = parsed
            .xml("[Content_Types].xml")
            .unwrap()
            .children_named("Default")
            .into_iter()
            .map(|d| d.attr("Extension").unwrap())
            .collect();
        assert_eq!(ct_exts, vec!["rels", "xml", "png"]);
    }

    #[test]
    fn inc3_scenario_6_fit_modes_and_inherited_opacity_alpha_mod_fix() {
        let fonts = default_latin_fonts();
        let mut images = ImageAssets::new();
        images.insert("wide_png", make_png_rgb(20, 10)); // 2:1
        images.insert("tall_png", make_png_rgb(10, 20)); // 1:2
        #[cfg(feature = "svg")]
        images.insert(
            "vec_svg",
            br##"<svg xmlns="http://www.w3.org/2000/svg" width="200" height="100"><rect width="200" height="100" fill="#2563eb"/></svg>"##
                .as_slice(),
        );

        let base_children = vec![
            // 0: contain letterboxed (2:1 in 100x100 -> draw_rect y+25, 100x50, no srcRect)
            json!({
                "node": {
                    "type": "box",
                    "width": 100.0,
                    "height": 100.0,
                    "align": "stretch",
                    "valign": "stretch",
                    "child": { "type": "image", "key": "wide_png", "fit": "contain" }
                }
            }),
            // 1: fill stretched (2:1 in 100x100 -> 100x100, no srcRect)
            json!({
                "node": {
                    "type": "box",
                    "width": 100.0,
                    "height": 100.0,
                    "align": "stretch",
                    "valign": "stretch",
                    "child": { "type": "image", "key": "wide_png", "fit": "fill" }
                }
            }),
            // 2: cover horizontally cropped (2:1 in 100x100 -> l=25000, t=0, r=25000, b=0)
            json!({
                "node": {
                    "type": "box",
                    "width": 100.0,
                    "height": 100.0,
                    "align": "stretch",
                    "valign": "stretch",
                    "child": { "type": "image", "key": "wide_png", "fit": "cover" }
                }
            }),
            // 3: cover vertically cropped (1:2 in 100x100 -> l=0, t=25000, r=0, b=25000)
            json!({
                "node": {
                    "type": "box",
                    "width": 100.0,
                    "height": 100.0,
                    "align": "stretch",
                    "valign": "stretch",
                    "child": { "type": "image", "key": "tall_png", "fit": "cover" }
                }
            }),
            // 4: cover aspect-exact (2:1 in 100x50 -> no srcRect)
            json!({
                "node": {
                    "type": "box",
                    "width": 100.0,
                    "height": 50.0,
                    "align": "stretch",
                    "valign": "stretch",
                    "child": { "type": "image", "key": "wide_png", "fit": "cover" }
                }
            }),
            // 5: nested opacity 0.5 * 0.5 = 0.25 -> <a:alphaModFix amt="25000"/>
            json!({
                "node": {
                    "type": "box",
                    "width": 100.0,
                    "height": 50.0,
                    "opacity": 0.5,
                    "align": "stretch",
                    "valign": "stretch",
                    "child": {
                        "type": "box",
                        "opacity": 0.5,
                        "align": "stretch",
                        "valign": "stretch",
                        "child": { "type": "image", "key": "wide_png", "fit": "contain" }
                    }
                }
            }),
        ];

        #[cfg(feature = "svg")]
        let children = {
            let mut all = base_children;
            // 6: pure-vector SVG with cover crop + nested opacity 0.25 -> alphaModFix strictly before extLst
            all.push(json!({
                "node": {
                    "type": "box",
                    "width": 100.0,
                    "height": 100.0,
                    "opacity": 0.5,
                    "align": "stretch",
                    "valign": "stretch",
                    "child": {
                        "type": "box",
                        "opacity": 0.5,
                        "align": "stretch",
                        "valign": "stretch",
                        "child": { "type": "image", "key": "vec_svg", "fit": "cover" }
                    }
                }
            }));
            all
        };
        #[cfg(not(feature = "svg"))]
        let children = base_children;

        let spec = json!({
            "defaultPageSize": { "width": 960.0, "height": 540.0 },
            "themes": minimal_themes(),
            "defaultTheme": "light",
            "pages": [{
                "type": "page",
                "root": {
                    "type": "row",
                    "gap": 10.0,
                    "children": children
                }
            }]
        });

        let doc = compile_ok(&spec, &fonts, &images);
        assert!(!doc.has_errors());
        let (_, parsed) = emit_and_parse(&doc, &PptxOptions::default());

        let pics = parsed.slide_pictures(1).unwrap();
        let emu = |pt: i64| pt * 12_700;

        // 0: contain letterboxed at (0, 25, 100, 50), no srcRect, no alphaModFix.
        assert_eq!(
            pics[0].sp_pr_xfrm().unwrap(),
            (0, emu(25), emu(100), emu(50))
        );
        assert!(
            pics[0]
                .child("p:blipFill")
                .unwrap()
                .child("a:srcRect")
                .is_none()
        );
        assert!(
            pics[0]
                .child("p:blipFill")
                .unwrap()
                .child("a:blip")
                .unwrap()
                .child("a:alphaModFix")
                .is_none()
        );

        // 1: fill stretched at (110, 0, 100, 100), no srcRect.
        assert_eq!(
            pics[1].sp_pr_xfrm().unwrap(),
            (emu(110), 0, emu(100), emu(100))
        );
        assert!(
            pics[1]
                .child("p:blipFill")
                .unwrap()
                .child("a:srcRect")
                .is_none()
        );

        // 2: cover horizontally cropped at slot (220, 0, 100, 100), srcRect l=25000, r=25000.
        assert_eq!(
            pics[2].sp_pr_xfrm().unwrap(),
            (emu(220), 0, emu(100), emu(100))
        );
        let bf2 = pics[2].child("p:blipFill").unwrap();
        let bf2_tags: Vec<&str> = bf2
            .child_elements()
            .into_iter()
            .map(|e| e.name.as_str())
            .collect();
        assert_eq!(bf2_tags, vec!["a:blip", "a:srcRect", "a:stretch"]);
        let sr2 = bf2.child("a:srcRect").unwrap();
        assert_eq!(sr2.attr("l"), Some("25000"));
        assert_eq!(sr2.attr("t"), Some("0"));
        assert_eq!(sr2.attr("r"), Some("25000"));
        assert_eq!(sr2.attr("b"), Some("0"));

        // 3: cover vertically cropped at slot (330, 0, 100, 100), srcRect t=25000, b=25000.
        assert_eq!(
            pics[3].sp_pr_xfrm().unwrap(),
            (emu(330), 0, emu(100), emu(100))
        );
        let sr3 = pics[3]
            .child("p:blipFill")
            .unwrap()
            .child("a:srcRect")
            .unwrap();
        assert_eq!(sr3.attr("l"), Some("0"));
        assert_eq!(sr3.attr("t"), Some("25000"));
        assert_eq!(sr3.attr("r"), Some("0"));
        assert_eq!(sr3.attr("b"), Some("25000"));

        // 4: cover aspect-exact at slot (440, 0, 100, 50), no srcRect.
        assert_eq!(
            pics[4].sp_pr_xfrm().unwrap(),
            (emu(440), 0, emu(100), emu(50))
        );
        assert!(
            pics[4]
                .child("p:blipFill")
                .unwrap()
                .child("a:srcRect")
                .is_none()
        );

        // 5: nested opacity 0.25 -> <a:alphaModFix amt="25000"/>.
        let alpha5 = pics[5]
            .child("p:blipFill")
            .unwrap()
            .child("a:blip")
            .unwrap()
            .child("a:alphaModFix")
            .unwrap();
        assert_eq!(alpha5.attr("amt"), Some("25000"));

        // 6: pure-vector SVG with cover crop + opacity 0.25 -> alphaModFix strictly before extLst.
        #[cfg(feature = "svg")]
        {
            let blip6 = pics[6]
                .child("p:blipFill")
                .unwrap()
                .child("a:blip")
                .unwrap();
            let blip6_tags: Vec<&str> = blip6
                .child_elements()
                .into_iter()
                .map(|e| e.name.as_str())
                .collect();
            assert_eq!(blip6_tags, vec!["a:alphaModFix", "a:extLst"]);
            assert_eq!(
                blip6.child("a:alphaModFix").unwrap().attr("amt"),
                Some("25000")
            );
            let sr6 = pics[6]
                .child("p:blipFill")
                .unwrap()
                .child("a:srcRect")
                .unwrap();
            assert_eq!(sr6.attr("l"), Some("25000"));
            assert_eq!(sr6.attr("r"), Some("25000"));
        }
    }

    #[test]
    fn inc3_scenario_7_rounded_clipped_box_image_and_guardrails() {
        let fonts = default_latin_fonts();
        let mut images = ImageAssets::new();
        images.insert("wide", make_png_rgb(20, 10)); // 2:1
        images.insert("sq_rgba", make_png_rgba(12, 12)); // 1:1 semi-transparent

        let make_single_page = |root: Value| -> ParsedPptx {
            let spec = json!({
                "defaultPageSize": { "width": 960.0, "height": 540.0 },
                "themes": minimal_themes(),
                "defaultTheme": "light",
                "pages": [{ "type": "page", "root": root }]
            });
            let doc = compile_ok(&spec, &fonts, &images);
            assert!(!doc.has_errors());
            let (_, parsed) = emit_and_parse(&doc, &PptxOptions::default());
            parsed
        };

        let geom_info = |el: &XmlElement| -> (String, Option<String>) {
            let geom = el.child("p:spPr").unwrap().child("a:prstGeom").unwrap();
            let prst = geom.attr("prst").unwrap().to_owned();
            let adj = geom
                .child("a:avLst")
                .and_then(|av| av.child("a:gd"))
                .and_then(|gd| gd.attr("fmla"))
                .map(str::to_owned);
            (prst, adj)
        };
        let emu = |pt: i64| pt * 12_700;

        // (a) Eligible: no fill/stroke across cover, fill, and aspect-matching contain -> single `<p:pic>` with roundRect.
        for (fit, box_w, box_h, radius, exp_adj) in [
            ("cover", 100.0, 100.0, 16.0, "val 16000"),
            ("fill", 100.0, 100.0, 20.0, "val 20000"),
            ("contain", 100.0, 50.0, 10.0, "val 20000"),
        ] {
            let parsed = make_single_page(json!({
                "type": "box",
                "width": box_w,
                "height": box_h,
                "radius": radius,
                "clip": true,
                "align": "stretch",
                "valign": "stretch",
                "child": { "type": "image", "key": "wide", "fit": fit }
            }));
            let shapes = parsed.slide_shapes(1).unwrap();
            assert_eq!(shapes.len(), 1, "case (a) {fit} must emit only 1 <p:pic>");
            assert_eq!(shapes[0].name, "p:pic");
            assert_eq!(
                shapes[0].sp_pr_xfrm().unwrap(),
                (0, 0, emu(box_w as i64), emu(box_h as i64))
            );
            assert_eq!(
                geom_info(shapes[0]),
                ("roundRect".to_owned(), Some(exp_adj.to_owned()))
            );
        }

        // (b) Eligible: fill only (transparent RGBA PNG on top of filled box) -> `<p:sp>` behind `<p:pic>`, both roundRect.
        {
            let parsed = make_single_page(json!({
                "type": "box",
                "width": 100.0,
                "height": 100.0,
                "radius": 16.0,
                "clip": true,
                "fill": { "type": "solid", "color": "surface" },
                "align": "stretch",
                "valign": "stretch",
                "child": { "type": "image", "key": "sq_rgba", "fit": "contain" }
            }));
            let shapes = parsed.slide_shapes(1).unwrap();
            assert_eq!(shapes.len(), 2);
            assert_eq!(shapes[0].name, "p:sp");
            assert_eq!(shapes[1].name, "p:pic");
            assert_eq!(
                geom_info(shapes[0]),
                ("roundRect".to_owned(), Some("val 16000".to_owned()))
            );
            assert_eq!(
                geom_info(shapes[1]),
                ("roundRect".to_owned(), Some("val 16000".to_owned()))
            );
            assert!(
                shapes[1]
                    .child("p:spPr")
                    .unwrap()
                    .child("a:ln")
                    .unwrap()
                    .child("a:noFill")
                    .is_some()
            );
        }

        let uniform_stroke = |weight: f64, color: &str| -> Value {
            json!({
                "top": { "weight": weight, "color": color },
                "right": { "weight": weight, "color": color },
                "bottom": { "weight": weight, "color": color },
                "left": { "weight": weight, "color": color }
            })
        };
        let uniform_padding =
            |pad: f64| -> Value { json!({ "top": pad, "right": pad, "bottom": pad, "left": pad }) };

        // (c) Eligible: non-degenerate Uniform stroke with radius > weight (16 > 4 -> inner_radius = 12 on 92x92 -> adj 13043).
        {
            let parsed = make_single_page(json!({
                "type": "box",
                "width": 100.0,
                "height": 100.0,
                "radius": 16.0,
                "clip": true,
                "fill": { "type": "solid", "color": "surface" },
                "stroke": uniform_stroke(4.0, "accent"),
                "align": "stretch",
                "valign": "stretch",
                "child": { "type": "image", "key": "wide", "fit": "cover" }
            }));
            let shapes = parsed.slide_shapes(1).unwrap();
            assert_eq!(shapes.len(), 2);
            assert_eq!(shapes[0].name, "p:sp");
            assert_eq!(shapes[1].name, "p:pic");
            assert_eq!(shapes[0].sp_pr_xfrm().unwrap(), (0, 0, emu(100), emu(100)));
            assert_eq!(
                geom_info(shapes[0]),
                ("roundRect".to_owned(), Some("val 16000".to_owned()))
            );
            assert_eq!(
                shapes[0]
                    .child("p:spPr")
                    .unwrap()
                    .child("a:ln")
                    .unwrap()
                    .attr("algn"),
                Some("in")
            );
            assert_eq!(
                shapes[1].sp_pr_xfrm().unwrap(),
                (emu(4), emu(4), emu(92), emu(92))
            );
            assert_eq!(
                geom_info(shapes[1]),
                ("roundRect".to_owned(), Some("val 13043".to_owned()))
            );
            assert!(
                shapes[1]
                    .child("p:spPr")
                    .unwrap()
                    .child("a:ln")
                    .unwrap()
                    .child("a:noFill")
                    .is_some()
            );
        }

        // (d) Eligible: Uniform stroke with radius <= weight (8 <= 10 -> inner_radius = 0 -> pic uses prst="rect").
        {
            let parsed = make_single_page(json!({
                "type": "box",
                "width": 100.0,
                "height": 100.0,
                "radius": 8.0,
                "clip": true,
                "stroke": uniform_stroke(10.0, "accent"),
                "align": "stretch",
                "valign": "stretch",
                "child": { "type": "image", "key": "wide", "fit": "cover" }
            }));
            let shapes = parsed.slide_shapes(1).unwrap();
            assert_eq!(shapes.len(), 2);
            assert_eq!(shapes[0].name, "p:sp");
            assert_eq!(shapes[1].name, "p:pic");
            assert_eq!(
                geom_info(shapes[0]),
                ("roundRect".to_owned(), Some("val 8000".to_owned()))
            );
            assert_eq!(
                shapes[1].sp_pr_xfrm().unwrap(),
                (emu(10), emu(10), emu(80), emu(80))
            );
            assert_eq!(geom_info(shapes[1]), ("rect".to_owned(), None));
        }

        // Ineligible cases: every single one must emit an unrounded `<p:pic>` (`prst="rect"`).
        let ineligible_cases: [(&str, Value); 5] = [
            (
                "non_zero_padding",
                json!({
                    "type": "box",
                    "width": 100.0,
                    "height": 100.0,
                    "padding": uniform_padding(4.0),
                    "radius": 12.0,
                    "clip": true,
                    "align": "stretch",
                    "valign": "stretch",
                    "child": { "type": "image", "key": "wide", "fit": "cover" }
                }),
            ),
            (
                "letterboxed_contain",
                json!({
                    "type": "box",
                    "width": 100.0,
                    "height": 100.0,
                    "radius": 12.0,
                    "clip": true,
                    "align": "stretch",
                    "valign": "stretch",
                    "child": { "type": "image", "key": "wide", "fit": "contain" }
                }),
            ),
            (
                "unstretched_cover_smaller_than_inner_rect",
                json!({
                    "type": "box",
                    "width": 200.0,
                    "height": 200.0,
                    "radius": 12.0,
                    "clip": true,
                    "align": "start",
                    "valign": "start",
                    "child": { "type": "image", "key": "wide", "fit": "cover" }
                }),
            ),
            (
                "clip_false",
                json!({
                    "type": "box",
                    "width": 100.0,
                    "height": 100.0,
                    "radius": 12.0,
                    "clip": false,
                    "align": "stretch",
                    "valign": "stretch",
                    "child": { "type": "image", "key": "wide", "fit": "cover" }
                }),
            ),
            (
                "radius_zero",
                json!({
                    "type": "box",
                    "width": 100.0,
                    "height": 100.0,
                    "radius": 0.0,
                    "clip": true,
                    "align": "stretch",
                    "valign": "stretch",
                    "child": { "type": "image", "key": "wide", "fit": "cover" }
                }),
            ),
        ];

        for (label, root) in ineligible_cases {
            let parsed = make_single_page(root);
            let pics = parsed.slide_pictures(1).unwrap();
            assert_eq!(pics.len(), 1, "expected 1 <p:pic> for {label}");
            assert_eq!(
                geom_info(pics[0]),
                ("rect".to_owned(), None),
                "ineligible case `{label}` must emit unrounded prst=\"rect\""
            );
        }
    }

    #[test]
    fn inc3_scenario_8_svg_feature_gating_for_pptx() {
        let fonts = default_latin_fonts();
        let plain_svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="20"><rect width="40" height="20" fill="#2563eb"/></svg>"##;
        let svgz = make_svgz(plain_svg);

        for (key, payload) in [
            ("plain_svg", plain_svg.as_bytes().to_vec()),
            ("gz_svg", svgz),
        ] {
            let mut images = ImageAssets::new();
            images.insert(key, payload);
            let spec = json!({
                "defaultPageSize": { "width": 960.0, "height": 540.0 },
                "themes": minimal_themes(),
                "defaultTheme": "light",
                "pages": [{
                    "type": "page",
                    "root": {
                        "type": "box",
                        "width": 80.0,
                        "height": 40.0,
                        "align": "stretch",
                        "valign": "stretch",
                        "child": { "type": "image", "key": key, "fit": "contain" }
                    }
                }]
            });

            #[cfg(not(feature = "svg"))]
            {
                let err = compile(&to_json(&spec), &fonts, &images).unwrap_err();
                assert_eq!(
                    err.code(),
                    ErrorCode::InvalidImageAsset,
                    "expected Pass 2 InvalidImageAsset for `{key}` when svg feature is disabled"
                );
                assert_eq!(err.ast_path(), Some("pages[0].root.child.key"));
            }

            #[cfg(feature = "svg")]
            {
                let doc = compile_ok(&spec, &fonts, &images);
                assert!(!doc.has_errors());
                let (_, parsed) = emit_and_parse(&doc, &PptxOptions::default());
                assert_eq!(parsed.slide_pictures(1).unwrap().len(), 1);
                assert!(parsed.entry("ppt/media/image1.svg").is_ok());
                assert!(parsed.entry("ppt/media/image1_fallback.png").is_ok());
            }
        }
    }

    // -----------------------------------------------------------------------
    // Increment 4 — Charts as grouped DrawingML shapes (Scenarios 1–6)
    // -----------------------------------------------------------------------

    fn chart_themes(font_stack: Value) -> Value {
        json!({
            "light": {
                "colors": {
                    "bg": "#ffffff",
                    "surface": "#f8fafc",
                    "ink": "#111827",
                    "muted": "#64748b",
                    "accent": "#2563eb",
                    "border": "#cbd5e1"
                },
                "fonts": {
                    "sans": font_stack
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
                "tableStyles": {},
                "chart": {
                    "fontRole": "sans",
                    "series": ["accent", "#10b981", "#f59e0b", "#7c3aed"],
                    "actualColor": "accent",
                    "forecastColor": "#93c5fd",
                    "positiveColor": "#166534",
                    "negativeColor": "#991b1b",
                    "mutedBarColor": "#94a3b8",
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
                    "compactThresholds": { "narrowWidth": 260.0, "shortHeight": 160.0 },
                    "minPlotSize": { "width": 60.0, "height": 40.0 },
                    "typography": {
                        "regular": { "tickSize": 8.0, "axisLabelSize": 9.0, "valueSize": 8.5, "legendSize": 8.0 },
                        "compact": { "tickSize": 7.0, "axisLabelSize": 7.5, "valueSize": 7.0, "legendSize": 7.0 }
                    }
                }
            }
        })
    }

    fn assert_group_contains_all_children(grp: &XmlElement, context: &str) {
        let g = match grp.grp_sp_xfrm() {
            Ok(xfrm) => xfrm,
            Err(err) => panic!("{context}: failed to parse group xfrm: {err}"),
        };
        assert_eq!(g.x, g.ch_x, "{context}: off.x != chOff.x");
        assert_eq!(g.y, g.ch_y, "{context}: off.y != chOff.y");
        assert_eq!(g.cx, g.ch_cx, "{context}: ext.cx != chExt.cx");
        assert_eq!(g.cy, g.ch_cy, "{context}: ext.cy != chExt.cy");
        assert!(g.cx >= 1 && g.cy >= 1, "{context}: degenerate group extent");
        let children = grp.group_children();
        assert!(
            !children.is_empty(),
            "{context}: expected non-empty chart group"
        );

        for (idx, child) in children.iter().enumerate() {
            let (cx, cy, cw, ch) = match child.sp_pr_xfrm() {
                Ok(coords) => coords,
                Err(err) => panic!("{context} child[{idx}]: failed to parse spPr xfrm: {err}"),
            };
            let half = child
                .child("p:spPr")
                .and_then(|sp| sp.child("a:ln"))
                .and_then(|ln| ln.attr("w"))
                .and_then(|w| w.parse::<i64>().ok())
                .map_or(0, |w| (w + 1) / 2);
            assert!(
                cx - half >= g.x,
                "{context} child[{idx}] left ({cx} - {half}) < group x ({})",
                g.x
            );
            assert!(
                cy - half >= g.y,
                "{context} child[{idx}] top ({cy} - {half}) < group y ({})",
                g.y
            );
            assert!(
                cx + cw + half <= g.x + g.cx,
                "{context} child[{idx}] right ({} + {half}) > group right ({})",
                cx + cw,
                g.x + g.cx
            );
            assert!(
                cy + ch + half <= g.y + g.cy,
                "{context} child[{idx}] bottom ({} + {half}) > group bottom ({})",
                cy + ch,
                g.y + g.cy
            );
        }
    }

    #[test]
    fn inc4_scenario_1_and_3_chart_text_font_map_cjk_rtl_and_box_opacity() {
        let mut fonts = default_latin_fonts();
        fonts.register(build_synthetic_cjk_font()).unwrap();
        fonts.register(build_synthetic_arabic_font()).unwrap();
        let images = ImageAssets::new();

        let spec = json!({
            "defaultPageSize": { "width": 960.0, "height": 540.0 },
            "themes": chart_themes(json!(["Instrument Sans", "Test CJK", "Test Arabic"])),
            "defaultTheme": "light",
            "pages": [{
                "type": "page",
                "root": {
                    "type": "box",
                    "width": 520.0,
                    "height": 300.0,
                    "padding": { "top": 20.0, "right": 20.0, "bottom": 20.0, "left": 20.0 },
                    "opacity": 0.5,
                    "align": "stretch",
                    "valign": "stretch",
                    "child": {
                        "type": "chart",
                        "spec": {
                            "type": "timelineBars",
                            "categories": ["Q1", "\u{4E2D}\u{6587}", "\u{0627}\u{0628}\u{062A}"],
                            "values": [42.0, 68.0, 55.0],
                            "axisLabel": "Revenue",
                            "legendLoc": "none"
                        }
                    }
                }
            }]
        });

        let doc = compile_ok(&spec, &fonts, &images);
        assert!(
            !doc.has_errors(),
            "unexpected diagnostics: {:?}",
            doc.diagnostics()
        );

        let mut font_map = IndexMap::new();
        font_map.insert("Instrument Sans".to_owned(), "Calibri".to_owned());
        font_map.insert("Test CJK".to_owned(), "Microsoft YaHei".to_owned());
        font_map.insert("Test Arabic".to_owned(), "Tahoma".to_owned());
        let (_, parsed) = emit_and_parse(&doc, &PptxOptions { font_map });

        let groups = parsed.slide_groups(1).unwrap();
        assert_eq!(groups.len(), 1);
        let grp = groups[0];
        assert_group_contains_all_children(grp, "inc4_cjk_rtl_opacity");

        // Zero `algn="in"` strokes inside chart group.
        for ln in grp.descendants_named("a:ln") {
            assert_ne!(ln.attr("algn"), Some("in"));
        }

        // Every solidFill inside chart group must carry `<a:alpha>` <= 50000 due to box opacity=0.5.
        let fills = grp.descendants_named("a:solidFill");
        assert!(!fills.is_empty());
        for fill in &fills {
            let alpha_val: i64 = fill.descendants_named("a:alpha")[0]
                .attr("val")
                .unwrap()
                .parse()
                .unwrap();
            assert!(
                alpha_val <= 50_000,
                "expected inherited opacity 0.5 alpha <= 50000, got {alpha_val}"
            );
        }

        // Verify CJK `<a:ea>`, Arabic RTL `rtl="1"` + `<a:cs>`, mapped Latin `<a:latin>`,
        // `wrap="none"`, `anchor="ctr"`, omitted `<a:lnSpc>`, and explicit `<a:endParaRPr>`.
        let mut saw_cjk = false;
        let mut saw_arabic_rtl = false;
        let mut saw_latin = false;
        for sp in grp.group_children() {
            if let Some(tx_body) = sp.child("p:txBody") {
                let bp = tx_body.child("a:bodyPr").unwrap();
                assert_eq!(bp.attr("wrap"), Some("none"));
                assert_eq!(bp.attr("anchor"), Some("ctr"));
                assert!(bp.child("a:noAutofit").is_some());
                let p = tx_body.child("a:p").unwrap();
                let ppr = p.child("a:pPr").unwrap();
                assert!(ppr.child("a:lnSpc").is_none());
                assert!(p.child("a:endParaRPr").is_some());
                let txt = sp.text_content();
                let rpr = p.child("a:r").unwrap().child("a:rPr").unwrap();
                if txt.contains('\u{4E2D}') {
                    saw_cjk = true;
                    assert_eq!(
                        rpr.child("a:ea").unwrap().attr("typeface"),
                        Some("Microsoft YaHei")
                    );
                } else if txt.contains('\u{0627}') {
                    saw_arabic_rtl = true;
                    assert_eq!(ppr.attr("rtl"), Some("1"));
                    assert_eq!(rpr.child("a:cs").unwrap().attr("typeface"), Some("Tahoma"));
                } else if txt == "Q1" {
                    saw_latin = true;
                    assert_eq!(
                        rpr.child("a:latin").unwrap().attr("typeface"),
                        Some("Calibri")
                    );
                }
            }
        }
        assert!(saw_cjk, "expected CJK chart label");
        assert!(saw_arabic_rtl, "expected Arabic RTL chart label");
        assert!(saw_latin, "expected Latin chart label");
    }

    #[test]
    fn inc4_scenario_4_all_11_presets_all_10_marks_clipping_and_determinism() {
        let fonts = default_latin_fonts();
        let images = ImageAssets::new();

        // Construct an 11-slide deck covering every chart preset (all 11) and every mark (6 categorical + 4 XY),
        // including `yLim` clipping (`multiScenarioLines`), `xLim`/`yLim` clipping (`scatter`),
        // primary & secondary right Y-axis `lineOverlay`, and inline bubble size legend.
        let presets: Vec<(&str, Value)> = vec![
            (
                "timelineBars_with_all_6_categorical_marks_and_dual_line_overlay",
                json!({
                    "type": "timelineBars",
                    "categories": ["2022", "2023", "2024", "2025E", "2026E"],
                    "values": [100.0, 125.0, 148.0, 175.0, 210.0],
                    "forecastStart": 3,
                    "axisLabel": "Revenue ($M)",
                    "valueFmt": "${:,.1f}",
                    "marks": [
                        {
                            "type": "band",
                            "span": { "type": "value", "start": 120.0, "end": 160.0 },
                            "label": "Target Zone",
                            "labelPlacement": "legend",
                            "opacity": 0.14
                        },
                        {
                            "type": "band",
                            "span": { "type": "category", "startIndex": 3, "endIndex": 4 },
                            "edgeStyle": "dashed"
                        },
                        {
                            "type": "referenceLine",
                            "value": 150.0,
                            "label": "Budget",
                            "labelPlacement": "inline",
                            "lineStyle": "dashed"
                        },
                        {
                            "type": "pointMarker",
                            "categoryIndex": 2,
                            "value": 148.0,
                            "shape": "diamond",
                            "label": "Peak Actual",
                            "labelPlacement": "legend"
                        },
                        {
                            "type": "growthArrow",
                            "startIndex": 0,
                            "endIndex": 4,
                            "startValue": 100.0,
                            "endValue": 210.0,
                            "label": "+110%"
                        },
                        {
                            "type": "callout",
                            "categoryIndex": 1,
                            "value": 125.0,
                            "text": "Launch"
                        },
                        {
                            "type": "lineOverlay",
                            "values": [95.0, 120.0, 142.0, 168.0, 198.0],
                            "axis": { "type": "primary" },
                            "label": "Run-Rate",
                            "lineStyle": "dashed",
                            "marker": "circle"
                        },
                        {
                            "type": "lineOverlay",
                            "values": [0.18, 0.21, 0.23, 0.25, 0.27],
                            "axis": {
                                "type": "secondary",
                                "axisLabel": "Margin",
                                "valueFmt": "{:.0%}",
                                "yLim": { "min": 0.0, "max": 0.35 }
                            },
                            "label": "EBITDA %",
                            "marker": "square"
                        }
                    ]
                }),
            ),
            (
                "stackedTimelineBars",
                json!({
                    "type": "stackedTimelineBars",
                    "categories": ["Q1", "Q2", "Q3", "Q4"],
                    "series": [
                        { "name": "Core", "values": [40.0, 48.0, 52.0, 60.0] },
                        { "name": "Cloud", "values": [20.0, 26.0, 34.0, 45.0] }
                    ],
                    "segmentLabels": "fit",
                    "showTotals": true
                }),
            ),
            (
                "groupedBars",
                json!({
                    "type": "groupedBars",
                    "categories": ["NA", "EMEA", "APAC"],
                    "series": [
                        { "name": "FY24", "values": [80.0, 62.0, 44.0] },
                        { "name": "FY25", "values": [96.0, 74.0, 58.0] }
                    ],
                    "marks": [
                        {
                            "type": "growthArrow",
                            "startIndex": 0,
                            "endIndex": 0,
                            "startSeriesIndex": 0,
                            "endSeriesIndex": 1,
                            "startValue": 80.0,
                            "endValue": 96.0,
                            "label": "+20%"
                        }
                    ]
                }),
            ),
            (
                "varianceBridge",
                json!({
                    "type": "varianceBridge",
                    "steps": [
                        { "label": "FY24", "kind": "total", "value": 100.0 },
                        { "label": "Volume", "kind": "delta", "value": 24.0 },
                        { "label": "Price", "kind": "delta", "value": 12.0 },
                        { "label": "FX", "kind": "delta", "value": -9.0 },
                        { "label": "FY25", "kind": "total", "value": 127.0 }
                    ],
                    "valueFmt": "${:,.0f}"
                }),
            ),
            (
                "multiScenarioLines_with_ylim_clipping",
                json!({
                    "type": "multiScenarioLines",
                    "categories": ["2022", "2023", "2024", "2025", "2026"],
                    "series": [
                        { "name": "Bull", "values": [90.0, 120.0, 165.0, 220.0, 280.0], "marker": "circle" },
                        { "name": "Base", "values": [90.0, 105.0, 122.0, 140.0, 158.0], "marker": "square" },
                        { "name": "Bear", "values": [90.0, 72.0, 55.0, 40.0, 28.0], "lineStyle": "dashed", "marker": "triangleUp" }
                    ],
                    "yLim": { "min": 60.0, "max": 200.0 },
                    "endLabels": "nameAndValue"
                }),
            ),
            (
                "horizontalBars_with_marks",
                json!({
                    "type": "horizontalBars",
                    "categories": ["Alpha", "Beta", "Gamma", "Delta"],
                    "values": [42.0, 28.0, -14.0, 19.0],
                    "colorMode": "bySign",
                    "marks": [
                        { "type": "referenceLine", "value": 25.0, "label": "Hurdle", "labelPlacement": "inline" },
                        { "type": "band", "span": { "type": "value", "start": 10.0, "end": 30.0 }, "opacity": 0.12 },
                        { "type": "pointMarker", "categoryIndex": 0, "value": 42.0, "shape": "triangleUp" },
                        { "type": "callout", "categoryIndex": 2, "value": -14.0, "text": "Drag" }
                    ]
                }),
            ),
            (
                "groupedHorizontalBars",
                json!({
                    "type": "groupedHorizontalBars",
                    "categories": ["Enterprise", "Mid-Market", "SMB"],
                    "series": [
                        { "name": "Prior", "values": [55.0, 38.0, 22.0] },
                        { "name": "Current", "values": [68.0, 44.0, 29.0] }
                    ]
                }),
            ),
            (
                "stackedHorizontalBars",
                json!({
                    "type": "stackedHorizontalBars",
                    "categories": ["North", "South", "West"],
                    "series": [
                        { "name": "Inflow", "values": [45.0, 32.0, 50.0] },
                        { "name": "Outflow", "values": [-18.0, -24.0, -12.0] }
                    ],
                    "segmentLabels": "fit",
                    "showTotals": true
                }),
            ),
            (
                "footballField",
                json!({
                    "type": "footballField",
                    "ranges": [
                        { "label": "DCF", "low": 42.0, "high": 64.0, "midpoint": 53.0 },
                        { "label": "Trading Comps", "low": 38.0, "high": 56.0, "midpoint": 47.0 },
                        { "label": "Precedent M&A", "low": 46.0, "high": 70.0, "midpoint": 58.0 }
                    ],
                    "axisLabel": "Implied Share Price ($)",
                    "valueFmt": "${:,.0f}"
                }),
            ),
            (
                "scatter_with_xlim_ylim_and_all_4_xy_marks",
                json!({
                    "type": "scatter",
                    "series": [
                        {
                            "name": "Peers",
                            "points": [
                                { "x": 5.0, "y": 12.0, "label": "P1" },
                                { "x": 15.0, "y": 24.0, "label": "P2" },
                                { "x": 28.0, "y": 35.0, "label": "P3" },
                                { "x": 55.0, "y": 80.0, "label": "Outlier" }
                            ]
                        },
                        {
                            "name": "Target",
                            "shape": "diamond",
                            "points": [
                                { "x": 20.0, "y": 30.0, "label": "Co" }
                            ]
                        }
                    ],
                    "xAxisLabel": "Growth (%)",
                    "yAxisLabel": "Margin (%)",
                    "xLim": { "min": 0.0, "max": 40.0 },
                    "yLim": { "min": 0.0, "max": 50.0 },
                    "marks": [
                        { "type": "referenceLine", "axis": "x", "value": 18.0, "label": "Median X", "labelPlacement": "legend" },
                        { "type": "referenceLine", "axis": "y", "value": 25.0, "label": "Median Y", "labelPlacement": "inline" },
                        { "type": "band", "span": { "type": "x", "start": 10.0, "end": 25.0 }, "opacity": 0.1 },
                        { "type": "band", "span": { "type": "y", "start": 20.0, "end": 35.0 }, "opacity": 0.1 },
                        { "type": "pointMarker", "x": 20.0, "y": 30.0, "shape": "plus", "label": "Focus", "labelPlacement": "legend" },
                        { "type": "callout", "x": 28.0, "y": 35.0, "text": "Leader" }
                    ]
                }),
            ),
            (
                "bubble_with_inline_size_legend",
                json!({
                    "type": "bubble",
                    "series": [
                        {
                            "name": "Core",
                            "points": [
                                { "x": 12.0, "y": 18.0, "size": 25.0, "label": "A" },
                                { "x": 26.0, "y": 34.0, "size": 90.0, "label": "B" },
                                { "x": 38.0, "y": 22.0, "size": 50.0, "label": "C" }
                            ]
                        }
                    ],
                    "xAxisLabel": "Share (%)",
                    "yAxisLabel": "Return (%)",
                    "sizeLabel": "ARR ($M)",
                    "sizeFmt": "${:,.0f}M",
                    "sizeLegendLoc": "bottom",
                    "fillOpacity": 0.55,
                    "marks": [
                        { "type": "referenceLine", "axis": "y", "value": 25.0 },
                        { "type": "callout", "x": 26.0, "y": 34.0, "text": "Flagship" }
                    ]
                }),
            ),
            (
                "xyLines_with_xlim_ylim_and_marks",
                json!({
                    "type": "xyLines",
                    "series": [
                        {
                            "name": "Cohort 24",
                            "points": [
                                { "x": 0.0, "y": 0.0 },
                                { "x": 4.0, "y": 14.0 },
                                { "x": 13.0, "y": 31.0 },
                                { "x": 19.0, "y": 42.0 }
                            ],
                            "marker": "circle"
                        },
                        {
                            "name": "Baseline",
                            "points": [
                                { "x": 0.0, "y": 0.0 },
                                { "x": 4.0, "y": 5.0 },
                                { "x": 13.0, "y": 2.0 },
                                { "x": 19.0, "y": 0.0 }
                            ],
                            "lineStyle": "dashed",
                            "marker": "square"
                        }
                    ],
                    "xAxisLabel": "Lag Months",
                    "yAxisLabel": "Loss (%)",
                    "xValueFmt": "{:.0f} mo",
                    "yValueFmt": "{:.0f}%",
                    "xLim": { "min": 0.0, "max": 20.0 },
                    "yLim": { "min": 0.0, "max": 50.0 },
                    "marks": [
                        { "type": "referenceLine", "axis": "x", "value": 12.0, "label": "1Y" },
                        { "type": "band", "span": { "type": "y", "start": 10.0, "end": 25.0 }, "opacity": 0.1 }
                    ]
                }),
            ),
        ];

        assert_eq!(presets.len(), 12);

        let pages: Vec<Value> = presets
            .iter()
            .map(|(_, chart_spec)| {
                json!({
                    "type": "page",
                    "root": {
                        "type": "box",
                        "width": 760.0,
                        "height": 420.0,
                        "padding": { "top": 24.0, "right": 24.0, "bottom": 24.0, "left": 24.0 },
                        "align": "stretch",
                        "valign": "stretch",
                        "child": {
                            "type": "chart",
                            "spec": chart_spec
                        }
                    }
                })
            })
            .collect();

        let doc_spec = json!({
            "defaultPageSize": { "width": 960.0, "height": 540.0 },
            "themes": chart_themes(json!(["Instrument Sans"])),
            "defaultTheme": "light",
            "pages": pages
        });

        let doc = compile_ok(&doc_spec, &fonts, &images);
        assert!(
            !doc.has_errors(),
            "unexpected hard diagnostics across 12 presets: {:?}",
            doc.diagnostics()
        );

        let (bytes_1, parsed) = emit_and_parse(&doc, &PptxOptions::default());
        let (bytes_2, _) = emit_and_parse(&doc, &PptxOptions::default());
        assert_eq!(
            bytes_1, bytes_2,
            "repeated emit_pptx must be bit-for-bit identical"
        );

        // Extra unused fonts and unused images must produce bit-for-bit identical bytes.
        let mut extra_fonts = default_latin_fonts();
        extra_fonts
            .register(build_renamed_font(
                "Unused Chart Font",
                "UnusedChartFont-Regular",
            ))
            .unwrap();
        let mut extra_images = ImageAssets::new();
        extra_images.insert("unused_logo", make_png_rgb(16, 16));
        let doc_extra = compile_ok(&doc_spec, &extra_fonts, &extra_images);
        let (bytes_extra, _) = emit_and_parse(&doc_extra, &PptxOptions::default());
        assert_eq!(
            bytes_1, bytes_extra,
            "unused fonts/images must not affect emitted PPTX bytes"
        );

        for (idx, (preset_label, _)) in presets.iter().enumerate() {
            let slide_num = idx + 1;
            let groups = parsed.slide_groups(slide_num).unwrap();
            assert_eq!(
                groups.len(),
                1,
                "slide {slide_num} ({preset_label}) must emit exactly 1 <p:grpSp>"
            );
            assert_group_contains_all_children(groups[0], preset_label);
        }
    }

    /// Rebuilds a valid ZIP archive replacing `target_part` with `replacement` bytes (Deflate)
    /// while preserving deterministic ZIP metadata so `ParsedPptx::parse_and_validate` reaches
    /// XML/XSD/bounds validation of the mutated slide XML.
    fn rebuild_pptx_with_replaced_part(
        base_pptx: &[u8],
        target_part: &str,
        replacement: &[u8],
    ) -> Result<Vec<u8>, String> {
        use std::io::Write as _;

        use flate2::Compression;
        use flate2::write::DeflateEncoder;

        let parsed = ParsedPptx::parse_and_validate(base_pptx)?;
        let mut out = Vec::new();
        struct CdRec {
            name: Vec<u8>,
            flags: u16,
            method: u16,
            dos_time: u16,
            dos_date: u16,
            crc32: u32,
            comp_size: u32,
            uncomp_size: u32,
            external_attr: u32,
            local_off: u32,
        }
        let mut recs = Vec::new();
        let mut replaced = false;
        for entry in parsed.entries() {
            let data: &[u8] = if entry.name == target_part {
                replaced = true;
                replacement
            } else {
                &entry.data
            };
            let crc32 = crc32fast::hash(data);
            let comp: Vec<u8> = if entry.method == 0 {
                data.to_vec()
            } else {
                let mut enc = DeflateEncoder::new(Vec::new(), Compression::default());
                enc.write_all(data).map_err(|err| err.to_string())?;
                enc.finish().map_err(|err| err.to_string())?
            };
            let local_off = u32::try_from(out.len()).map_err(|err| err.to_string())?;
            let name_bytes = entry.name.as_bytes();
            let name_len = u16::try_from(name_bytes.len()).map_err(|err| err.to_string())?;
            let comp_size = u32::try_from(comp.len()).map_err(|err| err.to_string())?;
            let uncomp_size = u32::try_from(data.len()).map_err(|err| err.to_string())?;

            out.extend_from_slice(&0x0403_4B50_u32.to_le_bytes());
            out.extend_from_slice(&20_u16.to_le_bytes());
            out.extend_from_slice(&entry.flags.to_le_bytes());
            out.extend_from_slice(&entry.method.to_le_bytes());
            out.extend_from_slice(&entry.dos_time.to_le_bytes());
            out.extend_from_slice(&entry.dos_date.to_le_bytes());
            out.extend_from_slice(&crc32.to_le_bytes());
            out.extend_from_slice(&comp_size.to_le_bytes());
            out.extend_from_slice(&uncomp_size.to_le_bytes());
            out.extend_from_slice(&name_len.to_le_bytes());
            out.extend_from_slice(&0_u16.to_le_bytes());
            out.extend_from_slice(name_bytes);
            out.extend_from_slice(&comp);

            recs.push(CdRec {
                name: name_bytes.to_vec(),
                flags: entry.flags,
                method: entry.method,
                dos_time: entry.dos_time,
                dos_date: entry.dos_date,
                crc32,
                comp_size,
                uncomp_size,
                external_attr: entry.external_attr,
                local_off,
            });
        }
        if !replaced {
            return Err(format!(
                "target part `{target_part}` not found in base PPTX"
            ));
        }

        let cd_off = u32::try_from(out.len()).map_err(|err| err.to_string())?;
        for r in &recs {
            let name_len = u16::try_from(r.name.len()).map_err(|err| err.to_string())?;
            out.extend_from_slice(&0x0201_4B50_u32.to_le_bytes());
            out.extend_from_slice(&((3_u16 << 8) | 20_u16).to_le_bytes());
            out.extend_from_slice(&20_u16.to_le_bytes());
            out.extend_from_slice(&r.flags.to_le_bytes());
            out.extend_from_slice(&r.method.to_le_bytes());
            out.extend_from_slice(&r.dos_time.to_le_bytes());
            out.extend_from_slice(&r.dos_date.to_le_bytes());
            out.extend_from_slice(&r.crc32.to_le_bytes());
            out.extend_from_slice(&r.comp_size.to_le_bytes());
            out.extend_from_slice(&r.uncomp_size.to_le_bytes());
            out.extend_from_slice(&name_len.to_le_bytes());
            out.extend_from_slice(&0_u16.to_le_bytes());
            out.extend_from_slice(&0_u16.to_le_bytes());
            out.extend_from_slice(&0_u16.to_le_bytes());
            out.extend_from_slice(&0_u16.to_le_bytes());
            out.extend_from_slice(&r.external_attr.to_le_bytes());
            out.extend_from_slice(&r.local_off.to_le_bytes());
            out.extend_from_slice(&r.name);
        }
        let cd_size = u32::try_from(out.len()).map_err(|err| err.to_string())? - cd_off;
        let total = u16::try_from(recs.len()).map_err(|err| err.to_string())?;
        out.extend_from_slice(&0x0605_4B50_u32.to_le_bytes());
        out.extend_from_slice(&0_u16.to_le_bytes());
        out.extend_from_slice(&0_u16.to_le_bytes());
        out.extend_from_slice(&total.to_le_bytes());
        out.extend_from_slice(&total.to_le_bytes());
        out.extend_from_slice(&cd_size.to_le_bytes());
        out.extend_from_slice(&cd_off.to_le_bytes());
        out.extend_from_slice(&0_u16.to_le_bytes());
        Ok(out)
    }

    #[test]
    fn inc4_scenario_6_inspector_rejects_group_custgeom_path_pt_and_flip_mutations() {
        let fonts = default_latin_fonts();
        let images = ImageAssets::new();

        // Emit a real chart with `<p:grpSp>`, `<a:custGeom>` (line path + diamond marker),
        // and `<p:cxnSp>` connectors so we can mutate real emitted slide XML.
        let spec = json!({
            "defaultPageSize": { "width": 960.0, "height": 540.0 },
            "themes": chart_themes(json!(["Instrument Sans"])),
            "defaultTheme": "light",
            "pages": [{
                "type": "page",
                "root": {
                    "type": "box",
                    "width": 500.0,
                    "height": 300.0,
                    "align": "stretch",
                    "valign": "stretch",
                    "child": {
                        "type": "chart",
                        "spec": {
                            "type": "multiScenarioLines",
                            "categories": ["Q1", "Q2", "Q3"],
                            "series": [
                                { "name": "Base", "values": [10.0, 25.0, 40.0], "marker": "diamond" }
                            ],
                            "legendLoc": "none"
                        }
                    }
                }
            }]
        });

        let doc = compile_ok(&spec, &fonts, &images);
        let (base_bytes, parsed) = emit_and_parse(&doc, &PptxOptions::default());
        let slide_xml =
            String::from_utf8(parsed.entry("ppt/slides/slide1.xml").unwrap().data.clone()).unwrap();

        // Sanity: base slide contains `<p:grpSp>`, `<a:custGeom>`, `<a:path `, `<p:cxnSp>`, `<a:chExt `.
        assert!(slide_xml.contains("<p:grpSp>"));
        assert!(slide_xml.contains("<a:custGeom>"));
        assert!(slide_xml.contains("<a:path "));
        assert!(slide_xml.contains("<p:cxnSp>"));

        let grp = parsed.slide_groups(1).unwrap()[0];
        // Verify connector flips parse cleanly on real emitted chart connectors.
        for cxn in grp.descendants_named("p:cxnSp") {
            let _ = cxn.sp_pr_xfrm_flips().unwrap();
        }
        let g = grp.grp_sp_xfrm().unwrap();
        let ch_ext_orig = format!(r#"<a:chExt cx="{}" cy="{}"/>"#, g.ch_cx, g.ch_cy);
        let ext_orig = format!(r#"<a:ext cx="{}" cy="{}"/>"#, g.cx, g.cy);
        assert!(slide_xml.contains(&ch_ext_orig));

        let first_path = grp.descendants_named("a:path")[0];
        let pw: i64 = first_path.attr("w").unwrap().parse().unwrap();
        let ph: i64 = first_path.attr("h").unwrap().parse().unwrap();
        let path_wh_orig = format!(r#"<a:path w="{pw}" h="{ph}""#);
        assert!(slide_xml.contains(&path_wh_orig));

        let first_move_pt = first_path.child("a:moveTo").unwrap().child("a:pt").unwrap();
        let mx = first_move_pt.attr("x").unwrap();
        let my = first_move_pt.attr("y").unwrap();
        let move_to_orig = format!(r#"<a:moveTo><a:pt x="{mx}" y="{my}"/></a:moveTo>"#);
        assert!(slide_xml.contains(&move_to_orig));

        // Locate `<p:cxnSp>`'s `<a:xfrm>` to test invalid `flipH`/`flipV`.
        let cxn_pos = slide_xml.find("<p:cxnSp>").unwrap();
        let cxn_xfrm_rel = slide_xml[cxn_pos..].find("<a:xfrm").unwrap();
        let cxn_xfrm_idx = cxn_pos + cxn_xfrm_rel;
        let mutate_cxn_xfrm = |attr: &str| -> String {
            let mut s = slide_xml.clone();
            s.insert_str(cxn_xfrm_idx + "<a:xfrm".len(), attr);
            s
        };

        let mutations: Vec<(&str, String, &str)> = vec![
            (
                "chExt cx=0",
                slide_xml.replacen(&ch_ext_orig, &format!(r#"<a:chExt cx="0" cy="{}"/>"#, g.ch_cy), 1),
                "a:chExt cx=0",
            ),
            (
                "chExt cy=0",
                slide_xml.replacen(&ch_ext_orig, &format!(r#"<a:chExt cx="{}" cy="0"/>"#, g.ch_cx), 1),
                "a:chExt cy=0",
            ),
            (
                "grp ext cx=0",
                slide_xml.replacen(
                    &format!("{ext_orig}<a:chOff"),
                    &format!(r#"<a:ext cx="0" cy="{}"/><a:chOff"#, g.cy),
                    1,
                ),
                "a:ext cx=0",
            ),
            (
                "custGeom XSD order (gdLst before avLst)",
                slide_xml.replacen("<a:avLst/><a:gdLst/>", "<a:gdLst/><a:avLst/>", 1),
                "XSD child order violation",
            ),
            (
                "custGeom XSD order (pathLst before rect)",
                slide_xml.replacen(
                    r#"<a:rect l="l" t="t" r="r" b="b"/><a:pathLst>"#,
                    r#"<a:pathLst></a:pathLst><a:rect l="l" t="t" r="r" b="b"/><a:pathLst>"#,
                    1,
                ),
                "XSD child order violation",
            ),
            (
                "path w=0",
                slide_xml.replacen(&path_wh_orig, &format!(r#"<a:path w="0" h="{ph}""#), 1),
                "a:path dimensions",
            ),
            (
                "path h=0",
                slide_xml.replacen(&path_wh_orig, &format!(r#"<a:path w="{pw}" h="0""#), 1),
                "a:path dimensions",
            ),
            (
                "moveTo wrong pt count (2)",
                slide_xml.replacen(
                    &move_to_orig,
                    &format!(r#"<a:moveTo><a:pt x="{mx}" y="{my}"/><a:pt x="0" y="0"/></a:moveTo>"#),
                    1,
                ),
                "expected 1 a:pt",
            ),
            (
                "quadBezTo wrong pt count (1)",
                slide_xml.replacen(
                    &move_to_orig,
                    &format!(r#"{move_to_orig}<a:quadBezTo><a:pt x="0" y="0"/></a:quadBezTo>"#),
                    1,
                ),
                "expected 2 a:pt",
            ),
            (
                "cubicBezTo wrong pt count (2)",
                slide_xml.replacen(
                    &move_to_orig,
                    &format!(
                        r#"{move_to_orig}<a:cubicBezTo><a:pt x="0" y="0"/><a:pt x="0" y="0"/></a:cubicBezTo>"#
                    ),
                    1,
                ),
                "expected 3 a:pt",
            ),
            (
                "pt x negative (-1)",
                slide_xml.replacen(
                    &move_to_orig,
                    &format!(r#"<a:moveTo><a:pt x="-1" y="{my}"/></a:moveTo>"#),
                    1,
                ),
                "outside path bounds",
            ),
            (
                "pt x exceeds w (w+1)",
                slide_xml.replacen(
                    &move_to_orig,
                    &format!(r#"<a:moveTo><a:pt x="{}" y="{my}"/></a:moveTo>"#, pw + 1),
                    1,
                ),
                "outside path bounds",
            ),
            (
                "pt y exceeds h (h+1)",
                slide_xml.replacen(
                    &move_to_orig,
                    &format!(r#"<a:moveTo><a:pt x="{mx}" y="{}"/></a:moveTo>"#, ph + 1),
                    1,
                ),
                "outside path bounds",
            ),
            (
                "invalid flipH value",
                mutate_cxn_xfrm(r#" flipH="yes""#),
                "invalid boolean `flipH",
            ),
            (
                "invalid flipV value",
                mutate_cxn_xfrm(r#" flipV="2""#),
                "invalid boolean `flipV",
            ),
            (
                "close command with unexpected child pt",
                slide_xml.replacen("<a:close/>", r#"<a:close><a:pt x="0" y="0"/></a:close>"#, 1),
                "expected 0 a:pt",
            ),
            (
                "grpSp missing nvGrpSpPr first",
                slide_xml.replacen("<p:grpSp><p:nvGrpSpPr>", "<p:grpSp><p:grpSpPr/><p:nvGrpSpPr>", 1),
                "p:grpSp must begin with p:nvGrpSpPr",
            ),
        ];

        for (label, mutated_xml, expected_substr) in mutations {
            assert_ne!(
                mutated_xml, slide_xml,
                "mutation `{label}` failed to modify slide1.xml"
            );
            let mutated_pptx = rebuild_pptx_with_replaced_part(
                &base_bytes,
                "ppt/slides/slide1.xml",
                mutated_xml.as_bytes(),
            )
            .unwrap();
            let err = ParsedPptx::parse_and_validate(&mutated_pptx)
                .expect_err(&format!("mutation `{label}` should have failed validation"));
            assert!(
                err.contains(expected_substr),
                "mutation `{label}` error `{err}` missing expected `{expected_substr}`"
            );
        }
    }

    #[test]
    fn metadata_empty_and_blank_fields_omit_core_props_elements() {
        let fonts = default_latin_fonts();
        let images = ImageAssets::new();

        for (label, metadata) in [
            (
                "empty strings",
                json!({
                    "title": "",
                    "author": "",
                    "subject": "",
                    "keywords": ["", ""]
                }),
            ),
            (
                "whitespace-only strings",
                json!({
                    "title": "   ",
                    "author": "   ",
                    "subject": "   ",
                    "keywords": ["   ", "\u{00A0}"]
                }),
            ),
        ] {
            let spec = json!({
                "metadata": metadata,
                "defaultPageSize": { "width": 960.0, "height": 540.0 },
                "themes": minimal_themes(),
                "defaultTheme": "light",
                "pages": [{
                    "type": "page",
                    "root": {
                        "type": "text",
                        "textStyle": "body",
                        "runs": [{ "type": "text", "text": "Clean" }]
                    }
                }]
            });
            let doc = compile_ok(&spec, &fonts, &images);
            let (_, parsed) = emit_and_parse(&doc, &PptxOptions::default());
            let core = parsed.xml("docProps/core.xml").unwrap();
            assert!(
                core.child("dc:title").is_none(),
                "{label}: expected no <dc:title>, got {:?}",
                core.child("dc:title")
            );
            assert!(
                core.child("dc:subject").is_none(),
                "{label}: expected no <dc:subject>, got {:?}",
                core.child("dc:subject")
            );
            assert!(
                core.child("dc:creator").is_none(),
                "{label}: expected no <dc:creator>, got {:?}",
                core.child("dc:creator")
            );
            assert!(
                core.child("cp:keywords").is_none(),
                "{label}: expected no <cp:keywords>, got {:?}",
                core.child("cp:keywords")
            );
        }

        // Non-blank padded metadata stays verbatim while blank keyword entries are dropped.
        let padded_spec = json!({
            "metadata": {
                "title": "  Q4 Board Deck  ",
                "author": " Finance Team ",
                "subject": " Review ",
                "keywords": ["  finance ", "   ", "", "board  "]
            },
            "defaultPageSize": { "width": 960.0, "height": 540.0 },
            "themes": minimal_themes(),
            "defaultTheme": "light",
            "pages": [{
                "type": "page",
                "root": {
                    "type": "text",
                    "textStyle": "body",
                    "runs": [{ "type": "text", "text": "Padded" }]
                }
            }]
        });
        let doc = compile_ok(&padded_spec, &fonts, &images);
        let (_, parsed) = emit_and_parse(&doc, &PptxOptions::default());
        let core = parsed.xml("docProps/core.xml").unwrap();
        assert_eq!(
            core.child("dc:title").unwrap().text_content(),
            "  Q4 Board Deck  "
        );
        assert_eq!(
            core.child("dc:creator").unwrap().text_content(),
            " Finance Team "
        );
        assert_eq!(core.child("dc:subject").unwrap().text_content(), " Review ");
        assert_eq!(
            core.child("cp:keywords").unwrap().text_content(),
            "  finance , board  "
        );
    }

    #[test]
    fn rule_arrowheads_pptx_straight_connector_head_tail_ends_opacity_zero_and_determinism() {
        let fonts = default_latin_fonts();
        let images = ImageAssets::new();

        // Slide 1: horizontal start-only, horizontal end-only dashed, horizontal both dotted,
        //          vertical both (weight 3.0 -> cross 8.4pt), box.opacity=0.5 arrowed rule,
        //          zero-length arrowed rule (emits no shape), and plain arrowless rule.
        let spec = json!({
            "defaultPageSize": { "width": 960.0, "height": 540.0 },
            "themes": minimal_themes(),
            "defaultTheme": "light",
            "pages": [{
                "type": "page",
                "root": {
                    "type": "stack",
                    "align": "start",
                    "children": [
                        {
                            // 0: horizontal start-only, y=0..5.6, y_mid=2.8, w=100
                            "node": {
                                "type": "box",
                                "width": 100.0,
                                "child": {
                                    "type": "rule",
                                    "direction": "horizontal",
                                    "weight": 1.5,
                                    "color": "ink",
                                    "startArrow": "triangle"
                                }
                            }
                        },
                        {
                            // 1: horizontal end-only dashed, y=5.6..11.2, y_mid=8.4, w=100
                            "node": {
                                "type": "box",
                                "width": 100.0,
                                "child": {
                                    "type": "rule",
                                    "direction": "horizontal",
                                    "weight": 1.5,
                                    "color": "accent",
                                    "style": "dashed",
                                    "endArrow": "triangle"
                                }
                            }
                        },
                        {
                            // 2: horizontal both dotted, y=11.2..16.8, y_mid=14.0, w=80
                            "node": {
                                "type": "box",
                                "width": 80.0,
                                "child": {
                                    "type": "rule",
                                    "direction": "horizontal",
                                    "weight": 2.0,
                                    "color": "ink",
                                    "style": "dotted",
                                    "startArrow": "triangle",
                                    "endArrow": "triangle"
                                }
                            }
                        },
                        {
                            // 3: vertical both (weight 3.0 -> w=8.4, x_mid=4.2), y=16.8..76.8, h=60
                            "node": {
                                "type": "box",
                                "height": 60.0,
                                "child": {
                                    "type": "rule",
                                    "direction": "vertical",
                                    "weight": 3.0,
                                    "color": "ink",
                                    "startArrow": "triangle",
                                    "endArrow": "triangle"
                                }
                            }
                        },
                        {
                            // 4: box.opacity=0.5 arrowed rule, y=76.8..82.4, y_mid=79.6, w=100
                            "node": {
                                "type": "box",
                                "width": 100.0,
                                "opacity": 0.5,
                                "child": {
                                    "type": "rule",
                                    "direction": "horizontal",
                                    "weight": 1.5,
                                    "color": "accent",
                                    "endArrow": "triangle"
                                }
                            }
                        },
                        {
                            // zero-length arrowed rule -> emits NO shape
                            "node": {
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
                            // 5: plain arrowless rule -> stays on prst="line" with no headEnd/tailEnd
                            "node": {
                                "type": "box",
                                "width": 100.0,
                                "child": {
                                    "type": "rule",
                                    "direction": "horizontal",
                                    "weight": 1.5,
                                    "color": "ink"
                                }
                            }
                        }
                    ]
                }
            }]
        });

        let doc_a = compile_ok(&spec, &fonts, &images);
        let (bytes_a, parsed) = emit_and_parse(&doc_a, &PptxOptions::default());
        let doc_b = compile_ok(&spec, &fonts, &images);
        let bytes_b = doc_b.emit_pptx(&PptxOptions::default()).unwrap();
        assert_eq!(
            bytes_a, bytes_b,
            "PPTX arrowed rule emission must be deterministic"
        );

        let shapes = parsed.slide_shapes(1).unwrap();
        // 6 connectors emitted (zero-length arrowed rule omitted!).
        assert_eq!(
            shapes.len(),
            6,
            "expected 6 connector shapes (zero-length arrowed rule omitted), got {}",
            shapes.len()
        );
        for shape in &shapes {
            assert_eq!(shape.name, "p:cxnSp");
        }

        struct InspectedCxn<'a> {
            prst: &'a str,
            xfrm: (i64, i64, i64, i64),
            ln: &'a XmlElement,
            ln_children: Vec<&'a str>,
            dash: &'a str,
            head_end: Option<&'a XmlElement>,
            tail_end: Option<&'a XmlElement>,
        }

        fn inspect_cxn(el: &XmlElement) -> InspectedCxn<'_> {
            let sp_pr = el.child("p:spPr").unwrap();
            let prst = sp_pr.child("a:prstGeom").unwrap().attr("prst").unwrap();
            let xfrm = el.sp_pr_xfrm().unwrap();
            let ln = sp_pr.child("a:ln").unwrap();
            let ln_children: Vec<&str> = ln
                .child_elements()
                .into_iter()
                .map(|c| c.name.as_str())
                .collect();
            let dash = ln.child("a:prstDash").unwrap().attr("val").unwrap();
            let head_end = ln.child("a:headEnd");
            let tail_end = ln.child("a:tailEnd");
            InspectedCxn {
                prst,
                xfrm,
                ln,
                ln_children,
                dash,
                head_end,
                tail_end,
            }
        }

        // 0: horizontal start-only -> straightConnector1, y_mid = 2.8pt = 35560 EMU
        let c0 = inspect_cxn(shapes[0]);
        assert_eq!(c0.prst, "straightConnector1");
        assert_eq!(c0.xfrm, (0, 35_560, 1_270_000, 0));
        assert_eq!(
            c0.ln_children,
            vec!["a:solidFill", "a:prstDash", "a:headEnd"]
        );
        assert_eq!(c0.dash, "solid");
        let h0 = c0.head_end.unwrap();
        assert_eq!(h0.attr("type"), Some("triangle"));
        assert_eq!(h0.attr("w"), Some("med"));
        assert_eq!(h0.attr("len"), Some("med"));
        assert!(c0.tail_end.is_none());

        // 1: horizontal end-only dashed -> straightConnector1, y_mid = 8.4pt = 106680 EMU
        let c1 = inspect_cxn(shapes[1]);
        assert_eq!(c1.prst, "straightConnector1");
        assert_eq!(c1.xfrm, (0, 106_680, 1_270_000, 0));
        assert_eq!(
            c1.ln_children,
            vec!["a:solidFill", "a:prstDash", "a:tailEnd"]
        );
        assert_eq!(c1.dash, "dash");
        assert!(c1.head_end.is_none());
        let t1 = c1.tail_end.unwrap();
        assert_eq!(t1.attr("type"), Some("triangle"));
        assert_eq!(t1.attr("w"), Some("med"));
        assert_eq!(t1.attr("len"), Some("med"));

        // 2: horizontal both dotted -> straightConnector1, y_mid = 14.0pt = 177800 EMU
        let c2 = inspect_cxn(shapes[2]);
        assert_eq!(c2.prst, "straightConnector1");
        assert_eq!(c2.xfrm, (0, 177_800, 1_016_000, 0));
        assert_eq!(
            c2.ln_children,
            vec!["a:solidFill", "a:prstDash", "a:headEnd", "a:tailEnd"]
        );
        assert_eq!(c2.dash, "sysDot");
        for end_el in [c2.head_end.unwrap(), c2.tail_end.unwrap()] {
            assert_eq!(end_el.attr("type"), Some("triangle"));
            assert_eq!(end_el.attr("w"), Some("med"));
            assert_eq!(end_el.attr("len"), Some("med"));
        }

        // 3: vertical both (weight 3.0 -> cross 8.4pt, x_mid = 4.2pt = 53340 EMU, y = 16.8pt = 213360 EMU)
        let c3 = inspect_cxn(shapes[3]);
        assert_eq!(c3.prst, "straightConnector1");
        assert_eq!(c3.xfrm, (53_340, 213_360, 0, 762_000));
        assert_eq!(c3.ln.attr("w"), Some("38100"));
        assert_eq!(
            c3.ln_children,
            vec!["a:solidFill", "a:prstDash", "a:headEnd", "a:tailEnd"]
        );
        assert_eq!(c3.dash, "solid");
        assert_eq!(c3.head_end.unwrap().attr("type"), Some("triangle"));
        assert_eq!(c3.tail_end.unwrap().attr("type"), Some("triangle"));

        // 4: box.opacity = 0.5 -> alpha 50000 inside solidFill/srgbClr
        let c4 = inspect_cxn(shapes[4]);
        assert_eq!(c4.prst, "straightConnector1");
        assert_eq!(
            c4.ln_children,
            vec!["a:solidFill", "a:prstDash", "a:tailEnd"]
        );
        let alpha4 = c4
            .ln
            .child("a:solidFill")
            .unwrap()
            .child("a:srgbClr")
            .unwrap()
            .child("a:alpha")
            .unwrap();
        assert_eq!(alpha4.attr("val"), Some("50000"));
        assert!(c4.head_end.is_none());
        assert_eq!(c4.tail_end.unwrap().attr("type"), Some("triangle"));

        // 5: arrowless rule stays on prst="line" with no headEnd/tailEnd
        let c5 = inspect_cxn(shapes[5]);
        assert_eq!(c5.prst, "line");
        assert_eq!(c5.ln_children, vec!["a:solidFill", "a:prstDash"]);
        assert_eq!(c5.dash, "solid");
        assert!(c5.head_end.is_none());
        assert!(c5.tail_end.is_none());

        // Omitted vs explicit `"none"` arrowless rules produce bit-for-bit identical PPTX bytes.
        let plain_omitted = json!({
            "defaultPageSize": { "width": 960.0, "height": 540.0 },
            "themes": minimal_themes(),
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
            "defaultPageSize": { "width": 960.0, "height": 540.0 },
            "themes": minimal_themes(),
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
        let plain_bytes_a = compile_ok(&plain_omitted, &fonts, &images)
            .emit_pptx(&PptxOptions::default())
            .unwrap();
        let plain_bytes_b = compile_ok(&plain_explicit_none, &fonts, &images)
            .emit_pptx(&PptxOptions::default())
            .unwrap();
        assert_eq!(
            plain_bytes_a, plain_bytes_b,
            "omitted and explicit-none arrowless rules must emit byte-identical PPTX bytes"
        );
    }

    #[test]
    fn scenario_8_diagram_unglued_pptx_all_8_directions_multi_segment_custgeom_z_order_and_zero_skip()
     {
        let fonts = default_latin_fonts();
        let images = ImageAssets::new();

        // 3x3 grid of anchored 40x40 boxes centered on `c` at (200, 140), surrounded by 8 boxes at
        // E/W/S/N/SE/SW/NE/NW offsets, plus an abutting box `abut` for zero-length edge testing.
        // Center box `c`: x=200..240, y=140..180 (right=240, left=200, top=140, bottom=180, mid=(220,160))
        // `e`:  (300, 140) -> c.right (240,160) -> e.left (300,160): E  (dx=+60, dy=0)  flipH=0 flipV=0
        // `w`:  (100, 140) -> c.left  (200,160) -> w.right(140,160): W  (dx=-60, dy=0)  flipH=1 flipV=0
        // `s`:  (200, 240) -> c.bottom(220,180) -> s.top  (220,240): S  (dx=0, dy=+60)  flipH=0 flipV=0
        // `n`:  (200,  40) -> c.top   (220,140) -> n.bottom(220,80): N  (dx=0, dy=-60)  flipH=0 flipV=1
        // `se`: (300, 240) -> c.right (240,160) -> se.top (320,240): SE (dx=+80, dy=+80) flipH=0 flipV=0
        // `sw`: (100, 240) -> c.left  (200,160) -> sw.top (120,240): SW (dx=-80, dy=+80) flipH=1 flipV=0
        // `ne`: (300,  40) -> c.right (240,160) -> ne.bottom(320,80): NE (dx=+80, dy=-80) flipH=0 flipV=1
        // `nw`: (100,  40) -> c.left  (200,160) -> nw.bottom(120,80): NW (dx=-80, dy=-80) flipH=1 flipV=1
        // `abut`: (240, 140) -> c.right (240,160) -> abut.left (240,160): zero-length skipped!
        let make_box = |anchor: &str, left: f64, top: f64| -> Value {
            json!({
                "inset": { "top": top, "right": 0.0, "bottom": 0.0, "left": left },
                "node": {
                    "type": "box",
                    "anchor": anchor,
                    "width": 40.0,
                    "height": 40.0,
                    "fill": { "type": "solid", "color": "surface" }
                }
            })
        };

        let connectors = vec![
            // 0: E
            json!({ "type": "edge", "from": { "anchor": "c", "side": "right" }, "to": { "anchor": "e", "side": "left" }, "stroke": { "weight": 1.5, "color": "ink" }, "endArrow": "triangle" }),
            // 1: W
            json!({ "type": "edge", "from": { "anchor": "c", "side": "left" }, "to": { "anchor": "w", "side": "right" }, "stroke": { "weight": 1.5, "color": "ink" }, "endArrow": "triangle" }),
            // 2: S
            json!({ "type": "edge", "from": { "anchor": "c", "side": "bottom" }, "to": { "anchor": "s", "side": "top" }, "stroke": { "weight": 1.5, "color": "ink" }, "endArrow": "triangle" }),
            // 3: N
            json!({ "type": "edge", "from": { "anchor": "c", "side": "top" }, "to": { "anchor": "n", "side": "bottom" }, "stroke": { "weight": 1.5, "color": "ink" }, "endArrow": "triangle" }),
            // 4: SE (double-headed)
            json!({ "type": "edge", "from": { "anchor": "c", "side": "right" }, "to": { "anchor": "se", "side": "top" }, "stroke": { "weight": 1.5, "color": "ink" }, "startArrow": "triangle", "endArrow": "triangle" }),
            // 5: SW
            json!({ "type": "edge", "from": { "anchor": "c", "side": "left" }, "to": { "anchor": "sw", "side": "top" }, "stroke": { "weight": 1.5, "color": "ink" }, "endArrow": "triangle" }),
            // 6: NE
            json!({ "type": "edge", "from": { "anchor": "c", "side": "right" }, "to": { "anchor": "ne", "side": "bottom" }, "stroke": { "weight": 1.5, "color": "ink" }, "endArrow": "triangle" }),
            // 7: NW
            json!({ "type": "edge", "from": { "anchor": "c", "side": "left" }, "to": { "anchor": "nw", "side": "bottom" }, "stroke": { "weight": 1.5, "color": "ink" }, "endArrow": "triangle" }),
            // 8: Flat-collapsed opposite elbow (`c.right` -> `e.left`, same y) -> emits 1-segment `<p:cxnSp>`!
            json!({ "type": "edge", "from": { "anchor": "c", "side": "right" }, "to": { "anchor": "e", "side": "left" }, "route": { "type": "elbow" }, "stroke": { "weight": 1.0, "color": "ink" } }),
            // 9: Multi-segment perpendicular elbow (`c.right` -> `se.top`), dashed, both arrows -> `<p:sp>` `<a:custGeom>`.
            json!({
                "type": "edge",
                "from": { "anchor": "c", "side": "right" },
                "to": { "anchor": "se", "side": "top" },
                "route": { "type": "elbow" },
                "stroke": { "weight": 1.5, "color": "ink", "style": "dashed" },
                "startArrow": "triangle",
                "endArrow": "triangle",
                "labels": [{
                    "node": {
                        "type": "box",
                        "padding": { "top": 2.0, "right": 6.0, "bottom": 2.0, "left": 6.0 },
                        "fill": { "type": "solid", "color": "surface" },
                        "radius": 4.0,
                        "child": {
                            "type": "text",
                            "textStyle": "body",
                            "runs": [{ "type": "text", "text": "ELBOW-PILL" }]
                        }
                    }
                }]
            }),
            // 10: Multi-segment corridor (`n.top` -> `ne.top`, clearance 15), dotted, endArrow -> `<p:sp>` `<a:custGeom>`.
            json!({
                "type": "edge",
                "from": { "anchor": "n", "side": "top" },
                "to": { "anchor": "ne", "side": "top" },
                "route": { "type": "corridor", "clearance": 15.0 },
                "stroke": { "weight": 2.0, "color": "ink", "style": "dotted" },
                "endArrow": "triangle"
            }),
            // 11: Zero-length collapsed straight edge (`c.right` -> `abut.left`) -> skipped cleanly without consuming shape ID!
            json!({
                "type": "edge",
                "from": { "anchor": "c", "side": "right" },
                "to": { "anchor": "abut", "side": "left" },
                "stroke": { "weight": 1.5, "color": "ink" },
                "endArrow": "triangle"
            }),
        ];

        let spec = json!({
            "defaultPageSize": { "width": 500.0, "height": 340.0 },
            "themes": minimal_themes(),
            "defaultTheme": "light",
            "pages": [{
                "type": "page",
                "root": {
                    "type": "diagram",
                    "child": {
                        "type": "box",
                        "width": 500.0,
                        "height": 340.0,
                        "child": {
                            "type": "layer",
                            "children": [
                                make_box("c", 200.0, 140.0),
                                make_box("e", 300.0, 140.0),
                                make_box("w", 100.0, 140.0),
                                make_box("s", 200.0, 240.0),
                                make_box("n", 200.0, 40.0),
                                make_box("se", 300.0, 240.0),
                                make_box("sw", 100.0, 240.0),
                                make_box("ne", 300.0, 40.0),
                                make_box("nw", 100.0, 40.0),
                                {
                                    "inset": { "top": 140.0, "right": 0.0, "bottom": 0.0, "left": 240.0 },
                                    "node": { "type": "box", "anchor": "abut", "width": 10.0, "height": 40.0 }
                                }
                            ]
                        }
                    },
                    "connectors": connectors
                }
            }]
        });

        let doc = compile_ok(&spec, &fonts, &images);
        let (bytes_a, parsed) = emit_and_parse(&doc, &PptxOptions::default());
        let bytes_b = doc.emit_pptx(&PptxOptions::default()).unwrap();
        assert_eq!(bytes_a, bytes_b, "diagram PPTX bytes must be deterministic");

        let sld = parsed.slide(1).unwrap();
        // Hard OOXML invariants: ZERO <a:stCxn>, ZERO <a:endCxn>, ZERO <a:custGeom> inside <p:cxnSp>.
        assert!(sld.descendants_named("a:stCxn").is_empty());
        assert!(sld.descendants_named("a:endCxn").is_empty());
        for cxn in sld.descendants_named("p:cxnSp") {
            assert!(
                cxn.descendants_named("a:custGeom").is_empty(),
                "p:cxnSp must never contain a:custGeom"
            );
        }

        // Slide shapes z-order:
        // [0..9): 9 painted child boxes (`c`, `e`, `w`, `s`, `n`, `se`, `sw`, `ne`, `nw`; `abut` is unpainted so omitted)
        // [9..18): 9 one-segment `<p:cxnSp>` connectors (8 compass directions + flat-collapsed elbow)
        // [18..20): 2 multi-segment `<p:sp>` `<a:custGeom>` connectors (elbow + corridor)
        // [20]: 1 merged `box -> text` pill label (`ELBOW-PILL`) AFTER all connectors!
        // (Zero-length connector 11 emitted NO shape and consumed NO shape ID!)
        let shapes = parsed.slide_shapes(1).unwrap();
        assert_eq!(
            shapes.len(),
            21,
            "expected 9 boxes + 9 cxnSp + 2 custGeom + 1 merged pill"
        );

        // Verify consecutive shape IDs (confirming skipped zero-length edge consumed NO shape ID):
        // shape[0] has id=2 .. shape[20] has id=22.
        let ids: Vec<u64> = shapes
            .iter()
            .map(|sh| {
                sh.descendants_named("p:cNvPr")[0]
                    .attr("id")
                    .unwrap()
                    .parse::<u64>()
                    .unwrap()
            })
            .collect();
        let expected_ids: Vec<u64> = (2..=22).collect();
        assert_eq!(
            ids, expected_ids,
            "skipped zero-length connector must not leave shape ID gap"
        );

        // Verify all 8 compass directions + flat-collapsed elbow on `<p:cxnSp prst="straightConnector1">`:
        let pt_emu = |pt: i64| pt * 12_700;
        type ExpectedCxn = (usize, (i64, i64, i64, i64), (bool, bool));
        let expected_cxns: [ExpectedCxn; 9] = [
            // E:  (240,160)->(300,160)
            (9, (pt_emu(240), pt_emu(160), pt_emu(60), 0), (false, false)),
            // W:  (200,160)->(140,160)
            (10, (pt_emu(140), pt_emu(160), pt_emu(60), 0), (true, false)),
            // S:  (220,180)->(220,240)
            (
                11,
                (pt_emu(220), pt_emu(180), 0, pt_emu(60)),
                (false, false),
            ),
            // N:  (220,140)->(220,80)
            (12, (pt_emu(220), pt_emu(80), 0, pt_emu(60)), (false, true)),
            // SE: (240,160)->(320,240)
            (
                13,
                (pt_emu(240), pt_emu(160), pt_emu(80), pt_emu(80)),
                (false, false),
            ),
            // SW: (200,160)->(120,240)
            (
                14,
                (pt_emu(120), pt_emu(160), pt_emu(80), pt_emu(80)),
                (true, false),
            ),
            // NE: (240,160)->(320,80)
            (
                15,
                (pt_emu(240), pt_emu(80), pt_emu(80), pt_emu(80)),
                (false, true),
            ),
            // NW: (200,160)->(120,80)
            (
                16,
                (pt_emu(120), pt_emu(80), pt_emu(80), pt_emu(80)),
                (true, true),
            ),
            // Flat-collapsed elbow E: (240,160)->(300,160)
            (
                17,
                (pt_emu(240), pt_emu(160), pt_emu(60), 0),
                (false, false),
            ),
        ];
        for (idx, expected_xfrm, expected_flips) in expected_cxns {
            let el = shapes[idx];
            assert_eq!(el.name, "p:cxnSp", "shape[{idx}] must be p:cxnSp");
            assert_eq!(
                el.sp_pr_xfrm().unwrap(),
                expected_xfrm,
                "xfrm mismatch on shape[{idx}]"
            );
            assert_eq!(
                el.sp_pr_xfrm_flips().unwrap(),
                expected_flips,
                "flipH/flipV mismatch on shape[{idx}]"
            );
            let prst = el
                .child("p:spPr")
                .unwrap()
                .child("a:prstGeom")
                .unwrap()
                .attr("prst");
            assert_eq!(prst, Some("straightConnector1"));
        }

        // Verify SE double-headed arrows on shape[13].
        let se_ln = shapes[13].child("p:spPr").unwrap().child("a:ln").unwrap();
        assert_eq!(
            se_ln.child("a:headEnd").unwrap().attr("type"),
            Some("triangle")
        );
        assert_eq!(
            se_ln.child("a:tailEnd").unwrap().attr("type"),
            Some("triangle")
        );

        // Verify multi-segment elbow on shape[18]: `<p:sp>` with `<a:custGeom>`, `<a:path fill="none">`,
        // `<a:noFill/>`, dashed `<a:ln>` with both headEnd & tailEnd, open polyline (no `<a:close>`).
        let elbow_sp = shapes[18];
        assert_eq!(elbow_sp.name, "p:sp");
        assert_eq!(
            elbow_sp.sp_pr_xfrm().unwrap(),
            (pt_emu(240), pt_emu(160), pt_emu(80), pt_emu(80))
        );
        let elbow_sp_pr = elbow_sp.child("p:spPr").unwrap();
        assert!(elbow_sp_pr.child("a:noFill").is_some());
        let elbow_path = elbow_sp_pr
            .child("a:custGeom")
            .unwrap()
            .child("a:pathLst")
            .unwrap()
            .child("a:path")
            .unwrap();
        assert_eq!(elbow_path.attr("fill"), Some("none"));
        assert!(elbow_path.children_named("a:close").is_empty());
        let elbow_cmds: Vec<&str> = elbow_path
            .child_elements()
            .iter()
            .map(|c| c.name.as_str())
            .collect();
        assert_eq!(elbow_cmds, vec!["a:moveTo", "a:lnTo", "a:lnTo"]);
        let elbow_ln = elbow_sp_pr.child("a:ln").unwrap();
        assert_eq!(
            elbow_ln.child("a:prstDash").unwrap().attr("val"),
            Some("dash")
        );
        assert_eq!(
            elbow_ln.child("a:headEnd").unwrap().attr("type"),
            Some("triangle")
        );
        assert_eq!(
            elbow_ln.child("a:tailEnd").unwrap().attr("type"),
            Some("triangle")
        );

        // Verify multi-segment corridor on shape[19]: `<p:sp>` with `<a:custGeom>`, dotted `<a:ln>`,
        // 4 points (moveTo + 3 lnTo), open path, tailEnd only.
        let corr_sp = shapes[19];
        assert_eq!(corr_sp.name, "p:sp");
        assert_eq!(
            corr_sp.sp_pr_xfrm().unwrap(),
            (pt_emu(220), pt_emu(25), pt_emu(100), pt_emu(15))
        );
        let corr_sp_pr = corr_sp.child("p:spPr").unwrap();
        assert!(corr_sp_pr.child("a:noFill").is_some());
        let corr_path = corr_sp_pr
            .child("a:custGeom")
            .unwrap()
            .child("a:pathLst")
            .unwrap()
            .child("a:path")
            .unwrap();
        assert_eq!(corr_path.attr("fill"), Some("none"));
        let corr_cmds: Vec<&str> = corr_path
            .child_elements()
            .iter()
            .map(|c| c.name.as_str())
            .collect();
        assert_eq!(corr_cmds, vec!["a:moveTo", "a:lnTo", "a:lnTo", "a:lnTo"]);
        let corr_ln = corr_sp_pr.child("a:ln").unwrap();
        assert_eq!(
            corr_ln.child("a:prstDash").unwrap().attr("val"),
            Some("sysDot")
        );
        assert!(corr_ln.child("a:headEnd").is_none());
        assert_eq!(
            corr_ln.child("a:tailEnd").unwrap().attr("type"),
            Some("triangle")
        );

        // Verify label pill shape[20] emitted AFTER all connectors with `box -> text` merge intact!
        let pill_sp = shapes[20];
        assert_eq!(pill_sp.name, "p:sp");
        assert_eq!(
            pill_sp
                .child("p:spPr")
                .unwrap()
                .child("a:prstGeom")
                .unwrap()
                .attr("prst"),
            Some("roundRect")
        );
        assert_eq!(
            pill_sp.child("p:txBody").unwrap().text_content(),
            "ELBOW-PILL"
        );
    }

    #[test]
    fn scenario_6_and_8_diagram_opacity_inheritance_and_sub_emu_dedup_pptx() {
        let fonts = default_latin_fonts();
        let images = ImageAssets::new();

        // Slide 1: `box({ opacity: 0.5 })` wrapping a `diagram` with a 1-segment straight connector,
        // a multi-segment elbow connector, and a merged `box -> text` pill label.
        // Slide 2: perpendicular elbow whose vertical leg is `2e-5 pt` (~0.25 EMU -> quantizes to 0 EMU
        // while staying above Pass 3's 1e-6 pt collapse threshold), verifying post-EMU dedup collapses it
        // cleanly into a 1-segment `<p:cxnSp prst="straightConnector1">` with zero duplicate vertices.
        let spec = json!({
            "defaultPageSize": { "width": 400.0, "height": 260.0 },
            "themes": minimal_themes(),
            "defaultTheme": "light",
            "pages": [
                {
                    "type": "page",
                    "root": {
                        "type": "box",
                        "width": 400.0,
                        "height": 260.0,
                        "opacity": 0.5,
                        "child": {
                            "type": "diagram",
                            "child": {
                                "type": "layer",
                                "children": [
                                    {
                                        "inset": { "top": 20.0, "right": 0.0, "bottom": 0.0, "left": 20.0 },
                                        "node": {
                                            "type": "box",
                                            "anchor": "a",
                                            "width": 60.0,
                                            "height": 40.0,
                                            "fill": { "type": "solid", "color": "surface" }
                                        }
                                    },
                                    {
                                        "inset": { "top": 20.0, "right": 0.0, "bottom": 0.0, "left": 180.0 },
                                        "node": {
                                            "type": "box",
                                            "anchor": "b",
                                            "width": 60.0,
                                            "height": 40.0,
                                            "fill": { "type": "solid", "color": "surface" }
                                        }
                                    },
                                    {
                                        "inset": { "top": 120.0, "right": 0.0, "bottom": 0.0, "left": 180.0 },
                                        "node": {
                                            "type": "box",
                                            "anchor": "c",
                                            "width": 60.0,
                                            "height": 40.0,
                                            "fill": { "type": "solid", "color": "surface" }
                                        }
                                    }
                                ]
                            },
                            "connectors": [
                                {
                                    "type": "edge",
                                    "from": { "anchor": "a", "side": "right" },
                                    "to": { "anchor": "b", "side": "left" },
                                    "stroke": { "weight": 1.5, "color": "ink" },
                                    "endArrow": "triangle",
                                    "labels": [{
                                        "node": {
                                            "type": "box",
                                            "padding": { "top": 2.0, "right": 4.0, "bottom": 2.0, "left": 4.0 },
                                            "fill": { "type": "solid", "color": "surface" },
                                            "child": {
                                                "type": "text",
                                                "textStyle": "body",
                                                "runs": [{ "type": "text", "text": "HALF" }]
                                            }
                                        }
                                    }]
                                },
                                {
                                    "type": "edge",
                                    "from": { "anchor": "a", "side": "bottom" },
                                    "to": { "anchor": "c", "side": "left" },
                                    "route": { "type": "elbow" },
                                    "stroke": { "weight": 1.5, "color": "ink" },
                                    "endArrow": "triangle"
                                }
                            ]
                        }
                    }
                },
                {
                    "type": "page",
                    "root": {
                        "type": "diagram",
                        "child": {
                            "type": "box",
                            "width": 400.0,
                            "height": 260.0,
                            "child": {
                                "type": "layer",
                                "children": [
                                    {
                                        "inset": { "top": 20.0, "right": 0.0, "bottom": 0.0, "left": 20.0 },
                                        "node": { "type": "box", "anchor": "s1", "width": 40.0, "height": 40.0 }
                                    },
                                    {
                                        "inset": { "top": 40.00002, "right": 0.0, "bottom": 0.0, "left": 100.0 },
                                        "node": { "type": "box", "anchor": "s2", "width": 40.0, "height": 40.0 }
                                    }
                                ]
                            }
                        },
                        "connectors": [{
                            "type": "edge",
                            "from": { "anchor": "s1", "side": "right" },
                            "to": { "anchor": "s2", "side": "top" },
                            "route": { "type": "elbow" },
                            "stroke": { "weight": 1.5, "color": "ink" },
                            "endArrow": "triangle"
                        }]
                    }
                }
            ]
        });

        let doc = compile_ok(&spec, &fonts, &images);
        let (bytes_a, parsed) = emit_and_parse(&doc, &PptxOptions::default());
        let bytes_b = doc.emit_pptx(&PptxOptions::default()).unwrap();
        assert_eq!(bytes_a, bytes_b);

        // Slide 1: 3 child boxes + 1 straight cxnSp + 1 elbow custGeom sp + 1 merged pill label sp.
        let s1 = parsed.slide_shapes(1).unwrap();
        assert_eq!(s1.len(), 6);

        let straight_cxn = s1[3];
        assert_eq!(straight_cxn.name, "p:cxnSp");
        assert_eq!(
            straight_cxn
                .child("p:spPr")
                .unwrap()
                .child("a:ln")
                .unwrap()
                .child("a:solidFill")
                .unwrap()
                .child("a:srgbClr")
                .unwrap()
                .child("a:alpha")
                .unwrap()
                .attr("val"),
            Some("50000"),
            "1-segment connector line must inherit opacity 0.5"
        );

        let elbow_sp = s1[4];
        assert_eq!(elbow_sp.name, "p:sp");
        assert_eq!(
            elbow_sp
                .child("p:spPr")
                .unwrap()
                .child("a:ln")
                .unwrap()
                .child("a:solidFill")
                .unwrap()
                .child("a:srgbClr")
                .unwrap()
                .child("a:alpha")
                .unwrap()
                .attr("val"),
            Some("50000"),
            "multi-segment connector line must inherit opacity 0.5"
        );

        let label_pill = s1[5];
        assert_eq!(label_pill.name, "p:sp");
        assert_eq!(label_pill.child("p:txBody").unwrap().text_content(), "HALF");
        assert_eq!(
            label_pill
                .child("p:spPr")
                .unwrap()
                .child("a:solidFill")
                .unwrap()
                .child("a:srgbClr")
                .unwrap()
                .child("a:alpha")
                .unwrap()
                .attr("val"),
            Some("50000"),
            "connector label fill must inherit opacity 0.5"
        );
        let run_alpha = label_pill.descendants_named("a:rPr")[0]
            .child("a:solidFill")
            .unwrap()
            .child("a:srgbClr")
            .unwrap()
            .child("a:alpha")
            .unwrap()
            .attr("val");
        assert_eq!(
            run_alpha,
            Some("50000"),
            "connector label text run must inherit opacity 0.5"
        );

        // Slide 2: sub-EMU vertical leg (`2e-5 pt`) deduplicates in EMU space into a single `<p:cxnSp>`
        // (`straightConnector1`) from (60, 40) to (120, 40) with zero `<a:custGeom>` emitted.
        let s2 = parsed.slide_shapes(2).unwrap();
        assert_eq!(
            s2.len(),
            1,
            "expected only the deduplicated straight connector"
        );
        assert!(
            parsed
                .slide(2)
                .unwrap()
                .descendants_named("a:custGeom")
                .is_empty()
        );
        let dedup_cxn = s2[0];
        assert_eq!(dedup_cxn.name, "p:cxnSp");
        assert_eq!(
            dedup_cxn
                .child("p:spPr")
                .unwrap()
                .child("a:prstGeom")
                .unwrap()
                .attr("prst"),
            Some("straightConnector1")
        );
        assert_eq!(
            dedup_cxn.sp_pr_xfrm().unwrap(),
            (60 * 12_700, 40 * 12_700, 60 * 12_700, 0)
        );
        assert_eq!(dedup_cxn.sp_pr_xfrm_flips().unwrap(), (false, false));
    }

    #[test]
    fn regression_diagram_pptx_sub_emu_opposite_elbow_merges_collinear_into_straight_connector() {
        let fonts = default_latin_fonts();
        let images = ImageAssets::new();

        // Opposite-side elbow with explicit `at: 0.5` and a sub-EMU vertical offset (`2e-5 pt`,
        // surviving f32 quantization and COLLAPSE_EPS) produces 4 points whose EMU coordinates
        // deduplicate to 3 forward-collinear points -> must merge into a single `<p:cxnSp>`
        // (`straightConnector1`) rather than emitting a 1-EMU-tall `<a:custGeom>`.
        let spec = json!({
            "defaultPageSize": { "width": 300.0, "height": 160.0 },
            "themes": minimal_themes(),
            "defaultTheme": "light",
            "pages": [{
                "type": "page",
                "root": {
                    "type": "diagram",
                    "child": {
                        "type": "box",
                        "width": 300.0,
                        "height": 160.0,
                        "child": {
                            "type": "layer",
                            "children": [
                                {
                                    "inset": { "top": 20.0, "right": 0.0, "bottom": 0.0, "left": 20.0 },
                                    "node": { "type": "box", "anchor": "a", "width": 40.0, "height": 40.0 }
                                },
                                {
                                    "inset": { "top": 20.00002, "right": 0.0, "bottom": 0.0, "left": 120.0 },
                                    "node": { "type": "box", "anchor": "b", "width": 40.0, "height": 40.0 }
                                }
                            ]
                        }
                    },
                    "connectors": [{
                        "type": "edge",
                        "from": { "anchor": "a", "side": "right", "at": 0.5 },
                        "to": { "anchor": "b", "side": "left", "at": 0.5 },
                        "route": { "type": "elbow" },
                        "stroke": { "weight": 1.5, "color": "ink" },
                        "startArrow": "triangle",
                        "endArrow": "triangle"
                    }]
                }
            }]
        });

        let doc = compile_ok(&spec, &fonts, &images);
        let (_, parsed) = emit_and_parse(&doc, &PptxOptions::default());
        let shapes = parsed.slide_shapes(1).unwrap();
        assert_eq!(shapes.len(), 1);
        assert!(
            parsed
                .slide(1)
                .unwrap()
                .descendants_named("a:custGeom")
                .is_empty(),
            "collinear post-EMU opposite elbow must not emit a:custGeom"
        );
        let cxn = shapes[0];
        assert_eq!(cxn.name, "p:cxnSp");
        assert_eq!(
            cxn.child("p:spPr")
                .unwrap()
                .child("a:prstGeom")
                .unwrap()
                .attr("prst"),
            Some("straightConnector1")
        );
        assert_eq!(
            cxn.sp_pr_xfrm().unwrap(),
            (60 * 12_700, 40 * 12_700, 60 * 12_700, 0)
        );
        assert_eq!(cxn.sp_pr_xfrm_flips().unwrap(), (false, false));
    }

    #[test]
    fn bus_scenario_6_and_10_pptx_all_directions_flips_arrows_collapse_opacity_and_z_order() {
        let fonts = default_latin_fonts();
        let images = ImageAssets::new();
        let pt_emu = |pt: i64| pt * 12_700;

        let make_box = |anchor: &str, left: f64, top: f64, w: f64, h: f64| -> Value {
            json!({
                "inset": { "top": top, "right": 0.0, "bottom": 0.0, "left": left },
                "node": {
                    "type": "box",
                    "anchor": anchor,
                    "width": w,
                    "height": h,
                    "fill": { "type": "solid", "color": "surface" }
                }
            })
        };

        // Slide 1 (600x480): 1-to-3 buses in all 4 directions (Bottom off-center fan-out, Top fan-in dashed,
        // Right double-headed dotted, Left fan-out solid) + trunk & branch labels.
        // Painted child boxes = 16; connectors = 4 * (1 + 1 + 3) = 20 `<p:cxnSp>`; labels = 2 merged pills.
        // Slide 2 (600x480): Zero-length collapses (N=1 collinear = 2 cxnSp, Ratio(0.0) = 3 cxnSp,
        // Ratio(1.0) = 3 cxnSp [1 staggered drop collapsed], sub-EMU 2e-5pt trunk skipped cleanly!)
        // + opacity=0.5 bus verifying `<a:alpha val="50000"/>` on bus connectors and labels.
        let spec = json!({
            "defaultPageSize": { "width": 600.0, "height": 480.0 },
            "themes": minimal_themes(),
            "defaultTheme": "light",
            "pages": [
                {
                    "type": "page",
                    "root": {
                        "type": "diagram",
                        "child": {
                            "type": "box",
                            "width": 600.0,
                            "height": 480.0,
                            "child": {
                                "type": "layer",
                                "children": [
                                    // Bottom off-center hub at (40,40), branches at (100,100), (180,100), (260,100); y_bar=70, x=[40,260].
                                    make_box("hb", 20.0, 20.0, 40.0, 20.0),
                                    make_box("vb1", 80.0, 100.0, 40.0, 20.0),
                                    make_box("vb2", 160.0, 100.0, 40.0, 20.0),
                                    make_box("vb3", 240.0, 100.0, 40.0, 20.0),
                                    // Top fan-in: hub at (140,220), branches at (60,160), (140,160), (220,160); y_bar=190, x=[60,220].
                                    make_box("ht", 120.0, 220.0, 40.0, 20.0),
                                    make_box("vt1", 40.0, 140.0, 40.0, 20.0),
                                    make_box("vt2", 120.0, 140.0, 40.0, 20.0),
                                    make_box("vt3", 200.0, 140.0, 40.0, 20.0),
                                    // Right double-headed: hub at (340,90), branches at (420,30), (420,90), (420,150); x_bar=380, y=[30,150].
                                    make_box("hr", 300.0, 80.0, 40.0, 20.0),
                                    make_box("rb1", 420.0, 20.0, 40.0, 20.0),
                                    make_box("rb2", 420.0, 80.0, 40.0, 20.0),
                                    make_box("rb3", 420.0, 140.0, 40.0, 20.0),
                                    // Left fan-out: hub at (520,310), branches at (440,250), (440,310), (440,370); x_bar=480, y=[250,370].
                                    make_box("hl", 520.0, 300.0, 40.0, 20.0),
                                    make_box("lb1", 400.0, 240.0, 40.0, 20.0),
                                    make_box("lb2", 400.0, 300.0, 40.0, 20.0),
                                    make_box("lb3", 400.0, 360.0, 40.0, 20.0)
                                ]
                            }
                        },
                        "connectors": [
                            {
                                "type": "bus",
                                "from": { "anchor": "hb", "side": "bottom" },
                                "branches": [
                                    {
                                        "to": { "anchor": "vb1", "side": "top" },
                                        "labels": [{
                                            "node": {
                                                "type": "box",
                                                "padding": { "top": 2.0, "right": 4.0, "bottom": 2.0, "left": 4.0 },
                                                "fill": { "type": "solid", "color": "surface" },
                                                "child": { "type": "text", "textStyle": "body", "runs": [{ "type": "text", "text": "BR1" }] }
                                            }
                                        }]
                                    },
                                    { "to": { "anchor": "vb2", "side": "top" } },
                                    { "to": { "anchor": "vb3", "side": "top" } }
                                ],
                                "stroke": { "weight": 1.5, "color": "ink" },
                                "endArrow": "triangle",
                                "labels": [{
                                    "node": {
                                        "type": "box",
                                        "padding": { "top": 2.0, "right": 4.0, "bottom": 2.0, "left": 4.0 },
                                        "fill": { "type": "solid", "color": "surface" },
                                        "child": { "type": "text", "textStyle": "body", "runs": [{ "type": "text", "text": "TRK" }] }
                                    }
                                }]
                            },
                            {
                                "type": "bus",
                                "from": { "anchor": "ht", "side": "top" },
                                "branches": [
                                    { "to": { "anchor": "vt1", "side": "bottom" } },
                                    { "to": { "anchor": "vt2", "side": "bottom" } },
                                    { "to": { "anchor": "vt3", "side": "bottom" } }
                                ],
                                "stroke": { "weight": 1.5, "color": "ink", "style": "dashed" },
                                "startArrow": "triangle"
                            },
                            {
                                "type": "bus",
                                "from": { "anchor": "hr", "side": "right" },
                                "branches": [
                                    { "to": { "anchor": "rb1", "side": "left" } },
                                    { "to": { "anchor": "rb2", "side": "left" } },
                                    { "to": { "anchor": "rb3", "side": "left" } }
                                ],
                                "stroke": { "weight": 1.5, "color": "ink", "style": "dotted" },
                                "startArrow": "triangle",
                                "endArrow": "triangle"
                            },
                            {
                                "type": "bus",
                                "from": { "anchor": "hl", "side": "left" },
                                "branches": [
                                    { "to": { "anchor": "lb1", "side": "right" } },
                                    { "to": { "anchor": "lb2", "side": "right" } },
                                    { "to": { "anchor": "lb3", "side": "right" } }
                                ],
                                "stroke": { "weight": 1.5, "color": "ink" },
                                "endArrow": "triangle"
                            }
                        ]
                    }
                },
                {
                    "type": "page",
                    "root": {
                        "type": "box",
                        "width": 600.0,
                        "height": 480.0,
                        "opacity": 0.5,
                        "child": {
                            "type": "diagram",
                            "child": {
                                "type": "box",
                                "width": 600.0,
                                "height": 480.0,
                                "child": {
                                    "type": "layer",
                                    "children": [
                                        { "inset": { "top": 20.0, "right": 0.0, "bottom": 0.0, "left": 40.0 }, "node": { "type": "box", "anchor": "c_hub", "width": 40.0, "height": 20.0 } },
                                        { "inset": { "top": 100.0, "right": 0.0, "bottom": 0.0, "left": 40.0 }, "node": { "type": "box", "anchor": "c_col", "width": 40.0, "height": 20.0 } },
                                        { "inset": { "top": 140.0, "right": 0.0, "bottom": 0.0, "left": 140.0 }, "node": { "type": "box", "anchor": "c_far", "width": 40.0, "height": 20.0 } }
                                    ]
                                }
                            },
                            "connectors": [
                                // 0: N=1 collinear -> 2 cxnSp (trunk + drop; crossbar collapsed).
                                {
                                    "type": "bus",
                                    "from": { "anchor": "c_hub", "side": "bottom" },
                                    "branches": [{ "to": { "anchor": "c_col", "side": "top" } }],
                                    "stroke": { "weight": 1.5, "color": "ink" },
                                    "endArrow": "triangle"
                                },
                                // 1: Ratio(0.0) -> 3 cxnSp (crossbar + 2 drops; trunk collapsed).
                                {
                                    "type": "bus",
                                    "from": { "anchor": "c_hub", "side": "bottom" },
                                    "branches": [
                                        { "to": { "anchor": "c_col", "side": "top" } },
                                        { "to": { "anchor": "c_far", "side": "top" } }
                                    ],
                                    "bend": { "type": "ratio", "value": 0.0 },
                                    "stroke": { "weight": 1.5, "color": "ink" }
                                },
                                // 2: Ratio(1.0) -> 3 cxnSp (trunk + crossbar + far drop; nearest drop collapsed).
                                {
                                    "type": "bus",
                                    "from": { "anchor": "c_hub", "side": "bottom" },
                                    "branches": [
                                        { "to": { "anchor": "c_col", "side": "top" } },
                                        { "to": { "anchor": "c_far", "side": "top" } }
                                    ],
                                    "bend": { "type": "ratio", "value": 1.0 },
                                    "stroke": { "weight": 1.5, "color": "ink" }
                                },
                                // 3: Sub-EMU Offset(2e-5 pt) trunk -> skipped cleanly in EMU space without consuming shape ID!
                                //    Emits crossbar + 2 drops = 3 cxnSp + 1 label.
                                {
                                    "type": "bus",
                                    "from": { "anchor": "c_hub", "side": "bottom" },
                                    "branches": [
                                        { "to": { "anchor": "c_col", "side": "top" } },
                                        { "to": { "anchor": "c_far", "side": "top" } }
                                    ],
                                    "bend": { "type": "offset", "value": 0.00002 },
                                    "stroke": { "weight": 1.5, "color": "ink" },
                                    "labels": [{
                                        "node": {
                                            "type": "box",
                                            "padding": { "top": 2.0, "right": 4.0, "bottom": 2.0, "left": 4.0 },
                                            "fill": { "type": "solid", "color": "surface" },
                                            "child": { "type": "text", "textStyle": "body", "runs": [{ "type": "text", "text": "OP-LBL" }] }
                                        }
                                    }]
                                }
                            ]
                        }
                    }
                }
            ]
        });

        let doc = compile_ok(&spec, &fonts, &images);
        let (bytes_a, parsed) = emit_and_parse(&doc, &PptxOptions::default());
        let bytes_b = doc.emit_pptx(&PptxOptions::default()).unwrap();
        assert_eq!(bytes_a, bytes_b, "bus PPTX bytes must be deterministic");

        // Slide 1 hard OOXML invariants: ZERO stCxn, ZERO endCxn, ZERO custGeom anywhere on bus slide!
        let sld1 = parsed.slide(1).unwrap();
        assert!(sld1.descendants_named("a:stCxn").is_empty());
        assert!(sld1.descendants_named("a:endCxn").is_empty());
        assert!(sld1.descendants_named("a:custGeom").is_empty());

        let s1 = parsed.slide_shapes(1).unwrap();
        // 16 painted child boxes + 20 cxnSp (4 * (1+1+3)) + 2 label pills = 38 shapes!
        assert_eq!(s1.len(), 38);
        for cxn in &s1[16..36] {
            assert_eq!(cxn.name, "p:cxnSp");
            assert_eq!(
                cxn.child("p:spPr")
                    .unwrap()
                    .child("a:prstGeom")
                    .unwrap()
                    .attr("prst"),
                Some("straightConnector1")
            );
        }

        // Bus 0 (Bottom off-center fan-out, shapes 16..21):
        // trunk (40,40)->(40,70), crossbar (40,70)->(260,70), drops (100,70)->(100,100), (180,70)->(180,100), (260,70)->(260,100).
        assert_eq!(
            s1[16].sp_pr_xfrm().unwrap(),
            (pt_emu(40), pt_emu(40), 0, pt_emu(30))
        );
        assert_eq!(s1[16].sp_pr_xfrm_flips().unwrap(), (false, false));
        assert!(
            s1[16]
                .child("p:spPr")
                .unwrap()
                .child("a:ln")
                .unwrap()
                .child("a:headEnd")
                .is_none()
        );
        assert!(
            s1[16]
                .child("p:spPr")
                .unwrap()
                .child("a:ln")
                .unwrap()
                .child("a:tailEnd")
                .is_none()
        );
        assert_eq!(
            s1[17].sp_pr_xfrm().unwrap(),
            (pt_emu(40), pt_emu(70), pt_emu(220), 0)
        );
        assert!(
            s1[17]
                .child("p:spPr")
                .unwrap()
                .child("a:ln")
                .unwrap()
                .child("a:headEnd")
                .is_none()
        );
        assert!(
            s1[17]
                .child("p:spPr")
                .unwrap()
                .child("a:ln")
                .unwrap()
                .child("a:tailEnd")
                .is_none()
        );
        for (idx, x) in [(18, 100), (19, 180), (20, 260)] {
            assert_eq!(
                s1[idx].sp_pr_xfrm().unwrap(),
                (pt_emu(x), pt_emu(70), 0, pt_emu(30))
            );
            assert_eq!(s1[idx].sp_pr_xfrm_flips().unwrap(), (false, false));
            let ln = s1[idx].child("p:spPr").unwrap().child("a:ln").unwrap();
            assert!(ln.child("a:headEnd").is_none());
            assert_eq!(
                ln.child("a:tailEnd").unwrap().attr("type"),
                Some("triangle")
            );
        }

        // Bus 1 (Top fan-in dashed, shapes 21..26): flipV=true on trunk & drops, headEnd ONLY on trunk!
        assert_eq!(
            s1[21].sp_pr_xfrm().unwrap(),
            (pt_emu(140), pt_emu(190), 0, pt_emu(30))
        );
        assert_eq!(s1[21].sp_pr_xfrm_flips().unwrap(), (false, true));
        let b1_trunk_ln = s1[21].child("p:spPr").unwrap().child("a:ln").unwrap();
        assert_eq!(
            b1_trunk_ln.child("a:prstDash").unwrap().attr("val"),
            Some("dash")
        );
        assert_eq!(
            b1_trunk_ln.child("a:headEnd").unwrap().attr("type"),
            Some("triangle")
        );
        assert!(b1_trunk_ln.child("a:tailEnd").is_none());
        assert_eq!(
            s1[22].sp_pr_xfrm().unwrap(),
            (pt_emu(60), pt_emu(190), pt_emu(160), 0)
        );
        assert_eq!(s1[22].sp_pr_xfrm_flips().unwrap(), (false, false));
        assert!(
            s1[22]
                .child("p:spPr")
                .unwrap()
                .child("a:ln")
                .unwrap()
                .child("a:headEnd")
                .is_none()
        );
        for (idx, x) in [(23, 60), (24, 140), (25, 220)] {
            assert_eq!(
                s1[idx].sp_pr_xfrm().unwrap(),
                (pt_emu(x), pt_emu(160), 0, pt_emu(30))
            );
            assert_eq!(s1[idx].sp_pr_xfrm_flips().unwrap(), (false, true));
            let ln = s1[idx].child("p:spPr").unwrap().child("a:ln").unwrap();
            assert!(ln.child("a:headEnd").is_none());
            assert!(ln.child("a:tailEnd").is_none());
        }

        // Bus 2 (Right double-headed dotted, shapes 26..31): headEnd on trunk, none on crossbar, tailEnd on drops!
        assert_eq!(
            s1[26].sp_pr_xfrm().unwrap(),
            (pt_emu(340), pt_emu(90), pt_emu(40), 0)
        );
        assert_eq!(s1[26].sp_pr_xfrm_flips().unwrap(), (false, false));
        let b2_trunk_ln = s1[26].child("p:spPr").unwrap().child("a:ln").unwrap();
        assert_eq!(
            b2_trunk_ln.child("a:prstDash").unwrap().attr("val"),
            Some("sysDot")
        );
        assert_eq!(
            b2_trunk_ln.child("a:headEnd").unwrap().attr("type"),
            Some("triangle")
        );
        assert!(b2_trunk_ln.child("a:tailEnd").is_none());
        assert_eq!(
            s1[27].sp_pr_xfrm().unwrap(),
            (pt_emu(380), pt_emu(30), 0, pt_emu(120))
        );
        assert!(
            s1[27]
                .child("p:spPr")
                .unwrap()
                .child("a:ln")
                .unwrap()
                .child("a:headEnd")
                .is_none()
        );
        assert!(
            s1[27]
                .child("p:spPr")
                .unwrap()
                .child("a:ln")
                .unwrap()
                .child("a:tailEnd")
                .is_none()
        );
        for (idx, y) in [(28, 30), (29, 90), (30, 150)] {
            assert_eq!(
                s1[idx].sp_pr_xfrm().unwrap(),
                (pt_emu(380), pt_emu(y), pt_emu(40), 0)
            );
            assert_eq!(s1[idx].sp_pr_xfrm_flips().unwrap(), (false, false));
            let ln = s1[idx].child("p:spPr").unwrap().child("a:ln").unwrap();
            assert!(ln.child("a:headEnd").is_none());
            assert_eq!(
                ln.child("a:tailEnd").unwrap().attr("type"),
                Some("triangle")
            );
        }

        // Bus 3 (Left fan-out, shapes 31..36): flipH=true on trunk & drops, flipH=false on vertical crossbar!
        assert_eq!(
            s1[31].sp_pr_xfrm().unwrap(),
            (pt_emu(480), pt_emu(310), pt_emu(40), 0)
        );
        assert_eq!(s1[31].sp_pr_xfrm_flips().unwrap(), (true, false));
        assert_eq!(
            s1[32].sp_pr_xfrm().unwrap(),
            (pt_emu(480), pt_emu(250), 0, pt_emu(120))
        );
        assert_eq!(s1[32].sp_pr_xfrm_flips().unwrap(), (false, false));
        for (idx, y) in [(33, 250), (34, 310), (35, 370)] {
            assert_eq!(
                s1[idx].sp_pr_xfrm().unwrap(),
                (pt_emu(440), pt_emu(y), pt_emu(40), 0)
            );
            assert_eq!(s1[idx].sp_pr_xfrm_flips().unwrap(), (true, false));
            let ln = s1[idx].child("p:spPr").unwrap().child("a:ln").unwrap();
            assert!(ln.child("a:headEnd").is_none());
            assert_eq!(
                ln.child("a:tailEnd").unwrap().attr("type"),
                Some("triangle")
            );
        }

        // Labels emitted AFTER all connectors (trunk label first, then branch label)!
        assert_eq!(s1[36].name, "p:sp");
        assert_eq!(s1[36].child("p:txBody").unwrap().text_content(), "TRK");
        assert_eq!(s1[37].name, "p:sp");
        assert_eq!(s1[37].child("p:txBody").unwrap().text_content(), "BR1");

        // Slide 2: 2 + 3 + 3 + 3 = 11 cxnSp + 1 label pill = 12 shapes (consecutive IDs 2..=13, zero gaps!).
        let s2 = parsed.slide_shapes(2).unwrap();
        assert_eq!(
            s2.len(),
            12,
            "expected 11 non-collapsed bus cxnSp + 1 label pill"
        );
        let ids: Vec<u64> = s2
            .iter()
            .map(|sh| {
                sh.descendants_named("p:cNvPr")[0]
                    .attr("id")
                    .unwrap()
                    .parse::<u64>()
                    .unwrap()
            })
            .collect();
        assert_eq!(ids, (2..=13).collect::<Vec<u64>>());
        // Inherited opacity 0.5 propagated to bus connectors and label pill.
        let cxn_alpha = s2[0]
            .child("p:spPr")
            .unwrap()
            .child("a:ln")
            .unwrap()
            .child("a:solidFill")
            .unwrap()
            .child("a:srgbClr")
            .unwrap()
            .child("a:alpha")
            .unwrap()
            .attr("val");
        assert_eq!(cxn_alpha, Some("50000"));
        assert_eq!(s2[11].child("p:txBody").unwrap().text_content(), "OP-LBL");
    }

    #[cfg(feature = "svg")]
    #[test]
    fn pptx_svg_fallback_png_unions_nested_and_doubly_nested_clip_paths() {
        use crate::image_fixtures::encode_base64;

        let fonts = default_latin_fonts();
        let single_nested_svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100" viewBox="0 0 100 100">
            <defs>
                <rect id="r2" x="20" y="0" width="60" height="100"/>
                <clipPath id="inner"><rect x="20" y="0" width="60" height="100"/></clipPath>
                <clipPath id="outer">
                    <rect x="0" y="0" width="60" height="100"/>
                    <use href="#r2" clip-path="url(#inner)"/>
                </clipPath>
            </defs>
            <rect x="0" y="0" width="100" height="100" fill="#ff0000" clip-path="url(#outer)"/>
        </svg>"##;

        let doubly_nested_svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100" viewBox="0 0 100 100">
            <defs>
                <clipPath id="c3"><rect x="30" y="0" width="50" height="100"/></clipPath>
                <clipPath id="c2"><rect x="25" y="0" width="50" height="100"/></clipPath>
                <rect id="r3" x="20" y="0" width="60" height="100" clip-path="url(#c3)"/>
                <clipPath id="c1">
                    <rect x="0" y="0" width="40" height="100"/>
                    <use href="#r3" clip-path="url(#c2)"/>
                </clipPath>
            </defs>
            <rect x="0" y="0" width="100" height="100" fill="#ff0000" clip-path="url(#c1)"/>
        </svg>"##;

        // Embedded sub-SVG forces `MediaSlotKind::SvgRasterOnly` (`image2.png`), while pure-vector
        // `single_nested_svg` exercises `MediaSlotKind::SvgVector` (`image1_fallback.png`).
        let doubly_b64 = encode_base64(doubly_nested_svg.as_bytes());
        let embedded_doubly_svg = format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100" viewBox="0 0 100 100">
                <image width="100" height="100" href="data:image/svg+xml;base64,{doubly_b64}"/>
            </svg>"##
        );

        let mut images = ImageAssets::new();
        images.insert("nested_vec", single_nested_svg.as_bytes().to_vec());
        images.insert(
            "nested_raster_only",
            embedded_doubly_svg.as_bytes().to_vec(),
        );

        let spec = json!({
            "defaultPageSize": { "width": 300.0, "height": 150.0 },
            "themes": minimal_themes(),
            "defaultTheme": "light",
            "pages": [{
                "type": "page",
                "root": {
                    "type": "row",
                    "gap": 10.0,
                    "children": [
                        {
                            "node": {
                                "type": "box",
                                "width": 100.0,
                                "height": 100.0,
                                "align": "stretch",
                                "valign": "stretch",
                                "child": { "type": "image", "key": "nested_vec", "fit": "fill" }
                            }
                        },
                        {
                            "node": {
                                "type": "box",
                                "width": 100.0,
                                "height": 100.0,
                                "align": "stretch",
                                "valign": "stretch",
                                "child": { "type": "image", "key": "nested_raster_only", "fit": "fill" }
                            }
                        }
                    ]
                }
            }]
        });

        let doc = compile_ok(&spec, &fonts, &images);
        assert!(!doc.has_errors());
        let (_, parsed) = emit_and_parse(&doc, &PptxOptions::default());

        let px_at = |px: &[u8], w: u32, x: u32, y: u32| -> [u8; 4] {
            let i = ((y * w + x) * 4) as usize;
            [px[i], px[i + 1], px[i + 2], px[i + 3]]
        };

        // 1. SvgVector fallback PNG (`image1_fallback.png`, 2x = 200x200): overlap at x=40pt (80px) is solid red.
        let fb1 = parsed.entry("ppt/media/image1_fallback.png").unwrap();
        let (w1, h1, _, px1) = decode_png_bytes(&fb1.data);
        assert_eq!((w1, h1), (200, 200));
        assert_eq!(px_at(&px1, w1, 20, 100), [255, 0, 0, 255]);
        assert_eq!(px_at(&px1, w1, 80, 100), [255, 0, 0, 255]);
        assert_eq!(px_at(&px1, w1, 140, 100), [255, 0, 0, 255]);
        assert_eq!(px_at(&px1, w1, 180, 100), [0, 0, 0, 0]);

        // 2. SvgRasterOnly PNG (`image2.png`, 2x = 200x200): doubly-nested clip via embedded sub-SVG
        //    renders solid red at x=15, 35, 45, 70pt (30, 70, 90, 140px) and transparent at x=78, 90pt.
        let img2 = parsed.entry("ppt/media/image2.png").unwrap();
        let (w2, h2, _, px2) = decode_png_bytes(&img2.data);
        assert_eq!((w2, h2), (200, 200));
        assert_eq!(px_at(&px2, w2, 30, 100), [255, 0, 0, 255]);
        assert_eq!(px_at(&px2, w2, 70, 100), [255, 0, 0, 255]);
        assert_eq!(px_at(&px2, w2, 90, 100), [255, 0, 0, 255]);
        assert_eq!(px_at(&px2, w2, 140, 100), [255, 0, 0, 255]);
        assert_eq!(px_at(&px2, w2, 156, 100), [0, 0, 0, 0]);
        assert_eq!(px_at(&px2, w2, 180, 100), [0, 0, 0, 0]);
    }
}
