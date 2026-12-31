//! Layer 1 PPTX styling helpers: color/opacity, linear gradient projection, strokes, and script fonts.

use crate::compiler::bind::table::BoundTableBorder;
use crate::compiler::bind::{
    BoundDocument, BoundFill, BoundGradientStop, BoundStrokeSide, FontStackId,
};
use crate::compiler::emit::common::{ClassifiedFill, classify_fill};
use crate::compiler::emit::pptx::context::ValidatedFontMap;
use crate::compiler::emit::pptx::units::{Emu, SixtyThousandthsDeg, ThousandthsPct};
use crate::compiler::emit::pptx::xml::XmlWriter;
use crate::compiler::ingest::ValidatedGradientPoint;
use crate::error::F10Error;
use crate::fonts::FontSet;
use crate::geometry::Rect;
use crate::spec::{ArrowHead, Rgba, StrokeStyle};
use crate::text::ShapedParagraph;

/// DrawingML `<a:ln>` alignment mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum StrokeAlign {
    Center,
    Inset,
}

/// DrawingML `<a:path>` fill mode for `<a:custGeom>`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum CustomGeomFill {
    Default,
    None,
}

/// Local integer-EMU path command for `<a:custGeom><a:pathLst><a:path>`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum EmuPathCmd {
    MoveTo(i64, i64),
    LineTo(i64, i64),
    CubicTo {
        ctrl1: (i64, i64),
        ctrl2: (i64, i64),
        to: (i64, i64),
    },
    Close,
}

/// Projected OOXML linear gradient (`ang` + remapped & padded `[0..=100_000]` stops).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct ProjectedLinearGradient {
    pub ang: SixtyThousandthsDeg,
    pub stops: Vec<(ThousandthsPct, Rgba)>,
}

/// Resolved DrawingML typeface names for `<a:latin>`, `<a:ea>`, and `<a:cs>`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct ResolvedRunFonts<'a> {
    pub latin: &'a str,
    pub ea: &'a str,
    pub cs: &'a str,
}

/// Formats `color` RGB channels as uppercase 6-digit hex (`RRGGBB`).
pub(super) fn format_srgb_hex(color: Rgba) -> String {
    format!("{:02X}{:02X}{:02X}", color.r, color.g, color.b)
}

/// Multiplies `color.a / 255.0` by `inherited_opacity` into OOXML `[0..=100_000]` alpha.
pub(super) fn effective_alpha(
    color: Rgba,
    inherited_opacity: f64,
) -> Result<ThousandthsPct, F10Error> {
    let clamped_opacity = if inherited_opacity.is_finite() {
        inherited_opacity.clamp(0.0, 1.0)
    } else {
        1.0
    };
    let alpha = (f64::from(color.a) / 255.0) * clamped_opacity;
    ThousandthsPct::from_unit_interval(alpha)
}

/// Writes `<a:srgbClr val="RRGGBB">` with optional `<a:alpha val="..."/>` when `< 100_000`.
pub(super) fn write_srgb_clr(
    w: &mut XmlWriter,
    color: Rgba,
    inherited_opacity: f64,
) -> Result<(), F10Error> {
    let hex = format_srgb_hex(color);
    let alpha = effective_alpha(color, inherited_opacity)?;
    if alpha < ThousandthsPct::FULL {
        let alpha_str = alpha.to_string();
        w.elem("a:srgbClr", &[("val", hex.as_str())], |w| {
            w.empty("a:alpha", &[("val", alpha_str.as_str())])
        })
    } else {
        w.empty("a:srgbClr", &[("val", hex.as_str())])
    }
}

/// Writes `<a:solidFill><a:srgbClr .../></a:solidFill>` applying `inherited_opacity`.
pub(super) fn write_solid_fill(
    w: &mut XmlWriter,
    color: Rgba,
    inherited_opacity: f64,
) -> Result<(), F10Error> {
    w.elem("a:solidFill", &[], |w| {
        write_srgb_clr(w, color, inherited_opacity)
    })
}

/// Projects normalized `[0, 1]` gradient endpoints onto the bounding-box span along `(cos θ, sin θ)`
/// and pads endpoints at `0` / `100_000` when the projected span is inset inside `[0, 1]`.
pub(super) fn project_linear_gradient(
    start: ValidatedGradientPoint,
    end: ValidatedGradientPoint,
    stops: &[BoundGradientStop],
    width: f32,
    height: f32,
) -> Result<ProjectedLinearGradient, F10Error> {
    let w_f = f64::from(width);
    let h_f = f64::from(height);
    let x0 = f64::from(start.x) * w_f;
    let y0 = f64::from(start.y) * h_f;
    let x1 = f64::from(end.x) * w_f;
    let y1 = f64::from(end.y) * h_f;
    let dx = x1 - x0;
    let dy = y1 - y0;

    let theta = dy.atan2(dx);
    let ang = SixtyThousandthsDeg::from_radians(theta)?;
    let ux = theta.cos();
    let uy = theta.sin();

    let corners = [(0.0_f64, 0.0_f64), (w_f, 0.0), (0.0, h_f), (w_f, h_f)];
    let mut p_min = f64::INFINITY;
    let mut p_max = f64::NEG_INFINITY;
    for (cx, cy) in corners {
        let p = cx * ux + cy * uy;
        p_min = p_min.min(p);
        p_max = p_max.max(p);
    }
    let span = p_max - p_min;
    if !span.is_finite() || span <= 0.0 {
        return Err(F10Error::PptxEmitFailed {
            reason: "linear gradient bounding-box projection span is non-positive".to_owned(),
        });
    }

    let p0 = x0 * ux + y0 * uy;
    let p1 = x1 * ux + y1 * uy;
    let t0 = ((p0 - p_min) / span).clamp(0.0, 1.0);
    let t1 = ((p1 - p_min) / span).clamp(0.0, 1.0);

    let mut remapped = Vec::with_capacity(stops.len() + 2);
    for stop in stops {
        let pos_f = (t0 + f64::from(stop.offset) * (t1 - t0)).clamp(0.0, 1.0);
        let pos = ThousandthsPct::from_unit_interval(pos_f)?;
        remapped.push((pos, stop.color));
    }

    if t0 > 0.0
        && let (Some(first_stop), Some(&(first_pos, _))) = (stops.first(), remapped.first())
        && first_pos > ThousandthsPct::ZERO
    {
        remapped.insert(0, (ThousandthsPct::ZERO, first_stop.color));
    }
    if t1 < 1.0
        && let (Some(last_stop), Some(&(last_pos, _))) = (stops.last(), remapped.last())
        && last_pos < ThousandthsPct::FULL
    {
        remapped.push((ThousandthsPct::FULL, last_stop.color));
    }

    Ok(ProjectedLinearGradient {
        ang,
        stops: remapped,
    })
}

/// Writes `<a:noFill/>`, `<a:solidFill>`, or projected `<a:gradFill>` sharing `emit::common::classify_fill`.
pub(super) fn write_fill(
    w: &mut XmlWriter,
    fill: &BoundFill,
    width: f32,
    height: f32,
    inherited_opacity: f64,
) -> Result<(), F10Error> {
    match classify_fill(fill, width, height) {
        ClassifiedFill::None => w.empty("a:noFill", &[]),
        ClassifiedFill::Solid(rgba) => write_solid_fill(w, rgba, inherited_opacity),
        ClassifiedFill::LinearGradient { start, end, stops } => {
            let projected = project_linear_gradient(start, end, stops, width, height)?;
            let ang_str = projected.ang.to_string();
            w.elem("a:gradFill", &[], |w| {
                w.elem("a:gsLst", &[], |w| {
                    for &(pos, color) in &projected.stops {
                        let pos_str = pos.to_string();
                        w.elem("a:gs", &[("pos", pos_str.as_str())], |w| {
                            write_srgb_clr(w, color, inherited_opacity)
                        })?;
                    }
                    Ok(())
                })?;
                w.empty("a:lin", &[("ang", ang_str.as_str()), ("scaled", "0")])
            })
        }
    }
}

/// Maps `StrokeStyle` to DrawingML `<a:prstDash val="..."/>`.
pub(super) const fn prst_dash_val(style: StrokeStyle) -> &'static str {
    match style {
        StrokeStyle::Solid => "solid",
        StrokeStyle::Dashed => "dash",
        StrokeStyle::Dotted => "sysDot",
    }
}

/// Maps `ArrowHead` to DrawingML `<a:headEnd>` / `<a:tailEnd>` `type` (`None` omits the element).
const fn arrow_end_type(head: ArrowHead) -> Option<&'static str> {
    match head {
        ArrowHead::None => None,
        ArrowHead::Triangle => Some("triangle"),
    }
}

/// Writes `<a:ln w="..." cap="flat" [algn="in"]>` with solid color + preset dash.
pub(super) fn write_ln(
    w: &mut XmlWriter,
    side: BoundStrokeSide,
    inherited_opacity: f64,
    align: StrokeAlign,
) -> Result<(), F10Error> {
    write_ln_with_arrows(
        w,
        side,
        inherited_opacity,
        align,
        ArrowHead::None,
        ArrowHead::None,
    )
}

/// Writes `<a:ln w="..." cap="flat" [algn="in"]>` with solid color, preset dash, and optional
/// `<a:headEnd>` / `<a:tailEnd>` elements in ECMA-376 `CT_LineProperties` child order.
pub(super) fn write_ln_with_arrows(
    w: &mut XmlWriter,
    side: BoundStrokeSide,
    inherited_opacity: f64,
    align: StrokeAlign,
    start_arrow: ArrowHead,
    end_arrow: ArrowHead,
) -> Result<(), F10Error> {
    let width_emu = Emu::from_line_width_pt(side.weight)?;
    let width_str = width_emu.to_string();
    let dash = prst_dash_val(side.style);
    let attrs: &[(&str, &str)] = match align {
        StrokeAlign::Center => &[("w", width_str.as_str()), ("cap", "flat")],
        StrokeAlign::Inset => &[("w", width_str.as_str()), ("cap", "flat"), ("algn", "in")],
    };
    w.elem("a:ln", attrs, |w| {
        write_solid_fill(w, side.color, inherited_opacity)?;
        w.empty("a:prstDash", &[("val", dash)])?;
        if let Some(head_type) = arrow_end_type(start_arrow) {
            w.empty(
                "a:headEnd",
                &[("type", head_type), ("w", "med"), ("len", "med")],
            )?;
        }
        if let Some(tail_type) = arrow_end_type(end_arrow) {
            w.empty(
                "a:tailEnd",
                &[("type", tail_type), ("w", "med"), ("len", "med")],
            )?;
        }
        Ok(())
    })
}

/// Writes explicit `<{tag}><a:noFill/></{tag}>` so PowerPoint never inherits default line styles.
pub(super) fn write_no_fill_ln(w: &mut XmlWriter, tag: &'static str) -> Result<(), F10Error> {
    w.elem(tag, &[], |w| w.empty("a:noFill", &[]))
}

/// Writes explicit `<a:ln><a:noFill/></a:ln>` so PowerPoint never inherits default line styles.
pub(super) fn write_no_ln(w: &mut XmlWriter) -> Result<(), F10Error> {
    write_no_fill_ln(w, "a:ln")
}

/// Writes `<a:xfrm><a:off .../><a:ext .../></a:xfrm>` from top-left `Rect` in PostScript points.
pub(super) fn write_rect_xfrm(w: &mut XmlWriter, rect: Rect) -> Result<(), F10Error> {
    let x = Emu::from_pt("x", rect.x())?.to_string();
    let y = Emu::from_pt("y", rect.y())?.to_string();
    let cx = Emu::from_non_negative_pt("cx", rect.width())?.to_string();
    let cy = Emu::from_non_negative_pt("cy", rect.height())?.to_string();
    w.elem("a:xfrm", &[], |w| {
        w.empty("a:off", &[("x", x.as_str()), ("y", y.as_str())])?;
        w.empty("a:ext", &[("cx", cx.as_str()), ("cy", cy.as_str())])
    })
}

/// Horizontal/vertical flip attributes emitted on `<a:xfrm>`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct XfrmFlip {
    pub flip_h: bool,
    pub flip_v: bool,
}

impl XfrmFlip {
    pub(super) const NONE: Self = Self {
        flip_h: false,
        flip_v: false,
    };
}

/// Writes `<a:xfrm [flipH="1"] [flipV="1"]><a:off .../><a:ext .../></a:xfrm>` from integer EMU.
pub(super) fn write_emu_xfrm(
    w: &mut XmlWriter,
    x: i64,
    y: i64,
    cx: i64,
    cy: i64,
    flip: XfrmFlip,
) -> Result<(), F10Error> {
    let x_str = x.to_string();
    let y_str = y.to_string();
    let cx_str = cx.to_string();
    let cy_str = cy.to_string();
    let attrs: &[(&str, &str)] = match (flip.flip_h, flip.flip_v) {
        (false, false) => &[],
        (true, false) => &[("flipH", "1")],
        (false, true) => &[("flipV", "1")],
        (true, true) => &[("flipH", "1"), ("flipV", "1")],
    };
    w.elem("a:xfrm", attrs, |w| {
        w.empty("a:off", &[("x", x_str.as_str()), ("y", y_str.as_str())])?;
        w.empty("a:ext", &[("cx", cx_str.as_str()), ("cy", cy_str.as_str())])
    })
}

/// Writes `<a:custGeom>` in strict ECMA-376 `CT_CustomGeometry2D` child order
/// (`avLst -> gdLst -> ahLst -> cxnLst -> rect -> pathLst`).
pub(super) fn write_cust_geom(
    w: &mut XmlWriter,
    path_w: i64,
    path_h: i64,
    fill_mode: CustomGeomFill,
    cmds: &[EmuPathCmd],
) -> Result<(), F10Error> {
    let w_str = path_w.to_string();
    let h_str = path_h.to_string();
    let path_attrs: &[(&str, &str)] = match fill_mode {
        CustomGeomFill::None => &[
            ("w", w_str.as_str()),
            ("h", h_str.as_str()),
            ("fill", "none"),
        ],
        CustomGeomFill::Default => &[("w", w_str.as_str()), ("h", h_str.as_str())],
    };

    w.elem("a:custGeom", &[], |w| {
        w.empty("a:avLst", &[])?;
        w.empty("a:gdLst", &[])?;
        w.empty("a:ahLst", &[])?;
        w.empty("a:cxnLst", &[])?;
        w.empty("a:rect", &[("l", "l"), ("t", "t"), ("r", "r"), ("b", "b")])?;
        w.elem("a:pathLst", &[], |w| {
            w.elem("a:path", path_attrs, |w| {
                for cmd in cmds {
                    match *cmd {
                        EmuPathCmd::MoveTo(px, py) => {
                            w.elem("a:moveTo", &[], |w| write_emu_pt(w, px, py))?;
                        }
                        EmuPathCmd::LineTo(px, py) => {
                            w.elem("a:lnTo", &[], |w| write_emu_pt(w, px, py))?;
                        }
                        EmuPathCmd::CubicTo { ctrl1, ctrl2, to } => {
                            w.elem("a:cubicBezTo", &[], |w| {
                                write_emu_pt(w, ctrl1.0, ctrl1.1)?;
                                write_emu_pt(w, ctrl2.0, ctrl2.1)?;
                                write_emu_pt(w, to.0, to.1)
                            })?;
                        }
                        EmuPathCmd::Close => {
                            w.empty("a:close", &[])?;
                        }
                    }
                }
                Ok(())
            })
        })
    })
}

fn write_emu_pt(w: &mut XmlWriter, x: i64, y: i64) -> Result<(), F10Error> {
    let x_str = x.to_string();
    let y_str = y.to_string();
    w.empty("a:pt", &[("x", x_str.as_str()), ("y", y_str.as_str())])
}

/// Writes `<a:prstGeom prst="roundRect">` with `adj` when `clamped_radius > 0`, else `prst="rect"`.
pub(super) fn write_rect_or_round_rect_geom(
    w: &mut XmlWriter,
    clamped_radius: f32,
    width: f32,
    height: f32,
) -> Result<(), F10Error> {
    if clamped_radius > 0.0 {
        let adj = ThousandthsPct::from_round_rect_adj(clamped_radius, width, height)?;
        let fmla = format!("val {adj}");
        w.elem("a:prstGeom", &[("prst", "roundRect")], |w| {
            w.elem("a:avLst", &[], |w| {
                w.empty("a:gd", &[("name", "adj"), ("fmla", fmla.as_str())])
            })
        })
    } else {
        w.elem("a:prstGeom", &[("prst", "rect")], |w| {
            w.empty("a:avLst", &[])
        })
    }
}

/// Writes a table cell border element (`a:lnL`, `a:lnR`, `a:lnT`, `a:lnB`) from `BoundTableBorder`.
///
/// Validates line width first (including `Double` total thickness `2 * weight + gap`) so negative,
/// non-finite, or `> 1584pt` widths fail fast; emits `<{tag}><a:noFill/></{tag}>` if the quantized
/// width is `0` EMU.
pub(super) fn write_table_border_ln(
    w: &mut XmlWriter,
    tag: &'static str,
    border: BoundTableBorder,
    inherited_opacity: f64,
) -> Result<(), F10Error> {
    let (width_emu, color, dash, cmpd) = match border {
        BoundTableBorder::Solid { weight, color } => (
            Emu::from_line_width_pt(weight)?,
            color,
            prst_dash_val(StrokeStyle::Solid),
            None,
        ),
        BoundTableBorder::Dashed { weight, color } => (
            Emu::from_line_width_pt(weight)?,
            color,
            prst_dash_val(StrokeStyle::Dashed),
            None,
        ),
        BoundTableBorder::Dotted { weight, color } => (
            Emu::from_line_width_pt(weight)?,
            color,
            prst_dash_val(StrokeStyle::Dotted),
            None,
        ),
        BoundTableBorder::Double { weight, gap, color } => {
            if !weight.is_non_negative() || !gap.is_non_negative() {
                return Err(F10Error::PptxEmitFailed {
                    reason: format!(
                        "double table border has negative component (weight={weight}, gap={gap})"
                    ),
                });
            }
            (
                Emu::from_line_width_pt_f64(border.thickness_f64())?,
                color,
                prst_dash_val(StrokeStyle::Solid),
                Some("dbl"),
            )
        }
    };

    if width_emu.get() == 0 {
        return write_no_fill_ln(w, tag);
    }

    let width_str = width_emu.to_string();
    let attrs: &[(&str, &str)] = match cmpd {
        Some(cmpd_val) => &[
            ("w", width_str.as_str()),
            ("cap", "flat"),
            ("cmpd", cmpd_val),
        ],
        None => &[("w", width_str.as_str()), ("cap", "flat")],
    };
    w.elem(tag, attrs, |w| {
        write_solid_fill(w, color, inherited_opacity)?;
        w.empty("a:prstDash", &[("val", dash)])
    })
}

/// Resolves the primary (first) family name of `stack_id`, mapped through `font_map`.
pub(super) fn resolve_stack_primary_family<'a>(
    doc: &'a BoundDocument,
    stack_id: FontStackId,
    font_map: &'a ValidatedFontMap,
) -> Result<&'a str, F10Error> {
    let raw = stack_first_family(doc, stack_id)?;
    Ok(font_map.resolve(raw))
}

/// Resolves `<a:latin>`, `<a:ea>`, and `<a:cs>` fallback families directly from `stack_id[0]` + `font_map`.
pub(super) fn resolve_fallback_fonts<'a>(
    doc: &'a BoundDocument,
    font_map: &'a ValidatedFontMap,
    stack_id: FontStackId,
) -> Result<ResolvedRunFonts<'a>, F10Error> {
    let primary = resolve_stack_primary_family(doc, stack_id, font_map)?;
    Ok(ResolvedRunFonts {
        latin: primary,
        ea: primary,
        cs: primary,
    })
}

/// Resolves `<a:latin>`, `<a:ea>`, and `<a:cs>` for one run from `ShapedParagraph` glyph runs
/// via `FontSet::face_family` classified by Unicode script, falling back to `fallback_family` and
/// applying `ValidatedFontMap`.
pub(super) fn resolve_paragraph_run_fonts<'a>(
    fonts: &'a FontSet,
    font_map: &'a ValidatedFontMap,
    paragraph: &ShapedParagraph,
    run_index: u32,
    fallback_family: &'a str,
) -> ResolvedRunFonts<'a> {
    let mut latin: Option<&'a str> = None;
    let mut weak_latin: Option<&'a str> = None;
    let mut ea: Option<&'a str> = None;
    let mut cs: Option<&'a str> = None;

    for line in &paragraph.lines {
        for glyph_run in &line.glyph_runs {
            if glyph_run.run_index != run_index {
                continue;
            }
            let Some(family) = fonts.face_family(glyph_run.blob_id, glyph_run.face_index) else {
                continue;
            };
            for glyph in &glyph_run.glyphs {
                let Some(slice) = paragraph.text.get(glyph.text_range.clone()) else {
                    continue;
                };
                for ch in slice.chars() {
                    match classify_char_script(ch) {
                        CharScript::Latin => {
                            if latin.is_none() {
                                latin = Some(family);
                            }
                        }
                        CharScript::EastAsian => {
                            if ea.is_none() {
                                ea = Some(family);
                            }
                        }
                        CharScript::ComplexScript => {
                            if cs.is_none() {
                                cs = Some(family);
                            }
                        }
                        CharScript::WeakNonSpace => {
                            if weak_latin.is_none() {
                                weak_latin = Some(family);
                            }
                        }
                        CharScript::Neutral => {}
                    }
                }
            }
        }
    }

    ResolvedRunFonts {
        latin: font_map.resolve(latin.or(weak_latin).unwrap_or(fallback_family)),
        ea: font_map.resolve(ea.unwrap_or(fallback_family)),
        cs: font_map.resolve(cs.unwrap_or(fallback_family)),
    }
}

/// Resolves `<a:latin>`, `<a:ea>`, and `<a:cs>` for one run from `ShapedParagraph` glyph runs
/// via `FontSet::face_family` classified by Unicode script, falling back to `stack_id[0]` and
/// applying `ValidatedFontMap`.
pub(super) fn resolve_run_fonts<'a>(
    doc: &'a BoundDocument,
    fonts: &'a FontSet,
    font_map: &'a ValidatedFontMap,
    paragraph: &ShapedParagraph,
    run_index: u32,
    stack_id: FontStackId,
) -> Result<ResolvedRunFonts<'a>, F10Error> {
    let fallback = stack_first_family(doc, stack_id)?;
    Ok(resolve_paragraph_run_fonts(
        fonts, font_map, paragraph, run_index, fallback,
    ))
}

fn stack_first_family(doc: &BoundDocument, stack_id: FontStackId) -> Result<&str, F10Error> {
    doc.font_stack(stack_id)
        .and_then(|stack| stack.families.first())
        .map(|fam| fam.canonical_name.as_str())
        .ok_or_else(|| F10Error::PptxEmitFailed {
            reason: format!("missing bound font stack {}", stack_id.as_usize()),
        })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CharScript {
    Latin,
    EastAsian,
    ComplexScript,
    WeakNonSpace,
    Neutral,
}

fn classify_char_script(ch: char) -> CharScript {
    let cp = ch as u32;
    if is_east_asian_codepoint(cp) {
        return CharScript::EastAsian;
    }
    if is_complex_script_codepoint(cp) {
        return CharScript::ComplexScript;
    }
    if is_strong_latin_codepoint(ch, cp) {
        return CharScript::Latin;
    }
    if ch.is_whitespace() || ch.is_control() {
        return CharScript::Neutral;
    }
    CharScript::WeakNonSpace
}

const fn is_east_asian_codepoint(cp: u32) -> bool {
    matches!(
        cp,
        0x1100..=0x11FF
            | 0x2E80..=0x2EFF
            | 0x2F00..=0x2FDF
            | 0x2FF0..=0x2FFF
            | 0x3000..=0x303F
            | 0x3040..=0x309F
            | 0x30A0..=0x30FF
            | 0x3100..=0x312F
            | 0x3130..=0x318F
            | 0x3190..=0x31EF
            | 0x31F0..=0x31FF
            | 0x3200..=0x32FF
            | 0x3300..=0x33FF
            | 0x3400..=0x4DBF
            | 0x4E00..=0x9FFF
            | 0xA960..=0xA97F
            | 0xAC00..=0xD7AF
            | 0xD7B0..=0xD7FF
            | 0xF900..=0xFAFF
            | 0xFE10..=0xFE1F
            | 0xFE30..=0xFE4F
            | 0xFF00..=0xFFEF
            | 0x20000..=0x2FA1F
            | 0x30000..=0x323AF
    )
}

const fn is_complex_script_codepoint(cp: u32) -> bool {
    matches!(
        cp,
        0x0590..=0x05FF
            | 0x0600..=0x06FF
            | 0x0700..=0x074F
            | 0x0750..=0x077F
            | 0x0780..=0x07BF
            | 0x07C0..=0x07FF
            | 0x0800..=0x08FF
            | 0x0900..=0x0DFF
            | 0x0E00..=0x0EFF
            | 0x0F00..=0x109F
            | 0x1780..=0x17FF
            | 0xFB1D..=0xFB4F
            | 0xFB50..=0xFDFF
            | 0xFE70..=0xFEFF
    )
}

const fn is_strong_latin_codepoint(ch: char, cp: u32) -> bool {
    ch.is_ascii_alphanumeric()
        || matches!(
            cp,
            0x00C0..=0x02AF
                | 0x0370..=0x052F
                | 0x1D00..=0x1FFF
                | 0x2C60..=0x2C7F
                | 0xA720..=0xA7FF
        )
}

#[cfg(test)]
mod tests {
    use crate::compiler::bind::table::BoundTableBorder;
    use crate::compiler::bind::{BoundFill, BoundGradientStop};
    use crate::compiler::emit::pptx::style::{
        CharScript, classify_char_script, effective_alpha, project_linear_gradient, write_fill,
        write_no_fill_ln, write_no_ln, write_table_border_ln,
    };
    use crate::compiler::emit::pptx::units::ThousandthsPct;
    use crate::compiler::emit::pptx::xml::XmlWriter;
    use crate::compiler::ingest::ValidatedGradientPoint;
    use crate::error::ErrorCode;
    use crate::geometry::Pt;
    use crate::spec::Rgba;

    const RED: Rgba = Rgba {
        r: 255,
        g: 0,
        b: 0,
        a: 255,
    };
    const GREEN: Rgba = Rgba {
        r: 0,
        g: 255,
        b: 0,
        a: 255,
    };
    const BLUE: Rgba = Rgba {
        r: 0,
        g: 0,
        b: 255,
        a: 255,
    };

    #[test]
    fn project_linear_gradient_handles_cardinal_diagonal_and_inset_spans() {
        let stops = [
            BoundGradientStop {
                offset: 0.0,
                color: RED,
            },
            BoundGradientStop {
                offset: 1.0,
                color: BLUE,
            },
        ];

        // Horizontal left -> right: ang = 0, stops at 0 and 100_000.
        let horiz = project_linear_gradient(
            ValidatedGradientPoint { x: 0.0, y: 0.0 },
            ValidatedGradientPoint { x: 1.0, y: 0.0 },
            &stops,
            200.0,
            100.0,
        )
        .unwrap();
        assert_eq!(horiz.ang.to_string(), "0");
        assert_eq!(
            horiz.stops,
            vec![(ThousandthsPct::ZERO, RED), (ThousandthsPct::FULL, BLUE)]
        );

        // Vertical top -> bottom: ang = 5_400_000 (90°).
        let vert = project_linear_gradient(
            ValidatedGradientPoint { x: 0.0, y: 0.0 },
            ValidatedGradientPoint { x: 0.0, y: 1.0 },
            &stops,
            200.0,
            100.0,
        )
        .unwrap();
        assert_eq!(vert.ang.to_string(), "5400000");
        assert_eq!(vert.stops.len(), 2);

        // Diagonal on 100x100 square: ang = 2_700_000 (45°), full span [0, 100_000].
        let diag = project_linear_gradient(
            ValidatedGradientPoint { x: 0.0, y: 0.0 },
            ValidatedGradientPoint { x: 1.0, y: 1.0 },
            &stops,
            100.0,
            100.0,
        )
        .unwrap();
        assert_eq!(diag.ang.to_string(), "2700000");
        assert_eq!(
            diag.stops,
            vec![(ThousandthsPct::ZERO, RED), (ThousandthsPct::FULL, BLUE)]
        );

        // Inset horizontal [0.2, 0.8] with 3 stops -> padded at 0 and 100_000.
        let three_stops = [
            BoundGradientStop {
                offset: 0.0,
                color: RED,
            },
            BoundGradientStop {
                offset: 0.5,
                color: GREEN,
            },
            BoundGradientStop {
                offset: 1.0,
                color: BLUE,
            },
        ];
        let inset = project_linear_gradient(
            ValidatedGradientPoint { x: 0.2, y: 0.0 },
            ValidatedGradientPoint { x: 0.8, y: 0.0 },
            &three_stops,
            200.0,
            100.0,
        )
        .unwrap();
        assert_eq!(inset.ang.to_string(), "0");
        assert_eq!(inset.stops.len(), 5);
        assert_eq!(inset.stops[0], (ThousandthsPct::ZERO, RED));
        assert_eq!(inset.stops[1].0.to_string(), "20000");
        assert_eq!(inset.stops[2].0.to_string(), "50000");
        assert_eq!(inset.stops[3].0.to_string(), "80000");
        assert_eq!(inset.stops[4], (ThousandthsPct::FULL, BLUE));
    }

    #[test]
    fn effective_alpha_multiplies_color_alpha_and_inherited_opacity() {
        let half_rgba = Rgba {
            r: 10,
            g: 20,
            b: 30,
            a: 128,
        };
        let combined = effective_alpha(half_rgba, 0.5).unwrap();
        assert_eq!(combined.to_string(), "25098");
        assert_eq!(effective_alpha(RED, 1.0).unwrap(), ThousandthsPct::FULL);
        assert_eq!(effective_alpha(RED, 0.0).unwrap(), ThousandthsPct::ZERO);
    }

    #[test]
    fn script_classifier_routes_latin_cjk_arabic_and_neutrals() {
        assert_eq!(classify_char_script('A'), CharScript::Latin);
        assert_eq!(classify_char_script('7'), CharScript::Latin);
        assert_eq!(classify_char_script('\u{00E9}'), CharScript::Latin);
        assert_eq!(classify_char_script('\u{4E2D}'), CharScript::EastAsian);
        assert_eq!(classify_char_script('\u{3042}'), CharScript::EastAsian);
        assert_eq!(classify_char_script('\u{AC00}'), CharScript::EastAsian);
        assert_eq!(classify_char_script('\u{0627}'), CharScript::ComplexScript);
        assert_eq!(classify_char_script('\u{05D0}'), CharScript::ComplexScript);
        assert_eq!(classify_char_script(' '), CharScript::Neutral);
        assert_eq!(classify_char_script('-'), CharScript::WeakNonSpace);
    }

    #[test]
    fn write_fill_collapses_empty_single_stop_and_zero_length_gradients() {
        let render = |fill: &BoundFill| -> String {
            let mut w = XmlWriter::new();
            w.elem("root", &[], |w| write_fill(w, fill, 100.0, 50.0, 1.0))
                .unwrap();
            String::from_utf8(w.finish().unwrap()).unwrap()
        };

        let empty = BoundFill::LinearGradient {
            start: ValidatedGradientPoint { x: 0.0, y: 0.0 },
            end: ValidatedGradientPoint { x: 1.0, y: 0.0 },
            stops: Vec::new(),
        };
        assert!(render(&empty).contains("<a:noFill/>"));

        let single = BoundFill::LinearGradient {
            start: ValidatedGradientPoint { x: 0.0, y: 0.0 },
            end: ValidatedGradientPoint { x: 1.0, y: 0.0 },
            stops: vec![BoundGradientStop {
                offset: 0.0,
                color: RED,
            }],
        };
        let single_xml = render(&single);
        assert!(single_xml.contains("<a:solidFill><a:srgbClr val=\"FF0000\"/></a:solidFill>"));

        let zero_len = BoundFill::LinearGradient {
            start: ValidatedGradientPoint { x: 0.5, y: 0.5 },
            end: ValidatedGradientPoint { x: 0.5, y: 0.5 },
            stops: vec![
                BoundGradientStop {
                    offset: 0.0,
                    color: RED,
                },
                BoundGradientStop {
                    offset: 1.0,
                    color: BLUE,
                },
            ],
        };
        let zero_xml = render(&zero_len);
        assert!(zero_xml.contains("<a:solidFill><a:srgbClr val=\"0000FF\"/></a:solidFill>"));
    }

    #[test]
    fn write_table_border_ln_emits_all_styles_opacity_zero_fallback_and_bounds_errors() {
        let pt = |v: f32| Pt::new("border", v).unwrap();
        let render = |tag: &'static str, border: BoundTableBorder, opacity: f64| {
            let mut w = XmlWriter::new();
            let res = w.elem("root", &[], |w| {
                write_table_border_ln(w, tag, border, opacity)
            });
            res.map(|()| String::from_utf8(w.finish().unwrap()).unwrap())
        };

        // Solid, Dashed, Dotted.
        let solid = render(
            "a:lnT",
            BoundTableBorder::Solid {
                weight: pt(1.0),
                color: RED,
            },
            1.0,
        )
        .unwrap();
        assert!(solid.contains(
            r#"<a:lnT w="12700" cap="flat"><a:solidFill><a:srgbClr val="FF0000"/></a:solidFill><a:prstDash val="solid"/></a:lnT>"#
        ));

        let dashed = render(
            "a:lnB",
            BoundTableBorder::Dashed {
                weight: pt(0.5),
                color: GREEN,
            },
            1.0,
        )
        .unwrap();
        assert!(dashed.contains(
            r#"<a:lnB w="6350" cap="flat"><a:solidFill><a:srgbClr val="00FF00"/></a:solidFill><a:prstDash val="dash"/></a:lnB>"#
        ));

        let dotted = render(
            "a:lnR",
            BoundTableBorder::Dotted {
                weight: pt(0.75),
                color: BLUE,
            },
            0.5,
        )
        .unwrap();
        assert!(dotted.contains(
            r#"<a:lnR w="9525" cap="flat"><a:solidFill><a:srgbClr val="0000FF"><a:alpha val="50000"/></a:srgbClr></a:solidFill><a:prstDash val="sysDot"/></a:lnR>"#
        ));

        // Double: w = round((2 * weight + gap) * 12_700), cmpd="dbl", prstDash="solid", with opacity.
        let half_blue = Rgba {
            r: 0,
            g: 0,
            b: 255,
            a: 128,
        };
        let dbl = render(
            "a:lnB",
            BoundTableBorder::Double {
                weight: pt(0.5),
                gap: pt(0.75),
                color: half_blue,
            },
            0.5,
        )
        .unwrap();
        // (2 * 0.5 + 0.75) * 12_700 = 1.75 * 12_700 = 22_225 EMU.
        // alpha = (128 / 255) * 0.5 = 25098.
        assert!(dbl.contains(
            r#"<a:lnB w="22225" cap="flat" cmpd="dbl"><a:solidFill><a:srgbClr val="0000FF"><a:alpha val="25098"/></a:srgbClr></a:solidFill><a:prstDash val="solid"/></a:lnB>"#
        ));

        // Zero-EMU quantized width (both exact 0 and sub-0.5-EMU positive) falls back to `<a:noFill/>`.
        for zero_border in [
            BoundTableBorder::Solid {
                weight: Pt::ZERO,
                color: RED,
            },
            BoundTableBorder::Solid {
                weight: pt(0.000_01),
                color: RED,
            },
            BoundTableBorder::Double {
                weight: Pt::ZERO,
                gap: Pt::ZERO,
                color: RED,
            },
            BoundTableBorder::Double {
                weight: pt(0.000_01),
                gap: pt(0.000_01),
                color: RED,
            },
        ] {
            let xml = render("a:lnL", zero_border, 1.0).unwrap();
            assert!(
                xml.contains("<a:lnL><a:noFill/></a:lnL>"),
                "expected noFill fallback, got {xml}"
            );
        }

        // Negative or > 1584pt widths fail fast BEFORE zero fallback.
        for bad_border in [
            BoundTableBorder::Solid {
                weight: pt(-0.5),
                color: RED,
            },
            BoundTableBorder::Solid {
                weight: pt(-1e-7),
                color: RED,
            },
            BoundTableBorder::Solid {
                weight: pt(1585.0),
                color: RED,
            },
            BoundTableBorder::Double {
                weight: pt(800.0),
                gap: pt(0.0),
                color: RED,
            },
            BoundTableBorder::Double {
                weight: pt(792.0),
                gap: pt(1.0),
                color: RED,
            },
            BoundTableBorder::Double {
                weight: pt(-1.0),
                gap: pt(5.0),
                color: RED,
            },
            BoundTableBorder::Double {
                weight: pt(1.0),
                gap: pt(-0.5),
                color: RED,
            },
        ] {
            let err = render("a:lnB", bad_border, 1.0).unwrap_err();
            assert_eq!(
                err.code(),
                ErrorCode::PptxEmitFailed,
                "expected error for {bad_border:?}"
            );
        }

        // `write_no_fill_ln` and delegated `write_no_ln`.
        let mut w = XmlWriter::new();
        w.elem("root", &[], |w| {
            write_no_fill_ln(w, "a:lnL")?;
            write_no_ln(w)
        })
        .unwrap();
        let no_fill_xml = String::from_utf8(w.finish().unwrap()).unwrap();
        assert!(no_fill_xml.contains("<a:lnL><a:noFill/></a:lnL><a:ln><a:noFill/></a:ln>"));
    }

    #[test]
    fn resolve_paragraph_run_fonts_maps_latin_ea_cs_and_fallback() {
        use f10_fonts::DEFAULT_LATIN_FONTS;
        use indexmap::IndexMap;

        use crate::compiler::emit::PptxOptions;
        use crate::compiler::emit::pptx::context::ValidatedFontMap;
        use crate::compiler::emit::pptx::style::{ResolvedRunFonts, resolve_paragraph_run_fonts};
        use crate::fonts::FontSet;
        use crate::test_support::font_fixtures::{
            build_format4_cmap, build_sfnt, build_synthetic_cjk_font, build_utf16_name_table,
            read_sfnt_tables, strip_variation_tables,
        };
        use crate::text::{ShapedParagraph, TextMeasureStyle, TextShaper};

        let mut fonts = FontSet::new();
        for bundled in DEFAULT_LATIN_FONTS {
            fonts.register(bundled.bytes).unwrap();
        }
        fonts.register(build_synthetic_cjk_font()).unwrap();

        let (version, mut tables) = read_sfnt_tables(DEFAULT_LATIN_FONTS[2].bytes);
        strip_variation_tables(&mut tables);
        tables.retain(|(tag, _)| tag != b"name" && tag != b"cmap");
        tables.push((
            *b"name",
            build_utf16_name_table("Test Arabic", "Regular", "TestArabic-Regular"),
        ));
        tables.push((
            *b"cmap",
            build_format4_cmap(&[(0x0020, 3), (0x0627, 4), (0x0628, 5), (0x062A, 6)]),
        ));
        fonts.register(build_sfnt(version, tables)).unwrap();

        let shaper = TextShaper::new(&fonts);
        let mut map = IndexMap::new();
        map.insert("Instrument Sans".to_owned(), "Calibri".to_owned());
        map.insert("Test CJK".to_owned(), "Microsoft YaHei".to_owned());
        map.insert("Test Arabic".to_owned(), "Tahoma".to_owned());
        let font_map = ValidatedFontMap::parse(&PptxOptions { font_map: map }).unwrap();

        // Mixed Latin + CJK + Arabic resolves all 3 script slots independently through `font_map`.
        let stack = ["Instrument Sans", "Test CJK", "Test Arabic"];
        let style = TextMeasureStyle {
            families: &stack,
            size: Pt::new("sz", 10.0).unwrap(),
            weight: 400,
            italic: false,
            letter_spacing: Pt::ZERO,
            tnum: false,
        };
        let (_, shaped) =
            shaper.measure_and_shape_text("Q1 \u{4E2D}\u{6587} \u{0627}\u{0628}", &style);
        let resolved =
            resolve_paragraph_run_fonts(&fonts, &font_map, &shaped, 0, "Instrument Sans");
        assert_eq!(
            resolved,
            ResolvedRunFonts {
                latin: "Calibri",
                ea: "Microsoft YaHei",
                cs: "Tahoma",
            }
        );

        // Empty paragraph falls back all 3 slots to mapped fallback family.
        let empty = ShapedParagraph::empty();
        assert_eq!(
            resolve_paragraph_run_fonts(&fonts, &font_map, &empty, 0, "Instrument Sans"),
            ResolvedRunFonts {
                latin: "Calibri",
                ea: "Calibri",
                cs: "Calibri",
            }
        );
        // Unmapped fallback preserves literal fallback family name.
        assert_eq!(
            resolve_paragraph_run_fonts(&fonts, &font_map, &empty, 0, "FallbackFont"),
            ResolvedRunFonts {
                latin: "FallbackFont",
                ea: "FallbackFont",
                cs: "FallbackFont",
            }
        );
    }

    #[test]
    fn write_ln_with_arrows_emits_schema_ordered_head_and_tail_ends() {
        use crate::compiler::bind::BoundStrokeSide;
        use crate::compiler::emit::pptx::style::{StrokeAlign, write_ln, write_ln_with_arrows};
        use crate::spec::{ArrowHead, StrokeStyle};

        let render = |side: BoundStrokeSide,
                      opacity: f64,
                      align: StrokeAlign,
                      start: ArrowHead,
                      end: ArrowHead|
         -> String {
            let mut w = XmlWriter::new();
            w.elem("root", &[], |w| {
                write_ln_with_arrows(w, side, opacity, align, start, end)
            })
            .unwrap();
            String::from_utf8(w.finish().unwrap()).unwrap()
        };

        let side = BoundStrokeSide {
            weight: Pt::new("w", 1.5).unwrap(),
            color: RED,
            style: StrokeStyle::Dashed,
        };

        // Arrowless matches write_ln byte-for-byte with no headEnd/tailEnd.
        let mut plain_w = XmlWriter::new();
        plain_w
            .elem("root", &[], |w| write_ln(w, side, 1.0, StrokeAlign::Center))
            .unwrap();
        let plain_expected = String::from_utf8(plain_w.finish().unwrap()).unwrap();
        let plain = render(
            side,
            1.0,
            StrokeAlign::Center,
            ArrowHead::None,
            ArrowHead::None,
        );
        assert_eq!(plain, plain_expected);
        assert!(!plain.contains("headEnd"));
        assert!(!plain.contains("tailEnd"));

        // Start-only emits headEnd after prstDash.
        let start_only = render(
            side,
            1.0,
            StrokeAlign::Center,
            ArrowHead::Triangle,
            ArrowHead::None,
        );
        assert!(start_only.contains(
            r#"<a:ln w="19050" cap="flat"><a:solidFill><a:srgbClr val="FF0000"/></a:solidFill><a:prstDash val="dash"/><a:headEnd type="triangle" w="med" len="med"/></a:ln>"#
        ));

        // End-only emits tailEnd after prstDash.
        let end_only = render(
            side,
            0.5,
            StrokeAlign::Center,
            ArrowHead::None,
            ArrowHead::Triangle,
        );
        assert!(end_only.contains(
            r#"<a:ln w="19050" cap="flat"><a:solidFill><a:srgbClr val="FF0000"><a:alpha val="50000"/></a:srgbClr></a:solidFill><a:prstDash val="dash"/><a:tailEnd type="triangle" w="med" len="med"/></a:ln>"#
        ));

        // Both arrows emit solidFill -> prstDash -> headEnd -> tailEnd in exact order.
        let dotted_side = BoundStrokeSide {
            weight: Pt::new("w", 2.0).unwrap(),
            color: BLUE,
            style: StrokeStyle::Dotted,
        };
        let both = render(
            dotted_side,
            1.0,
            StrokeAlign::Inset,
            ArrowHead::Triangle,
            ArrowHead::Triangle,
        );
        assert!(both.contains(
            r#"<a:ln w="25400" cap="flat" algn="in"><a:solidFill><a:srgbClr val="0000FF"/></a:solidFill><a:prstDash val="sysDot"/><a:headEnd type="triangle" w="med" len="med"/><a:tailEnd type="triangle" w="med" len="med"/></a:ln>"#
        ));
    }
}
