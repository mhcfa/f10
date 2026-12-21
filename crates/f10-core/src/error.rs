//! Fail-fast error contract for boundary validation, asset registration, and Pass 4 audit/emission.

use std::fmt;
use std::num::{NonZeroU32, NonZeroUsize};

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

/// Inline run kind that cannot be nested inside itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum NestedInlineKind {
    Link,
    Sup,
}

impl fmt::Display for NestedInlineKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Link => f.write_str("link"),
            Self::Sup => f.write_str("sup"),
        }
    }
}

/// Target output format for `F10Error::EmitBlocked`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum EmitTarget {
    Pdf,
    Pptx,
    Raster,
}

impl fmt::Display for EmitTarget {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Pdf => f.write_str("PDF"),
            Self::Pptx => f.write_str("PPTX"),
            Self::Raster => f.write_str("raster"),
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
    FontRegistryCapacityExceeded,
    InvalidJson,
    EmptyDocument,
    DuplicatePageId,
    ControlCharacter,
    InvalidIdentifier,
    InvalidColor,
    InvalidValue,
    UnknownTheme,
    UnknownColorToken,
    UnknownFontRole,
    UnknownFontFamily,
    UnknownTextStyle,
    UnknownTableStyle,
    UnknownPageRef,
    UnknownImageAsset,
    InvalidImageAsset,
    InvalidBoxSizing,
    InvalidBoxStroke,
    InvalidGrid,
    InvalidTable,
    TableFillConflict,
    NestedInline,
    InvalidLinkUrl,
    NodeCapacityExceeded,
    EmitBlocked,
    PdfEmitFailed,
    PptxEmitFailed,
    InvalidPptxOptions,
    InvalidPageSelector,
    MissingChartTheme,
    InvalidChart,
    DuplicateAnchor,
    UnknownAnchor,
    InvalidDiagram,
    DuplicateNodeId,
    RasterEmitFailed,
    InvalidRasterOptions,
    InvalidFrameState,
    DuplicateSpanId,
}

impl ErrorCode {
    /// Returns the canonical `SCREAMING_SNAKE_CASE` wire string for this error code.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::InvalidGeometry => "INVALID_GEOMETRY",
            Self::EmptyFontData => "EMPTY_FONT_DATA",
            Self::InvalidFont => "INVALID_FONT",
            Self::FontRegistryCapacityExceeded => "FONT_REGISTRY_CAPACITY_EXCEEDED",
            Self::InvalidJson => "INVALID_JSON",
            Self::EmptyDocument => "EMPTY_DOCUMENT",
            Self::DuplicatePageId => "DUPLICATE_PAGE_ID",
            Self::ControlCharacter => "CONTROL_CHARACTER",
            Self::InvalidIdentifier => "INVALID_IDENTIFIER",
            Self::InvalidColor => "INVALID_COLOR",
            Self::InvalidValue => "INVALID_VALUE",
            Self::UnknownTheme => "UNKNOWN_THEME",
            Self::UnknownColorToken => "UNKNOWN_COLOR_TOKEN",
            Self::UnknownFontRole => "UNKNOWN_FONT_ROLE",
            Self::UnknownFontFamily => "UNKNOWN_FONT_FAMILY",
            Self::UnknownTextStyle => "UNKNOWN_TEXT_STYLE",
            Self::UnknownTableStyle => "UNKNOWN_TABLE_STYLE",
            Self::UnknownPageRef => "UNKNOWN_PAGE_REF",
            Self::UnknownImageAsset => "UNKNOWN_IMAGE_ASSET",
            Self::InvalidImageAsset => "INVALID_IMAGE_ASSET",
            Self::InvalidBoxSizing => "INVALID_BOX_SIZING",
            Self::InvalidBoxStroke => "INVALID_BOX_STROKE",
            Self::InvalidGrid => "INVALID_GRID",
            Self::InvalidTable => "INVALID_TABLE",
            Self::TableFillConflict => "TABLE_FILL_CONFLICT",
            Self::NestedInline => "NESTED_INLINE",
            Self::InvalidLinkUrl => "INVALID_LINK_URL",
            Self::NodeCapacityExceeded => "NODE_CAPACITY_EXCEEDED",
            Self::EmitBlocked => "EMIT_BLOCKED",
            Self::PdfEmitFailed => "PDF_EMIT_FAILED",
            Self::PptxEmitFailed => "PPTX_EMIT_FAILED",
            Self::InvalidPptxOptions => "INVALID_PPTX_OPTIONS",
            Self::InvalidPageSelector => "INVALID_PAGE_SELECTOR",
            Self::MissingChartTheme => "MISSING_CHART_THEME",
            Self::InvalidChart => "INVALID_CHART",
            Self::DuplicateAnchor => "DUPLICATE_ANCHOR",
            Self::UnknownAnchor => "UNKNOWN_ANCHOR",
            Self::InvalidDiagram => "INVALID_DIAGRAM",
            Self::DuplicateNodeId => "DUPLICATE_NODE_ID",
            Self::RasterEmitFailed => "RASTER_EMIT_FAILED",
            Self::InvalidRasterOptions => "INVALID_RASTER_OPTIONS",
            Self::InvalidFrameState => "INVALID_FRAME_STATE",
            Self::DuplicateSpanId => "DUPLICATE_SPAN_ID",
        }
    }
}

/// Fail-fast error returned by geometry constructors, font registration, Pass 1–2 validation, and Pass 4 audit/emission.
#[derive(Debug, thiserror::Error)]
pub enum F10Error {
    #[error("{0}")]
    InvalidGeometry(#[from] GeometryError),
    #[error("font data is empty")]
    EmptyFontData,
    #[error("invalid font data: {reason}")]
    InvalidFont { reason: String },
    #[error("font registry {resource} capacity exceeded")]
    FontRegistryCapacityExceeded { resource: FontRegistryResource },
    #[error("invalid document JSON: {message}")]
    InvalidJson { message: String },
    #[error("document must contain at least one page")]
    EmptyDocument,
    #[error("duplicate page id `{page_id}` at `{ast_path}`")]
    DuplicatePageId { ast_path: String, page_id: String },
    #[error("forbidden control character U+{code_point:04X} at `{ast_path}`")]
    ControlCharacter { ast_path: String, code_point: u32 },
    #[error("invalid identifier at `{ast_path}`: {reason}")]
    InvalidIdentifier { ast_path: String, reason: String },
    #[error("invalid color `{value}` at `{ast_path}`")]
    InvalidColor { ast_path: String, value: String },
    #[error("invalid value at `{ast_path}`: {reason}")]
    InvalidValue { ast_path: String, reason: String },
    #[error("unknown theme `{theme}` at `{ast_path}`")]
    UnknownTheme { ast_path: String, theme: String },
    #[error("unknown color token `{token}` in theme `{theme}` at `{ast_path}`")]
    UnknownColorToken {
        ast_path: String,
        theme: String,
        token: String,
    },
    #[error("unknown font role `{role}` in theme `{theme}` at `{ast_path}`")]
    UnknownFontRole {
        ast_path: String,
        theme: String,
        role: String,
    },
    #[error("unknown font family `{family}` for role `{role}` in theme `{theme}` at `{ast_path}`")]
    UnknownFontFamily {
        ast_path: String,
        theme: String,
        role: String,
        family: String,
    },
    #[error("unknown text style `{style}` in theme `{theme}` at `{ast_path}`")]
    UnknownTextStyle {
        ast_path: String,
        theme: String,
        style: String,
    },
    #[error("unknown table style `{style}` in theme `{theme}` at `{ast_path}`")]
    UnknownTableStyle {
        ast_path: String,
        theme: String,
        style: String,
    },
    #[error("unknown page reference `{target_id}` at `{ast_path}`")]
    UnknownPageRef { ast_path: String, target_id: String },
    #[error("unknown image asset `{key}` at `{ast_path}`")]
    UnknownImageAsset { ast_path: String, key: String },
    #[error("invalid image asset `{key}` at `{ast_path}`: {reason}")]
    InvalidImageAsset {
        ast_path: String,
        key: String,
        reason: String,
    },
    #[error("invalid box sizing at `{ast_path}`: {reason}")]
    InvalidBoxSizing { ast_path: String, reason: String },
    #[error("invalid box stroke at `{ast_path}`: {reason}")]
    InvalidBoxStroke { ast_path: String, reason: String },
    #[error("invalid grid at `{ast_path}`: {reason}")]
    InvalidGrid { ast_path: String, reason: String },
    #[error("invalid table at `{ast_path}`: {reason}")]
    InvalidTable { ast_path: String, reason: String },
    #[error(
        "table fill conflict at row {row} col {col} at `{ast_path}`: explicit row.fill and column.fill both set without cell.fill override"
    )]
    TableFillConflict {
        ast_path: String,
        row: usize,
        col: usize,
    },
    #[error("nested `{kind}` inline run is forbidden at `{ast_path}`")]
    NestedInline {
        ast_path: String,
        kind: NestedInlineKind,
    },
    #[error("invalid link url `{href}` at `{ast_path}`: {reason}")]
    InvalidLinkUrl {
        ast_path: String,
        href: String,
        reason: String,
    },
    #[error("node arena capacity exceeded")]
    NodeCapacityExceeded,
    #[error(
        "cannot emit {target}: document has {error_count} hard layout {}",
        if error_count.get() == 1 { "error" } else { "errors" }
    )]
    EmitBlocked {
        target: EmitTarget,
        error_count: NonZeroUsize,
    },
    #[error("PDF emission failed: {reason}")]
    PdfEmitFailed { reason: String },
    #[error("PPTX emission failed: {reason}")]
    PptxEmitFailed { reason: String },
    #[error("invalid PPTX options: {reason}")]
    InvalidPptxOptions { reason: String },
    #[error("invalid page selector `{selector}`: {reason}")]
    InvalidPageSelector { selector: String, reason: String },
    #[error("theme `{theme}` has no `chart` configuration required by chart at `{ast_path}`")]
    MissingChartTheme { ast_path: String, theme: String },
    #[error("invalid chart at `{ast_path}`: {reason}")]
    InvalidChart { ast_path: String, reason: String },
    #[error("duplicate anchor `{anchor}` at `{ast_path}`")]
    DuplicateAnchor { ast_path: String, anchor: String },
    #[error("unknown anchor `{anchor}` at `{ast_path}`")]
    UnknownAnchor { ast_path: String, anchor: String },
    #[error("invalid diagram at `{ast_path}`: {reason}")]
    InvalidDiagram { ast_path: String, reason: String },
    #[error("duplicate node id `{node_id}` at `{ast_path}`")]
    DuplicateNodeId { ast_path: String, node_id: String },
    #[error("raster emission failed: {reason}")]
    RasterEmitFailed { reason: String },
    #[error("invalid raster options: {reason}")]
    InvalidRasterOptions { reason: String },
    #[error("invalid frame state: {reason}")]
    InvalidFrameState { reason: String },
    #[error("duplicate span id `{id}` on page {page} at `{ast_path}`")]
    DuplicateSpanId {
        ast_path: String,
        page: NonZeroU32,
        id: String,
    },
}

impl F10Error {
    /// Returns the stable machine-readable error code for this error.
    pub fn code(&self) -> ErrorCode {
        match self {
            Self::InvalidGeometry(_) => ErrorCode::InvalidGeometry,
            Self::EmptyFontData => ErrorCode::EmptyFontData,
            Self::InvalidFont { .. } => ErrorCode::InvalidFont,
            Self::FontRegistryCapacityExceeded { .. } => ErrorCode::FontRegistryCapacityExceeded,
            Self::InvalidJson { .. } => ErrorCode::InvalidJson,
            Self::EmptyDocument => ErrorCode::EmptyDocument,
            Self::DuplicatePageId { .. } => ErrorCode::DuplicatePageId,
            Self::ControlCharacter { .. } => ErrorCode::ControlCharacter,
            Self::InvalidIdentifier { .. } => ErrorCode::InvalidIdentifier,
            Self::InvalidColor { .. } => ErrorCode::InvalidColor,
            Self::InvalidValue { .. } => ErrorCode::InvalidValue,
            Self::UnknownTheme { .. } => ErrorCode::UnknownTheme,
            Self::UnknownColorToken { .. } => ErrorCode::UnknownColorToken,
            Self::UnknownFontRole { .. } => ErrorCode::UnknownFontRole,
            Self::UnknownFontFamily { .. } => ErrorCode::UnknownFontFamily,
            Self::UnknownTextStyle { .. } => ErrorCode::UnknownTextStyle,
            Self::UnknownTableStyle { .. } => ErrorCode::UnknownTableStyle,
            Self::UnknownPageRef { .. } => ErrorCode::UnknownPageRef,
            Self::UnknownImageAsset { .. } => ErrorCode::UnknownImageAsset,
            Self::InvalidImageAsset { .. } => ErrorCode::InvalidImageAsset,
            Self::InvalidBoxSizing { .. } => ErrorCode::InvalidBoxSizing,
            Self::InvalidBoxStroke { .. } => ErrorCode::InvalidBoxStroke,
            Self::InvalidGrid { .. } => ErrorCode::InvalidGrid,
            Self::InvalidTable { .. } => ErrorCode::InvalidTable,
            Self::TableFillConflict { .. } => ErrorCode::TableFillConflict,
            Self::NestedInline { .. } => ErrorCode::NestedInline,
            Self::InvalidLinkUrl { .. } => ErrorCode::InvalidLinkUrl,
            Self::NodeCapacityExceeded => ErrorCode::NodeCapacityExceeded,
            Self::EmitBlocked { .. } => ErrorCode::EmitBlocked,
            Self::PdfEmitFailed { .. } => ErrorCode::PdfEmitFailed,
            Self::PptxEmitFailed { .. } => ErrorCode::PptxEmitFailed,
            Self::InvalidPptxOptions { .. } => ErrorCode::InvalidPptxOptions,
            Self::InvalidPageSelector { .. } => ErrorCode::InvalidPageSelector,
            Self::MissingChartTheme { .. } => ErrorCode::MissingChartTheme,
            Self::InvalidChart { .. } => ErrorCode::InvalidChart,
            Self::DuplicateAnchor { .. } => ErrorCode::DuplicateAnchor,
            Self::UnknownAnchor { .. } => ErrorCode::UnknownAnchor,
            Self::InvalidDiagram { .. } => ErrorCode::InvalidDiagram,
            Self::DuplicateNodeId { .. } => ErrorCode::DuplicateNodeId,
            Self::RasterEmitFailed { .. } => ErrorCode::RasterEmitFailed,
            Self::InvalidRasterOptions { .. } => ErrorCode::InvalidRasterOptions,
            Self::InvalidFrameState { .. } => ErrorCode::InvalidFrameState,
            Self::DuplicateSpanId { .. } => ErrorCode::DuplicateSpanId,
        }
    }

    /// Returns the 0-based JSON AST path associated with this error, if any.
    pub fn ast_path(&self) -> Option<&str> {
        match self {
            Self::InvalidGeometry(_)
            | Self::EmptyFontData
            | Self::InvalidFont { .. }
            | Self::FontRegistryCapacityExceeded { .. }
            | Self::InvalidJson { .. }
            | Self::NodeCapacityExceeded
            | Self::EmitBlocked { .. }
            | Self::PdfEmitFailed { .. }
            | Self::PptxEmitFailed { .. }
            | Self::InvalidPptxOptions { .. }
            | Self::InvalidPageSelector { .. }
            | Self::RasterEmitFailed { .. }
            | Self::InvalidRasterOptions { .. }
            | Self::InvalidFrameState { .. } => None,
            Self::EmptyDocument => Some("pages"),
            Self::DuplicatePageId { ast_path, .. }
            | Self::ControlCharacter { ast_path, .. }
            | Self::InvalidIdentifier { ast_path, .. }
            | Self::InvalidColor { ast_path, .. }
            | Self::InvalidValue { ast_path, .. }
            | Self::UnknownTheme { ast_path, .. }
            | Self::UnknownColorToken { ast_path, .. }
            | Self::UnknownFontRole { ast_path, .. }
            | Self::UnknownFontFamily { ast_path, .. }
            | Self::UnknownTextStyle { ast_path, .. }
            | Self::UnknownTableStyle { ast_path, .. }
            | Self::UnknownPageRef { ast_path, .. }
            | Self::UnknownImageAsset { ast_path, .. }
            | Self::InvalidImageAsset { ast_path, .. }
            | Self::InvalidBoxSizing { ast_path, .. }
            | Self::InvalidBoxStroke { ast_path, .. }
            | Self::InvalidGrid { ast_path, .. }
            | Self::InvalidTable { ast_path, .. }
            | Self::TableFillConflict { ast_path, .. }
            | Self::NestedInline { ast_path, .. }
            | Self::InvalidLinkUrl { ast_path, .. }
            | Self::MissingChartTheme { ast_path, .. }
            | Self::InvalidChart { ast_path, .. }
            | Self::DuplicateAnchor { ast_path, .. }
            | Self::UnknownAnchor { ast_path, .. }
            | Self::InvalidDiagram { ast_path, .. }
            | Self::DuplicateNodeId { ast_path, .. }
            | Self::DuplicateSpanId { ast_path, .. } => Some(ast_path.as_str()),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::error::Error;
    use std::num::{NonZeroU32, NonZeroUsize};

    use crate::error::{EmitTarget, ErrorCode, F10Error, FontRegistryResource, NestedInlineKind};
    use crate::geometry::{GeometryError, GeometryErrorKind};

    #[test]
    fn error_variants_map_to_expected_codes_paths_and_messages() {
        let geom_err = GeometryError {
            field: "width",
            value: -4.0,
            kind: GeometryErrorKind::Negative,
        };
        let err: F10Error = geom_err.into();
        assert_eq!(err.code(), ErrorCode::InvalidGeometry);
        assert_eq!(err.ast_path(), None);
        assert!(err.source().is_some());
        assert!(err.to_string().contains("width"));

        let cases: Vec<(F10Error, ErrorCode, &str, Option<&str>, &str)> = vec![
            (
                F10Error::EmptyFontData,
                ErrorCode::EmptyFontData,
                "\"EMPTY_FONT_DATA\"",
                None,
                "empty",
            ),
            (
                F10Error::InvalidFont {
                    reason: "bad header".to_owned(),
                },
                ErrorCode::InvalidFont,
                "\"INVALID_FONT\"",
                None,
                "bad header",
            ),
            (
                F10Error::FontRegistryCapacityExceeded {
                    resource: FontRegistryResource::Blobs,
                },
                ErrorCode::FontRegistryCapacityExceeded,
                "\"FONT_REGISTRY_CAPACITY_EXCEEDED\"",
                None,
                "blobs",
            ),
            (
                F10Error::InvalidJson {
                    message: "expected value".to_owned(),
                },
                ErrorCode::InvalidJson,
                "\"INVALID_JSON\"",
                None,
                "expected value",
            ),
            (
                F10Error::EmptyDocument,
                ErrorCode::EmptyDocument,
                "\"EMPTY_DOCUMENT\"",
                Some("pages"),
                "at least one page",
            ),
            (
                F10Error::DuplicatePageId {
                    ast_path: "pages[1].id".to_owned(),
                    page_id: "cover".to_owned(),
                },
                ErrorCode::DuplicatePageId,
                "\"DUPLICATE_PAGE_ID\"",
                Some("pages[1].id"),
                "cover",
            ),
            (
                F10Error::ControlCharacter {
                    ast_path: "metadata.title".to_owned(),
                    code_point: 0x0009,
                },
                ErrorCode::ControlCharacter,
                "\"CONTROL_CHARACTER\"",
                Some("metadata.title"),
                "U+0009",
            ),
            (
                F10Error::InvalidIdentifier {
                    ast_path: "pages[0].id".to_owned(),
                    reason: "must not contain '#'".to_owned(),
                },
                ErrorCode::InvalidIdentifier,
                "\"INVALID_IDENTIFIER\"",
                Some("pages[0].id"),
                "must not contain '#'",
            ),
            (
                F10Error::InvalidColor {
                    ast_path: "themes[\"light\"].colors[\"ink\"]".to_owned(),
                    value: "#fff".to_owned(),
                },
                ErrorCode::InvalidColor,
                "\"INVALID_COLOR\"",
                Some("themes[\"light\"].colors[\"ink\"]"),
                "#fff",
            ),
            (
                F10Error::InvalidValue {
                    ast_path: "defaultPageSize.width".to_owned(),
                    reason: "must be positive".to_owned(),
                },
                ErrorCode::InvalidValue,
                "\"INVALID_VALUE\"",
                Some("defaultPageSize.width"),
                "must be positive",
            ),
            (
                F10Error::UnknownTheme {
                    ast_path: "defaultTheme".to_owned(),
                    theme: "missing".to_owned(),
                },
                ErrorCode::UnknownTheme,
                "\"UNKNOWN_THEME\"",
                Some("defaultTheme"),
                "missing",
            ),
            (
                F10Error::UnknownColorToken {
                    ast_path: "pages[0].fill.color".to_owned(),
                    theme: "light".to_owned(),
                    token: "brand".to_owned(),
                },
                ErrorCode::UnknownColorToken,
                "\"UNKNOWN_COLOR_TOKEN\"",
                Some("pages[0].fill.color"),
                "brand",
            ),
            (
                F10Error::UnknownFontRole {
                    ast_path: "themes[\"light\"].textStyles[\"body\"].fontRole".to_owned(),
                    theme: "light".to_owned(),
                    role: "serif".to_owned(),
                },
                ErrorCode::UnknownFontRole,
                "\"UNKNOWN_FONT_ROLE\"",
                Some("themes[\"light\"].textStyles[\"body\"].fontRole"),
                "serif",
            ),
            (
                F10Error::UnknownFontFamily {
                    ast_path: "themes[\"light\"].fonts[\"sans\"][0]".to_owned(),
                    theme: "light".to_owned(),
                    role: "sans".to_owned(),
                    family: "Arial".to_owned(),
                },
                ErrorCode::UnknownFontFamily,
                "\"UNKNOWN_FONT_FAMILY\"",
                Some("themes[\"light\"].fonts[\"sans\"][0]"),
                "unknown font family `Arial` for role `sans` in theme `light` at `themes[\"light\"].fonts[\"sans\"][0]`",
            ),
            (
                F10Error::UnknownTextStyle {
                    ast_path: "pages[0].root.textStyle".to_owned(),
                    theme: "light".to_owned(),
                    style: "h1".to_owned(),
                },
                ErrorCode::UnknownTextStyle,
                "\"UNKNOWN_TEXT_STYLE\"",
                Some("pages[0].root.textStyle"),
                "h1",
            ),
            (
                F10Error::UnknownTableStyle {
                    ast_path: "pages[0].root.tableStyle".to_owned(),
                    theme: "light".to_owned(),
                    style: "financial".to_owned(),
                },
                ErrorCode::UnknownTableStyle,
                "\"UNKNOWN_TABLE_STYLE\"",
                Some("pages[0].root.tableStyle"),
                "financial",
            ),
            (
                F10Error::UnknownPageRef {
                    ast_path: "pages[0].root.runs[0].targetId".to_owned(),
                    target_id: "appendix".to_owned(),
                },
                ErrorCode::UnknownPageRef,
                "\"UNKNOWN_PAGE_REF\"",
                Some("pages[0].root.runs[0].targetId"),
                "appendix",
            ),
            (
                F10Error::UnknownImageAsset {
                    ast_path: "pages[0].root.key".to_owned(),
                    key: "hero".to_owned(),
                },
                ErrorCode::UnknownImageAsset,
                "\"UNKNOWN_IMAGE_ASSET\"",
                Some("pages[0].root.key"),
                "hero",
            ),
            (
                F10Error::InvalidImageAsset {
                    ast_path: "pages[0].root.key".to_owned(),
                    key: "hero".to_owned(),
                    reason: "corrupt PNG".to_owned(),
                },
                ErrorCode::InvalidImageAsset,
                "\"INVALID_IMAGE_ASSET\"",
                Some("pages[0].root.key"),
                "corrupt PNG",
            ),
            (
                F10Error::InvalidBoxSizing {
                    ast_path: "pages[0].root".to_owned(),
                    reason: "width and maxWidth cannot be combined".to_owned(),
                },
                ErrorCode::InvalidBoxSizing,
                "\"INVALID_BOX_SIZING\"",
                Some("pages[0].root"),
                "maxWidth",
            ),
            (
                F10Error::InvalidBoxStroke {
                    ast_path: "pages[0].root".to_owned(),
                    reason: "per-side stroke requires radius 0".to_owned(),
                },
                ErrorCode::InvalidBoxStroke,
                "\"INVALID_BOX_STROKE\"",
                Some("pages[0].root"),
                "radius 0",
            ),
            (
                F10Error::InvalidGrid {
                    ast_path: "pages[0].root.columns".to_owned(),
                    reason: "grid `columns` must contain at least one track".to_owned(),
                },
                ErrorCode::InvalidGrid,
                "\"INVALID_GRID\"",
                Some("pages[0].root.columns"),
                "at least one track",
            ),
            (
                F10Error::InvalidTable {
                    ast_path: "pages[0].root.columns".to_owned(),
                    reason: "table `columns` must contain at least one column".to_owned(),
                },
                ErrorCode::InvalidTable,
                "\"INVALID_TABLE\"",
                Some("pages[0].root.columns"),
                "at least one column",
            ),
            (
                F10Error::TableFillConflict {
                    ast_path: "pages[0].root.rows[1].cells[2]".to_owned(),
                    row: 1,
                    col: 2,
                },
                ErrorCode::TableFillConflict,
                "\"TABLE_FILL_CONFLICT\"",
                Some("pages[0].root.rows[1].cells[2]"),
                "row 1 col 2",
            ),
            (
                F10Error::NestedInline {
                    ast_path: "pages[0].root.runs[0].runs[0]".to_owned(),
                    kind: NestedInlineKind::Link,
                },
                ErrorCode::NestedInline,
                "\"NESTED_INLINE\"",
                Some("pages[0].root.runs[0].runs[0]"),
                "link",
            ),
            (
                F10Error::InvalidLinkUrl {
                    ast_path: "pages[0].root.runs[0].href".to_owned(),
                    href: "javascript:alert(1)".to_owned(),
                    reason: "unsupported scheme".to_owned(),
                },
                ErrorCode::InvalidLinkUrl,
                "\"INVALID_LINK_URL\"",
                Some("pages[0].root.runs[0].href"),
                "javascript:alert(1)",
            ),
            (
                F10Error::NodeCapacityExceeded,
                ErrorCode::NodeCapacityExceeded,
                "\"NODE_CAPACITY_EXCEEDED\"",
                None,
                "capacity exceeded",
            ),
            (
                F10Error::EmitBlocked {
                    target: EmitTarget::Pdf,
                    error_count: NonZeroUsize::new(1).unwrap(),
                },
                ErrorCode::EmitBlocked,
                "\"EMIT_BLOCKED\"",
                None,
                "cannot emit PDF: document has 1 hard layout error",
            ),
            (
                F10Error::EmitBlocked {
                    target: EmitTarget::Pdf,
                    error_count: NonZeroUsize::new(3).unwrap(),
                },
                ErrorCode::EmitBlocked,
                "\"EMIT_BLOCKED\"",
                None,
                "cannot emit PDF: document has 3 hard layout errors",
            ),
            (
                F10Error::EmitBlocked {
                    target: EmitTarget::Pptx,
                    error_count: NonZeroUsize::new(1).unwrap(),
                },
                ErrorCode::EmitBlocked,
                "\"EMIT_BLOCKED\"",
                None,
                "cannot emit PPTX: document has 1 hard layout error",
            ),
            (
                F10Error::EmitBlocked {
                    target: EmitTarget::Pptx,
                    error_count: NonZeroUsize::new(2).unwrap(),
                },
                ErrorCode::EmitBlocked,
                "\"EMIT_BLOCKED\"",
                None,
                "cannot emit PPTX: document has 2 hard layout errors",
            ),
            (
                F10Error::EmitBlocked {
                    target: EmitTarget::Raster,
                    error_count: NonZeroUsize::new(1).unwrap(),
                },
                ErrorCode::EmitBlocked,
                "\"EMIT_BLOCKED\"",
                None,
                "cannot emit raster: document has 1 hard layout error",
            ),
            (
                F10Error::EmitBlocked {
                    target: EmitTarget::Raster,
                    error_count: NonZeroUsize::new(2).unwrap(),
                },
                ErrorCode::EmitBlocked,
                "\"EMIT_BLOCKED\"",
                None,
                "cannot emit raster: document has 2 hard layout errors",
            ),
            (
                F10Error::PdfEmitFailed {
                    reason: "missing cached font".to_owned(),
                },
                ErrorCode::PdfEmitFailed,
                "\"PDF_EMIT_FAILED\"",
                None,
                "PDF emission failed: missing cached font",
            ),
            (
                F10Error::PptxEmitFailed {
                    reason: "mixed page sizes".to_owned(),
                },
                ErrorCode::PptxEmitFailed,
                "\"PPTX_EMIT_FAILED\"",
                None,
                "PPTX emission failed: mixed page sizes",
            ),
            (
                F10Error::InvalidPptxOptions {
                    reason: "blank fontMap key".to_owned(),
                },
                ErrorCode::InvalidPptxOptions,
                "\"INVALID_PPTX_OPTIONS\"",
                None,
                "invalid PPTX options: blank fontMap key",
            ),
            (
                F10Error::InvalidPageSelector {
                    selector: "missing".to_owned(),
                    reason: "no page with this id exists".to_owned(),
                },
                ErrorCode::InvalidPageSelector,
                "\"INVALID_PAGE_SELECTOR\"",
                None,
                "invalid page selector `missing`: no page with this id exists",
            ),
            (
                F10Error::MissingChartTheme {
                    ast_path: "pages[0].root".to_owned(),
                    theme: "light".to_owned(),
                },
                ErrorCode::MissingChartTheme,
                "\"MISSING_CHART_THEME\"",
                Some("pages[0].root"),
                "theme `light` has no `chart` configuration required by chart at `pages[0].root`",
            ),
            (
                F10Error::InvalidChart {
                    ast_path: "pages[0].root.spec.categories".to_owned(),
                    reason: "categories must not be empty".to_owned(),
                },
                ErrorCode::InvalidChart,
                "\"INVALID_CHART\"",
                Some("pages[0].root.spec.categories"),
                "invalid chart at `pages[0].root.spec.categories`: categories must not be empty",
            ),
            (
                F10Error::DuplicateAnchor {
                    ast_path: "pages[0].root.child.children[1].node.anchor".to_owned(),
                    anchor: "step-a".to_owned(),
                },
                ErrorCode::DuplicateAnchor,
                "\"DUPLICATE_ANCHOR\"",
                Some("pages[0].root.child.children[1].node.anchor"),
                "duplicate anchor `step-a` at `pages[0].root.child.children[1].node.anchor`",
            ),
            (
                F10Error::UnknownAnchor {
                    ast_path: "pages[0].root.connectors[0].to.anchor".to_owned(),
                    anchor: "missing".to_owned(),
                },
                ErrorCode::UnknownAnchor,
                "\"UNKNOWN_ANCHOR\"",
                Some("pages[0].root.connectors[0].to.anchor"),
                "unknown anchor `missing` at `pages[0].root.connectors[0].to.anchor`",
            ),
            (
                F10Error::InvalidDiagram {
                    ast_path: "pages[0].root.connectors[0].route".to_owned(),
                    reason: "corridor route requires matching sides".to_owned(),
                },
                ErrorCode::InvalidDiagram,
                "\"INVALID_DIAGRAM\"",
                Some("pages[0].root.connectors[0].route"),
                "invalid diagram at `pages[0].root.connectors[0].route`: corridor route requires matching sides",
            ),
            (
                F10Error::DuplicateNodeId {
                    ast_path: "pages[0].root.children[1].node.id".to_owned(),
                    node_id: "hero-title".to_owned(),
                },
                ErrorCode::DuplicateNodeId,
                "\"DUPLICATE_NODE_ID\"",
                Some("pages[0].root.children[1].node.id"),
                "duplicate node id `hero-title` at `pages[0].root.children[1].node.id`",
            ),
            (
                F10Error::RasterEmitFailed {
                    reason: "canvas exceeds limit".to_owned(),
                },
                ErrorCode::RasterEmitFailed,
                "\"RASTER_EMIT_FAILED\"",
                None,
                "raster emission failed: canvas exceeds limit",
            ),
            (
                F10Error::InvalidRasterOptions {
                    reason: "scale must be positive".to_owned(),
                },
                ErrorCode::InvalidRasterOptions,
                "\"INVALID_RASTER_OPTIONS\"",
                None,
                "invalid raster options: scale must be positive",
            ),
            (
                F10Error::InvalidFrameState {
                    reason: "unknown target id".to_owned(),
                },
                ErrorCode::InvalidFrameState,
                "\"INVALID_FRAME_STATE\"",
                None,
                "invalid frame state: unknown target id",
            ),
            (
                F10Error::DuplicateSpanId {
                    ast_path: "pages[0].root.runs[1].id".to_owned(),
                    page: NonZeroU32::new(1).unwrap(),
                    id: "kpi-rev".to_owned(),
                },
                ErrorCode::DuplicateSpanId,
                "\"DUPLICATE_SPAN_ID\"",
                Some("pages[0].root.runs[1].id"),
                "duplicate span id `kpi-rev` on page 1 at `pages[0].root.runs[1].id`",
            ),
        ];

        for (error, expected_code, expected_json, expected_path, expected_substr) in cases {
            assert_eq!(error.code(), expected_code);
            assert_eq!(serde_json::to_string(&error.code()).unwrap(), expected_json);
            assert_eq!(error.ast_path(), expected_path);
            assert!(
                error.to_string().contains(expected_substr),
                "expected `{}` to contain `{expected_substr}`",
                error
            );
        }

        assert_eq!(
            serde_json::to_string(&FontRegistryResource::Blobs).unwrap(),
            "\"blobs\""
        );
        assert_eq!(
            serde_json::to_string(&FontRegistryResource::Faces).unwrap(),
            "\"faces\""
        );
        assert_eq!(FontRegistryResource::Faces.to_string(), "faces");

        assert_eq!(
            serde_json::to_string(&NestedInlineKind::Link).unwrap(),
            "\"link\""
        );
        assert_eq!(
            serde_json::to_string(&NestedInlineKind::Sup).unwrap(),
            "\"sup\""
        );
        assert_eq!(NestedInlineKind::Link.to_string(), "link");
        assert_eq!(NestedInlineKind::Sup.to_string(), "sup");

        assert_eq!(serde_json::to_string(&EmitTarget::Pdf).unwrap(), "\"pdf\"");
        assert_eq!(
            serde_json::to_string(&EmitTarget::Pptx).unwrap(),
            "\"pptx\""
        );
        assert_eq!(
            serde_json::to_string(&EmitTarget::Raster).unwrap(),
            "\"raster\""
        );
        assert_eq!(EmitTarget::Pdf.to_string(), "PDF");
        assert_eq!(EmitTarget::Pptx.to_string(), "PPTX");
        assert_eq!(EmitTarget::Raster.to_string(), "raster");
    }

    #[test]
    fn error_code_as_str_matches_serde_json_for_every_variant() {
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
            ErrorCode::DuplicateAnchor,
            ErrorCode::UnknownAnchor,
            ErrorCode::InvalidDiagram,
            ErrorCode::DuplicateNodeId,
            ErrorCode::RasterEmitFailed,
            ErrorCode::InvalidRasterOptions,
            ErrorCode::InvalidFrameState,
            ErrorCode::DuplicateSpanId,
        ];

        assert_eq!(all_codes.len(), 43);

        for code in all_codes {
            let expected = match serde_json::to_value(code) {
                Ok(serde_json::Value::String(s)) => s,
                other => panic!("expected string serialization for {code:?}, got {other:?}"),
            };
            assert_eq!(code.as_str(), expected);
        }
    }
}
