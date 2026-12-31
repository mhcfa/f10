//! Pass 4 deterministic in-memory PDF (`krilla 0.8`), PPTX (OOXML), and pure-Rust raster/PNG emitters.

mod common;
pub(crate) mod frame;
mod pdf;
#[cfg(feature = "pptx")]
mod pptx;
#[cfg(feature = "raster")]
mod raster;
#[cfg(all(feature = "svg", any(feature = "raster", feature = "pptx")))]
mod svg_raster;

#[cfg(test)]
mod tests;

use std::num::NonZeroU32;
#[cfg(feature = "raster")]
use std::sync::Arc;

use indexmap::IndexMap;
use serde::{Deserialize, Serialize};

#[cfg(feature = "raster")]
use crate::compiler::CompiledInner;
use crate::compiler::bind::BoundDocument;
pub use crate::compiler::emit::frame::{
    CameraRect, CameraSpec, EmphasisBox, EmphasisBoxRegion, EmphasisFillBlend, EmphasisStyle,
    FrameState, FrameTarget, MorphPair, SlideDirection, SpotlightCutout, SpotlightSpec,
    StrokeReveal, SvgDrawFillMode, SvgDrawOrder, TableSection, TargetOverride, Transform2D,
    TransformAnchor, TransitionKind, TransitionSpec, WipeBounds, WipeReveal,
};
#[cfg(feature = "pptx")]
pub(crate) use crate::compiler::emit::pptx::ValidatedFontMap;
#[cfg(feature = "raster")]
pub use crate::compiler::emit::raster::RasterSession;
#[cfg(feature = "raster")]
pub(crate) use crate::compiler::emit::raster::ValidatedRasterOptions;
use crate::compiler::inspect::DebugPdfOptions;
#[cfg(not(feature = "raster"))]
use crate::compiler::inspect::PageSelector;
use crate::compiler::layout::LaidOutDocument;
use crate::diagnostic::Diagnostic;
use crate::error::F10Error;
use crate::fonts::FontSet;

/// Default scale factor (`2.0` -> 144 DPI, exact `1920x1080` for `960x540pt` decks).
pub(crate) const DEFAULT_RASTER_SCALE: f32 = 2.0;

/// Maximum scale factor accepted by `RasterSize::Scale`.
#[cfg(feature = "raster")]
pub(crate) const MAX_RASTER_SCALE: f32 = 64.0;

/// Maximum pixel dimension along either axis (`16,384px`).
#[cfg(any(feature = "raster", all(feature = "svg", feature = "pptx")))]
pub(crate) const MAX_RASTER_EDGE_PX: u32 = 16_384;

/// Maximum RGBA8 canvas buffer budget (`256 MiB`).
#[cfg(any(feature = "raster", all(feature = "svg", feature = "pptx")))]
pub(crate) const MAX_RASTER_CANVAS_BYTES: usize = 256 * 1024 * 1024;

/// Options for `CompiledDocument::emit_pptx`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PptxOptions {
    /// Case-insensitive mapping from source font family name to emitted PowerPoint typeface name.
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub font_map: IndexMap<String, String>,
}

/// Target pixel sizing mode for `CompiledDocument::raster_session`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
pub enum RasterSize {
    /// Uniform `pt -> px` scale factor (default `2.0` -> 144 DPI).
    Scale { scale: f32 },
    /// Fixed pixel canvas with centered uniform `contain` scaling and `Page.fill`-matched mattes.
    Canvas { width: u32, height: u32 },
}

impl Default for RasterSize {
    fn default() -> Self {
        Self::Scale {
            scale: DEFAULT_RASTER_SCALE,
        }
    }
}

/// Options for `CompiledDocument::raster_session`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RasterOptions {
    #[serde(default)]
    pub size: RasterSize,
}

/// Opaque straight-RGBA8 rendered frame (`width * height * 4` bytes, `alpha == 255` everywhere).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RasterFrame {
    width: NonZeroU32,
    height: NonZeroU32,
    pixels: Vec<u8>,
}

impl RasterFrame {
    #[cfg(feature = "raster")]
    pub(crate) fn new(width: NonZeroU32, height: NonZeroU32, pixels: Vec<u8>) -> Self {
        Self {
            width,
            height,
            pixels,
        }
    }

    pub const fn width(&self) -> u32 {
        self.width.get()
    }

    pub const fn height(&self) -> u32 {
        self.height.get()
    }

    pub fn pixels(&self) -> &[u8] {
        &self.pixels
    }

    pub fn into_pixels(self) -> Vec<u8> {
        self.pixels
    }
}

/// Placeholder session type exposed unconditionally when the `raster` Cargo feature is disabled.
#[cfg(not(feature = "raster"))]
#[derive(Debug)]
pub struct RasterSession {
    _private: (),
}

#[cfg(not(feature = "raster"))]
impl RasterSession {
    pub fn page_pixel_size(&self, _page: &PageSelector) -> Result<(u32, u32), F10Error> {
        Err(F10Error::RasterEmitFailed {
            reason: "raster support is disabled (enable the `raster` Cargo feature)".to_owned(),
        })
    }

    pub fn render_frame(
        &mut self,
        _page: &PageSelector,
        _state: Option<&FrameState>,
    ) -> Result<RasterFrame, F10Error> {
        Err(F10Error::RasterEmitFailed {
            reason: "raster support is disabled (enable the `raster` Cargo feature)".to_owned(),
        })
    }

    pub fn render_png(
        &mut self,
        _page: &PageSelector,
        _state: Option<&FrameState>,
    ) -> Result<Vec<u8>, F10Error> {
        Err(F10Error::RasterEmitFailed {
            reason: "raster support is disabled (enable the `raster` Cargo feature)".to_owned(),
        })
    }

    pub fn render_transition(
        &mut self,
        _from_page: &PageSelector,
        _to_page: &PageSelector,
        _transition: &TransitionSpec,
    ) -> Result<RasterFrame, F10Error> {
        Err(F10Error::RasterEmitFailed {
            reason: "raster support is disabled (enable the `raster` Cargo feature)".to_owned(),
        })
    }

    pub fn render_transition_png(
        &mut self,
        _from_page: &PageSelector,
        _to_page: &PageSelector,
        _transition: &TransitionSpec,
    ) -> Result<Vec<u8>, F10Error> {
        Err(F10Error::RasterEmitFailed {
            reason: "raster support is disabled (enable the `raster` Cargo feature)".to_owned(),
        })
    }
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

/// Validates `RasterOptions` once before creating a `RasterSession`.
#[cfg(feature = "raster")]
pub(crate) fn validate_raster_options(
    options: &RasterOptions,
) -> Result<ValidatedRasterOptions, F10Error> {
    raster::validate_raster_options(options)
}

/// Constructs an owned `RasterSession` sharing compiled state via `Arc<CompiledInner>`.
#[cfg(feature = "raster")]
pub(crate) fn create_raster_session(
    inner: Arc<CompiledInner>,
    options: ValidatedRasterOptions,
) -> Result<RasterSession, F10Error> {
    raster::create_raster_session(inner, options)
}
