//! Opaque compiled document handle exposing Pass 3 diagnostics and gated Pass 4 PDF emission.

use std::num::NonZeroUsize;

use crate::compiler::bind::BoundDocument;
use crate::compiler::emit;
use crate::compiler::layout::LaidOutDocument;
use crate::diagnostic::Diagnostic;
use crate::error::F10Error;
use crate::fonts::FontSet;

const _: fn() = || {
    fn assert_send_sync<T: Send + Sync>() {}
    assert_send_sync::<CompiledDocument>();
};

/// Opaque in-memory compiled document retaining bound AST, solved geometry, diagnostics, and font snapshot.
#[derive(Debug)]
pub struct CompiledDocument {
    doc: BoundDocument,
    layout: LaidOutDocument,
    diagnostics: Vec<Diagnostic>,
    fonts: FontSet,
}

impl CompiledDocument {
    pub(crate) fn new(
        doc: BoundDocument,
        layout: LaidOutDocument,
        diagnostics: Vec<Diagnostic>,
        fonts: FontSet,
    ) -> Self {
        Self {
            doc,
            layout,
            diagnostics,
            fonts,
        }
    }

    /// Returns deterministically sorted Pass 3 diagnostics collected across all pages.
    pub fn diagnostics(&self) -> &[Diagnostic] {
        &self.diagnostics
    }

    /// Returns `true` when at least one hard (`Severity::Error`) diagnostic is present.
    pub fn has_errors(&self) -> bool {
        self.diagnostics.iter().any(Diagnostic::is_error)
    }

    /// Emits deterministic in-memory PDF bytes, refusing documents with hard layout errors.
    pub fn emit_pdf(&self) -> Result<Vec<u8>, F10Error> {
        let error_count = self
            .diagnostics
            .iter()
            .filter(|diag| diag.is_error())
            .count();
        if let Some(error_count) = NonZeroUsize::new(error_count) {
            return Err(F10Error::EmitBlocked { error_count });
        }
        emit::emit_pdf(&self.doc, &self.layout, &self.fonts)
    }
}
