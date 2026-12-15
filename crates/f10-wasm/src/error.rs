//! Exhaustive `f10-core` error-code mapping and JS `F10Error` construction.

use f10_core::format::FormatError;
use f10_core::{ErrorCode, F10Error};
use wasm_bindgen::prelude::JsValue;

/// Pure-Rust representation of a JS `F10Error` thrown across the WASM boundary.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct WasmErrorPayload {
    pub code: ErrorCode,
    pub ast_path: Option<String>,
    pub message: String,
}

impl WasmErrorPayload {
    pub(crate) fn invalid_options_json(context: &str, err: &serde_json::Error) -> Self {
        Self {
            code: ErrorCode::InvalidJson,
            ast_path: None,
            message: format!("invalid {context} JSON: {err}"),
        }
    }

    pub(crate) fn invalid_markdown_view(view: &str, err: &serde_json::Error) -> Self {
        Self {
            code: ErrorCode::InvalidValue,
            ast_path: None,
            message: format!("unsupported markdown view `{view}`: {err}"),
        }
    }

    pub(crate) fn invalid_bytes_arg(param: &str) -> Self {
        Self {
            code: ErrorCode::InvalidValue,
            ast_path: None,
            message: format!("expected Uint8Array for `{param}`"),
        }
    }

    pub(crate) fn json_serialization_failed(context: &str, err: &serde_json::Error) -> Self {
        Self {
            code: ErrorCode::InvalidJson,
            ast_path: None,
            message: format!("failed to serialize {context} JSON: {err}"),
        }
    }

    pub(crate) fn into_js_error(self) -> JsValue {
        let err = js_sys::Error::new(&self.message);
        let target: &JsValue = err.as_ref();
        if let Err(set_err) = js_sys::Reflect::set(
            target,
            &JsValue::from_str("name"),
            &JsValue::from_str("F10Error"),
        ) {
            return set_err;
        }
        if let Err(set_err) = js_sys::Reflect::set(
            target,
            &JsValue::from_str("code"),
            &JsValue::from_str(error_code_str(self.code)),
        ) {
            return set_err;
        }
        if let Some(ast_path) = self.ast_path
            && let Err(set_err) = js_sys::Reflect::set(
                target,
                &JsValue::from_str("astPath"),
                &JsValue::from_str(&ast_path),
            )
        {
            return set_err;
        }
        err.into()
    }
}

impl From<F10Error> for WasmErrorPayload {
    fn from(err: F10Error) -> Self {
        Self {
            code: err.code(),
            ast_path: err.ast_path().map(str::to_owned),
            message: err.to_string(),
        }
    }
}

impl From<FormatError> for WasmErrorPayload {
    fn from(err: FormatError) -> Self {
        let code = match err {
            FormatError::ControlCharacter { .. } => ErrorCode::ControlCharacter,
            FormatError::InvalidSyntax { .. }
            | FormatError::PrecisionOnInteger { .. }
            | FormatError::PrecisionOutOfRange { .. }
            | FormatError::NonFiniteValue
            | FormatError::PercentageOverflow => ErrorCode::InvalidValue,
        };
        Self {
            code,
            ast_path: None,
            message: err.to_string(),
        }
    }
}

/// Exhaustively maps every `f10_core::ErrorCode` variant to its canonical `SCREAMING_SNAKE_CASE` string.
pub(crate) const fn error_code_str(code: ErrorCode) -> &'static str {
    match code {
        ErrorCode::InvalidGeometry => "INVALID_GEOMETRY",
        ErrorCode::EmptyFontData => "EMPTY_FONT_DATA",
        ErrorCode::InvalidFont => "INVALID_FONT",
        ErrorCode::FontRegistryCapacityExceeded => "FONT_REGISTRY_CAPACITY_EXCEEDED",
        ErrorCode::InvalidJson => "INVALID_JSON",
        ErrorCode::EmptyDocument => "EMPTY_DOCUMENT",
        ErrorCode::DuplicatePageId => "DUPLICATE_PAGE_ID",
        ErrorCode::ControlCharacter => "CONTROL_CHARACTER",
        ErrorCode::InvalidIdentifier => "INVALID_IDENTIFIER",
        ErrorCode::InvalidColor => "INVALID_COLOR",
        ErrorCode::InvalidValue => "INVALID_VALUE",
        ErrorCode::UnknownTheme => "UNKNOWN_THEME",
        ErrorCode::UnknownColorToken => "UNKNOWN_COLOR_TOKEN",
        ErrorCode::UnknownFontRole => "UNKNOWN_FONT_ROLE",
        ErrorCode::UnknownFontFamily => "UNKNOWN_FONT_FAMILY",
        ErrorCode::UnknownTextStyle => "UNKNOWN_TEXT_STYLE",
        ErrorCode::UnknownTableStyle => "UNKNOWN_TABLE_STYLE",
        ErrorCode::UnknownPageRef => "UNKNOWN_PAGE_REF",
        ErrorCode::UnknownImageAsset => "UNKNOWN_IMAGE_ASSET",
        ErrorCode::InvalidImageAsset => "INVALID_IMAGE_ASSET",
        ErrorCode::InvalidBoxSizing => "INVALID_BOX_SIZING",
        ErrorCode::InvalidBoxStroke => "INVALID_BOX_STROKE",
        ErrorCode::InvalidGrid => "INVALID_GRID",
        ErrorCode::InvalidTable => "INVALID_TABLE",
        ErrorCode::TableFillConflict => "TABLE_FILL_CONFLICT",
        ErrorCode::NestedInline => "NESTED_INLINE",
        ErrorCode::InvalidLinkUrl => "INVALID_LINK_URL",
        ErrorCode::NodeCapacityExceeded => "NODE_CAPACITY_EXCEEDED",
        ErrorCode::EmitBlocked => "EMIT_BLOCKED",
        ErrorCode::PdfEmitFailed => "PDF_EMIT_FAILED",
        ErrorCode::PptxEmitFailed => "PPTX_EMIT_FAILED",
        ErrorCode::InvalidPptxOptions => "INVALID_PPTX_OPTIONS",
        ErrorCode::InvalidPageSelector => "INVALID_PAGE_SELECTOR",
        ErrorCode::MissingChartTheme => "MISSING_CHART_THEME",
        ErrorCode::InvalidChart => "INVALID_CHART",
    }
}

#[cfg(test)]
mod tests {
    use std::num::NonZeroUsize;

    use f10_core::{EmitTarget, ErrorCode, F10Error, MarkdownView};

    use crate::error::{WasmErrorPayload, error_code_str};

    #[test]
    fn error_code_str_matches_serde_json_for_every_variant() {
        let all_codes = [
            ErrorCode::InvalidGeometry,
            ErrorCode::EmptyFontData,
            ErrorCode::InvalidFont,
            ErrorCode::FontRegistryCapacityExceeded,
            ErrorCode::InvalidJson,
            ErrorCode::EmptyDocument,
            ErrorCode::DuplicatePageId,
            ErrorCode::ControlCharacter,
            ErrorCode::InvalidIdentifier,
            ErrorCode::InvalidColor,
            ErrorCode::InvalidValue,
            ErrorCode::UnknownTheme,
            ErrorCode::UnknownColorToken,
            ErrorCode::UnknownFontRole,
            ErrorCode::UnknownFontFamily,
            ErrorCode::UnknownTextStyle,
            ErrorCode::UnknownTableStyle,
            ErrorCode::UnknownPageRef,
            ErrorCode::UnknownImageAsset,
            ErrorCode::InvalidImageAsset,
            ErrorCode::InvalidBoxSizing,
            ErrorCode::InvalidBoxStroke,
            ErrorCode::InvalidGrid,
            ErrorCode::InvalidTable,
            ErrorCode::TableFillConflict,
            ErrorCode::NestedInline,
            ErrorCode::InvalidLinkUrl,
            ErrorCode::NodeCapacityExceeded,
            ErrorCode::EmitBlocked,
            ErrorCode::PdfEmitFailed,
            ErrorCode::PptxEmitFailed,
            ErrorCode::InvalidPptxOptions,
            ErrorCode::InvalidPageSelector,
            ErrorCode::MissingChartTheme,
            ErrorCode::InvalidChart,
        ];

        assert_eq!(all_codes.len(), 35);

        for code in all_codes {
            let expected = match serde_json::to_value(code) {
                Ok(serde_json::Value::String(s)) => s,
                other => panic!("expected string serialization for {code:?}, got {other:?}"),
            };
            assert_eq!(error_code_str(code), expected);
        }
    }

    #[test]
    fn wasm_error_payload_preserves_f10_error_code_path_and_message() {
        let ast_err = F10Error::UnknownTheme {
            ast_path: "pages[0].theme".to_owned(),
            theme: "dark".to_owned(),
        };
        let payload = WasmErrorPayload::from(ast_err);
        assert_eq!(payload.code, ErrorCode::UnknownTheme);
        assert_eq!(payload.ast_path.as_deref(), Some("pages[0].theme"));
        assert!(payload.message.contains("dark"));

        let Some(one) = NonZeroUsize::new(1) else {
            panic!("1 is non-zero");
        };
        let non_ast_err = F10Error::EmitBlocked {
            target: EmitTarget::Pdf,
            error_count: one,
        };
        let payload = WasmErrorPayload::from(non_ast_err);
        assert_eq!(payload.code, ErrorCode::EmitBlocked);
        assert_eq!(payload.ast_path, None);
        assert!(payload.message.contains("1 hard layout error"));

        let Err(serde_err) =
            serde_json::from_value::<MarkdownView>(serde_json::Value::String("html".to_owned()))
        else {
            panic!("invalid view must fail deserialization");
        };
        let view_err = WasmErrorPayload::invalid_markdown_view("html", &serde_err);
        assert_eq!(view_err.code, ErrorCode::InvalidValue);
        assert_eq!(view_err.ast_path, None);
        assert!(view_err.message.contains("html"));
        assert!(view_err.message.contains("layout"));

        let bytes_err = WasmErrorPayload::invalid_bytes_arg("bytes");
        assert_eq!(bytes_err.code, ErrorCode::InvalidValue);
        assert_eq!(bytes_err.ast_path, None);
        assert!(bytes_err.message.contains("Uint8Array"));
    }

    #[test]
    fn format_error_payload_maps_every_variant_without_ast_path() {
        use f10_core::format::FormatError;

        let cases = [
            (
                FormatError::ControlCharacter { code_point: 0x0A },
                ErrorCode::ControlCharacter,
            ),
            (
                FormatError::InvalidSyntax {
                    input: "bad".to_owned(),
                },
                ErrorCode::InvalidValue,
            ),
            (
                FormatError::PrecisionOnInteger {
                    input: "{:.1d}".to_owned(),
                },
                ErrorCode::InvalidValue,
            ),
            (
                FormatError::PrecisionOutOfRange { decimals: 101 },
                ErrorCode::InvalidValue,
            ),
            (FormatError::NonFiniteValue, ErrorCode::InvalidValue),
            (FormatError::PercentageOverflow, ErrorCode::InvalidValue),
        ];

        for (err, expected_code) in cases {
            let expected_msg = err.to_string();
            let payload = WasmErrorPayload::from(err);
            assert_eq!(payload.code, expected_code);
            assert_eq!(payload.ast_path, None);
            assert_eq!(payload.message, expected_msg);
            assert!(!payload.message.is_empty());
        }
    }
}
