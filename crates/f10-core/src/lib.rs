//! Pure in-memory document compiler core for `f10`.

pub(crate) mod charts;
pub(crate) mod compiler;
pub(crate) mod diagnostic;
pub(crate) mod error;
pub(crate) mod fonts;
pub mod format;
pub(crate) mod geometry;
pub(crate) mod id;
pub(crate) mod images;
pub(crate) mod spec;
pub(crate) mod text;

pub use charts::tag::{ChartPart, ChartRole, ChartTarget};
pub use compiler::{
    CompiledDocument, DebugPdfOptions, DocumentSummary, MarkdownOptions, MarkdownView,
    PageSelector, PageSummary, PptxOptions, WrapperDisplay, compile,
};
pub use diagnostic::{Diagnostic, DiagnosticCode, Severity, sort_diagnostics};
pub use error::{EmitTarget, ErrorCode, F10Error, FontRegistryResource, NestedInlineKind};
pub use fonts::{FontAxisInfo, FontBytes, FontFaceInfo, FontSet, FontSlant};
pub use geometry::{GeometryError, GeometryErrorKind, Point, Pt, Rect, Size};
pub use id::{FontBlobId, FontFaceId, NodeId};
pub use images::{ImageAssets, ImageBytes};

/// Target-inventory DTOs returned by `CompiledDocument::targets`.
pub mod targets {
    pub use crate::compiler::{
        ChartMarkKind, ChartMarkTargetInfo, ChartTargetEntry, ChartTargets,
        DiagramBusBranchTargetInfo, DiagramConnectorLabelTargetInfo, DiagramConnectorTargetInfo,
        DiagramTargets, DocumentTargets, ListItemTargetInfo, ListTargets, NodeTargetInfo,
        PageTargets, SankeyStageTargetInfo, TableBodyRowTargetInfo, TableColumnTargetInfo,
        TableRowTargetInfo, TableTargets, TargetNodeDetail, TargetNodeKind, TextFillSlotInfo,
    };
    pub use crate::spec::TableRowKind;
}

/// Dynamic text-fill and verification DTOs used by `CompiledDocument::check_text_fills` and `FrameState`.
pub mod text_fill {
    pub use crate::compiler::{
        TextFill, TextFillCheckEntry, TextFillCheckEntryResult, TextFillCheckReport,
        TextFillCheckRequest, TextFillDiagnostic, TextFillDiagnosticCode, TextFillFit,
    };
}

/// Pure-Rust rasterization session, frame-state, and transition DTOs.
pub mod raster {
    pub use crate::compiler::{
        CameraRect, CameraSpec, EmphasisBox, EmphasisBoxRegion, FrameState, FrameTarget,
        RasterFrame, RasterOptions, RasterSession, RasterSize, SlideDirection, StrokeReveal,
        TargetOverride, Transform2D, TransformAnchor, TransitionKind, TransitionSpec, WipeBounds,
        WipeReveal,
    };
}

#[cfg(test)]
#[path = "../tests/common/mod.rs"]
pub(crate) mod test_support;

#[cfg(all(test, feature = "pptx"))]
#[path = "../tests/common/pptx_inspector.rs"]
pub(crate) mod pptx_inspector;
