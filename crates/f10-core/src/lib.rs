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
    ArrowheadReveal, CaptionCheckEntry, CaptionCheckEntryResult, CaptionCheckReport,
    CaptionCheckRequest, CaptionDiagnostic, CaptionDiagnosticCode, CaptionMode, CaptionOverlay,
    CaptionStyle, ChartMarkKind, ChartMarkTargetInfo, ChartTargetEntry, ChartTargets, ClipOverride,
    CompiledDocument, DebugPdfOptions, DiagramBusBranchTargetInfo, DiagramConnectorLabelTargetInfo,
    DiagramConnectorTargetInfo, DiagramTargets, DocumentSummary, DocumentTargets, EmphasisBox,
    EmphasisBoxRegion, FrameState, FrameTarget, ImageTransform, ListItemTargetInfo, ListTargets,
    MarkdownOptions, MarkdownView, MarkerReveal, NodeTargetInfo, PageSelector, PageSummary,
    PageTargets, PptxOptions, RasterFrame, RasterOptions, RasterSession, RasterSize, SafeZoneRect,
    SankeyStageTargetInfo, SlideDirection, StrokeReveal, StrokeRevealMode, TableBodyRowTargetInfo,
    TableColumnTargetInfo, TableRowTargetInfo, TableTargets, TargetNodeDetail, TargetNodeKind,
    TargetOverride, TextCursor, TextReveal, TextRevealCutoff, TextRevealUnit, Transform2D,
    TransformAnchor, TransitionKind, TransitionSpec, WipeDirection, WrapperDisplay, compile,
};
pub use diagnostic::{Diagnostic, DiagnosticCode, Severity, sort_diagnostics};
pub use error::{EmitTarget, ErrorCode, F10Error, FontRegistryResource, NestedInlineKind};
pub use fonts::{FontAxisInfo, FontBytes, FontFaceInfo, FontSet, FontSlant};
pub use geometry::{GeometryError, GeometryErrorKind, Point, Pt, Rect, Size};
pub use id::{FontBlobId, FontFaceId, NodeId};
pub use images::{ImageAssets, ImageBytes};
pub use spec::{StrokeStyle, TableRowKind, TextAlign};

#[cfg(test)]
#[path = "../tests/common/mod.rs"]
pub(crate) mod test_support;

#[cfg(all(test, feature = "pptx"))]
#[path = "../tests/common/pptx_inspector.rs"]
pub(crate) mod pptx_inspector;
