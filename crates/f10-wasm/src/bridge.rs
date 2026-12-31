//! Native-testable pure-Rust bridge helpers for JSON options, view parsing, and bundled font loading.

use f10_core::format::ValueFormatSpec;
use f10_core::raster::{FrameState, RasterOptions, TransitionSpec};
use f10_core::{DebugPdfOptions, MarkdownOptions, MarkdownView, PageSelector, PptxOptions};
use serde::Serialize;

use crate::error::WasmErrorPayload;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub(crate) struct PixelSizePayload {
    pub width: u32,
    pub height: u32,
}

pub(crate) fn parse_blob_index(index: f64) -> Result<usize, WasmErrorPayload> {
    if !index.is_finite() || index < 0.0 || index.fract() != 0.0 || index > f64::from(u32::MAX) {
        return Err(WasmErrorPayload::invalid_blob_index(index));
    }
    let normalized = if index == 0.0 { 0.0 } else { index };
    let raw = normalized as u32;
    usize::try_from(raw).map_err(|_| WasmErrorPayload::invalid_blob_index(index))
}

pub(crate) fn parse_markdown_view(view: &str) -> Result<MarkdownView, WasmErrorPayload> {
    serde_json::from_value::<MarkdownView>(serde_json::Value::String(view.to_owned()))
        .map_err(|err| WasmErrorPayload::invalid_markdown_view(view, &err))
}

pub(crate) fn parse_markdown_options(
    options_json: Option<&str>,
) -> Result<MarkdownOptions, WasmErrorPayload> {
    let Some(raw) = options_json else {
        return Ok(MarkdownOptions::default());
    };
    serde_json::from_str::<MarkdownOptions>(raw)
        .map_err(|err| WasmErrorPayload::invalid_options_json("markdown options", &err))
}

pub(crate) fn parse_debug_pdf_options(
    options_json: Option<&str>,
) -> Result<DebugPdfOptions, WasmErrorPayload> {
    let Some(raw) = options_json else {
        return Ok(DebugPdfOptions::default());
    };
    serde_json::from_str::<DebugPdfOptions>(raw)
        .map_err(|err| WasmErrorPayload::invalid_options_json("debug PDF options", &err))
}

pub(crate) fn parse_pptx_options(
    options_json: Option<&str>,
) -> Result<PptxOptions, WasmErrorPayload> {
    let Some(raw) = options_json else {
        return Ok(PptxOptions::default());
    };
    serde_json::from_str::<PptxOptions>(raw)
        .map_err(|err| WasmErrorPayload::invalid_options_json("PPTX options", &err))
}

pub(crate) fn parse_raster_options(
    options_json: Option<&str>,
) -> Result<RasterOptions, WasmErrorPayload> {
    let Some(raw) = options_json else {
        return Ok(RasterOptions::default());
    };
    serde_json::from_str::<RasterOptions>(raw)
        .map_err(|err| WasmErrorPayload::invalid_options_json("raster options", &err))
}

pub(crate) fn parse_page_selector(page_json: &str) -> Result<PageSelector, WasmErrorPayload> {
    serde_json::from_str::<PageSelector>(page_json)
        .map_err(|err| WasmErrorPayload::invalid_options_json("page selector", &err))
}

pub(crate) fn parse_frame_state(
    state_json: Option<&str>,
) -> Result<Option<FrameState>, WasmErrorPayload> {
    let Some(raw) = state_json else {
        return Ok(None);
    };
    serde_json::from_str::<FrameState>(raw)
        .map(Some)
        .map_err(|err| WasmErrorPayload::invalid_options_json("frame state", &err))
}

pub(crate) fn parse_transition_spec(
    transition_json: &str,
) -> Result<TransitionSpec, WasmErrorPayload> {
    serde_json::from_str::<TransitionSpec>(transition_json)
        .map_err(|err| WasmErrorPayload::invalid_options_json("transition spec", &err))
}

pub(crate) fn serialize_json<T: Serialize + ?Sized>(
    value: &T,
    context: &str,
) -> Result<String, WasmErrorPayload> {
    serde_json::to_string(value)
        .map_err(|err| WasmErrorPayload::json_serialization_failed(context, &err))
}

pub(crate) fn format_number_value(
    value: f64,
    format: Option<&str>,
) -> Result<String, WasmErrorPayload> {
    let spec = format.map(ValueFormatSpec::parse).transpose()?;
    Ok(f10_core::format::format_number(value, spec.as_ref())?)
}

pub(crate) fn format_signed_delta_value(
    value: f64,
    format: Option<&str>,
) -> Result<String, WasmErrorPayload> {
    let spec = format.map(ValueFormatSpec::parse).transpose()?;
    Ok(f10_core::format::format_signed_delta(value, spec.as_ref())?)
}

#[cfg(feature = "bundled-fonts")]
pub(crate) fn load_bundled_latin_fonts() -> Result<f10_core::FontSet, WasmErrorPayload> {
    let mut fonts = f10_core::FontSet::new();
    for bundled in f10_fonts::DEFAULT_LATIN_FONTS {
        fonts.register(bundled.bytes)?;
    }
    Ok(fonts)
}

#[cfg(test)]
mod tests {
    use std::num::NonZeroU32;

    use f10_core::raster::{
        EmphasisFillBlend, EmphasisStyle, FrameState, FrameTarget, MorphPair, RasterOptions,
        RasterSize, SlideDirection, TableSection, TransitionKind,
    };
    use f10_core::{
        DebugPdfOptions, ErrorCode, MarkdownOptions, MarkdownView, PageSelector, PptxOptions,
        WrapperDisplay,
    };
    use indexmap::IndexMap;

    use crate::bridge::{
        PixelSizePayload, format_number_value, format_signed_delta_value, parse_blob_index,
        parse_debug_pdf_options, parse_frame_state, parse_markdown_options, parse_markdown_view,
        parse_page_selector, parse_pptx_options, parse_raster_options, parse_transition_spec,
        serialize_json,
    };

    #[test]
    fn parse_blob_index_accepts_u32_integers_and_rejects_invalid_numbers() {
        assert_eq!(parse_blob_index(0.0), Ok(0));
        assert_eq!(parse_blob_index(-0.0), Ok(0));
        assert_eq!(parse_blob_index(1.0), Ok(1));
        assert_eq!(parse_blob_index(42.0), Ok(42));
        let Ok(max_index) = usize::try_from(u32::MAX) else {
            panic!("u32::MAX fits in usize");
        };
        assert_eq!(parse_blob_index(f64::from(u32::MAX)), Ok(max_index));

        for bad in [
            -1.0,
            -0.5,
            -f64::MIN_POSITIVE,
            0.5,
            1.5,
            f64::NAN,
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::from(u32::MAX) + 1.0,
            f64::MAX,
            f64::MIN,
        ] {
            let Err(err) = parse_blob_index(bad) else {
                panic!("expected INVALID_VALUE for blob index {bad:?}");
            };
            assert_eq!(err.code, ErrorCode::InvalidValue);
            assert_eq!(err.ast_path, None);
            assert!(!err.message.is_empty());
        }
    }

    #[test]
    fn parse_markdown_view_accepts_layout_and_rejects_others() {
        assert_eq!(parse_markdown_view("layout"), Ok(MarkdownView::Layout));

        for bad in ["", "html", "Layout", "LAYOUT", "json"] {
            let Err(err) = parse_markdown_view(bad) else {
                panic!("expected invalid view error for {bad:?}");
            };
            assert_eq!(err.code, ErrorCode::InvalidValue);
            assert_eq!(err.ast_path, None);
            assert!(err.message.contains("layout"));
        }
    }

    #[test]
    fn parse_markdown_options_handles_defaults_filters_and_invalid_json() {
        assert_eq!(parse_markdown_options(None), Ok(MarkdownOptions::default()));
        assert_eq!(
            parse_markdown_options(Some("{}")),
            Ok(MarkdownOptions::default())
        );

        let Ok(parsed) =
            parse_markdown_options(Some(r#"{"pages":[1,"summary"],"wrappers":"expanded"}"#))
        else {
            panic!("valid markdown options should parse");
        };
        let Some(p1) = NonZeroU32::new(1) else {
            panic!("1 is non-zero");
        };
        assert_eq!(
            parsed,
            MarkdownOptions {
                pages: Some(vec![
                    PageSelector::Number(p1),
                    PageSelector::Id("summary".to_owned()),
                ]),
                wrappers: WrapperDisplay::Expanded,
            }
        );

        let Ok(empty_pages) = parse_markdown_options(Some(r#"{"pages":[]}"#)) else {
            panic!("empty pages allowlist should deserialize");
        };
        assert_eq!(empty_pages.pages, Some(Vec::new()));

        for bad in [
            "",
            "{bad",
            r#"{"unknown":true}"#,
            r#"{"pages":[0]}"#,
            r#"{"pages":[-1]}"#,
            r#"{"wrappers":"all"}"#,
        ] {
            let Err(err) = parse_markdown_options(Some(bad)) else {
                panic!("expected INVALID_JSON for {bad:?}");
            };
            assert_eq!(err.code, ErrorCode::InvalidJson);
            assert_eq!(err.ast_path, None);
        }
    }

    #[test]
    fn parse_debug_pdf_options_handles_defaults_filters_and_invalid_json() {
        assert_eq!(
            parse_debug_pdf_options(None),
            Ok(DebugPdfOptions::default())
        );
        assert_eq!(
            parse_debug_pdf_options(Some("{}")),
            Ok(DebugPdfOptions::default())
        );

        let Ok(parsed) =
            parse_debug_pdf_options(Some(r#"{"pages":[2,"cover"],"wrappers":"expanded"}"#))
        else {
            panic!("valid debug PDF options should parse");
        };
        let Some(p2) = NonZeroU32::new(2) else {
            panic!("2 is non-zero");
        };
        assert_eq!(
            parsed,
            DebugPdfOptions {
                pages: Some(vec![
                    PageSelector::Number(p2),
                    PageSelector::Id("cover".to_owned()),
                ]),
                wrappers: WrapperDisplay::Expanded,
            }
        );

        for bad in [
            "",
            "{bad",
            r#"{"unknown":true}"#,
            r#"{"pages":[0]}"#,
            r#"{"wrappers":"invalid"}"#,
        ] {
            let Err(err) = parse_debug_pdf_options(Some(bad)) else {
                panic!("expected INVALID_JSON for {bad:?}");
            };
            assert_eq!(err.code, ErrorCode::InvalidJson);
            assert_eq!(err.ast_path, None);
        }
    }

    #[test]
    fn parse_pptx_options_handles_defaults_font_map_and_invalid_json() {
        assert_eq!(parse_pptx_options(None), Ok(PptxOptions::default()));
        assert_eq!(parse_pptx_options(Some("{}")), Ok(PptxOptions::default()));
        assert_eq!(
            parse_pptx_options(Some(r#"{"fontMap":{}}"#)),
            Ok(PptxOptions::default())
        );

        let Ok(parsed) = parse_pptx_options(Some(
            r#"{"fontMap":{"Instrument Sans":"Arial","JetBrains Mono":"Consolas"}}"#,
        )) else {
            panic!("valid PPTX options should parse");
        };
        let mut expected_map = IndexMap::new();
        expected_map.insert("Instrument Sans".to_owned(), "Arial".to_owned());
        expected_map.insert("JetBrains Mono".to_owned(), "Consolas".to_owned());
        assert_eq!(
            parsed,
            PptxOptions {
                font_map: expected_map,
            }
        );

        for bad in [
            "",
            "{bad",
            "null",
            "42",
            r#""str""#,
            r#"{"unknown":true}"#,
            r#"{"font_map":{"Instrument Sans":"Arial"}}"#,
            r#"{"fontMap":["Arial"]}"#,
            r#"{"fontMap":{"Instrument Sans":123}}"#,
            r#"{"fontMap":null}"#,
        ] {
            let Err(err) = parse_pptx_options(Some(bad)) else {
                panic!("expected INVALID_JSON for {bad:?}");
            };
            assert_eq!(err.code, ErrorCode::InvalidJson);
            assert_eq!(err.ast_path, None);
            assert!(err.message.contains("PPTX options"));
        }
    }

    #[test]
    fn parse_raster_options_handles_defaults_variants_and_invalid_json() {
        assert_eq!(parse_raster_options(None), Ok(RasterOptions::default()));
        assert_eq!(
            parse_raster_options(Some("{}")),
            Ok(RasterOptions::default())
        );
        assert_eq!(
            parse_raster_options(Some(r#"{"size":{"type":"scale","scale":1.5}}"#)),
            Ok(RasterOptions {
                size: RasterSize::Scale { scale: 1.5 },
            })
        );
        assert_eq!(
            parse_raster_options(Some(
                r#"{"size":{"type":"canvas","width":1920,"height":1080}}"#
            )),
            Ok(RasterOptions {
                size: RasterSize::Canvas {
                    width: 1920,
                    height: 1080,
                },
            })
        );

        for bad in [
            "",
            "{bad",
            "null",
            "42",
            r#""str""#,
            r#"{"unknown":true}"#,
            r#"{"size":null}"#,
            r#"{"size":{"type":"pixel","width":100}}"#,
            r#"{"size":{"type":"scale","scale":null}}"#,
            r#"{"size":{"type":"scale","scale":"2"}}"#,
            r#"{"size":{"type":"scale","scale":2,"extra":true}}"#,
            r#"{"size":{"type":"canvas","width":1920}}"#,
            r#"{"size":{"type":"canvas","width":-1,"height":1080}}"#,
            r#"{"size":{"type":"canvas","width":1920.5,"height":1080}}"#,
            r#"{"size":{"type":"canvas","width":1920,"height":1080,"extra":1}}"#,
        ] {
            let Err(err) = parse_raster_options(Some(bad)) else {
                panic!("expected INVALID_JSON for {bad:?}");
            };
            assert_eq!(err.code, ErrorCode::InvalidJson);
            assert_eq!(err.ast_path, None);
            assert!(err.message.contains("raster options"));
        }
    }

    #[test]
    fn parse_page_selector_handles_numbers_ids_and_invalid_json() {
        let Some(p1) = NonZeroU32::new(1) else {
            panic!("1 is non-zero");
        };
        assert_eq!(parse_page_selector("1"), Ok(PageSelector::Number(p1)));
        assert_eq!(
            parse_page_selector(r#""cover""#),
            Ok(PageSelector::Id("cover".to_owned()))
        );
        assert_eq!(
            parse_page_selector(r#""""#),
            Ok(PageSelector::Id(String::new()))
        );

        for bad in [
            "", "{bad", "0", "-1", "1.5", "null", "true", "{}", "[]", "cover",
        ] {
            let Err(err) = parse_page_selector(bad) else {
                panic!("expected INVALID_JSON for {bad:?}");
            };
            assert_eq!(err.code, ErrorCode::InvalidJson);
            assert_eq!(err.ast_path, None);
            assert!(err.message.contains("page selector"));
        }

        let Ok(size_json) = serialize_json(
            &PixelSizePayload {
                width: 1920,
                height: 1080,
            },
            "pixel size",
        ) else {
            panic!("pixel size serialization should succeed");
        };
        assert_eq!(size_json, r#"{"width":1920,"height":1080}"#);
    }

    #[test]
    fn serialize_json_produces_expected_output() {
        let Ok(json) = serialize_json(&[1_u32, 2, 3], "numbers") else {
            panic!("slice serialization should succeed");
        };
        assert_eq!(json, "[1,2,3]");
    }

    #[cfg(feature = "bundled-fonts")]
    #[test]
    fn load_bundled_latin_fonts_registers_six_variable_faces_across_three_families() {
        let Ok(fonts) = crate::bridge::load_bundled_latin_fonts() else {
            panic!("bundled Latin fonts should load cleanly");
        };
        assert_eq!(fonts.blob_count(), 6);
        assert_eq!(fonts.face_count(), 6);
        let families: Vec<&str> = fonts.family_names().collect();
        assert_eq!(
            families,
            vec!["Instrument Sans", "JetBrains Mono", "Newsreader"]
        );
        assert!(fonts.faces().iter().all(|face| !face.axes.is_empty()));
    }

    #[test]
    fn format_helpers_match_core_outputs_and_map_errors() {
        assert_eq!(format_number_value(1234.5, None).as_deref(), Ok("1,234.5"));
        assert_eq!(format_number_value(-0.0, None).as_deref(), Ok("0"));
        assert_eq!(
            format_number_value(1e22, None).as_deref(),
            Ok("10,000,000,000,000,000,000,000")
        );
        assert_eq!(
            format_number_value(-45.0, Some("Rev: US${:(,.0f}M")).as_deref(),
            Ok("Rev: (US$45M)")
        );
        assert_eq!(
            format_number_value(-1234.5, Some("€{:,.2f}")).as_deref(),
            Ok("-€1,234.50")
        );
        assert_eq!(
            format_number_value(-0.001, Some("{:.1f}")).as_deref(),
            Ok("0.0")
        );
        assert_eq!(
            format_number_value(0.342, Some("{:.1%}")).as_deref(),
            Ok("34.2%")
        );
        assert_eq!(
            format_number_value(12345.6, Some("{:,d}")).as_deref(),
            Ok("12,346")
        );

        assert_eq!(format_signed_delta_value(38.0, None).as_deref(), Ok("+38"));
        assert_eq!(
            format_signed_delta_value(38.0, Some("${:(,.0f}M")).as_deref(),
            Ok("+$38M")
        );
        assert_eq!(
            format_signed_delta_value(-14.0, Some("${:(,.0f}M")).as_deref(),
            Ok("($14M)")
        );
        assert_eq!(
            format_signed_delta_value(-0.001, Some("${:(,.0f}M")).as_deref(),
            Ok("$0M")
        );

        // Excel-parity decimal rounding and 15-significant-digit normalization.
        assert_eq!(
            format_number_value(0.7 + 0.1435, Some("{:.1%}")).as_deref(),
            Ok("84.4%")
        );
        assert_eq!(
            format_number_value(14.35, Some("{:+.1f} pp")).as_deref(),
            Ok("+14.4 pp")
        );
        assert_eq!(
            format_number_value(0.145, Some("{:.0%}")).as_deref(),
            Ok("15%")
        );
        assert_eq!(
            format_number_value(2.675, Some("{:.2f}")).as_deref(),
            Ok("2.68")
        );
        assert_eq!(
            format_number_value(1.25, Some("{:.1f}")).as_deref(),
            Ok("1.3")
        );
        assert_eq!(format_number_value(2.5, Some("{:.0f}")).as_deref(), Ok("3"));
        assert_eq!(
            format_number_value(-2.5, Some("{:.0f}")).as_deref(),
            Ok("-3")
        );
        assert_eq!(format_number_value(2.5, Some("{:d}")).as_deref(), Ok("3"));
        assert_eq!(format_number_value(-2.5, Some("{:d}")).as_deref(), Ok("-3"));
        assert_eq!(format_number_value(0.1 + 0.2, None).as_deref(), Ok("0.3"));
        assert_eq!(
            format_number_value(0.7 + 0.1435, Some("{:%}")).as_deref(),
            Ok("84.35%")
        );
        assert_eq!(
            format_number_value(1_234_567_890_123_456.0, None).as_deref(),
            Ok("1,234,567,890,123,460")
        );
        assert_eq!(
            format_signed_delta_value(14.35, Some("{:.1f} pp")).as_deref(),
            Ok("+14.4 pp")
        );
        assert_eq!(
            format_signed_delta_value(2.5, Some("{:.0f}")).as_deref(),
            Ok("+3")
        );
        assert_eq!(
            format_signed_delta_value(-2.5, Some("{:.0f}")).as_deref(),
            Ok("-3")
        );

        let error_cases = [
            (1.0, Some("\n{:}"), ErrorCode::ControlCharacter),
            (1.0, Some("no-braces"), ErrorCode::InvalidValue),
            (1.0, Some("{:.1d}"), ErrorCode::InvalidValue),
            (1.0, Some("{:.101f}"), ErrorCode::InvalidValue),
            (f64::NAN, None, ErrorCode::InvalidValue),
            (f64::INFINITY, Some("{:.1f}"), ErrorCode::InvalidValue),
            (f64::NEG_INFINITY, Some("{:.1f}"), ErrorCode::InvalidValue),
            (1e308, Some("{:.1%}"), ErrorCode::InvalidValue),
            (1e308, Some("{:%}"), ErrorCode::InvalidValue),
        ];

        for (value, fmt, expected_code) in error_cases {
            let Err(num_err) = format_number_value(value, fmt) else {
                panic!("expected format_number_value error for ({value:?}, {fmt:?})");
            };
            assert_eq!(num_err.code, expected_code);
            assert_eq!(num_err.ast_path, None);

            let Err(delta_err) = format_signed_delta_value(value, fmt) else {
                panic!("expected format_signed_delta_value error for ({value:?}, {fmt:?})");
            };
            assert_eq!(delta_err.code, expected_code);
            assert_eq!(delta_err.ast_path, None);
        }
    }

    #[test]
    fn parse_frame_state_and_transition_spec_contracts() {
        assert_eq!(parse_frame_state(None), Ok(None));
        assert_eq!(
            parse_frame_state(Some("{}")),
            Ok(Some(FrameState::default()))
        );
        let Ok(Some(parsed_fs)) = parse_frame_state(Some(
            r#"{"overrides":[{"target":{"type":"node","id":"card"},"opacity":0.5}],"spotlight":{"cutouts":[{"region":{"type":"target","target":{"type":"node","id":"card"}}}],"dimOpacity":0.25},"camera":{"rect":{"x":10,"y":20,"width":320,"height":180}}}"#,
        )) else {
            panic!("valid frame state JSON should parse");
        };
        assert_eq!(parsed_fs.overrides.len(), 1);
        let Some(spot) = parsed_fs.spotlight.as_ref() else {
            panic!("expected parsed spotlight");
        };
        assert_eq!(spot.cutouts.len(), 1);
        assert_eq!(spot.dim_opacity, 0.25);
        assert_eq!(spot.opacity, 1.0);
        let Some(cam) = parsed_fs.camera.as_ref() else {
            panic!("expected parsed camera");
        };
        assert_eq!(cam.rect.width, 320.0);
        for bad in [
            "",
            "{bad",
            "null",
            r#"{"unknown":1}"#,
            r#"{"overrides":null}"#,
            r#"{"camera":{"rect":{"x":0,"y":0,"width":100,"height":100,"extra":1}}}"#,
            r#"{"camera":{"rect":{"x":0,"y":0,"width":100,"height":100},"extra":true}}"#,
            r#"{"camera":{"rect":{"x":0,"y":0,"width":100}}}"#,
            r#"{"camera":{"rect":{"x":0,"y":0,"width":100,"height":100},"pinnedNodes":["card"]}}"#,
            r#"{"overrides":[{"target":{"type":"node","id":"card"},"textFill":{"text":"removed"}}]}"#,
            r#"{"spotlight":{"cutouts":[{"region":{"type":"rect","x":0,"y":0,"width":10,"height":10},"extra":1}],"dimOpacity":0.25}}"#,
            r#"{"spotlight":{"cutouts":[{"region":{"type":"rect","x":0,"y":0,"width":10,"height":10}}],"dimOpacity":0.25,"extra":1}}"#,
            r#"{"overrides":[{"target":{"type":"node","id":"card"},"textReveal":{"cutoff":{"type":"progress","progress":0.5}}}]}"#,
            r#"{"overrides":[{"target":{"type":"node","id":"card"},"imageTransform":{"scale":1.1}}]}"#,
            r#"{"overrides":[{"target":{"type":"node","id":"card"},"clip":{"type":"wipe","direction":"leftToRight","progress":0.5}}]}"#,
            r#"{"overrides":[{"target":{"type":"node","id":"card"},"transform":{"rotateDeg":15}}]}"#,
            r#"{"overrides":[{"target":{"type":"node","id":"card"},"transform":{"anchor":{"type":"topLeft"}}}]}"#,
            r#"{"overrides":[{"target":{"type":"node","id":"card"},"transform":{"anchor":{"type":"point","x":0,"y":0}}}]}"#,
            r#"{"overrides":[{"target":{"type":"node","id":"card"},"strokeReveal":{"progress":0.5,"mode":"sequential"}}]}"#,
            r#"{"overrides":[{"target":{"type":"node","id":"card"},"strokeReveal":{"progress":0.5,"arrowhead":"lateFade"}}]}"#,
            r#"{"overrides":[{"target":{"type":"node","id":"card"},"strokeReveal":{"progress":0.5,"markers":"alongStroke"}}]}"#,
            r##"{"emphasisBoxes":[{"region":{"type":"rect","x":0,"y":0,"width":10,"height":10},"strokeColor":"#000000","scale":1.0}]}"##,
            r##"{"emphasisBoxes":[{"region":{"type":"rect","x":0,"y":0,"width":10,"height":10},"strokeColor":"#000000","strokeStyle":"dashed"}]}"##,
            r##"{"emphasisBoxes":[{"region":{"type":"rect","x":0,"y":0,"width":10,"height":10},"style":"halo","strokeColor":"#000000"}]}"##,
            r##"{"emphasisBoxes":[{"region":{"type":"rect","x":0,"y":0,"width":10,"height":10},"style":"wash","fillColor":"#f5c54259","fillBlend":"overlay"}]}"##,
            r#"{"overrides":[{"target":{"type":"tableCell","id":"tbl","section":"footer","rowIndex":0,"colIndex":0}}]}"#,
            r#"{"overrides":[{"target":{"type":"diagramAnchor","id":"diag","anchor":"a","extra":1}}]}"#,
        ] {
            let Err(err) = parse_frame_state(Some(bad)) else {
                panic!("expected INVALID_JSON for frame state {bad:?}");
            };
            assert_eq!(err.code, ErrorCode::InvalidJson);
            assert_eq!(err.ast_path, None);
            assert!(err.message.contains("frame state"));
        }

        // Track 2 FrameState JSON round-trip (`tableCell` default/header, `diagramAnchor`, active `emphasisBoxes`).
        let Ok(Some(track2_fs)) = parse_frame_state(Some(
            r##"{"overrides":[{"target":{"type":"tableCell","id":"tbl","rowIndex":1,"colIndex":2},"opacity":0.3},{"target":{"type":"tableCell","id":"tbl","section":"header","rowIndex":0,"colIndex":1},"opacity":0.5},{"target":{"type":"diagramAnchor","id":"diag","anchor":"stage-a"},"opacity":0.4}],"emphasisBoxes":[{"region":{"type":"target","target":{"type":"tableCell","id":"tbl","rowIndex":1,"colIndex":2}},"style":"wash","fillColor":"#F5C54259","fillBlend":"auto","progress":0.6,"opacity":0.8},{"region":{"type":"rect","x":10,"y":20,"width":80,"height":18},"style":"underline","strokeColor":"#2563EB","strokeWidth":2.5,"progress":0.5}]}"##,
        )) else {
            panic!("valid Track 2 frame state JSON should parse");
        };
        assert_eq!(track2_fs.overrides.len(), 3);
        assert_eq!(
            track2_fs.overrides[0].target,
            FrameTarget::TableCell {
                id: "tbl".to_owned(),
                section: TableSection::Body,
                row_index: 1,
                col_index: 2,
            }
        );
        assert_eq!(
            track2_fs.overrides[1].target,
            FrameTarget::TableCell {
                id: "tbl".to_owned(),
                section: TableSection::Header,
                row_index: 0,
                col_index: 1,
            }
        );
        assert_eq!(
            track2_fs.overrides[2].target,
            FrameTarget::DiagramAnchor {
                id: "diag".to_owned(),
                anchor: "stage-a".to_owned(),
            }
        );
        assert_eq!(track2_fs.emphasis_boxes.len(), 2);
        assert_eq!(track2_fs.emphasis_boxes[0].style, EmphasisStyle::Wash);
        assert_eq!(
            track2_fs.emphasis_boxes[0].fill_blend,
            EmphasisFillBlend::Auto
        );
        assert_eq!(track2_fs.emphasis_boxes[0].progress, 0.6);
        assert_eq!(track2_fs.emphasis_boxes[1].style, EmphasisStyle::Underline);
        assert_eq!(track2_fs.emphasis_boxes[1].progress, 0.5);
        assert_eq!(track2_fs.emphasis_boxes[1].opacity, 1.0);

        let Ok(parsed_tr) =
            parse_transition_spec(r#"{"kind":{"type":"slide","direction":"left"},"progress":0.5}"#)
        else {
            panic!("valid transition spec JSON should parse");
        };
        assert_eq!(
            parsed_tr.kind,
            TransitionKind::Slide {
                direction: SlideDirection::Left
            }
        );
        assert_eq!(parsed_tr.progress, 0.5);

        let Ok(parsed_morph) = parse_transition_spec(r#"{"kind":{"type":"morph"},"progress":0.5}"#)
        else {
            panic!("valid morph transition spec JSON should parse");
        };
        assert_eq!(
            parsed_morph.kind,
            TransitionKind::Morph {
                exclude: Vec::new(),
                pairs: Vec::new(),
            }
        );
        assert_eq!(parsed_morph.progress, 0.5);

        let Ok(parsed_morph_overrides) = parse_transition_spec(
            r#"{"kind":{"type":"morph","exclude":["hdr"],"pairs":[{"from":"a","to":"b"}]},"progress":0.5}"#,
        ) else {
            panic!("valid morph transition spec with exclude/pairs should parse");
        };
        assert_eq!(
            parsed_morph_overrides.kind,
            TransitionKind::Morph {
                exclude: vec!["hdr".to_owned()],
                pairs: vec![MorphPair {
                    from: "a".to_owned(),
                    to: "b".to_owned(),
                }],
            }
        );

        for bad in [
            "",
            "{bad",
            "null",
            "{}",
            r#"{"kind":{"type":"fade","extra":1},"progress":0.5}"#,
            r#"{"kind":{"type":"fade","exclude":["a"]},"progress":0.5}"#,
            r#"{"kind":{"type":"slide","direction":"left","pairs":[]},"progress":0.5}"#,
            r#"{"kind":{"type":"morph","extra":1},"progress":0.5}"#,
            r#"{"kind":{"type":"morph","pairs":[{"from":"a","to":"b","extra":1}]},"progress":0.5}"#,
            r#"{"kind":{"type":"morph","pairs":[{"from":"a"}]},"progress":0.5}"#,
            r#"{"kind":{"type":"wipe"},"progress":0.5}"#,
        ] {
            let Err(err) = parse_transition_spec(bad) else {
                panic!("expected INVALID_JSON for transition spec {bad:?}");
            };
            assert_eq!(err.code, ErrorCode::InvalidJson);
            assert_eq!(err.ast_path, None);
            assert!(err.message.contains("transition spec"));
        }
    }
}
