//! Pure in-memory document compiler core for `f10`.

pub mod diagnostic;
pub mod error;
pub mod fonts;
pub mod geometry;
pub mod id;

pub use diagnostic::{Diagnostic, DiagnosticCode, Severity, sort_diagnostics};
pub use error::{ErrorCode, F10Error, FontRegistryResource};
pub use fonts::{FontBytes, FontFaceInfo, FontSet, FontSlant};
pub use geometry::{GeometryError, GeometryErrorKind, Point, Pt, Rect, Size};
pub use id::{FontBlobId, FontFaceId, NodeId};
