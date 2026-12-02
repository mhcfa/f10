//! Pass 4 deterministic in-memory PDF emitter (`krilla 0.8`).

mod pdf;
#[cfg(feature = "svg")]
mod svg;

#[cfg(test)]
mod tests;

use crate::compiler::bind::BoundDocument;
use crate::compiler::layout::LaidOutDocument;
use crate::error::F10Error;
use crate::fonts::FontSet;

/// Emits a deterministic PDF 1.7 byte buffer from bound IR, solved layout geometry, and cached fonts.
pub(crate) fn emit_pdf(
    doc: &BoundDocument,
    layout: &LaidOutDocument,
    fonts: &FontSet,
) -> Result<Vec<u8>, F10Error> {
    pdf::emit_pdf(doc, layout, fonts)
}
