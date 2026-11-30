//! Fail-fast error contract for boundary validation and asset registration.

use std::fmt;

use serde::{Deserialize, Serialize};

use crate::geometry::GeometryError;

/// Resource table that exceeded its `u32` capacity inside `FontSet`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FontRegistryResource {
    Blobs,
    Faces,
}

impl fmt::Display for FontRegistryResource {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Blobs => f.write_str("blobs"),
            Self::Faces => f.write_str("faces"),
        }
    }
}

/// Stable machine-readable error code for `F10Error`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ErrorCode {
    InvalidGeometry,
    EmptyFontData,
    InvalidFont,
    UnsupportedVariableFont,
    FontRegistryCapacityExceeded,
}

/// Fail-fast error returned by geometry constructors, font registration, and Pass 1–2 validation.
#[derive(Debug, thiserror::Error)]
pub enum F10Error {
    #[error("{0}")]
    InvalidGeometry(#[from] GeometryError),
    #[error("font data is empty")]
    EmptyFontData,
    #[error("invalid font data: {reason}")]
    InvalidFont { reason: String },
    #[error(
        "unsupported variable font `{family}` (face {face_index}) with variation axes: {}",
        axes.join(", ")
    )]
    UnsupportedVariableFont {
        family: String,
        face_index: u32,
        axes: Vec<String>,
    },
    #[error("font registry {resource} capacity exceeded")]
    FontRegistryCapacityExceeded { resource: FontRegistryResource },
}

impl F10Error {
    /// Returns the stable machine-readable error code for this error.
    pub fn code(&self) -> ErrorCode {
        match self {
            Self::InvalidGeometry(_) => ErrorCode::InvalidGeometry,
            Self::EmptyFontData => ErrorCode::EmptyFontData,
            Self::InvalidFont { .. } => ErrorCode::InvalidFont,
            Self::UnsupportedVariableFont { .. } => ErrorCode::UnsupportedVariableFont,
            Self::FontRegistryCapacityExceeded { .. } => ErrorCode::FontRegistryCapacityExceeded,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::error::Error;

    use crate::error::{ErrorCode, F10Error, FontRegistryResource};
    use crate::geometry::{GeometryError, GeometryErrorKind};

    #[test]
    fn error_variants_map_to_expected_codes_and_messages() {
        let geom_err = GeometryError {
            field: "width",
            value: -4.0,
            kind: GeometryErrorKind::Negative,
        };
        let err: F10Error = geom_err.into();
        assert_eq!(err.code(), ErrorCode::InvalidGeometry);
        assert!(err.source().is_some());
        assert!(err.to_string().contains("width"));

        let empty = F10Error::EmptyFontData;
        assert_eq!(empty.code(), ErrorCode::EmptyFontData);
        assert_eq!(
            serde_json::to_string(&empty.code()).unwrap(),
            "\"EMPTY_FONT_DATA\""
        );

        let invalid = F10Error::InvalidFont {
            reason: "bad header".to_owned(),
        };
        assert_eq!(invalid.code(), ErrorCode::InvalidFont);
        assert!(invalid.to_string().contains("bad header"));

        let variable = F10Error::UnsupportedVariableFont {
            family: "Test Sans".to_owned(),
            face_index: 1,
            axes: vec!["wght".to_owned(), "opsz".to_owned()],
        };
        assert_eq!(variable.code(), ErrorCode::UnsupportedVariableFont);
        assert!(variable.to_string().contains("wght, opsz"));

        let blobs_cap = F10Error::FontRegistryCapacityExceeded {
            resource: FontRegistryResource::Blobs,
        };
        assert_eq!(blobs_cap.code(), ErrorCode::FontRegistryCapacityExceeded);
        assert!(blobs_cap.to_string().contains("blobs"));
        assert_eq!(
            serde_json::to_string(&FontRegistryResource::Blobs).unwrap(),
            "\"blobs\""
        );
        assert_eq!(
            serde_json::to_string(&FontRegistryResource::Faces).unwrap(),
            "\"faces\""
        );
    }
}
