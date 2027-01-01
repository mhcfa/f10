//! `f10-core` error-payload mapping and JS `F10Error` construction.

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

    pub(crate) fn invalid_blob_index(index: f64) -> Self {
        Self {
            code: ErrorCode::InvalidValue,
            ast_path: None,
            message: format!(
                "invalid font blob index `{index}`: expected non-negative integer <= {}",
                u32::MAX
            ),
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
            &JsValue::from_str(self.code.as_str()),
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

#[cfg(test)]
mod tests {
    use std::num::{NonZeroU32, NonZeroUsize};

    use f10_core::{EmitTarget, ErrorCode, F10Error, MarkdownView};

    use crate::error::WasmErrorPayload;

    #[test]
    fn wasm_error_payload_preserves_f10_error_code_path_and_message() {
        let ast_err = F10Error::UnknownTheme {
            ast_path: "pages[0].theme".to_owned(),
            theme: "dark".to_owned(),
        };
        let payload = WasmErrorPayload::from(ast_err);
        assert_eq!(payload.code, ErrorCode::UnknownTheme);
        assert_eq!(payload.code.as_str(), "UNKNOWN_THEME");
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

        let dup_span_err = F10Error::DuplicateSpanId {
            ast_path: "pages[0].root.runs[1].id".to_owned(),
            page: NonZeroU32::MIN,
            id: "kpi-rev".to_owned(),
        };
        let dup_payload = WasmErrorPayload::from(dup_span_err);
        assert_eq!(dup_payload.code, ErrorCode::DuplicateSpanId);
        assert_eq!(dup_payload.code.as_str(), "DUPLICATE_SPAN_ID");
        assert_eq!(
            dup_payload.ast_path.as_deref(),
            Some("pages[0].root.runs[1].id")
        );
        assert!(dup_payload.message.contains("kpi-rev"));

        let bytes_err = WasmErrorPayload::invalid_bytes_arg("bytes");
        assert_eq!(bytes_err.code, ErrorCode::InvalidValue);
        assert_eq!(bytes_err.ast_path, None);
        assert!(bytes_err.message.contains("Uint8Array"));

        let index_err = WasmErrorPayload::invalid_blob_index(-1.0);
        assert_eq!(index_err.code, ErrorCode::InvalidValue);
        assert_eq!(index_err.ast_path, None);
        assert!(index_err.message.contains("-1"));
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
