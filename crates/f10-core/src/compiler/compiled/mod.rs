//! Opaque compiled document handle exposing Pass 3 diagnostics, audit summaries, layout maps, and gated PDF emission.

mod markdown;
mod targets;

#[cfg(test)]
mod tests;

use std::collections::BTreeMap;
use std::num::{NonZeroU32, NonZeroUsize};
use std::sync::Arc;

use indexmap::IndexMap;
use serde::{Deserialize, Serialize};

pub use targets::{
    ChartMarkKind, ChartMarkTargetInfo, ChartTargetEntry, ChartTargets, DiagramBusBranchTargetInfo,
    DiagramConnectorLabelTargetInfo, DiagramConnectorTargetInfo, DiagramTargets, DocumentTargets,
    ListItemTargetInfo, ListTargets, NodeTargetInfo, PageTargets, SankeyStageTargetInfo,
    TableBodyRowTargetInfo, TableColumnTargetInfo, TableRowTargetInfo, TableTargets,
    TargetNodeDetail, TargetNodeKind, TextFillSlotInfo,
};

use crate::charts::{ChartPart, ChartRole, ChartTarget};
use crate::compiler::CompiledInner;
use crate::compiler::bind::BoundDocument;
use crate::compiler::emit::{
    self, ArrowheadReveal, ClipOverride, EmphasisBox, EmphasisBoxRegion, FrameState, FrameTarget,
    ImageTransform, MarkerReveal, PptxOptions, RasterFrame, RasterOptions, RasterSession,
    RasterSize, SlideDirection, StrokeReveal, StrokeRevealMode, TargetOverride, TextCursor,
    TextReveal, TextRevealCutoff, TextRevealUnit, Transform2D, TransformAnchor, TransitionKind,
    TransitionSpec, WipeDirection,
};
use crate::compiler::inspect::{DebugPdfOptions, PageSelector, WrapperDisplay};
use crate::compiler::layout::LaidOutDocument;
use crate::compiler::text_fill::{
    self, TextFill, TextFillCheckEntry, TextFillCheckEntryResult, TextFillCheckReport,
    TextFillCheckRequest, TextFillDiagnostic, TextFillDiagnosticCode, TextFillFit,
};
use crate::diagnostic::{Diagnostic, DiagnosticCode, Severity, sort_diagnostics};
use crate::error::{EmitTarget, F10Error};
use crate::fonts::FontSet;
use crate::geometry::Size;

const _: fn() = || {
    fn assert_send_sync<T: Send + Sync + 'static>() {}
    assert_send_sync::<CompiledDocument>();
    assert_send_sync::<MarkdownView>();
    assert_send_sync::<WrapperDisplay>();
    assert_send_sync::<PageSelector>();
    assert_send_sync::<MarkdownOptions>();
    assert_send_sync::<DebugPdfOptions>();
    assert_send_sync::<EmitTarget>();
    assert_send_sync::<PptxOptions>();
    assert_send_sync::<RasterSize>();
    assert_send_sync::<RasterOptions>();
    assert_send_sync::<RasterFrame>();
    assert_send_sync::<RasterSession>();
    assert_send_sync::<PageSummary>();
    assert_send_sync::<DocumentSummary>();
    assert_send_sync::<ChartRole>();
    assert_send_sync::<ChartPart>();
    assert_send_sync::<ChartTarget>();
    assert_send_sync::<FrameTarget>();
    assert_send_sync::<TransformAnchor>();
    assert_send_sync::<Transform2D>();
    assert_send_sync::<WipeDirection>();
    assert_send_sync::<ClipOverride>();
    assert_send_sync::<StrokeRevealMode>();
    assert_send_sync::<ArrowheadReveal>();
    assert_send_sync::<MarkerReveal>();
    assert_send_sync::<StrokeReveal>();
    assert_send_sync::<TextRevealUnit>();
    assert_send_sync::<TextRevealCutoff>();
    assert_send_sync::<TextCursor>();
    assert_send_sync::<TextReveal>();
    assert_send_sync::<ImageTransform>();
    assert_send_sync::<TargetOverride>();
    assert_send_sync::<EmphasisBoxRegion>();
    assert_send_sync::<EmphasisBox>();
    assert_send_sync::<TextFillFit>();
    assert_send_sync::<TextFill>();
    assert_send_sync::<FrameState>();
    assert_send_sync::<SlideDirection>();
    assert_send_sync::<TransitionKind>();
    assert_send_sync::<TransitionSpec>();
    assert_send_sync::<TextFillDiagnosticCode>();
    assert_send_sync::<TextFillCheckEntry>();
    assert_send_sync::<TextFillCheckRequest>();
    assert_send_sync::<TextFillDiagnostic>();
    assert_send_sync::<TextFillCheckEntryResult>();
    assert_send_sync::<TextFillCheckReport>();
    assert_send_sync::<DocumentTargets>();
    assert_send_sync::<PageTargets>();
    assert_send_sync::<TargetNodeKind>();
    assert_send_sync::<TextFillSlotInfo>();
    assert_send_sync::<NodeTargetInfo>();
    assert_send_sync::<TargetNodeDetail>();
    assert_send_sync::<ChartMarkKind>();
    assert_send_sync::<ChartMarkTargetInfo>();
    assert_send_sync::<SankeyStageTargetInfo>();
    assert_send_sync::<ChartTargetEntry>();
    assert_send_sync::<ChartTargets>();
    assert_send_sync::<TableRowTargetInfo>();
    assert_send_sync::<TableBodyRowTargetInfo>();
    assert_send_sync::<TableColumnTargetInfo>();
    assert_send_sync::<TableTargets>();
    assert_send_sync::<ListItemTargetInfo>();
    assert_send_sync::<ListTargets>();
    assert_send_sync::<DiagramConnectorLabelTargetInfo>();
    assert_send_sync::<DiagramBusBranchTargetInfo>();
    assert_send_sync::<DiagramConnectorTargetInfo>();
    assert_send_sync::<DiagramTargets>();
};

/// Markdown inspection view supported by `CompiledDocument::to_markdown`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MarkdownView {
    #[default]
    Layout,
}

/// Filtering and display options for `CompiledDocument::to_markdown`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MarkdownOptions {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pages: Option<Vec<PageSelector>>,
    #[serde(default)]
    pub wrappers: WrapperDisplay,
}

/// Per-page structural and diagnostic summary using 1-based physical page numbers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PageSummary {
    pub page: NonZeroU32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub page_id: Option<String>,
    pub page_number: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bookmark: Option<String>,
    pub theme: String,
    pub size: Size,
    pub node_count: usize,
    pub error_count: usize,
    pub warning_count: usize,
}

/// Whole-document structural, readiness, and diagnostic summary returned by `CompiledDocument::summary`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DocumentSummary {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    pub page_count: usize,
    pub node_count: usize,
    pub error_count: usize,
    pub warning_count: usize,
    pub can_emit_pdf: bool,
    pub diagnostics_by_code: IndexMap<DiagnosticCode, usize>,
    pub pages: Vec<PageSummary>,
}

/// Opaque in-memory compiled document retaining bound AST, solved geometry, diagnostics, and font snapshot.
#[derive(Debug)]
pub struct CompiledDocument {
    inner: Arc<CompiledInner>,
}

impl CompiledDocument {
    pub(crate) fn new(
        doc: BoundDocument,
        layout: LaidOutDocument,
        mut diagnostics: Vec<Diagnostic>,
        fonts: FontSet,
    ) -> Self {
        sort_diagnostics(&mut diagnostics);
        Self {
            inner: Arc::new(CompiledInner {
                doc,
                layout,
                diagnostics,
                fonts,
            }),
        }
    }

    pub(super) fn doc(&self) -> &BoundDocument {
        &self.inner.doc
    }

    pub(super) fn layout(&self) -> &LaidOutDocument {
        &self.inner.layout
    }

    /// Returns deterministically sorted Pass 3 diagnostics collected across all pages.
    pub fn diagnostics(&self) -> &[Diagnostic] {
        &self.inner.diagnostics
    }

    /// Returns `true` when at least one hard (`Severity::Error`) diagnostic is present.
    pub fn has_errors(&self) -> bool {
        self.inner.diagnostics.iter().any(Diagnostic::is_error)
    }

    /// Returns whole-document and per-page counts, geometry, readiness, and canonical diagnostic tallies.
    pub fn summary(&self) -> DocumentSummary {
        let page_count = self.inner.doc.pages.len();
        let mut page_node_counts = vec![0_usize; page_count];
        for node in self.inner.doc.nodes() {
            if let Some(count) = page_node_counts.get_mut(node.page_index) {
                *count += 1;
            }
        }

        let mut error_count = 0_usize;
        let mut warning_count = 0_usize;
        let mut page_errors = vec![0_usize; page_count];
        let mut page_warnings = vec![0_usize; page_count];
        let mut code_counts: BTreeMap<DiagnosticCode, usize> = BTreeMap::new();

        for diag in &self.inner.diagnostics {
            *code_counts.entry(diag.code).or_insert(0) += 1;
            let page_idx = diag
                .page
                .and_then(|p| usize::try_from(p.get()).ok())
                .and_then(|n| n.checked_sub(1));
            match diag.severity {
                Severity::Error => {
                    error_count += 1;
                    if let Some(idx) = page_idx
                        && let Some(slot) = page_errors.get_mut(idx)
                    {
                        *slot += 1;
                    }
                }
                Severity::Warning => {
                    warning_count += 1;
                    if let Some(idx) = page_idx
                        && let Some(slot) = page_warnings.get_mut(idx)
                    {
                        *slot += 1;
                    }
                }
            }
        }

        let pages = self
            .inner
            .doc
            .pages
            .iter()
            .enumerate()
            .map(|(idx, page)| {
                let page_num = u32::try_from(idx + 1)
                    .ok()
                    .and_then(NonZeroU32::new)
                    .unwrap_or(NonZeroU32::MIN);
                PageSummary {
                    page: page_num,
                    page_id: page.id.as_ref().map(|id| id.as_str().to_owned()),
                    page_number: page.page_number.clone(),
                    bookmark: page.bookmark.clone(),
                    theme: page.active_theme.as_str().to_owned(),
                    size: page.size,
                    node_count: page_node_counts.get(idx).copied().unwrap_or(0),
                    error_count: page_errors.get(idx).copied().unwrap_or(0),
                    warning_count: page_warnings.get(idx).copied().unwrap_or(0),
                }
            })
            .collect();

        DocumentSummary {
            title: self.inner.doc.metadata.title.clone(),
            page_count,
            node_count: self.inner.doc.node_count(),
            error_count,
            warning_count,
            can_emit_pdf: error_count == 0,
            diagnostics_by_code: code_counts.into_iter().collect(),
            pages,
        }
    }

    /// Returns the unconditional per-page semantic target inventory of all named (`id`-bearing) nodes.
    pub fn targets(&self) -> DocumentTargets {
        targets::extract_document_targets(self)
    }

    /// Hermetically audits dynamic `TextFill` strings against authored `box -> text` slots and the
    /// document's `FontSet` without requiring rasterization (`--no-default-features` safe).
    pub fn check_text_fills(
        &self,
        request: &TextFillCheckRequest,
    ) -> Result<TextFillCheckReport, F10Error> {
        text_fill::check_text_fills(
            &self.inner.doc,
            &self.inner.layout,
            &self.inner.fonts,
            request,
        )
    }

    /// Renders a deterministic Markdown audit report for the requested view and page filter.
    pub fn to_markdown(
        &self,
        view: MarkdownView,
        options: &MarkdownOptions,
    ) -> Result<String, F10Error> {
        match view {
            MarkdownView::Layout => markdown::render_layout(self, options),
        }
    }

    fn ensure_emittable(&self, target: EmitTarget) -> Result<(), F10Error> {
        let error_count = self
            .inner
            .diagnostics
            .iter()
            .filter(|diag| diag.is_error())
            .count();
        if let Some(error_count) = NonZeroUsize::new(error_count) {
            return Err(F10Error::EmitBlocked {
                target,
                error_count,
            });
        }
        Ok(())
    }

    /// Emits deterministic in-memory PDF bytes, refusing documents with hard layout errors.
    pub fn emit_pdf(&self) -> Result<Vec<u8>, F10Error> {
        self.ensure_emittable(EmitTarget::Pdf)?;
        emit::emit_pdf(&self.inner.doc, &self.inner.layout, &self.inner.fonts)
    }

    /// Emits deterministic in-memory PPTX bytes, refusing invalid options, hard layout errors,
    /// mixed page sizes, or out-of-range slide dimensions.
    pub fn emit_pptx(&self, options: &PptxOptions) -> Result<Vec<u8>, F10Error> {
        #[cfg(not(feature = "pptx"))]
        {
            let _ = options;
            Err(F10Error::PptxEmitFailed {
                reason: "PPTX support is disabled (enable the `pptx` Cargo feature)".to_owned(),
            })
        }
        #[cfg(feature = "pptx")]
        {
            let font_map = emit::validate_pptx_options(options)?;
            self.ensure_emittable(EmitTarget::Pptx)?;
            emit::emit_pptx(
                &self.inner.doc,
                &self.inner.layout,
                &self.inner.fonts,
                &font_map,
            )
        }
    }

    /// Emits a static resting-state PNG byte buffer for `page` using `options`.
    ///
    /// Refuses invalid options (`INVALID_RASTER_OPTIONS`), invalid page selectors
    /// (`INVALID_PAGE_SELECTOR`), disabled `raster` feature (`RASTER_EMIT_FAILED`),
    /// and documents with hard Pass 3 errors (`EMIT_BLOCKED`).
    pub fn emit_png(
        &self,
        page: &PageSelector,
        options: &RasterOptions,
    ) -> Result<Vec<u8>, F10Error> {
        let mut session = self.raster_session(options)?;
        session.render_png(page, None)
    }

    /// Emits a static resting-state opaque straight-RGBA8 `RasterFrame` for `page` using `options`.
    ///
    /// Refuses invalid options (`INVALID_RASTER_OPTIONS`), invalid page selectors
    /// (`INVALID_PAGE_SELECTOR`), disabled `raster` feature (`RASTER_EMIT_FAILED`),
    /// and documents with hard Pass 3 errors (`EMIT_BLOCKED`).
    pub fn emit_frame(
        &self,
        page: &PageSelector,
        options: &RasterOptions,
    ) -> Result<RasterFrame, F10Error> {
        let mut session = self.raster_session(options)?;
        session.render_frame(page, None)
    }

    /// Opens a stateful resting-state raster session sharing compiled state in `O(1)` via `Arc`.
    ///
    /// Refuses invalid options (`INVALID_RASTER_OPTIONS`) and documents with hard Pass 3 errors
    /// (`EMIT_BLOCKED`); advisory `Warning` diagnostics are permitted.
    pub fn raster_session(&self, options: &RasterOptions) -> Result<RasterSession, F10Error> {
        #[cfg(not(feature = "raster"))]
        {
            let _ = options;
            Err(F10Error::RasterEmitFailed {
                reason: "raster support is disabled (enable the `raster` Cargo feature)".to_owned(),
            })
        }
        #[cfg(feature = "raster")]
        {
            let validated = emit::validate_raster_options(options)?;
            self.ensure_emittable(EmitTarget::Raster)?;
            emit::create_raster_session(Arc::clone(&self.inner), validated)
        }
    }

    /// Emits a deterministic debug X-Ray PDF with pasteboard framing, status header,
    /// layout overlays, and diagnostic markers—permitting documents with Pass 3 errors.
    pub fn emit_debug_pdf(&self, options: &DebugPdfOptions) -> Result<Vec<u8>, F10Error> {
        emit::emit_debug_pdf(
            &self.inner.doc,
            &self.inner.layout,
            &self.inner.diagnostics,
            &self.inner.fonts,
            options,
        )
    }
}
