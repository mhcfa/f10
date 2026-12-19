//! Linear 4-pass document compiler pipeline (Pass 1–4 internals).

use std::fmt::Write as _;

pub(crate) mod bind;
pub(crate) mod caption;
pub(crate) mod compiled;
pub(crate) mod emit;
pub(crate) mod ingest;
pub(crate) mod inspect;
pub(crate) mod layout;

pub use caption::{
    CaptionCheckEntry, CaptionCheckEntryResult, CaptionCheckReport, CaptionCheckRequest,
    CaptionDiagnostic, CaptionDiagnosticCode, CaptionMode, CaptionOverlay, CaptionStyle,
    SafeZoneRect,
};
pub use compiled::{
    ChartMarkKind, ChartMarkTargetInfo, ChartTargetEntry, ChartTargets, CompiledDocument,
    DiagramBusBranchTargetInfo, DiagramConnectorLabelTargetInfo, DiagramConnectorTargetInfo,
    DiagramTargets, DocumentSummary, DocumentTargets, ListItemTargetInfo, ListTargets,
    MarkdownOptions, MarkdownView, NodeTargetInfo, PageSummary, PageTargets, SankeyStageTargetInfo,
    TableBodyRowTargetInfo, TableColumnTargetInfo, TableRowTargetInfo, TableTargets,
    TargetNodeDetail, TargetNodeKind,
};
pub use emit::{
    ArrowheadReveal, ClipOverride, EmphasisBox, EmphasisBoxRegion, FrameState, FrameTarget,
    ImageTransform, MarkerReveal, PptxOptions, RasterFrame, RasterOptions, RasterSession,
    RasterSize, SlideDirection, StrokeReveal, StrokeRevealMode, TargetOverride, TextCursor,
    TextReveal, TextRevealCutoff, TextRevealUnit, Transform2D, TransformAnchor, TransitionKind,
    TransitionSpec, WipeDirection,
};
pub use inspect::{DebugPdfOptions, PageSelector, WrapperDisplay};

use crate::diagnostic::Diagnostic;
use crate::error::F10Error;
use crate::fonts::FontSet;
use crate::images::ImageAssets;

/// Shared immutable compiled state owned via `Arc` by `CompiledDocument` and `RasterSession`.
#[derive(Debug)]
pub(crate) struct CompiledInner {
    pub(crate) doc: bind::BoundDocument,
    pub(crate) layout: layout::LaidOutDocument,
    pub(crate) diagnostics: Vec<Diagnostic>,
    pub(crate) fonts: FontSet,
}

/// Compiles canonical `DocumentSpec` JSON against hermetic `FontSet` and `ImageAssets` through Passes 1–3.
pub fn compile(
    spec_json: &str,
    fonts: &FontSet,
    images: &ImageAssets,
) -> Result<CompiledDocument, F10Error> {
    let validated = ingest::ingest_json(spec_json)?;
    let bound = bind::bind_document(validated, fonts, images)?;
    let output = layout::layout_document(&bound, fonts)?;
    Ok(CompiledDocument::new(
        bound,
        output.layout,
        output.diagnostics,
        fonts.clone(),
    ))
}

/// Formats a map-indexed JSON AST path segment with deterministic escaping (e.g., `themes["light"]`).
pub(crate) fn format_map_key(parent: &str, key: &str) -> String {
    let mut out = String::with_capacity(parent.len() + key.len() + 4);
    out.push_str(parent);
    out.push_str("[\"");
    for ch in key.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c.is_control() => {
                let _ = write!(out, "\\u{:04x}", u32::from(c));
            }
            c => out.push(c),
        }
    }
    out.push_str("\"]");
    out
}
