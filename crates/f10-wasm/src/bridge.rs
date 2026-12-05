//! Native-testable pure-Rust bridge helpers for JSON options, view parsing, and bundled font loading.

use f10_core::{DebugPdfOptions, MarkdownOptions, MarkdownView};
use serde::Serialize;

use crate::error::WasmErrorPayload;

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

pub(crate) fn serialize_json<T: Serialize + ?Sized>(
    value: &T,
    context: &str,
) -> Result<String, WasmErrorPayload> {
    serde_json::to_string(value)
        .map_err(|err| WasmErrorPayload::json_serialization_failed(context, &err))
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

    use f10_core::{
        DebugPdfOptions, ErrorCode, MarkdownOptions, MarkdownView, PageSelector, WrapperDisplay,
    };

    use crate::bridge::{
        parse_debug_pdf_options, parse_markdown_options, parse_markdown_view, serialize_json,
    };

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
    fn serialize_json_produces_expected_output() {
        let Ok(json) = serialize_json(&[1_u32, 2, 3], "numbers") else {
            panic!("slice serialization should succeed");
        };
        assert_eq!(json, "[1,2,3]");
    }

    #[cfg(feature = "bundled-fonts")]
    #[test]
    fn load_bundled_latin_fonts_registers_twelve_faces_across_three_families() {
        let Ok(fonts) = crate::bridge::load_bundled_latin_fonts() else {
            panic!("bundled Latin fonts should load cleanly");
        };
        assert_eq!(fonts.blob_count(), 12);
        assert_eq!(fonts.face_count(), 12);
        let families: Vec<&str> = fonts.family_names().collect();
        assert_eq!(
            families,
            vec!["Instrument Sans", "IBM Plex Mono", "Newsreader 16pt"]
        );
    }
}
