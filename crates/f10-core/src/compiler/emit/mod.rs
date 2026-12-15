//! Pass 4 deterministic in-memory PDF (`krilla 0.8`) and PPTX (OOXML) emitters.

mod common;
mod pdf;
#[cfg(feature = "pptx")]
mod pptx;

#[cfg(test)]
mod tests;

use indexmap::IndexMap;
use serde::{Deserialize, Serialize};

use crate::compiler::bind::BoundDocument;
#[cfg(feature = "pptx")]
pub(crate) use crate::compiler::emit::pptx::ValidatedFontMap;
use crate::compiler::inspect::DebugPdfOptions;
use crate::compiler::layout::LaidOutDocument;
use crate::diagnostic::Diagnostic;
use crate::error::F10Error;
use crate::fonts::FontSet;

/// Options for `CompiledDocument::emit_pptx`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PptxOptions {
    /// Case-insensitive mapping from source font family name to emitted PowerPoint typeface name.
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub font_map: IndexMap<String, String>,
}

/// Emits a deterministic PDF 1.7 byte buffer from bound IR, solved layout geometry, and cached fonts.
pub(crate) fn emit_pdf(
    doc: &BoundDocument,
    layout: &LaidOutDocument,
    fonts: &FontSet,
) -> Result<Vec<u8>, F10Error> {
    pdf::emit_pdf(doc, layout, fonts)
}

/// Emits a deterministic debug X-Ray PDF byte buffer with pasteboard, status headers, and layout overlays.
pub(crate) fn emit_debug_pdf(
    doc: &BoundDocument,
    layout: &LaidOutDocument,
    diagnostics: &[Diagnostic],
    fonts: &FontSet,
    options: &DebugPdfOptions,
) -> Result<Vec<u8>, F10Error> {
    pdf::debug::emit_debug_pdf(doc, layout, diagnostics, fonts, options)
}

/// Validates `PptxOptions` once into a normalized `ValidatedFontMap`.
#[cfg(feature = "pptx")]
pub(crate) fn validate_pptx_options(options: &PptxOptions) -> Result<ValidatedFontMap, F10Error> {
    pptx::validate_pptx_options(options)
}

/// Emits a deterministic in-memory `.pptx` byte buffer from bound IR, solved layout geometry,
/// registered fonts, and validated PPTX options.
#[cfg(feature = "pptx")]
pub(crate) fn emit_pptx(
    doc: &BoundDocument,
    layout: &LaidOutDocument,
    fonts: &FontSet,
    font_map: &ValidatedFontMap,
) -> Result<Vec<u8>, F10Error> {
    pptx::emit_pptx(doc, layout, fonts, font_map)
}
