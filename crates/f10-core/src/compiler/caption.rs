//! Unconditional hermetic caption layout, validation, and pre-render auditing (`check_captions`).
//!
//! Compiled regardless of Cargo feature flags so `CompiledDocument::check_captions` and
//! `RasterSession` burned-in caption painting share one exact `parley` + `FontSet` layout engine.

use std::num::NonZeroU32;

use serde::{Deserialize, Serialize};

use crate::compiler::bind::BoundDocument;
use crate::compiler::emit::MAX_RASTER_EDGE_PX;
use crate::diagnostic::Severity;
use crate::error::F10Error;
use crate::fonts::FontSet;
use crate::geometry::Pt;
use crate::spec::{Rgba, TextAlign, parse_hex_rgba};
use crate::text::{
    ParagraphSpec, PhysicalTextAlign, ShapedParagraph, ShapingRun, ShapingRunStyle, TextShaper,
    TextWidthConstraint, format_missing_glyphs_message, resolve_physical_align,
};

/// Reference short-edge height in `pt` (`1920x1080` -> `ref_scale = 2.0`; `1280x720` -> `4/3`).
pub(crate) const CAPTION_REF_SHORT_EDGE_PT: f32 = 540.0;
pub(crate) const DEFAULT_CAPTION_FONT_SIZE: f32 = 15.0;
pub(crate) const DEFAULT_CAPTION_FONT_WEIGHT: u16 = 500;
pub(crate) const DEFAULT_CAPTION_LEADING_RATIO: f32 = 4.0 / 3.0;
pub(crate) const DEFAULT_OUTER_BAR_HEIGHT_RATIO: f32 = 112.0 / 1080.0;
pub(crate) const OUTER_BAR_MIN_HEIGHT_PX: u32 = 24;
pub(crate) const OUTER_BAR_PAD_X_RATIO: f32 = 0.1;
pub(crate) const OUTER_BAR_PAD_X_MAX_REF: f32 = 36.0;
pub(crate) const OUTER_BAR_PAD_Y_REF: f32 = 6.0;
#[cfg(feature = "raster")]
pub(crate) const OUTER_BAR_HAIRLINE_PT: f32 = 0.5;
pub(crate) const SAFE_ZONE_PILL_PAD_X_REF: f32 = 12.0;
pub(crate) const SAFE_ZONE_PILL_PAD_Y_REF: f32 = 8.0;
pub(crate) const SAFE_ZONE_PILL_RADIUS_REF: f32 = 6.0;
const OVERFLOW_EPS_PT: f32 = 1e-3;

const DEFAULT_OUTER_BAR_TEXT_COLOR: Rgba = Rgba {
    r: 0xF9,
    g: 0xFA,
    b: 0xFB,
    a: 0xFF,
};
const DEFAULT_OUTER_BAR_BG_COLOR: Rgba = Rgba {
    r: 0x11,
    g: 0x18,
    b: 0x27,
    a: 0xFF,
};
const DEFAULT_OUTER_BAR_BORDER_COLOR: Rgba = Rgba {
    r: 0x37,
    g: 0x41,
    b: 0x51,
    a: 0xFF,
};
const DEFAULT_SAFE_ZONE_TEXT_COLOR: Rgba = Rgba {
    r: 0xFF,
    g: 0xFF,
    b: 0xFF,
    a: 0xFF,
};
const DEFAULT_SAFE_ZONE_BG_COLOR: Rgba = Rgba {
    r: 0x11,
    g: 0x18,
    b: 0x27,
    a: 0xCC,
};

const DEFAULT_PORTRAIT_SAFE_ZONE: SafeZoneRect = SafeZoneRect {
    x: 0.06,
    y: 0.64,
    width: 0.78,
    height: 0.14,
};
const DEFAULT_LANDSCAPE_SAFE_ZONE: SafeZoneRect = SafeZoneRect {
    x: 0.08,
    y: 0.80,
    width: 0.84,
    height: 0.14,
};

const fn default_max_caption_lines() -> NonZeroU32 {
    match NonZeroU32::new(2) {
        Some(v) => v,
        None => NonZeroU32::MIN,
    }
}

/// Caption presentation mode for burned-in overlays and `check_captions` auditing.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CaptionMode {
    #[default]
    None,
    OuterBar,
    SafeZone,
}

/// Normalized `[0, 1]` placement box for `CaptionMode::SafeZone`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SafeZoneRect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

/// Typography, color, alignment, and geometry overrides for caption layout and rendering.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CaptionStyle {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub font_families: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub font_size: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub font_weight: Option<u16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub italic: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub leading: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text_color: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub background_color: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub border_color: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub align: Option<TextAlign>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bar_height_ratio: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub safe_zone: Option<SafeZoneRect>,
}

/// Per-frame or per-transition burned-in caption overlay configuration.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CaptionOverlay {
    #[serde(default)]
    pub mode: CaptionMode,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(default)]
    pub style: CaptionStyle,
}

/// Diagnostic code emitted by `CompiledDocument::check_captions`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum CaptionDiagnosticCode {
    MissingGlyph,
    CaptionLineLimitExceeded,
    CaptionOverflow,
}

/// Single caption cue submitted to `CompiledDocument::check_captions`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CaptionCheckEntry {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mode: Option<CaptionMode>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub style: Option<CaptionStyle>,
}

/// Request payload for `CompiledDocument::check_captions`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CaptionCheckRequest {
    pub canvas_width: u32,
    pub canvas_height: u32,
    pub mode: CaptionMode,
    #[serde(default)]
    pub style: CaptionStyle,
    #[serde(default = "default_max_caption_lines")]
    pub max_lines: NonZeroU32,
    pub entries: Vec<CaptionCheckEntry>,
}

/// Structured caption diagnostic returned by `CompiledDocument::check_captions`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CaptionDiagnostic {
    pub code: CaptionDiagnosticCode,
    pub severity: Severity,
    pub entry_index: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub entry_id: Option<String>,
    pub line_count: usize,
    pub message: String,
}

/// Per-entry caption wrap, overflow, and missing-glyph summary returned by `check_captions`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CaptionCheckEntryResult {
    pub entry_index: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub entry_id: Option<String>,
    pub line_count: usize,
    pub overflows_box: bool,
    pub missing_glyph_count: usize,
}

/// Aggregate caption verification report returned by `CompiledDocument::check_captions`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CaptionCheckReport {
    pub has_errors: bool,
    pub error_count: usize,
    pub warning_count: usize,
    pub entries: Vec<CaptionCheckEntryResult>,
    pub diagnostics: Vec<CaptionDiagnostic>,
}

/// Validated, concrete caption styling with resolved hermetic font stack and `Rgba` colors.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ResolvedCaptionStyle {
    pub font_families: Vec<String>,
    pub font_size: f32,
    pub font_weight: u16,
    pub italic: bool,
    pub leading: f32,
    pub text_color: Rgba,
    pub background_color: Rgba,
    pub border_color: Rgba,
    pub align: TextAlign,
    pub bar_height_ratio: f32,
    pub safe_zone: Option<SafeZoneRect>,
}

/// Resolved geometry and optional shaped text for a single `CaptionMode` on `(canvas_w, canvas_h)`.
///
/// Strictly `Send + Sync + 'static` (zero `parley` state) so `RasterCaches` can retain it across frames.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum LaidOutCaptionGeometry {
    None,
    OuterBar {
        bar_y_px: u32,
        bar_h_px: u32,
        text_x_ref: f32,
        text_y_ref: f32,
        inner_max_w_ref: f32,
        inner_max_h_ref: f32,
        shaped: Option<ShapedParagraph>,
    },
    SafeZone {
        pill_rect_ref: Option<[f32; 4]>,
        pill_radius_ref: f32,
        text_x_ref: f32,
        text_y_ref: f32,
        inner_max_w_ref: f32,
        inner_max_h_ref: f32,
        shaped: Option<ShapedParagraph>,
    },
}

/// Complete resolved caption layout shared by `check_captions` and `RasterSession` painting.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct LaidOutCaption {
    pub canvas_width: u32,
    pub canvas_height: u32,
    pub ref_scale: f32,
    pub text_color: Rgba,
    pub background_color: Rgba,
    pub border_color: Rgba,
    pub overflows_box: bool,
    pub geometry: LaidOutCaptionGeometry,
}

impl LaidOutCaption {
    pub(crate) fn shaped(&self) -> Option<&ShapedParagraph> {
        match &self.geometry {
            LaidOutCaptionGeometry::None => None,
            LaidOutCaptionGeometry::OuterBar { shaped, .. }
            | LaidOutCaptionGeometry::SafeZone { shaped, .. } => shaped.as_ref(),
        }
    }

    pub(crate) fn line_count(&self) -> usize {
        self.shaped().map_or(0, |p| p.lines.len())
    }

    pub(crate) fn missing_glyph_count(&self) -> usize {
        self.shaped().map_or(0, |p| p.missing_glyphs.len())
    }

    #[cfg(feature = "raster")]
    pub(crate) const fn outer_bar_height_px(&self) -> Option<u32> {
        match self.geometry {
            LaidOutCaptionGeometry::OuterBar { bar_h_px, .. } => Some(bar_h_px),
            LaidOutCaptionGeometry::None | LaidOutCaptionGeometry::SafeZone { .. } => None,
        }
    }
}

/// Computes `OuterBar` height in pixels for canvas height `canvas_h` and validated `bar_height_ratio`.
pub(crate) fn compute_outer_bar_height_px(
    canvas_h: u32,
    bar_height_ratio: f32,
) -> Result<u32, F10Error> {
    if canvas_h < 2 {
        return Err(F10Error::InvalidCaptionOptions {
            reason: format!("outerBar caption mode requires canvas height >= 2 (got {canvas_h})"),
        });
    }
    let max_bar_h = canvas_h / 2;
    let min_bar_h = OUTER_BAR_MIN_HEIGHT_PX.min(max_bar_h);
    let raw = (f64::from(canvas_h) * f64::from(bar_height_ratio)).round();
    let clamped = raw.clamp(f64::from(min_bar_h), f64::from(max_bar_h));
    Ok(clamped as u32)
}

/// Validates and resolves `CaptionStyle` fields against `doc`'s `defaultTheme` and hermetic `fonts`.
///
/// All populated style fields validate unconditionally regardless of `mode`.
pub(crate) fn validate_and_resolve_style(
    doc: &BoundDocument,
    fonts: &FontSet,
    mode: CaptionMode,
    style: &CaptionStyle,
) -> Result<ResolvedCaptionStyle, F10Error> {
    let font_families = match &style.font_families {
        Some(raw_families) => {
            if raw_families.is_empty() {
                return Err(F10Error::InvalidCaptionOptions {
                    reason: "fontFamilies must not be empty".to_owned(),
                });
            }
            let mut resolved = Vec::with_capacity(raw_families.len());
            for (idx, raw) in raw_families.iter().enumerate() {
                validate_no_control_chars(raw, &format!("fontFamilies[{idx}]"))?;
                if raw.trim().is_empty() {
                    return Err(F10Error::InvalidCaptionOptions {
                        reason: format!("fontFamilies[{idx}] must not be empty or whitespace-only"),
                    });
                }
                let Some((canonical, _)) = fonts.resolve_family(raw) else {
                    return Err(F10Error::InvalidCaptionOptions {
                        reason: format!("unknown caption font family `{raw}` (not in FontSet)"),
                    });
                };
                resolved.push(canonical.to_owned());
            }
            resolved
        }
        None => resolve_default_caption_font_stack(doc, fonts),
    };

    let font_size = match style.font_size {
        Some(sz) => {
            if !sz.is_finite() || sz <= 0.0 {
                return Err(F10Error::InvalidCaptionOptions {
                    reason: format!("fontSize ({sz}) must be finite and > 0"),
                });
            }
            normalize_f32_zero(sz)
        }
        None => DEFAULT_CAPTION_FONT_SIZE,
    };

    let font_weight = match style.font_weight {
        Some(w) => {
            if !(1..=1000).contains(&w) {
                return Err(F10Error::InvalidCaptionOptions {
                    reason: format!("fontWeight ({w}) must be within 1..=1000"),
                });
            }
            w
        }
        None => DEFAULT_CAPTION_FONT_WEIGHT,
    };

    let italic = style.italic.unwrap_or(false);

    let leading = match style.leading {
        Some(l) => {
            if !l.is_finite() || l <= 0.0 {
                return Err(F10Error::InvalidCaptionOptions {
                    reason: format!("leading ({l}) must be finite and > 0"),
                });
            }
            normalize_f32_zero(l)
        }
        None => font_size * DEFAULT_CAPTION_LEADING_RATIO,
    };

    let (default_text_color, default_bg_color) = match mode {
        CaptionMode::None | CaptionMode::OuterBar => {
            (DEFAULT_OUTER_BAR_TEXT_COLOR, DEFAULT_OUTER_BAR_BG_COLOR)
        }
        CaptionMode::SafeZone => (DEFAULT_SAFE_ZONE_TEXT_COLOR, DEFAULT_SAFE_ZONE_BG_COLOR),
    };

    let text_color = match &style.text_color {
        Some(raw) => parse_caption_hex(raw, "textColor")?,
        None => default_text_color,
    };
    let background_color = match &style.background_color {
        Some(raw) => parse_caption_hex(raw, "backgroundColor")?,
        None => default_bg_color,
    };
    let border_color = match &style.border_color {
        Some(raw) => parse_caption_hex(raw, "borderColor")?,
        None => DEFAULT_OUTER_BAR_BORDER_COLOR,
    };

    let align = style.align.unwrap_or(TextAlign::Center);

    let bar_height_ratio = match style.bar_height_ratio {
        Some(r) => {
            if !r.is_finite() || r <= 0.0 || r > 0.5 {
                return Err(F10Error::InvalidCaptionOptions {
                    reason: format!("barHeightRatio ({r}) must be finite and within (0.0, 0.5]"),
                });
            }
            normalize_f32_zero(r)
        }
        None => DEFAULT_OUTER_BAR_HEIGHT_RATIO,
    };

    let safe_zone = match style.safe_zone {
        Some(rect) => {
            validate_safe_zone_rect(rect)?;
            Some(SafeZoneRect {
                x: normalize_f32_zero(rect.x),
                y: normalize_f32_zero(rect.y),
                width: normalize_f32_zero(rect.width),
                height: normalize_f32_zero(rect.height),
            })
        }
        None => None,
    };

    Ok(ResolvedCaptionStyle {
        font_families,
        font_size,
        font_weight,
        italic,
        leading,
        text_color,
        background_color,
        border_color,
        align,
        bar_height_ratio,
        safe_zone,
    })
}

/// Validates caption text allowing `\n` and rejecting all other Unicode control characters.
pub(crate) fn validate_caption_text(text: &str) -> Result<(), F10Error> {
    for ch in text.chars() {
        if ch.is_control() && ch != '\n' {
            return Err(F10Error::InvalidCaptionOptions {
                reason: format!(
                    "forbidden control character U+{:04X} in caption text",
                    u32::from(ch)
                ),
            });
        }
    }
    Ok(())
}

/// Validates and lays out a single `CaptionOverlay` for `(canvas_width, canvas_height)`.
#[cfg(any(feature = "raster", test))]
pub(crate) fn layout_caption(
    doc: &BoundDocument,
    fonts: &FontSet,
    shaper: &TextShaper<'_>,
    canvas_width: u32,
    canvas_height: u32,
    overlay: &CaptionOverlay,
) -> Result<LaidOutCaption, F10Error> {
    validate_canvas_dims(canvas_width, canvas_height)?;
    if let Some(text) = &overlay.text {
        validate_caption_text(text)?;
    }
    let resolved = validate_and_resolve_style(doc, fonts, overlay.mode, &overlay.style)?;
    layout_resolved_caption(
        shaper,
        canvas_width,
        canvas_height,
        overlay.mode,
        overlay.text.as_deref(),
        &resolved,
    )
}

/// Audits a batch of caption entries against the document's hermetic `FontSet` and `defaultTheme`.
pub(crate) fn check_captions(
    doc: &BoundDocument,
    fonts: &FontSet,
    request: &CaptionCheckRequest,
) -> Result<CaptionCheckReport, F10Error> {
    validate_canvas_dims(request.canvas_width, request.canvas_height)?;
    if request.mode == CaptionMode::OuterBar && request.canvas_height < 2 {
        return Err(F10Error::InvalidCaptionOptions {
            reason: format!(
                "outerBar caption mode requires canvasHeight >= 2 (got {})",
                request.canvas_height
            ),
        });
    }
    // Validate top-level request style unconditionally even when `entries` is empty.
    let _ = validate_and_resolve_style(doc, fonts, request.mode, &request.style)?;

    let shaper = TextShaper::new(fonts);
    let mut entry_results = Vec::with_capacity(request.entries.len());
    let mut diagnostics = Vec::new();
    let mut error_count = 0_usize;
    let mut warning_count = 0_usize;
    let max_lines = request.max_lines.get() as usize;

    for (entry_index, entry) in request.entries.iter().enumerate() {
        if let Some(id) = &entry.id {
            validate_no_control_chars(id, &format!("entries[{entry_index}].id"))?;
        }
        validate_caption_text(&entry.text)?;

        let effective_mode = entry.mode.unwrap_or(request.mode);
        let merged_style = merge_caption_style(&request.style, entry.style.as_ref());
        let resolved_style = validate_and_resolve_style(doc, fonts, effective_mode, &merged_style)?;

        let laid_out = layout_resolved_caption(
            &shaper,
            request.canvas_width,
            request.canvas_height,
            effective_mode,
            Some(entry.text.as_str()),
            &resolved_style,
        )?;

        let line_count = laid_out.line_count();
        let overflows_box = laid_out.overflows_box;
        let missing_glyph_count = laid_out.missing_glyph_count();

        entry_results.push(CaptionCheckEntryResult {
            entry_index,
            entry_id: entry.id.clone(),
            line_count,
            overflows_box,
            missing_glyph_count,
        });

        if effective_mode == CaptionMode::None {
            continue;
        }

        if let Some(shaped) = laid_out.shaped()
            && let Some(msg) = format_missing_glyphs_message(&shaped.missing_glyphs)
        {
            error_count += 1;
            diagnostics.push(CaptionDiagnostic {
                code: CaptionDiagnosticCode::MissingGlyph,
                severity: Severity::Error,
                entry_index,
                entry_id: entry.id.clone(),
                line_count,
                message: msg,
            });
        }

        if line_count > max_lines {
            warning_count += 1;
            diagnostics.push(CaptionDiagnostic {
                code: CaptionDiagnosticCode::CaptionLineLimitExceeded,
                severity: Severity::Warning,
                entry_index,
                entry_id: entry.id.clone(),
                line_count,
                message: format!(
                    "caption wraps to {line_count} lines, exceeding maxLines ({max_lines})"
                ),
            });
        }

        if overflows_box {
            warning_count += 1;
            let (mode_label, inner_max_w, inner_max_h) = match &laid_out.geometry {
                LaidOutCaptionGeometry::OuterBar {
                    inner_max_w_ref,
                    inner_max_h_ref,
                    ..
                } => ("outerBar", *inner_max_w_ref, *inner_max_h_ref),
                LaidOutCaptionGeometry::SafeZone {
                    inner_max_w_ref,
                    inner_max_h_ref,
                    ..
                } => ("safeZone", *inner_max_w_ref, *inner_max_h_ref),
                LaidOutCaptionGeometry::None => ("none", 0.0, 0.0),
            };
            let (shaped_w, shaped_h) = laid_out
                .shaped()
                .map_or((0.0, 0.0), |p| (p.width.get(), p.height.get()));
            diagnostics.push(CaptionDiagnostic {
                code: CaptionDiagnosticCode::CaptionOverflow,
                severity: Severity::Warning,
                entry_index,
                entry_id: entry.id.clone(),
                line_count,
                message: format!(
                    "caption text ({shaped_w:.1}x{shaped_h:.1}pt) overflows {mode_label} box ({inner_max_w:.1}x{inner_max_h:.1}pt)"
                ),
            });
        }
    }

    Ok(CaptionCheckReport {
        has_errors: error_count > 0,
        error_count,
        warning_count,
        entries: entry_results,
        diagnostics,
    })
}

fn layout_resolved_caption(
    shaper: &TextShaper<'_>,
    canvas_width: u32,
    canvas_height: u32,
    mode: CaptionMode,
    text: Option<&str>,
    style: &ResolvedCaptionStyle,
) -> Result<LaidOutCaption, F10Error> {
    let ref_scale = (canvas_width.min(canvas_height) as f32) / CAPTION_REF_SHORT_EDGE_PT;
    let canvas_w_ref = (canvas_width as f32) / ref_scale;
    let canvas_h_ref = (canvas_height as f32) / ref_scale;

    let active_text = text.filter(|raw| !raw.trim().is_empty());

    match mode {
        CaptionMode::None => Ok(LaidOutCaption {
            canvas_width,
            canvas_height,
            ref_scale,
            text_color: style.text_color,
            background_color: style.background_color,
            border_color: style.border_color,
            overflows_box: false,
            geometry: LaidOutCaptionGeometry::None,
        }),
        CaptionMode::OuterBar => {
            let bar_h_px = compute_outer_bar_height_px(canvas_height, style.bar_height_ratio)?;
            let bar_y_px = canvas_height - bar_h_px;
            let bar_y_ref = (bar_y_px as f32) / ref_scale;
            let bar_h_ref = (bar_h_px as f32) / ref_scale;

            let pad_x_ref = (canvas_w_ref * OUTER_BAR_PAD_X_RATIO).min(OUTER_BAR_PAD_X_MAX_REF);
            let inner_max_w_ref = (canvas_w_ref - 2.0 * pad_x_ref).max(0.0);
            let inner_max_h_ref = (bar_h_ref - 2.0 * OUTER_BAR_PAD_Y_REF).max(0.0);

            let (shaped, text_y_ref, overflows_box) = if let Some(txt) = active_text {
                let tight_w = pt_non_neg_clamped(inner_max_w_ref);
                let para =
                    shape_caption_text(shaper, txt, style, TextWidthConstraint::Tight(tight_w));
                let overflows = para.width.get() > inner_max_w_ref + OVERFLOW_EPS_PT
                    || para.height.get() > inner_max_h_ref + OVERFLOW_EPS_PT;
                let text_y = bar_y_ref + (bar_h_ref - para.height.get()) * 0.5;
                (Some(para), text_y, overflows)
            } else {
                (None, bar_y_ref, false)
            };

            Ok(LaidOutCaption {
                canvas_width,
                canvas_height,
                ref_scale,
                text_color: style.text_color,
                background_color: style.background_color,
                border_color: style.border_color,
                overflows_box,
                geometry: LaidOutCaptionGeometry::OuterBar {
                    bar_y_px,
                    bar_h_px,
                    text_x_ref: pad_x_ref,
                    text_y_ref,
                    inner_max_w_ref,
                    inner_max_h_ref,
                    shaped,
                },
            })
        }
        CaptionMode::SafeZone => {
            let zone = style.safe_zone.unwrap_or({
                if canvas_height > canvas_width {
                    DEFAULT_PORTRAIT_SAFE_ZONE
                } else {
                    DEFAULT_LANDSCAPE_SAFE_ZONE
                }
            });
            let zone_x = zone.x * canvas_w_ref;
            let zone_y = zone.y * canvas_h_ref;
            let zone_w = zone.width * canvas_w_ref;
            let zone_h = zone.height * canvas_h_ref;

            let inner_max_w_ref = (zone_w - 2.0 * SAFE_ZONE_PILL_PAD_X_REF).max(0.0);
            let inner_max_h_ref = (zone_h - 2.0 * SAFE_ZONE_PILL_PAD_Y_REF).max(0.0);

            let Some(txt) = active_text else {
                return Ok(LaidOutCaption {
                    canvas_width,
                    canvas_height,
                    ref_scale,
                    text_color: style.text_color,
                    background_color: style.background_color,
                    border_color: style.border_color,
                    overflows_box: false,
                    geometry: LaidOutCaptionGeometry::SafeZone {
                        pill_rect_ref: None,
                        pill_radius_ref: SAFE_ZONE_PILL_RADIUS_REF,
                        text_x_ref: zone_x,
                        text_y_ref: zone_y,
                        inner_max_w_ref,
                        inner_max_h_ref,
                        shaped: None,
                    },
                });
            };

            let loose_w = pt_non_neg_clamped(inner_max_w_ref);
            let para = shape_caption_text(shaper, txt, style, TextWidthConstraint::Loose(loose_w));
            let overflows_box = para.width.get() > inner_max_w_ref + OVERFLOW_EPS_PT
                || para.height.get() > inner_max_h_ref + OVERFLOW_EPS_PT;

            let pill_w = (para.width.get() + 2.0 * SAFE_ZONE_PILL_PAD_X_REF).min(zone_w);
            let pill_h = (para.height.get() + 2.0 * SAFE_ZONE_PILL_PAD_Y_REF).min(zone_h);
            let pill_x = match resolve_physical_align(style.align, para.is_rtl) {
                PhysicalTextAlign::Left => zone_x,
                PhysicalTextAlign::Center => zone_x + (zone_w - pill_w) * 0.5,
                PhysicalTextAlign::Right => zone_x + (zone_w - pill_w),
            };
            let pill_y = zone_y + (zone_h - pill_h) * 0.5;
            let text_x_ref = pill_x + SAFE_ZONE_PILL_PAD_X_REF;
            let text_y_ref = pill_y + (pill_h - para.height.get()) * 0.5;

            Ok(LaidOutCaption {
                canvas_width,
                canvas_height,
                ref_scale,
                text_color: style.text_color,
                background_color: style.background_color,
                border_color: style.border_color,
                overflows_box,
                geometry: LaidOutCaptionGeometry::SafeZone {
                    pill_rect_ref: Some([pill_x, pill_y, pill_w, pill_h]),
                    pill_radius_ref: SAFE_ZONE_PILL_RADIUS_REF,
                    text_x_ref,
                    text_y_ref,
                    inner_max_w_ref,
                    inner_max_h_ref,
                    shaped: Some(para),
                },
            })
        }
    }
}

fn shape_caption_text(
    shaper: &TextShaper<'_>,
    text: &str,
    style: &ResolvedCaptionStyle,
    width: TextWidthConstraint,
) -> ShapedParagraph {
    let families: Vec<&str> = style.font_families.iter().map(String::as_str).collect();
    let run_style = ShapingRunStyle {
        families: &families,
        size: pt_non_neg_clamped(style.font_size),
        weight: style.font_weight,
        italic: style.italic,
        letter_spacing: Pt::ZERO,
        tnum: false,
        superscript: false,
    };
    let runs = [ShapingRun {
        text,
        style: run_style,
        run_index: 0,
        link_index: None,
    }];
    let spec = ParagraphSpec {
        base_style: run_style,
        leading: pt_non_neg_clamped(style.leading),
        align: style.align,
        runs: &runs,
    };
    shaper.shape_paragraph(&spec, width)
}

fn merge_caption_style(base: &CaptionStyle, over: Option<&CaptionStyle>) -> CaptionStyle {
    let Some(over) = over else {
        return base.clone();
    };
    CaptionStyle {
        font_families: over
            .font_families
            .clone()
            .or_else(|| base.font_families.clone()),
        font_size: over.font_size.or(base.font_size),
        font_weight: over.font_weight.or(base.font_weight),
        italic: over.italic.or(base.italic),
        leading: over.leading.or(base.leading),
        text_color: over.text_color.clone().or_else(|| base.text_color.clone()),
        background_color: over
            .background_color
            .clone()
            .or_else(|| base.background_color.clone()),
        border_color: over
            .border_color
            .clone()
            .or_else(|| base.border_color.clone()),
        align: over.align.or(base.align),
        bar_height_ratio: over.bar_height_ratio.or(base.bar_height_ratio),
        safe_zone: over.safe_zone.or(base.safe_zone),
    }
}

/// Resolves the deterministic default caption font stack from `doc.default_theme`:
/// `textStyles["body"]` -> `fonts["sans"]` -> `fonts["body"]` -> first `textStyles` -> first `fonts` -> `FontSet` families.
fn resolve_default_caption_font_stack(doc: &BoundDocument, fonts: &FontSet) -> Vec<String> {
    if let Some(theme) = doc.themes.get(&doc.default_theme) {
        let candidate_stack_id = theme
            .text_styles
            .get("body")
            .map(|style| style.font_stack)
            .or_else(|| theme.fonts.get("sans").copied())
            .or_else(|| theme.fonts.get("body").copied())
            .or_else(|| {
                theme
                    .text_styles
                    .values()
                    .next()
                    .map(|style| style.font_stack)
            })
            .or_else(|| theme.fonts.values().next().copied());

        if let Some(stack_id) = candidate_stack_id
            && let Some(stack) = doc.font_stack(stack_id)
            && !stack.families.is_empty()
        {
            return stack
                .families
                .iter()
                .map(|family| family.canonical_name.clone())
                .collect();
        }
    }

    fonts.family_names().map(str::to_owned).collect()
}

fn validate_canvas_dims(width: u32, height: u32) -> Result<(), F10Error> {
    if width == 0 || height == 0 {
        return Err(F10Error::InvalidCaptionOptions {
            reason: format!("canvas dimensions ({width}x{height}) must both be positive"),
        });
    }
    if width > MAX_RASTER_EDGE_PX || height > MAX_RASTER_EDGE_PX {
        return Err(F10Error::InvalidCaptionOptions {
            reason: format!(
                "canvas dimensions ({width}x{height}) exceed maximum edge {MAX_RASTER_EDGE_PX}px"
            ),
        });
    }
    Ok(())
}

fn validate_safe_zone_rect(rect: SafeZoneRect) -> Result<(), F10Error> {
    if !rect.x.is_finite()
        || !rect.y.is_finite()
        || !rect.width.is_finite()
        || !rect.height.is_finite()
    {
        return Err(F10Error::InvalidCaptionOptions {
            reason: "safeZone coordinates and dimensions must be finite".to_owned(),
        });
    }
    if rect.x < 0.0 || rect.x >= 1.0 {
        return Err(F10Error::InvalidCaptionOptions {
            reason: format!("safeZone.x ({}) must be within [0.0, 1.0)", rect.x),
        });
    }
    if rect.y < 0.0 || rect.y >= 1.0 {
        return Err(F10Error::InvalidCaptionOptions {
            reason: format!("safeZone.y ({}) must be within [0.0, 1.0)", rect.y),
        });
    }
    if rect.width <= 0.0 || rect.width > 1.0 {
        return Err(F10Error::InvalidCaptionOptions {
            reason: format!("safeZone.width ({}) must be within (0.0, 1.0]", rect.width),
        });
    }
    if rect.height <= 0.0 || rect.height > 1.0 {
        return Err(F10Error::InvalidCaptionOptions {
            reason: format!(
                "safeZone.height ({}) must be within (0.0, 1.0]",
                rect.height
            ),
        });
    }
    if rect.x + rect.width > 1.0 {
        return Err(F10Error::InvalidCaptionOptions {
            reason: format!(
                "safeZone.x + safeZone.width ({} + {}) exceeds 1.0",
                rect.x, rect.width
            ),
        });
    }
    if rect.y + rect.height > 1.0 {
        return Err(F10Error::InvalidCaptionOptions {
            reason: format!(
                "safeZone.y + safeZone.height ({} + {}) exceeds 1.0",
                rect.y, rect.height
            ),
        });
    }
    Ok(())
}

fn parse_caption_hex(raw: &str, field: &str) -> Result<Rgba, F10Error> {
    validate_no_control_chars(raw, field)?;
    parse_hex_rgba(raw).ok_or_else(|| F10Error::InvalidCaptionOptions {
        reason: format!(
            "invalid hex color `{raw}` for caption {field} (expected #RRGGBB or #RRGGBBAA)"
        ),
    })
}

fn validate_no_control_chars(value: &str, field: &str) -> Result<(), F10Error> {
    for ch in value.chars() {
        if ch.is_control() {
            return Err(F10Error::InvalidCaptionOptions {
                reason: format!(
                    "forbidden control character U+{:04X} in caption {field}",
                    u32::from(ch)
                ),
            });
        }
    }
    Ok(())
}

fn normalize_f32_zero(v: f32) -> f32 {
    if v == 0.0 { 0.0 } else { v }
}

fn pt_non_neg_clamped(v: f32) -> Pt {
    Pt::non_negative("caption_pt", v.max(0.0)).unwrap_or(Pt::ZERO)
}

#[cfg(test)]
mod tests {
    use std::num::NonZeroU32;

    use f10_fonts::DEFAULT_LATIN_FONTS;
    use serde_json::json;

    use crate::compiler::caption::{
        CaptionCheckEntry, CaptionCheckRequest, CaptionDiagnosticCode, CaptionMode, CaptionOverlay,
        CaptionStyle, LaidOutCaptionGeometry, SafeZoneRect, layout_caption,
    };
    use crate::diagnostic::Severity;
    use crate::error::ErrorCode;
    use crate::fonts::FontSet;
    use crate::images::ImageAssets;
    use crate::spec::TextAlign;
    use crate::text::TextShaper;
    use crate::{CompiledDocument, compile};

    fn bundled_fonts() -> FontSet {
        let mut fonts = FontSet::new();
        for f in DEFAULT_LATIN_FONTS {
            fonts.register(f.bytes).unwrap();
        }
        fonts
    }

    fn compile_minimal(fonts: &FontSet) -> CompiledDocument {
        let spec = json!({
            "defaultPageSize": { "width": 960.0, "height": 540.0 },
            "themes": {
                "light": {
                    "colors": { "ink": "#111827" },
                    "fonts": { "sans": ["Instrument Sans"], "mono": ["JetBrains Mono"] },
                    "textStyles": {
                        "body": {
                            "fontRole": "sans",
                            "size": 12.0,
                            "weight": 400,
                            "leading": 16.0,
                            "color": "ink"
                        }
                    },
                    "tableStyles": {}
                }
            },
            "defaultTheme": "light",
            "pages": [{
                "type": "page",
                "id": "p1",
                "root": {
                    "type": "text",
                    "id": "t1",
                    "textStyle": "body",
                    "runs": [{ "type": "text", "text": "Hello" }]
                }
            }]
        });
        compile(&spec.to_string(), fonts, &ImageAssets::new()).unwrap()
    }

    #[test]
    fn check_captions_audits_clean_line_limit_overflow_and_missing_glyphs_hermetically() {
        let fonts = bundled_fonts();
        let compiled = compile_minimal(&fonts);

        let long_three_lines = "Quarterly revenue grew steadily across enterprise accounts in North America, EMEA, and APAC while operating margins expanded through disciplined cost management, infrastructure consolidation, and improved gross retention across all core customer cohorts throughout the fiscal year.";

        let req = CaptionCheckRequest {
            canvas_width: 1920,
            canvas_height: 1080,
            mode: CaptionMode::OuterBar,
            style: CaptionStyle::default(),
            max_lines: NonZeroU32::new(2).unwrap(),
            entries: vec![
                CaptionCheckEntry {
                    id: Some("clean".to_owned()),
                    text: "Revenue expanded 24% year over year.".to_owned(),
                    mode: None,
                    style: None,
                },
                CaptionCheckEntry {
                    id: Some("too-long".to_owned()),
                    text: long_three_lines.to_owned(),
                    mode: None,
                    style: None,
                },
                CaptionCheckEntry {
                    id: Some("cjk-missing".to_owned()),
                    text: "Growth 增长 🚀".to_owned(),
                    mode: None,
                    style: None,
                },
                CaptionCheckEntry {
                    id: Some("narrow-safe".to_owned()),
                    text: "Supercalifragilisticexpialidocious overflow text".to_owned(),
                    mode: Some(CaptionMode::SafeZone),
                    style: Some(CaptionStyle {
                        safe_zone: Some(SafeZoneRect {
                            x: 0.4,
                            y: 0.8,
                            width: 0.08,
                            height: 0.05,
                        }),
                        ..CaptionStyle::default()
                    }),
                },
                CaptionCheckEntry {
                    id: Some("none-mode".to_owned()),
                    text: "Ignored 🚀".to_owned(),
                    mode: Some(CaptionMode::None),
                    style: None,
                },
            ],
        };

        let report = compiled.check_captions(&req).unwrap();
        assert!(report.has_errors);
        assert_eq!(report.error_count, 1);
        assert!(report.warning_count >= 3);
        assert_eq!(report.entries.len(), 5);

        // 0: clean 1-line caption
        assert_eq!(report.entries[0].line_count, 1);
        assert!(!report.entries[0].overflows_box);
        assert_eq!(report.entries[0].missing_glyph_count, 0);

        // 1: >2-line caption triggers CaptionLineLimitExceeded + CaptionOverflow warnings
        assert!(report.entries[1].line_count > 2);
        assert!(report.entries[1].overflows_box);
        assert!(report.diagnostics.iter().any(|d| {
            d.entry_index == 1
                && d.code == CaptionDiagnosticCode::CaptionLineLimitExceeded
                && d.severity == Severity::Warning
        }));
        assert!(report.diagnostics.iter().any(|d| {
            d.entry_index == 1
                && d.code == CaptionDiagnosticCode::CaptionOverflow
                && d.severity == Severity::Warning
        }));

        // 2: CJK + emoji missing glyphs emit hard Error
        assert!(report.entries[2].missing_glyph_count >= 3);
        assert!(report.diagnostics.iter().any(|d| {
            d.entry_index == 2
                && d.code == CaptionDiagnosticCode::MissingGlyph
                && d.severity == Severity::Error
                && d.message.contains("U+589E")
                && d.message.contains("U+957F")
                && d.message.contains("U+1F680")
        }));

        // 3: narrow safeZone triggers CaptionOverflow warning
        assert!(report.entries[3].overflows_box);
        assert!(report.diagnostics.iter().any(|d| {
            d.entry_index == 3
                && d.code == CaptionDiagnosticCode::CaptionOverflow
                && d.severity == Severity::Warning
        }));

        // 4: explicit CaptionMode::None produces zero lines and zero diagnostics
        assert_eq!(report.entries[4].line_count, 0);
        assert!(!report.entries[4].overflows_box);
        assert_eq!(report.entries[4].missing_glyph_count, 0);
        assert!(!report.diagnostics.iter().any(|d| d.entry_index == 4));
    }

    #[test]
    fn caption_layout_preserves_exact_line_wrap_parity_between_720p_and_1080p() {
        let fonts = bundled_fonts();
        let compiled = compile_minimal(&fonts);
        let sample = "Operating leverage improved across every region during Q4 as cloud subscriptions outpaced hardware installations by twelve points.";

        let req_1080 = CaptionCheckRequest {
            canvas_width: 1920,
            canvas_height: 1080,
            mode: CaptionMode::OuterBar,
            style: CaptionStyle::default(),
            max_lines: NonZeroU32::new(2).unwrap(),
            entries: vec![CaptionCheckEntry {
                id: None,
                text: sample.to_owned(),
                mode: None,
                style: None,
            }],
        };
        let mut req_720 = req_1080.clone();
        req_720.canvas_width = 1280;
        req_720.canvas_height = 720;

        let r1080 = compiled.check_captions(&req_1080).unwrap();
        let r720 = compiled.check_captions(&req_720).unwrap();
        assert_eq!(r1080.entries[0].line_count, r720.entries[0].line_count);
        assert_eq!(r1080.entries[0].line_count, 2);

        // Verify portrait vs landscape default SafeZone selection
        let shaper = TextShaper::new(&fonts);
        let overlay = CaptionOverlay {
            mode: CaptionMode::SafeZone,
            text: Some("Short caption".to_owned()),
            style: CaptionStyle::default(),
        };
        let portrait =
            layout_caption(compiled.doc(), &fonts, &shaper, 1080, 1920, &overlay).unwrap();
        let landscape =
            layout_caption(compiled.doc(), &fonts, &shaper, 1920, 1080, &overlay).unwrap();
        match (portrait.geometry, landscape.geometry) {
            (
                LaidOutCaptionGeometry::SafeZone {
                    pill_rect_ref: Some(pr),
                    ..
                },
                LaidOutCaptionGeometry::SafeZone {
                    pill_rect_ref: Some(lr),
                    ..
                },
            ) => {
                // Portrait center Y is ~0.71 * 960 = 681.6pt, landscape is ~0.87 * 540 = 469.8pt
                assert!(pr[1] > lr[1]);
            }
            other => panic!("expected SafeZone pill rects, got {other:?}"),
        }
    }

    #[test]
    fn caption_validation_rejects_malformed_requests_styles_and_control_chars() {
        let fonts = bundled_fonts();
        let compiled = compile_minimal(&fonts);

        // Missing required `mode` field fails JSON deserialization.
        assert!(
            serde_json::from_value::<CaptionCheckRequest>(json!({
                "canvasWidth": 1920,
                "canvasHeight": 1080,
                "entries": []
            }))
            .is_err()
        );
        // Unknown fields rejected on all caption DTOs.
        assert!(serde_json::from_value::<CaptionStyle>(json!({ "unknown": true })).is_err());
        assert!(
            serde_json::from_value::<CaptionOverlay>(json!({ "mode": "outerBar", "extra": 1 }))
                .is_err()
        );
        assert!(
            serde_json::from_value::<SafeZoneRect>(json!({
                "x": 0.1, "y": 0.1, "width": 0.5, "height": 0.2, "extra": 1
            }))
            .is_err()
        );

        let base = CaptionCheckRequest {
            canvas_width: 1920,
            canvas_height: 1080,
            mode: CaptionMode::OuterBar,
            style: CaptionStyle::default(),
            max_lines: NonZeroU32::new(2).unwrap(),
            entries: vec![CaptionCheckEntry {
                id: Some("e0".to_owned()),
                text: "Hello\nWorld".to_owned(), // `\n` is allowed
                mode: None,
                style: None,
            }],
        };
        assert!(compiled.check_captions(&base).is_ok());

        let bad_cases: Vec<CaptionCheckRequest> = vec![
            CaptionCheckRequest {
                canvas_width: 0,
                ..base.clone()
            },
            CaptionCheckRequest {
                canvas_height: 16_385,
                ..base.clone()
            },
            CaptionCheckRequest {
                canvas_height: 1,
                mode: CaptionMode::OuterBar,
                ..base.clone()
            },
            CaptionCheckRequest {
                style: CaptionStyle {
                    font_families: Some(vec![]),
                    ..CaptionStyle::default()
                },
                ..base.clone()
            },
            CaptionCheckRequest {
                style: CaptionStyle {
                    font_families: Some(vec!["Nonexistent Font".to_owned()]),
                    ..CaptionStyle::default()
                },
                ..base.clone()
            },
            CaptionCheckRequest {
                style: CaptionStyle {
                    font_size: Some(0.0),
                    ..CaptionStyle::default()
                },
                ..base.clone()
            },
            CaptionCheckRequest {
                style: CaptionStyle {
                    font_size: Some(f32::NAN),
                    ..CaptionStyle::default()
                },
                ..base.clone()
            },
            CaptionCheckRequest {
                style: CaptionStyle {
                    font_weight: Some(0),
                    ..CaptionStyle::default()
                },
                ..base.clone()
            },
            CaptionCheckRequest {
                style: CaptionStyle {
                    font_weight: Some(1001),
                    ..CaptionStyle::default()
                },
                ..base.clone()
            },
            CaptionCheckRequest {
                style: CaptionStyle {
                    leading: Some(-1.0),
                    ..CaptionStyle::default()
                },
                ..base.clone()
            },
            CaptionCheckRequest {
                style: CaptionStyle {
                    text_color: Some("#fff".to_owned()),
                    ..CaptionStyle::default()
                },
                ..base.clone()
            },
            CaptionCheckRequest {
                style: CaptionStyle {
                    bar_height_ratio: Some(0.51),
                    ..CaptionStyle::default()
                },
                ..base.clone()
            },
            CaptionCheckRequest {
                style: CaptionStyle {
                    safe_zone: Some(SafeZoneRect {
                        x: 0.6,
                        y: 0.1,
                        width: 0.5,
                        height: 0.2,
                    }),
                    ..CaptionStyle::default()
                },
                ..base.clone()
            },
            // Explicit CaptionMode::None still validates text control characters and style
            CaptionCheckRequest {
                mode: CaptionMode::None,
                entries: vec![CaptionCheckEntry {
                    id: None,
                    text: "Tab\there".to_owned(),
                    mode: None,
                    style: None,
                }],
                ..base.clone()
            },
            CaptionCheckRequest {
                mode: CaptionMode::None,
                style: CaptionStyle {
                    background_color: Some("not-a-hex".to_owned()),
                    ..CaptionStyle::default()
                },
                entries: vec![],
                ..base
            },
        ];

        for (idx, bad) in bad_cases.into_iter().enumerate() {
            let err = compiled.check_captions(&bad).expect_err(&format!(
                "expected InvalidCaptionOptions for bad case {idx}"
            ));
            assert_eq!(
                err.code(),
                ErrorCode::InvalidCaptionOptions,
                "wrong error code for case {idx}: {err}"
            );
            assert_eq!(err.ast_path(), None);
        }

        // Verify align round-trip in CaptionStyle
        let styled = CaptionStyle {
            align: Some(TextAlign::End),
            ..CaptionStyle::default()
        };
        let encoded = serde_json::to_string(&styled).unwrap();
        let decoded: CaptionStyle = serde_json::from_str(&encoded).unwrap();
        assert_eq!(decoded, styled);
    }
}
