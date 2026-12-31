//! Layer 3 PPTX chart emitter: exhaustive `ChartScene` -> `<p:grpSp>` DrawingML lowering
//! with expanded group frame, `inherited_opacity` propagation, and geometric `ClipRect` clipping.

use std::f64::consts::PI;

use crate::charts::marks::{Aabb, Segment2D, liang_barsky_clip};
use crate::charts::scene::{TextBoxMetrics, chart_text_aabb};
use crate::charts::{
    ChartPrimitive, ChartScene, ChartStroke, ChartText, ChartTextAnchor, PathCommand,
};
use crate::compiler::bind::BoundStrokeSide;
use crate::compiler::emit::common::{KAPPA, SharedTextShaper, clamp_radius};
use crate::compiler::emit::pptx::context::{SlideContext, ValidatedFontMap};
use crate::compiler::emit::pptx::style::{
    CustomGeomFill, EmuPathCmd, StrokeAlign, XfrmFlip, resolve_paragraph_run_fonts,
    write_cust_geom, write_emu_xfrm, write_ln, write_no_ln, write_rect_or_round_rect_geom,
    write_solid_fill,
};
use crate::compiler::emit::pptx::text::{ChartTextRunStyle, write_chart_text_body};
use crate::compiler::emit::pptx::units::Emu;
use crate::compiler::emit::pptx::xml::{XmlWriter, is_xml_1_0_char};
use crate::error::F10Error;
use crate::fonts::FontSet;
use crate::geometry::{Point, Pt, Rect};
use crate::id::NodeId;
use crate::spec::Rgba;
use crate::text::TextMeasureStyle;

const GEOM_EPS: f64 = 1e-9;
const SEG_LEN_EPS: f64 = 1e-6;
const CIRCLE_CLIP_SEGMENTS: usize = 32;
const BEZIER_FLATNESS_PT: f64 = 0.25;
const BEZIER_MAX_DEPTH: u8 = 8;

/// Context passed from Layer 4 (`slide.rs`) into Layer 3 (`chart.rs`) for emitting one `ChartScene`.
pub(super) struct ChartEmitContext<'a, 's, 'sh> {
    pub fonts: &'a FontSet,
    pub font_map: &'a ValidatedFontMap,
    pub shaper: SharedTextShaper<'a, 'sh>,
    pub slide_ctx: &'s mut SlideContext,
    pub inherited_opacity: f64,
}

#[derive(Debug, Clone, Copy)]
struct ChartOrigin {
    node_id: NodeId,
    ox: f64,
    oy: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct EmuBounds {
    min_x: i64,
    min_y: i64,
    max_x: i64,
    max_y: i64,
}

impl EmuBounds {
    fn from_origin_extent(x: i64, y: i64, cx: i64, cy: i64) -> Result<Self, F10Error> {
        let max_x = x.checked_add(cx).ok_or_else(|| F10Error::PptxEmitFailed {
            reason: format!("chart shape right bound overflow ({x} + {cx})"),
        })?;
        let max_y = y.checked_add(cy).ok_or_else(|| F10Error::PptxEmitFailed {
            reason: format!("chart shape bottom bound overflow ({y} + {cy})"),
        })?;
        Emu::from_raw_coord("chart shape left", x)?;
        Emu::from_raw_coord("chart shape top", y)?;
        Emu::from_raw_coord("chart shape right", max_x)?;
        Emu::from_raw_coord("chart shape bottom", max_y)?;
        Ok(Self {
            min_x: x,
            min_y: y,
            max_x,
            max_y,
        })
    }

    fn expand_by_half_stroke(self, stroke: Option<ValidatedChartStroke>) -> Result<Self, F10Error> {
        let Some(stroke) = stroke else {
            return Ok(self);
        };
        let half = (stroke.width_emu.get() + 1) / 2;
        let min_x = self
            .min_x
            .checked_sub(half)
            .ok_or_else(|| F10Error::PptxEmitFailed {
                reason: "chart stroke outer left bound overflow".to_owned(),
            })?;
        let min_y = self
            .min_y
            .checked_sub(half)
            .ok_or_else(|| F10Error::PptxEmitFailed {
                reason: "chart stroke outer top bound overflow".to_owned(),
            })?;
        let max_x = self
            .max_x
            .checked_add(half)
            .ok_or_else(|| F10Error::PptxEmitFailed {
                reason: "chart stroke outer right bound overflow".to_owned(),
            })?;
        let max_y = self
            .max_y
            .checked_add(half)
            .ok_or_else(|| F10Error::PptxEmitFailed {
                reason: "chart stroke outer bottom bound overflow".to_owned(),
            })?;
        Emu::from_raw_coord("chart stroked shape left", min_x)?;
        Emu::from_raw_coord("chart stroked shape top", min_y)?;
        Emu::from_raw_coord("chart stroked shape right", max_x)?;
        Emu::from_raw_coord("chart stroked shape bottom", max_y)?;
        Ok(Self {
            min_x,
            min_y,
            max_x,
            max_y,
        })
    }

    fn union(self, other: Self) -> Self {
        Self {
            min_x: self.min_x.min(other.min_x),
            min_y: self.min_y.min(other.min_y),
            max_x: self.max_x.max(other.max_x),
            max_y: self.max_y.max(other.max_y),
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct ValidatedChartStroke {
    side: BoundStrokeSide,
    width_emu: Emu,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum PathSeg {
    Line((f64, f64)),
    Cubic {
        ctrl1: (f64, f64),
        ctrl2: (f64, f64),
        to: (f64, f64),
    },
}

#[derive(Debug, Clone, PartialEq)]
struct Subpath {
    start: (f64, f64),
    segments: Vec<PathSeg>,
    closed: bool,
}

struct LoweredChartShape<'a> {
    outer_bounds: EmuBounds,
    kind: LoweredChartShapeKind<'a>,
}

enum LoweredChartShapeKind<'a> {
    Rect {
        x: i64,
        y: i64,
        cx: i64,
        cy: i64,
        clamped_radius: f32,
        final_w: f32,
        final_h: f32,
        fill: Option<Rgba>,
        stroke: Option<ValidatedChartStroke>,
    },
    Line {
        x: i64,
        y: i64,
        cx: i64,
        cy: i64,
        flip_h: bool,
        flip_v: bool,
        stroke: ValidatedChartStroke,
    },
    Ellipse {
        x: i64,
        y: i64,
        cx: i64,
        cy: i64,
        fill: Option<Rgba>,
        stroke: Option<ValidatedChartStroke>,
    },
    CustomGeom {
        x: i64,
        y: i64,
        w: i64,
        h: i64,
        cmds: Vec<EmuPathCmd>,
        fill: Option<Rgba>,
        stroke: Option<ValidatedChartStroke>,
    },
    Text {
        x: i64,
        y: i64,
        cx: i64,
        cy: i64,
        content: &'a str,
        algn: &'static str,
        is_rtl: bool,
        style: ChartTextRunStyle<'a>,
    },
}

struct LoweringEnv<'a, 'sh, 'b, 'sc> {
    fonts: &'a FontSet,
    font_map: &'a ValidatedFontMap,
    shaper: &'b mut SharedTextShaper<'a, 'sh>,
    origin: ChartOrigin,
    families: &'b [&'sc str],
    fallback_family: &'sc str,
}

/// Emits one `<p:grpSp>` containing lowered DrawingML vector and text shapes for `scene`.
///
/// Validates chart bounds eagerly; skips emission cleanly (without consuming shape IDs) when
/// `scene.primitives` is empty, `rect` has zero area, or zero shapes survive clipping/lowering.
pub(super) fn emit_chart(
    w: &mut XmlWriter,
    ctx: &mut ChartEmitContext<'_, '_, '_>,
    node_id: NodeId,
    rect: Rect,
    scene: &ChartScene,
) -> Result<(), F10Error> {
    let ox = f64::from(rect.x().get());
    let oy = f64::from(rect.y().get());
    let rect_w = f64::from(rect.width().get());
    let rect_h = f64::from(rect.height().get());
    let vp_w = f64::from(scene.viewport.width().get());
    let vp_h = f64::from(scene.viewport.height().get());

    validate_finite_f64("chart origin x", ox, node_id)?;
    validate_finite_f64("chart origin y", oy, node_id)?;
    validate_finite_f64("chart rect width", rect_w, node_id)?;
    validate_finite_f64("chart rect height", rect_h, node_id)?;
    validate_finite_f64("chart viewport width", vp_w, node_id)?;
    validate_finite_f64("chart viewport height", vp_h, node_id)?;

    let origin_x_emu = Emu::from_pt_f64("chart origin x", ox)?.get();
    let origin_y_emu = Emu::from_pt_f64("chart origin y", oy)?.get();
    let _ = Emu::from_non_negative_pt_f64("chart rect width", rect_w)?;
    let _ = Emu::from_non_negative_pt_f64("chart rect height", rect_h)?;
    let vp_right_emu = Emu::from_pt_f64("chart viewport right", ox + vp_w)?.get();
    let vp_bottom_emu = Emu::from_pt_f64("chart viewport bottom", oy + vp_h)?.get();

    if scene.primitives.is_empty() || rect_w <= 0.0 || rect_h <= 0.0 {
        return Ok(());
    }

    let origin = ChartOrigin { node_id, ox, oy };
    let family_refs: Vec<&str> = scene.font_families.iter().map(String::as_str).collect();
    let fallback_family = scene
        .font_families
        .first()
        .map_or("Calibri", String::as_str);

    // Phase 1: Lower all primitives into slide-space EMU shapes with exact outer bounds.
    let mut lowered = Vec::with_capacity(scene.primitives.len());
    {
        let mut env = LoweringEnv {
            fonts: ctx.fonts,
            font_map: ctx.font_map,
            shaper: &mut ctx.shaper,
            origin,
            families: &family_refs,
            fallback_family,
        };
        lower_primitives(&mut env, &scene.primitives, None, &mut lowered)?;
    }

    if lowered.is_empty() {
        return Ok(());
    }

    // Phase 2: Compute expanded `<p:grpSp>` frame in integer EMU (1:1 slide-space scale)
    // covering `[origin .. origin + viewport]` union every child's outer bounds.
    let mut group_bounds = EmuBounds {
        min_x: origin_x_emu.min(vp_right_emu),
        min_y: origin_y_emu.min(vp_bottom_emu),
        max_x: origin_x_emu.max(vp_right_emu),
        max_y: origin_y_emu.max(vp_bottom_emu),
    };
    for shape in &lowered {
        group_bounds = group_bounds.union(shape.outer_bounds);
    }

    let grp_x = Emu::from_raw_coord("chart group x", group_bounds.min_x)?.get();
    let grp_y = Emu::from_raw_coord("chart group y", group_bounds.min_y)?.get();
    let raw_grp_cx = group_bounds
        .max_x
        .checked_sub(group_bounds.min_x)
        .ok_or_else(|| F10Error::PptxEmitFailed {
            reason: format!("chart group width overflow for node {node_id}"),
        })?;
    let raw_grp_cy = group_bounds
        .max_y
        .checked_sub(group_bounds.min_y)
        .ok_or_else(|| F10Error::PptxEmitFailed {
            reason: format!("chart group height overflow for node {node_id}"),
        })?;
    let grp_cx = Emu::from_raw_non_negative("chart group cx", raw_grp_cx.max(1))?.get();
    let grp_cy = Emu::from_raw_non_negative("chart group cy", raw_grp_cy.max(1))?.get();

    let group_id = ctx.slide_ctx.next_shape_id()?;
    let group_id_str = group_id.to_string();
    let group_name = format!("Chart {group_id}");
    let grp_x_str = grp_x.to_string();
    let grp_y_str = grp_y.to_string();
    let grp_cx_str = grp_cx.to_string();
    let grp_cy_str = grp_cy.to_string();

    w.elem("p:grpSp", &[], |w| {
        w.elem("p:nvGrpSpPr", &[], |w| {
            w.empty(
                "p:cNvPr",
                &[("id", group_id_str.as_str()), ("name", group_name.as_str())],
            )?;
            w.empty("p:cNvGrpSpPr", &[])?;
            w.empty("p:nvPr", &[])
        })?;
        w.elem("p:grpSpPr", &[], |w| {
            w.elem("a:xfrm", &[], |w| {
                w.empty(
                    "a:off",
                    &[("x", grp_x_str.as_str()), ("y", grp_y_str.as_str())],
                )?;
                w.empty(
                    "a:ext",
                    &[("cx", grp_cx_str.as_str()), ("cy", grp_cy_str.as_str())],
                )?;
                w.empty(
                    "a:chOff",
                    &[("x", grp_x_str.as_str()), ("y", grp_y_str.as_str())],
                )?;
                w.empty(
                    "a:chExt",
                    &[("cx", grp_cx_str.as_str()), ("cy", grp_cy_str.as_str())],
                )
            })
        })?;

        for shape in &lowered {
            write_lowered_shape(w, ctx.slide_ctx, shape, ctx.inherited_opacity)?;
        }
        Ok(())
    })
}

// ---------------------------------------------------------------------------
// Phase 1: Recursive lowering & validation
// ---------------------------------------------------------------------------

fn lower_primitives<'a, 'sc, 'out>(
    env: &mut LoweringEnv<'a, '_, '_, 'sc>,
    primitives: &'sc [ChartPrimitive],
    active_clip: Option<Aabb>,
    out: &mut Vec<LoweredChartShape<'out>>,
) -> Result<(), F10Error>
where
    'a: 'out,
    'sc: 'out,
{
    for primitive in primitives {
        match primitive {
            ChartPrimitive::Rect {
                rect,
                radius,
                fill,
                stroke,
            } => {
                lower_rect(env.origin, *rect, *radius, *fill, *stroke, active_clip, out)?;
            }
            ChartPrimitive::Line { start, end, stroke } => {
                lower_line(env.origin, *start, *end, *stroke, active_clip, out)?;
            }
            ChartPrimitive::Circle {
                center,
                radius,
                fill,
                stroke,
            } => {
                lower_circle(
                    env.origin,
                    *center,
                    *radius,
                    *fill,
                    *stroke,
                    active_clip,
                    out,
                )?;
            }
            ChartPrimitive::Polygon {
                points,
                fill,
                stroke,
            } => {
                lower_polygon(env.origin, points, *fill, *stroke, active_clip, out)?;
            }
            ChartPrimitive::Path {
                commands,
                fill,
                stroke,
            } => {
                lower_path(env.origin, commands, *fill, *stroke, active_clip, out)?;
            }
            ChartPrimitive::Text(chart_text) => {
                lower_text(env, chart_text, active_clip, out)?;
            }
            ChartPrimitive::ClipRect { rect, children } => {
                lower_clip_rect(env, *rect, children, active_clip, out)?;
            }
            ChartPrimitive::Tagged { tag: _, children } => {
                lower_primitives(env, children, active_clip, out)?;
            }
        }
    }
    Ok(())
}

fn build_rect_shape<'a>(
    origin: ChartOrigin,
    bounds: Aabb,
    radius: f32,
    fill: Option<Rgba>,
    stroke: Option<ValidatedChartStroke>,
) -> Result<LoweredChartShape<'a>, F10Error> {
    let final_w = (bounds.right - bounds.left) as f32;
    let final_h = (bounds.bottom - bounds.top) as f32;
    let x_emu = Emu::from_pt_f64("chart rect x", origin.ox + bounds.left)?.get();
    let y_emu = Emu::from_pt_f64("chart rect y", origin.oy + bounds.top)?.get();
    let right_emu = Emu::from_pt_f64("chart rect right", origin.ox + bounds.right)?.get();
    let bottom_emu = Emu::from_pt_f64("chart rect bottom", origin.oy + bounds.bottom)?.get();
    let cx = Emu::from_raw_non_negative(
        "chart rect cx",
        right_emu
            .checked_sub(x_emu)
            .ok_or_else(|| F10Error::PptxEmitFailed {
                reason: format!("chart rect width overflow for node {}", origin.node_id),
            })?
            .max(0),
    )?
    .get();
    let cy = Emu::from_raw_non_negative(
        "chart rect cy",
        bottom_emu
            .checked_sub(y_emu)
            .ok_or_else(|| F10Error::PptxEmitFailed {
                reason: format!("chart rect height overflow for node {}", origin.node_id),
            })?
            .max(0),
    )?
    .get();

    let clamped_radius = clamp_radius(radius, final_w, final_h);
    let outer_bounds =
        EmuBounds::from_origin_extent(x_emu, y_emu, cx, cy)?.expand_by_half_stroke(stroke)?;

    Ok(LoweredChartShape {
        outer_bounds,
        kind: LoweredChartShapeKind::Rect {
            x: x_emu,
            y: y_emu,
            cx,
            cy,
            clamped_radius,
            final_w,
            final_h,
            fill,
            stroke,
        },
    })
}

fn lower_rect(
    origin: ChartOrigin,
    rect: Rect,
    radius: Pt,
    fill: Option<Rgba>,
    stroke: Option<ChartStroke>,
    active_clip: Option<Aabb>,
    out: &mut Vec<LoweredChartShape<'_>>,
) -> Result<(), F10Error> {
    let x = f64::from(rect.x().get());
    let y = f64::from(rect.y().get());
    let w = f64::from(rect.width().get());
    let h = f64::from(rect.height().get());
    let r = f64::from(radius.get());
    validate_finite_f64("chart rect x", x, origin.node_id)?;
    validate_finite_f64("chart rect y", y, origin.node_id)?;
    validate_finite_f64("chart rect width", w, origin.node_id)?;
    validate_finite_f64("chart rect height", h, origin.node_id)?;
    validate_finite_f64("chart rect radius", r, origin.node_id)?;
    let validated_stroke = validate_optional_chart_stroke(stroke, origin.node_id)?;

    if w <= 0.0 || h <= 0.0 || (fill.is_none() && validated_stroke.is_none()) {
        return Ok(());
    }

    let mut left = x;
    let mut top = y;
    let mut right = x + w;
    let mut bottom = y + h;
    validate_finite_f64("chart rect right", right, origin.node_id)?;
    validate_finite_f64("chart rect bottom", bottom, origin.node_id)?;

    if let Some(clip) = active_clip {
        left = left.max(clip.left);
        top = top.max(clip.top);
        right = right.min(clip.right);
        bottom = bottom.min(clip.bottom);
        if right <= left || bottom <= top {
            return Ok(());
        }
    }

    let clipped_bounds = Aabb {
        left,
        top,
        right,
        bottom,
    };
    let was_clipped = left > x || top > y || right < x + w || bottom < y + h;
    if was_clipped
        && validated_stroke.is_some()
        && let Some(clip) = active_clip
    {
        let r_eff = f64::from(clamp_radius(r as f32, w as f32, h as f32));
        if r_eff > 0.0 {
            let rounded = rounded_rect_subpath(x, y, w, h, r_eff);
            let pts = flatten_subpath(&rounded);
            return emit_clipped_closed_contours(
                origin,
                &[(&pts, true)],
                fill,
                validated_stroke,
                clip,
                out,
            );
        }

        if fill.is_some() {
            out.push(build_rect_shape(origin, clipped_bounds, 0.0, fill, None)?);
        }

        let perimeter = [(x, y), (x + w, y), (x + w, y + h), (x, y + h)];
        let run_subpaths: Vec<Subpath> = clip_polyline_segments(&perimeter, true, clip)
            .into_iter()
            .map(|run| polyline_to_subpath(&run))
            .collect();
        if !run_subpaths.is_empty()
            && let Some(stroke_shape) =
                build_custom_geom_shape(origin, &run_subpaths, None, validated_stroke)?
        {
            out.push(stroke_shape);
        }
        return Ok(());
    }

    out.push(build_rect_shape(
        origin,
        clipped_bounds,
        r as f32,
        fill,
        validated_stroke,
    )?);
    Ok(())
}

fn lower_line(
    origin: ChartOrigin,
    start: Point,
    end: Point,
    stroke: ChartStroke,
    active_clip: Option<Aabb>,
    out: &mut Vec<LoweredChartShape<'_>>,
) -> Result<(), F10Error> {
    let mut x1 = f64::from(start.x.get());
    let mut y1 = f64::from(start.y.get());
    let mut x2 = f64::from(end.x.get());
    let mut y2 = f64::from(end.y.get());
    validate_finite_f64("chart line start.x", x1, origin.node_id)?;
    validate_finite_f64("chart line start.y", y1, origin.node_id)?;
    validate_finite_f64("chart line end.x", x2, origin.node_id)?;
    validate_finite_f64("chart line end.y", y2, origin.node_id)?;
    let validated_stroke = validate_chart_stroke(stroke, origin.node_id)?;

    if (x2 - x1).abs() <= GEOM_EPS && (y2 - y1).abs() <= GEOM_EPS {
        return Ok(());
    }

    if let Some(clip) = active_clip {
        let Some((t0, t1)) = liang_barsky_clip(Segment2D { x1, y1, x2, y2 }, clip) else {
            return Ok(());
        };
        let dx = x2 - x1;
        let dy = y2 - y1;
        let cx1 = x1 + t0 * dx;
        let cy1 = y1 + t0 * dy;
        let cx2 = x1 + t1 * dx;
        let cy2 = y1 + t1 * dy;
        if ((t1 - t0) <= GEOM_EPS
            && (cx2 - cx1).abs() <= SEG_LEN_EPS
            && (cy2 - cy1).abs() <= SEG_LEN_EPS)
            || ((cx2 - cx1).abs() <= GEOM_EPS && (cy2 - cy1).abs() <= GEOM_EPS)
        {
            return Ok(());
        }
        x1 = cx1;
        y1 = cy1;
        x2 = cx2;
        y2 = cy2;
    }

    let x1_emu = Emu::from_pt_f64("chart line x1", origin.ox + x1)?.get();
    let y1_emu = Emu::from_pt_f64("chart line y1", origin.oy + y1)?.get();
    let x2_emu = Emu::from_pt_f64("chart line x2", origin.ox + x2)?.get();
    let y2_emu = Emu::from_pt_f64("chart line y2", origin.oy + y2)?.get();

    let off_x = x1_emu.min(x2_emu);
    let off_y = y1_emu.min(y2_emu);
    let cx = Emu::from_raw_non_negative(
        "chart line cx",
        x1_emu
            .max(x2_emu)
            .checked_sub(off_x)
            .ok_or_else(|| F10Error::PptxEmitFailed {
                reason: format!("chart line width overflow for node {}", origin.node_id),
            })?,
    )?
    .get();
    let cy = Emu::from_raw_non_negative(
        "chart line cy",
        y1_emu
            .max(y2_emu)
            .checked_sub(off_y)
            .ok_or_else(|| F10Error::PptxEmitFailed {
                reason: format!("chart line height overflow for node {}", origin.node_id),
            })?,
    )?
    .get();
    if cx == 0 && cy == 0 {
        return Ok(());
    }

    let outer_bounds = EmuBounds::from_origin_extent(off_x, off_y, cx, cy)?
        .expand_by_half_stroke(Some(validated_stroke))?;

    out.push(LoweredChartShape {
        outer_bounds,
        kind: LoweredChartShapeKind::Line {
            x: off_x,
            y: off_y,
            cx,
            cy,
            flip_h: x2 < x1 && cx > 0,
            flip_v: y2 < y1 && cy > 0,
            stroke: validated_stroke,
        },
    });
    Ok(())
}

fn lower_circle(
    origin: ChartOrigin,
    center: Point,
    radius: Pt,
    fill: Option<Rgba>,
    stroke: Option<ChartStroke>,
    active_clip: Option<Aabb>,
    out: &mut Vec<LoweredChartShape<'_>>,
) -> Result<(), F10Error> {
    let cx = f64::from(center.x.get());
    let cy = f64::from(center.y.get());
    let r = f64::from(radius.get());
    validate_finite_f64("chart circle center.x", cx, origin.node_id)?;
    validate_finite_f64("chart circle center.y", cy, origin.node_id)?;
    if !r.is_finite() || r < 0.0 {
        return Err(F10Error::PptxEmitFailed {
            reason: format!(
                "invalid chart circle radius ({r}) for node {}: must be finite and >= 0",
                origin.node_id
            ),
        });
    }
    let validated_stroke = validate_optional_chart_stroke(stroke, origin.node_id)?;

    if r == 0.0 || (fill.is_none() && validated_stroke.is_none()) {
        return Ok(());
    }

    let fully_inside = match active_clip {
        None => true,
        Some(clip) => {
            cx - r >= clip.left
                && cx + r <= clip.right
                && cy - r >= clip.top
                && cy + r <= clip.bottom
        }
    };

    if fully_inside {
        let left_emu = Emu::from_pt_f64("chart circle left", origin.ox + cx - r)?.get();
        let top_emu = Emu::from_pt_f64("chart circle top", origin.oy + cy - r)?.get();
        let right_emu = Emu::from_pt_f64("chart circle right", origin.ox + cx + r)?.get();
        let bottom_emu = Emu::from_pt_f64("chart circle bottom", origin.oy + cy + r)?.get();
        let w_emu = Emu::from_raw_non_negative(
            "chart circle cx",
            right_emu
                .checked_sub(left_emu)
                .ok_or_else(|| F10Error::PptxEmitFailed {
                    reason: format!("chart circle width overflow for node {}", origin.node_id),
                })?
                .max(1),
        )?
        .get();
        let h_emu = Emu::from_raw_non_negative(
            "chart circle cy",
            bottom_emu
                .checked_sub(top_emu)
                .ok_or_else(|| F10Error::PptxEmitFailed {
                    reason: format!("chart circle height overflow for node {}", origin.node_id),
                })?
                .max(1),
        )?
        .get();
        let outer_bounds = EmuBounds::from_origin_extent(left_emu, top_emu, w_emu, h_emu)?
            .expand_by_half_stroke(validated_stroke)?;
        out.push(LoweredChartShape {
            outer_bounds,
            kind: LoweredChartShapeKind::Ellipse {
                x: left_emu,
                y: top_emu,
                cx: w_emu,
                cy: h_emu,
                fill,
                stroke: validated_stroke,
            },
        });
        return Ok(());
    }

    let Some(clip) = active_clip else {
        return Ok(());
    };
    if !clip.intersects_circle(cx, cy, r) {
        return Ok(());
    }

    let mut poly = Vec::with_capacity(CIRCLE_CLIP_SEGMENTS);
    for k in 0..CIRCLE_CLIP_SEGMENTS {
        let theta = (2.0 * PI * (k as f64)) / (CIRCLE_CLIP_SEGMENTS as f64);
        poly.push((cx + r * theta.cos(), cy + r * theta.sin()));
    }
    emit_clipped_closed_contours(origin, &[(&poly, true)], fill, validated_stroke, clip, out)
}

fn lower_polygon(
    origin: ChartOrigin,
    points: &[Point],
    fill: Option<Rgba>,
    stroke: Option<ChartStroke>,
    active_clip: Option<Aabb>,
    out: &mut Vec<LoweredChartShape<'_>>,
) -> Result<(), F10Error> {
    let validated_stroke = validate_optional_chart_stroke(stroke, origin.node_id)?;
    let mut pts = Vec::with_capacity(points.len());
    for pt in points {
        let x = f64::from(pt.x.get());
        let y = f64::from(pt.y.get());
        validate_finite_f64("chart polygon x", x, origin.node_id)?;
        validate_finite_f64("chart polygon y", y, origin.node_id)?;
        pts.push((x, y));
    }

    if pts.len() < 3 || (fill.is_none() && validated_stroke.is_none()) {
        return Ok(());
    }

    let fully_inside = match active_clip {
        None => true,
        Some(clip) => pts
            .iter()
            .all(|&(x, y)| x >= clip.left && x <= clip.right && y >= clip.top && y <= clip.bottom),
    };
    if fully_inside {
        let subpath = polygon_to_subpath(&pts);
        if let Some(shape) = build_custom_geom_shape(origin, &[subpath], fill, validated_stroke)? {
            out.push(shape);
        }
        return Ok(());
    }

    let Some(clip) = active_clip else {
        return Ok(());
    };
    emit_clipped_closed_contours(origin, &[(&pts, true)], fill, validated_stroke, clip, out)
}

fn lower_path(
    origin: ChartOrigin,
    commands: &[PathCommand],
    fill: Option<Rgba>,
    stroke: Option<ChartStroke>,
    active_clip: Option<Aabb>,
    out: &mut Vec<LoweredChartShape<'_>>,
) -> Result<(), F10Error> {
    let validated_stroke = validate_optional_chart_stroke(stroke, origin.node_id)?;
    let subpaths = parse_subpaths(commands, origin.node_id)?;

    if subpaths.is_empty() || (fill.is_none() && validated_stroke.is_none()) {
        return Ok(());
    }

    let Some(bbox) = subpaths_control_bbox(&subpaths) else {
        return Ok(());
    };

    let preserve_native = match active_clip {
        None => true,
        Some(clip) => {
            bbox.left >= clip.left
                && bbox.right <= clip.right
                && bbox.top >= clip.top
                && bbox.bottom <= clip.bottom
        }
    };

    if preserve_native {
        let all_open = subpaths.iter().all(|sp| !sp.closed);
        if fill.is_none()
            && all_open
            && (bbox.right - bbox.left) <= GEOM_EPS
            && (bbox.bottom - bbox.top) <= GEOM_EPS
        {
            return Ok(());
        }
        if let Some(shape) = build_custom_geom_shape(origin, &subpaths, fill, validated_stroke)? {
            out.push(shape);
        }
        return Ok(());
    }

    let Some(clip) = active_clip else {
        return Ok(());
    };
    if bbox.right < clip.left
        || bbox.left > clip.right
        || bbox.bottom < clip.top
        || bbox.top > clip.bottom
    {
        return Ok(());
    }

    let flattened: Vec<(Vec<(f64, f64)>, bool)> = subpaths
        .iter()
        .map(|sp| (flatten_subpath(sp), sp.closed))
        .collect();

    let all_flattened_inside = flattened.iter().all(|(pts, _)| {
        pts.iter()
            .all(|&(x, y)| x >= clip.left && x <= clip.right && y >= clip.top && y <= clip.bottom)
    });
    if all_flattened_inside {
        let all_open = flattened.iter().all(|(_, closed)| !*closed);
        if fill.is_none() && all_open {
            let mut min_x = f64::INFINITY;
            let mut min_y = f64::INFINITY;
            let mut max_x = f64::NEG_INFINITY;
            let mut max_y = f64::NEG_INFINITY;
            for (pts, _) in &flattened {
                for &(x, y) in pts {
                    min_x = min_x.min(x);
                    min_y = min_y.min(y);
                    max_x = max_x.max(x);
                    max_y = max_y.max(y);
                }
            }
            if !min_x.is_finite() || ((max_x - min_x) <= GEOM_EPS && (max_y - min_y) <= GEOM_EPS) {
                return Ok(());
            }
        }
        let flat_subpaths: Vec<Subpath> = flattened
            .iter()
            .filter(|(pts, _)| pts.len() >= 2)
            .map(|(pts, closed)| {
                if *closed {
                    polygon_to_subpath(pts)
                } else {
                    polyline_to_subpath(pts)
                }
            })
            .collect();
        if !flat_subpaths.is_empty()
            && let Some(shape) =
                build_custom_geom_shape(origin, &flat_subpaths, fill, validated_stroke)?
        {
            out.push(shape);
        }
        return Ok(());
    }

    let contour_refs: Vec<(&[(f64, f64)], bool)> = flattened
        .iter()
        .map(|(pts, closed)| (pts.as_slice(), *closed))
        .collect();
    emit_clipped_closed_contours(origin, &contour_refs, fill, validated_stroke, clip, out)
}

/// Emits a borderless Sutherland–Hodgman clipped fill `<p:sp>` (when `fill.is_some()`) followed
/// by an open Liang–Barsky clipped stroke `<p:sp>` (when `validated_stroke.is_some()`) so
/// `ClipRect` cut edges are never stroked.
fn emit_clipped_closed_contours<'a>(
    origin: ChartOrigin,
    contours: &[(&[(f64, f64)], bool)],
    fill: Option<Rgba>,
    validated_stroke: Option<ValidatedChartStroke>,
    clip: Aabb,
    out: &mut Vec<LoweredChartShape<'a>>,
) -> Result<(), F10Error> {
    if fill.is_some() {
        let mut poly_subpaths = Vec::new();
        for &(pts, _closed) in contours {
            if let Some(clipped) = clip_polygon_sutherland_hodgman(pts, clip) {
                poly_subpaths.push(polygon_to_subpath(&clipped));
            }
        }
        if !poly_subpaths.is_empty()
            && let Some(fill_shape) = build_custom_geom_shape(origin, &poly_subpaths, fill, None)?
        {
            out.push(fill_shape);
        }
    }

    if validated_stroke.is_some() {
        let mut run_subpaths = Vec::new();
        for &(pts, closed) in contours {
            for run in clip_polyline_segments(pts, closed, clip) {
                run_subpaths.push(polyline_to_subpath(&run));
            }
        }
        if !run_subpaths.is_empty()
            && let Some(stroke_shape) =
                build_custom_geom_shape(origin, &run_subpaths, None, validated_stroke)?
        {
            out.push(stroke_shape);
        }
    }

    Ok(())
}

/// Builds an unclipped closed rounded-rectangle `Subpath` using exact `KAPPA` cubic corner arcs.
fn rounded_rect_subpath(x: f64, y: f64, w: f64, h: f64, r: f64) -> Subpath {
    let x0 = x;
    let y0 = y;
    let x1 = x + w;
    let y1 = y + h;
    let k = r * f64::from(KAPPA);
    let mut segments = Vec::with_capacity(8);
    if x1 - r > x0 + r {
        segments.push(PathSeg::Line((x1 - r, y0)));
    }
    segments.push(PathSeg::Cubic {
        ctrl1: (x1 - r + k, y0),
        ctrl2: (x1, y0 + r - k),
        to: (x1, y0 + r),
    });
    if y1 - r > y0 + r {
        segments.push(PathSeg::Line((x1, y1 - r)));
    }
    segments.push(PathSeg::Cubic {
        ctrl1: (x1, y1 - r + k),
        ctrl2: (x1 - r + k, y1),
        to: (x1 - r, y1),
    });
    if x1 - r > x0 + r {
        segments.push(PathSeg::Line((x0 + r, y1)));
    }
    segments.push(PathSeg::Cubic {
        ctrl1: (x0 + r - k, y1),
        ctrl2: (x0, y1 - r + k),
        to: (x0, y1 - r),
    });
    if y1 - r > y0 + r {
        segments.push(PathSeg::Line((x0, y0 + r)));
    }
    segments.push(PathSeg::Cubic {
        ctrl1: (x0, y0 + r - k),
        ctrl2: (x0 + r - k, y0),
        to: (x0 + r, y0),
    });
    Subpath {
        start: (x0 + r, y0),
        segments,
        closed: true,
    }
}

fn lower_text<'a, 'sc, 'out>(
    env: &mut LoweringEnv<'a, '_, '_, 'sc>,
    chart_text: &'sc ChartText,
    active_clip: Option<Aabb>,
    out: &mut Vec<LoweredChartShape<'out>>,
) -> Result<(), F10Error>
where
    'a: 'out,
    'sc: 'out,
{
    let pos_x = f64::from(chart_text.position.x.get());
    let pos_y = f64::from(chart_text.position.y.get());
    let size = f64::from(chart_text.size.get());
    validate_finite_f64("chart text position.x", pos_x, env.origin.node_id)?;
    validate_finite_f64("chart text position.y", pos_y, env.origin.node_id)?;
    validate_finite_f64("chart text size", size, env.origin.node_id)?;
    let _ = Emu::from_pt_f64("chart text position.x", env.origin.ox + pos_x)?;
    let _ = Emu::from_pt_f64("chart text position.y", env.origin.oy + pos_y)?;

    if chart_text.content.is_empty() || !chart_text.size.is_positive() {
        return Ok(());
    }

    if let Some(bad) = chart_text.content.chars().find(|&ch| !is_xml_1_0_char(ch)) {
        return Err(F10Error::PptxEmitFailed {
            reason: format!(
                "illegal XML 1.0 character U+{:04X} in chart text for node {}",
                u32::from(bad),
                env.origin.node_id
            ),
        });
    }

    let measure_style = TextMeasureStyle {
        families: env.families,
        size: chart_text.size,
        weight: chart_text.weight,
        italic: chart_text.italic,
        letter_spacing: Pt::ZERO,
        tnum: chart_text.tnum,
    };
    let (measured, shaped) = env
        .shaper
        .get_or_init(env.fonts)
        .measure_and_shape_text(&chart_text.content, &measure_style);

    let aabb = chart_text_aabb(
        chart_text.position,
        chart_text.anchor,
        chart_text.baseline,
        TextBoxMetrics::from_measured(&measured),
    )
    .map_err(|err| F10Error::PptxEmitFailed {
        reason: format!(
            "invalid chart text bounding box for node {}: {err}",
            env.origin.node_id
        ),
    })?;

    if let Some(clip) = active_clip
        && !Aabb::from_rect(aabb).overlaps(clip)
    {
        return Ok(());
    }

    let x_emu = Emu::from_pt_f64("chart text x", env.origin.ox + f64::from(aabb.x().get()))?.get();
    let y_emu = Emu::from_pt_f64("chart text y", env.origin.oy + f64::from(aabb.y().get()))?.get();
    let cx_emu =
        Emu::from_non_negative_pt_f64("chart text cx", f64::from(aabb.width().get()))?.get();
    let cy_emu =
        Emu::from_non_negative_pt_f64("chart text cy", f64::from(aabb.height().get()))?.get();
    let outer_bounds = EmuBounds::from_origin_extent(x_emu, y_emu, cx_emu, cy_emu)?;

    let algn = match chart_text.anchor {
        ChartTextAnchor::Start => "l",
        ChartTextAnchor::Middle => "ctr",
        ChartTextAnchor::End => "r",
    };
    let resolved_fonts =
        resolve_paragraph_run_fonts(env.fonts, env.font_map, &shaped, 0, env.fallback_family);

    out.push(LoweredChartShape {
        outer_bounds,
        kind: LoweredChartShapeKind::Text {
            x: x_emu,
            y: y_emu,
            cx: cx_emu,
            cy: cy_emu,
            content: chart_text.content.as_str(),
            algn,
            is_rtl: shaped.is_rtl,
            style: ChartTextRunStyle {
                size: chart_text.size,
                weight: chart_text.weight,
                italic: chart_text.italic,
                color: chart_text.color,
                fonts: resolved_fonts,
            },
        },
    });
    Ok(())
}

fn lower_clip_rect<'a, 'sc, 'out>(
    env: &mut LoweringEnv<'a, '_, '_, 'sc>,
    rect: Rect,
    children: &'sc [ChartPrimitive],
    active_clip: Option<Aabb>,
    out: &mut Vec<LoweredChartShape<'out>>,
) -> Result<(), F10Error>
where
    'a: 'out,
    'sc: 'out,
{
    let x = f64::from(rect.x().get());
    let y = f64::from(rect.y().get());
    let w = f64::from(rect.width().get());
    let h = f64::from(rect.height().get());
    validate_finite_f64("chart clip rect x", x, env.origin.node_id)?;
    validate_finite_f64("chart clip rect y", y, env.origin.node_id)?;
    validate_finite_f64("chart clip rect width", w, env.origin.node_id)?;
    validate_finite_f64("chart clip rect height", h, env.origin.node_id)?;
    // Align clip bounds with `Rect::right()` / `Rect::bottom()` (`f32` sum) used by
    // `BandScale` / `LinearScale` so outer-edge primitives at `plot_box.right()` or
    // `plot_box.bottom()` are never dropped by 0.5-ULP `f32`/`f64` rounding drift.
    let right = rect.right().map_or(x + w, |r| f64::from(r.get()));
    let bottom = rect.bottom().map_or(y + h, |b| f64::from(b.get()));
    validate_finite_f64("chart clip rect right", right, env.origin.node_id)?;
    validate_finite_f64("chart clip rect bottom", bottom, env.origin.node_id)?;
    let _ = Emu::from_pt_f64("chart clip rect x", env.origin.ox + x)?;
    let _ = Emu::from_pt_f64("chart clip rect y", env.origin.oy + y)?;
    let _ = Emu::from_pt_f64("chart clip rect right", env.origin.ox + right)?;
    let _ = Emu::from_pt_f64("chart clip rect bottom", env.origin.oy + bottom)?;

    if w <= 0.0 || h <= 0.0 {
        return Ok(());
    }

    let local_clip = Aabb::from_ltrb(x, y, right, bottom);
    let effective_clip = match active_clip {
        None => local_clip,
        Some(outer) => {
            let inter_left = outer.left.max(local_clip.left);
            let inter_top = outer.top.max(local_clip.top);
            let inter_right = outer.right.min(local_clip.right);
            let inter_bottom = outer.bottom.min(local_clip.bottom);
            if inter_right <= inter_left || inter_bottom <= inter_top {
                return Ok(());
            }
            Aabb::from_ltrb(inter_left, inter_top, inter_right, inter_bottom)
        }
    };

    lower_primitives(env, children, Some(effective_clip), out)
}

// ---------------------------------------------------------------------------
// Phase 2: DrawingML XML serialization
// ---------------------------------------------------------------------------

fn write_lowered_shape(
    w: &mut XmlWriter,
    slide_ctx: &mut SlideContext,
    shape: &LoweredChartShape<'_>,
    inherited_opacity: f64,
) -> Result<(), F10Error> {
    let shape_id = slide_ctx.next_shape_id()?;
    let id_str = shape_id.to_string();

    match &shape.kind {
        LoweredChartShapeKind::Rect {
            x,
            y,
            cx,
            cy,
            clamped_radius,
            final_w,
            final_h,
            fill,
            stroke,
        } => {
            let name = format!("Shape {shape_id}");
            w.elem("p:sp", &[], |w| {
                w.elem("p:nvSpPr", &[], |w| {
                    w.empty(
                        "p:cNvPr",
                        &[("id", id_str.as_str()), ("name", name.as_str())],
                    )?;
                    w.empty("p:cNvSpPr", &[])?;
                    w.empty("p:nvPr", &[])
                })?;
                w.elem("p:spPr", &[], |w| {
                    write_emu_xfrm(w, *x, *y, *cx, *cy, XfrmFlip::NONE)?;
                    write_rect_or_round_rect_geom(w, *clamped_radius, *final_w, *final_h)?;
                    write_optional_solid_fill(w, *fill, inherited_opacity)?;
                    write_optional_chart_ln(w, *stroke, inherited_opacity)
                })
            })
        }
        LoweredChartShapeKind::Line {
            x,
            y,
            cx,
            cy,
            flip_h,
            flip_v,
            stroke,
        } => {
            let name = format!("Line {shape_id}");
            w.elem("p:cxnSp", &[], |w| {
                w.elem("p:nvCxnSpPr", &[], |w| {
                    w.empty(
                        "p:cNvPr",
                        &[("id", id_str.as_str()), ("name", name.as_str())],
                    )?;
                    w.empty("p:cNvCxnSpPr", &[])?;
                    w.empty("p:nvPr", &[])
                })?;
                w.elem("p:spPr", &[], |w| {
                    write_emu_xfrm(
                        w,
                        *x,
                        *y,
                        *cx,
                        *cy,
                        XfrmFlip {
                            flip_h: *flip_h,
                            flip_v: *flip_v,
                        },
                    )?;
                    w.elem("a:prstGeom", &[("prst", "line")], |w| {
                        w.empty("a:avLst", &[])
                    })?;
                    write_ln(w, stroke.side, inherited_opacity, StrokeAlign::Center)
                })
            })
        }
        LoweredChartShapeKind::Ellipse {
            x,
            y,
            cx,
            cy,
            fill,
            stroke,
        } => {
            let name = format!("Shape {shape_id}");
            w.elem("p:sp", &[], |w| {
                w.elem("p:nvSpPr", &[], |w| {
                    w.empty(
                        "p:cNvPr",
                        &[("id", id_str.as_str()), ("name", name.as_str())],
                    )?;
                    w.empty("p:cNvSpPr", &[])?;
                    w.empty("p:nvPr", &[])
                })?;
                w.elem("p:spPr", &[], |w| {
                    write_emu_xfrm(w, *x, *y, *cx, *cy, XfrmFlip::NONE)?;
                    w.elem("a:prstGeom", &[("prst", "ellipse")], |w| {
                        w.empty("a:avLst", &[])
                    })?;
                    write_optional_solid_fill(w, *fill, inherited_opacity)?;
                    write_optional_chart_ln(w, *stroke, inherited_opacity)
                })
            })
        }
        LoweredChartShapeKind::CustomGeom {
            x,
            y,
            w: path_w,
            h: path_h,
            cmds,
            fill,
            stroke,
        } => {
            let name = format!("Shape {shape_id}");
            w.elem("p:sp", &[], |w| {
                w.elem("p:nvSpPr", &[], |w| {
                    w.empty(
                        "p:cNvPr",
                        &[("id", id_str.as_str()), ("name", name.as_str())],
                    )?;
                    w.empty("p:cNvSpPr", &[])?;
                    w.empty("p:nvPr", &[])
                })?;
                w.elem("p:spPr", &[], |w| {
                    write_emu_xfrm(w, *x, *y, *path_w, *path_h, XfrmFlip::NONE)?;
                    let fill_mode = if fill.is_none() {
                        CustomGeomFill::None
                    } else {
                        CustomGeomFill::Default
                    };
                    write_cust_geom(w, *path_w, *path_h, fill_mode, cmds)?;
                    write_optional_solid_fill(w, *fill, inherited_opacity)?;
                    write_optional_chart_ln(w, *stroke, inherited_opacity)
                })
            })
        }
        LoweredChartShapeKind::Text {
            x,
            y,
            cx,
            cy,
            content,
            algn,
            is_rtl,
            style,
        } => {
            let name = format!("TextBox {shape_id}");
            w.elem("p:sp", &[], |w| {
                w.elem("p:nvSpPr", &[], |w| {
                    w.empty(
                        "p:cNvPr",
                        &[("id", id_str.as_str()), ("name", name.as_str())],
                    )?;
                    w.empty("p:cNvSpPr", &[("txBox", "1")])?;
                    w.empty("p:nvPr", &[])
                })?;
                w.elem("p:spPr", &[], |w| {
                    write_emu_xfrm(w, *x, *y, *cx, *cy, XfrmFlip::NONE)?;
                    w.elem("a:prstGeom", &[("prst", "rect")], |w| {
                        w.empty("a:avLst", &[])
                    })?;
                    w.empty("a:noFill", &[])?;
                    write_no_ln(w)
                })?;
                write_chart_text_body(w, content, algn, *is_rtl, *style, inherited_opacity)
            })
        }
    }
}

fn write_optional_solid_fill(
    w: &mut XmlWriter,
    fill: Option<Rgba>,
    inherited_opacity: f64,
) -> Result<(), F10Error> {
    match fill {
        Some(color) => write_solid_fill(w, color, inherited_opacity),
        None => w.empty("a:noFill", &[]),
    }
}

fn write_optional_chart_ln(
    w: &mut XmlWriter,
    stroke: Option<ValidatedChartStroke>,
    inherited_opacity: f64,
) -> Result<(), F10Error> {
    match stroke {
        Some(s) => write_ln(w, s.side, inherited_opacity, StrokeAlign::Center),
        None => write_no_ln(w),
    }
}

// ---------------------------------------------------------------------------
// Validation & custom-geometry EMU conversion
// ---------------------------------------------------------------------------

fn validate_finite_f64(field: &str, value: f64, node_id: NodeId) -> Result<(), F10Error> {
    if !value.is_finite() {
        return Err(F10Error::PptxEmitFailed {
            reason: format!("non-finite {field} ({value}) for chart node {node_id}"),
        });
    }
    Ok(())
}

fn validate_chart_stroke(
    stroke: ChartStroke,
    node_id: NodeId,
) -> Result<ValidatedChartStroke, F10Error> {
    let width_pt = f64::from(stroke.width.get());
    if !width_pt.is_finite() || width_pt <= 0.0 {
        return Err(F10Error::PptxEmitFailed {
            reason: format!(
                "invalid chart stroke width ({width_pt}pt) for node {node_id}: must be finite and > 0"
            ),
        });
    }
    let width_emu = Emu::from_line_width_pt(stroke.width)?;
    Ok(ValidatedChartStroke {
        side: BoundStrokeSide {
            weight: stroke.width,
            color: stroke.color,
            style: stroke.style,
        },
        width_emu,
    })
}

fn validate_optional_chart_stroke(
    stroke: Option<ChartStroke>,
    node_id: NodeId,
) -> Result<Option<ValidatedChartStroke>, F10Error> {
    match stroke {
        Some(s) => Ok(Some(validate_chart_stroke(s, node_id)?)),
        None => Ok(None),
    }
}

fn build_custom_geom_shape<'a>(
    origin: ChartOrigin,
    subpaths: &[Subpath],
    fill: Option<Rgba>,
    stroke: Option<ValidatedChartStroke>,
) -> Result<Option<LoweredChartShape<'a>>, F10Error> {
    let mut raw_cmds: Vec<EmuPathCmd> = Vec::new();
    let mut min_x = i64::MAX;
    let mut min_y = i64::MAX;
    let mut max_x = i64::MIN;
    let mut max_y = i64::MIN;
    let mut has_point = false;

    let mut include_pt = |pt: (f64, f64)| -> Result<(i64, i64), F10Error> {
        let ex = Emu::from_pt_f64("chart path x", origin.ox + pt.0)?.get();
        let ey = Emu::from_pt_f64("chart path y", origin.oy + pt.1)?.get();
        min_x = min_x.min(ex);
        min_y = min_y.min(ey);
        max_x = max_x.max(ex);
        max_y = max_y.max(ey);
        has_point = true;
        Ok((ex, ey))
    };

    for sp in subpaths {
        if sp.segments.is_empty() {
            continue;
        }
        let (sx, sy) = include_pt(sp.start)?;
        raw_cmds.push(EmuPathCmd::MoveTo(sx, sy));
        for seg in &sp.segments {
            match *seg {
                PathSeg::Line(to) => {
                    let (tx, ty) = include_pt(to)?;
                    raw_cmds.push(EmuPathCmd::LineTo(tx, ty));
                }
                PathSeg::Cubic { ctrl1, ctrl2, to } => {
                    let c1_emu = include_pt(ctrl1)?;
                    let c2_emu = include_pt(ctrl2)?;
                    let to_emu = include_pt(to)?;
                    raw_cmds.push(EmuPathCmd::CubicTo {
                        ctrl1: c1_emu,
                        ctrl2: c2_emu,
                        to: to_emu,
                    });
                }
            }
        }
        if sp.closed {
            raw_cmds.push(EmuPathCmd::Close);
        }
    }

    if !has_point || raw_cmds.is_empty() {
        return Ok(None);
    }

    let raw_w = max_x
        .checked_sub(min_x)
        .ok_or_else(|| F10Error::PptxEmitFailed {
            reason: format!("chart path width overflow for node {}", origin.node_id),
        })?;
    let raw_h = max_y
        .checked_sub(min_y)
        .ok_or_else(|| F10Error::PptxEmitFailed {
            reason: format!("chart path height overflow for node {}", origin.node_id),
        })?;
    let w = Emu::from_raw_non_negative("chart path w", raw_w.max(1))?.get();
    let h = Emu::from_raw_non_negative("chart path h", raw_h.max(1))?.get();

    for cmd in &mut raw_cmds {
        match cmd {
            EmuPathCmd::MoveTo(px, py) | EmuPathCmd::LineTo(px, py) => {
                *px -= min_x;
                *py -= min_y;
            }
            EmuPathCmd::CubicTo { ctrl1, ctrl2, to } => {
                ctrl1.0 -= min_x;
                ctrl1.1 -= min_y;
                ctrl2.0 -= min_x;
                ctrl2.1 -= min_y;
                to.0 -= min_x;
                to.1 -= min_y;
            }
            EmuPathCmd::Close => {}
        }
    }

    let outer_bounds =
        EmuBounds::from_origin_extent(min_x, min_y, w, h)?.expand_by_half_stroke(stroke)?;
    Ok(Some(LoweredChartShape {
        outer_bounds,
        kind: LoweredChartShapeKind::CustomGeom {
            x: min_x,
            y: min_y,
            w,
            h,
            cmds: raw_cmds,
            fill,
            stroke,
        },
    }))
}

fn polygon_to_subpath(points: &[(f64, f64)]) -> Subpath {
    let start = points.first().copied().unwrap_or((0.0, 0.0));
    let segments = points.iter().skip(1).copied().map(PathSeg::Line).collect();
    Subpath {
        start,
        segments,
        closed: true,
    }
}

fn polyline_to_subpath(points: &[(f64, f64)]) -> Subpath {
    let start = points.first().copied().unwrap_or((0.0, 0.0));
    let segments = points.iter().skip(1).copied().map(PathSeg::Line).collect();
    Subpath {
        start,
        segments,
        closed: false,
    }
}

// ---------------------------------------------------------------------------
// Geometric ClipRect pre-clipper, subpath parser & Bézier flattener
// ---------------------------------------------------------------------------

fn parse_subpaths(commands: &[PathCommand], node_id: NodeId) -> Result<Vec<Subpath>, F10Error> {
    let mut subpaths: Vec<Subpath> = Vec::new();
    let mut current: Option<Subpath> = None;
    let mut last_closed_start: Option<(f64, f64)> = None;

    let pt_pair = |field: &str, pt: Point| -> Result<(f64, f64), F10Error> {
        let x = f64::from(pt.x.get());
        let y = f64::from(pt.y.get());
        validate_finite_f64(field, x, node_id)?;
        validate_finite_f64(field, y, node_id)?;
        Ok((x, y))
    };

    for cmd in commands {
        match *cmd {
            PathCommand::MoveTo(pt) => {
                let p = pt_pair("chart path moveTo", pt)?;
                if let Some(prev) = current.take()
                    && !prev.segments.is_empty()
                {
                    subpaths.push(prev);
                }
                current = Some(Subpath {
                    start: p,
                    segments: Vec::new(),
                    closed: false,
                });
                last_closed_start = None;
            }
            PathCommand::LineTo(pt) => {
                let p = pt_pair("chart path lineTo", pt)?;
                let sp = current.get_or_insert_with(|| Subpath {
                    start: last_closed_start.take().unwrap_or((0.0, 0.0)),
                    segments: Vec::new(),
                    closed: false,
                });
                sp.segments.push(PathSeg::Line(p));
            }
            PathCommand::CubicTo { ctrl1, ctrl2, to } => {
                let c1 = pt_pair("chart path cubicTo.ctrl1", ctrl1)?;
                let c2 = pt_pair("chart path cubicTo.ctrl2", ctrl2)?;
                let t = pt_pair("chart path cubicTo.to", to)?;
                let sp = current.get_or_insert_with(|| Subpath {
                    start: last_closed_start.take().unwrap_or((0.0, 0.0)),
                    segments: Vec::new(),
                    closed: false,
                });
                sp.segments.push(PathSeg::Cubic {
                    ctrl1: c1,
                    ctrl2: c2,
                    to: t,
                });
            }
            PathCommand::Close => {
                if let Some(mut sp) = current.take() {
                    let start = sp.start;
                    if !sp.segments.is_empty() {
                        sp.closed = true;
                        subpaths.push(sp);
                    }
                    last_closed_start = Some(start);
                }
            }
        }
    }

    if let Some(prev) = current
        && !prev.segments.is_empty()
    {
        subpaths.push(prev);
    }

    Ok(subpaths)
}

fn subpaths_control_bbox(subpaths: &[Subpath]) -> Option<Aabb> {
    let mut min_x = f64::INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut max_y = f64::NEG_INFINITY;
    let mut any = false;

    let mut include = |(x, y): (f64, f64)| {
        min_x = min_x.min(x);
        min_y = min_y.min(y);
        max_x = max_x.max(x);
        max_y = max_y.max(y);
        any = true;
    };

    for sp in subpaths {
        if sp.segments.is_empty() {
            continue;
        }
        include(sp.start);
        for seg in &sp.segments {
            match *seg {
                PathSeg::Line(to) => include(to),
                PathSeg::Cubic { ctrl1, ctrl2, to } => {
                    include(ctrl1);
                    include(ctrl2);
                    include(to);
                }
            }
        }
    }

    any.then(|| Aabb::from_ltrb(min_x, min_y, max_x, max_y))
}

fn flatten_subpath(subpath: &Subpath) -> Vec<(f64, f64)> {
    let mut pts = Vec::with_capacity(subpath.segments.len() + 1);
    pts.push(subpath.start);
    let mut cursor = subpath.start;
    for seg in &subpath.segments {
        match *seg {
            PathSeg::Line(to) => {
                pts.push(to);
                cursor = to;
            }
            PathSeg::Cubic { ctrl1, ctrl2, to } => {
                flatten_cubic_bezier(cursor, ctrl1, ctrl2, to, 0, &mut pts);
                cursor = to;
            }
        }
    }
    pts
}

fn midpoint(a: (f64, f64), b: (f64, f64)) -> (f64, f64) {
    (0.5 * (a.0 + b.0), 0.5 * (a.1 + b.1))
}

fn flatten_cubic_bezier(
    p0: (f64, f64),
    p1: (f64, f64),
    p2: (f64, f64),
    p3: (f64, f64),
    depth: u8,
    out: &mut Vec<(f64, f64)>,
) {
    // Upper bound on chord deviation: `(1/4) * max(|3*p1 - 2*p0 - p3|, |3*p2 - p0 - 2*p3|)`.
    let d1x = 3.0 * p1.0 - 2.0 * p0.0 - p3.0;
    let d1y = 3.0 * p1.1 - 2.0 * p0.1 - p3.1;
    let d2x = 3.0 * p2.0 - p0.0 - 2.0 * p3.0;
    let d2y = 3.0 * p2.1 - p0.1 - 2.0 * p3.1;
    let thresh = 4.0 * BEZIER_FLATNESS_PT;
    let max_d_sq = (d1x * d1x + d1y * d1y).max(d2x * d2x + d2y * d2y);
    if depth >= BEZIER_MAX_DEPTH || max_d_sq <= thresh * thresh {
        out.push(p3);
        return;
    }
    let m01 = midpoint(p0, p1);
    let m12 = midpoint(p1, p2);
    let m23 = midpoint(p2, p3);
    let m012 = midpoint(m01, m12);
    let m123 = midpoint(m12, m23);
    let mid = midpoint(m012, m123);
    flatten_cubic_bezier(p0, m01, m012, mid, depth + 1, out);
    flatten_cubic_bezier(mid, m123, m23, p3, depth + 1, out);
}

#[derive(Clone, Copy)]
enum ClipEdge {
    Left(f64),
    Right(f64),
    Top(f64),
    Bottom(f64),
}

impl ClipEdge {
    fn is_inside(self, p: (f64, f64)) -> bool {
        match self {
            Self::Left(v) => p.0 >= v,
            Self::Right(v) => p.0 <= v,
            Self::Top(v) => p.1 >= v,
            Self::Bottom(v) => p.1 <= v,
        }
    }

    fn intersect(self, a: (f64, f64), b: (f64, f64)) -> (f64, f64) {
        match self {
            Self::Left(x) | Self::Right(x) => {
                let dx = b.0 - a.0;
                if dx.abs() <= 1e-15 {
                    return (x, a.1);
                }
                let t = ((x - a.0) / dx).clamp(0.0, 1.0);
                (x, a.1 + t * (b.1 - a.1))
            }
            Self::Top(y) | Self::Bottom(y) => {
                let dy = b.1 - a.1;
                if dy.abs() <= 1e-15 {
                    return (a.0, y);
                }
                let t = ((y - a.1) / dy).clamp(0.0, 1.0);
                (a.0 + t * (b.0 - a.0), y)
            }
        }
    }
}

fn points_close(a: (f64, f64), b: (f64, f64)) -> bool {
    (a.0 - b.0).abs() <= GEOM_EPS && (a.1 - b.1).abs() <= GEOM_EPS
}

/// Clips a polygon against axis-aligned `clip` via Sutherland–Hodgman, deduplicating
/// consecutive/wrap points within `1e-9` and discarding degenerate `< 3`-vertex or zero-area results.
fn clip_polygon_sutherland_hodgman(points: &[(f64, f64)], clip: Aabb) -> Option<Vec<(f64, f64)>> {
    if points.len() < 3 {
        return None;
    }

    let edges = [
        ClipEdge::Left(clip.left),
        ClipEdge::Right(clip.right),
        ClipEdge::Top(clip.top),
        ClipEdge::Bottom(clip.bottom),
    ];

    let mut current: Vec<(f64, f64)> = points.to_vec();
    let mut next: Vec<(f64, f64)> = Vec::with_capacity(points.len() + 4);

    for edge in edges {
        next.clear();
        let &initial_prev = current.last()?;
        let mut prev = initial_prev;
        let mut prev_in = edge.is_inside(prev);
        for &curr in &current {
            let curr_in = edge.is_inside(curr);
            if curr_in {
                if !prev_in {
                    next.push(edge.intersect(prev, curr));
                }
                next.push(curr);
            } else if prev_in {
                next.push(edge.intersect(prev, curr));
            }
            prev = curr;
            prev_in = curr_in;
        }
        std::mem::swap(&mut current, &mut next);
        if current.len() < 3 {
            return None;
        }
    }

    let mut deduped: Vec<(f64, f64)> = Vec::with_capacity(current.len());
    for pt in current {
        if deduped.last().is_none_or(|&prev| !points_close(prev, pt)) {
            deduped.push(pt);
        }
    }
    while deduped.len() > 1
        && let (Some(&first), Some(&last)) = (deduped.first(), deduped.last())
        && points_close(first, last)
    {
        deduped.pop();
    }

    if deduped.len() < 3 {
        return None;
    }

    let &(ox, oy) = deduped.first()?;
    let mut area_2x = 0.0_f64;
    for (&a, &b) in deduped
        .iter()
        .zip(deduped.iter().skip(1).chain(deduped.first()))
    {
        area_2x += (a.0 - ox) * (b.1 - oy) - (b.0 - ox) * (a.1 - oy);
    }
    if !area_2x.is_finite() || area_2x.abs() <= GEOM_EPS {
        return None;
    }

    Some(deduped)
}

/// Clips a polyline (or hollow closed ring when `closed == true`) against `clip` using
/// `liang_barsky_clip`, splitting cleanly into contiguous polyline runs on clip exit/re-entry.
fn clip_polyline_segments(points: &[(f64, f64)], closed: bool, clip: Aabb) -> Vec<Vec<(f64, f64)>> {
    if points.len() < 2 {
        return Vec::new();
    }

    let mut runs: Vec<Vec<(f64, f64)>> = Vec::new();
    let mut can_extend = false;
    let mut first_seg_started_unclipped = false;
    let mut saw_first_non_degen = false;

    let mut process_seg = |a: (f64, f64), b: (f64, f64)| {
        let dx = b.0 - a.0;
        let dy = b.1 - a.1;
        if dx.abs() <= GEOM_EPS && dy.abs() <= GEOM_EPS {
            return;
        }
        let is_first = !saw_first_non_degen;
        saw_first_non_degen = true;

        let Some((t0, t1)) = liang_barsky_clip(
            Segment2D {
                x1: a.0,
                y1: a.1,
                x2: b.0,
                y2: b.1,
            },
            clip,
        ) else {
            can_extend = false;
            return;
        };

        let p0 = (a.0 + t0 * dx, a.1 + t0 * dy);
        let p1 = (a.0 + t1 * dx, a.1 + t1 * dy);
        if ((t1 - t0) <= GEOM_EPS
            && (p1.0 - p0.0).abs() <= SEG_LEN_EPS
            && (p1.1 - p0.1).abs() <= SEG_LEN_EPS)
            || points_close(p0, p1)
        {
            can_extend = false;
            return;
        }

        let started_unclipped = t0 <= 1e-12;
        let ended_unclipped = t1 >= 1.0 - 1e-12;
        if is_first && started_unclipped {
            first_seg_started_unclipped = true;
        }

        if can_extend
            && started_unclipped
            && let Some(last_run) = runs.last_mut()
            && last_run.last().is_some_and(|&prev| points_close(prev, p0))
        {
            last_run.push(p1);
        } else {
            runs.push(vec![p0, p1]);
        }

        can_extend = ended_unclipped;
    };

    for pair in points.windows(2) {
        if let [a, b] = pair {
            process_seg(*a, *b);
        }
    }
    if closed && let (Some(&last), Some(&first)) = (points.last(), points.first()) {
        process_seg(last, first);
    }

    // If a closed ring's wrap-around closing edge remained inside at the seam with the first run,
    // stitch the trailing run onto the head of the first run for a continuous stroke join.
    if closed
        && runs.len() >= 2
        && first_seg_started_unclipped
        && can_extend
        && let (Some(first_start), Some(last_end)) = (
            runs.first().and_then(|r| r.first().copied()),
            runs.last().and_then(|r| r.last().copied()),
        )
        && points_close(first_start, last_end)
        && let Some(mut trailing) = runs.pop()
        && let Some(first_run) = runs.first_mut()
    {
        trailing.extend(first_run.iter().skip(1).copied());
        *first_run = trailing;
    }

    runs
}

#[cfg(test)]
mod tests {
    use f10_fonts::DEFAULT_LATIN_FONTS;

    use crate::charts::marks::Aabb;
    use crate::charts::{
        ChartClipState, ChartCompactMode, ChartPrimitive, ChartScene, ChartStroke, ChartText,
        ChartTextAnchor, ChartTextBaseline, ChartViewport, PathCommand,
    };
    use crate::compiler::emit::PptxOptions;
    use crate::compiler::emit::common::SharedTextShaper;
    use crate::compiler::emit::pptx::chart::{
        ChartEmitContext, PathSeg, Subpath, clip_polygon_sutherland_hodgman,
        clip_polyline_segments, emit_chart, flatten_subpath, parse_subpaths, validate_finite_f64,
    };
    use crate::compiler::emit::pptx::context::{SlideContext, ValidatedFontMap};
    use crate::compiler::emit::pptx::xml::XmlWriter;
    use crate::error::ErrorCode;
    use crate::fonts::FontSet;
    use crate::geometry::{Point, Pt, Rect};
    use crate::id::NodeId;
    use crate::spec::{Rgba, StrokeStyle};
    use crate::text::TextShaper;

    fn pt(v: f32) -> Pt {
        Pt::new("test", v).unwrap()
    }

    fn p(x: f32, y: f32) -> Point {
        Point { x: pt(x), y: pt(y) }
    }

    const INK: Rgba = Rgba {
        r: 17,
        g: 24,
        b: 39,
        a: 255,
    };
    const BLUE: Rgba = Rgba {
        r: 37,
        g: 99,
        b: 235,
        a: 255,
    };

    fn solid_stroke(w: f32) -> ChartStroke {
        ChartStroke {
            color: INK,
            width: pt(w),
            style: StrokeStyle::Solid,
        }
    }

    fn latin_fonts() -> FontSet {
        let mut fonts = FontSet::new();
        for bundled in DEFAULT_LATIN_FONTS {
            fonts.register(bundled.bytes).unwrap();
        }
        fonts
    }

    fn render_scene_xml(
        fonts: &FontSet,
        font_map: &ValidatedFontMap,
        origin_rect: Rect,
        scene: &ChartScene,
        inherited_opacity: f64,
    ) -> Result<(String, u32), crate::error::F10Error> {
        let mut shaper_slot: Option<TextShaper<'_>> = None;
        let mut slide_ctx = SlideContext::new();
        let mut w = XmlWriter::new();
        w.elem("p:spTree", &[], |w| {
            let mut ctx = ChartEmitContext {
                fonts,
                font_map,
                shaper: SharedTextShaper::Lazy(&mut shaper_slot),
                slide_ctx: &mut slide_ctx,
                inherited_opacity,
            };
            emit_chart(w, &mut ctx, NodeId::new(1), origin_rect, scene)
        })?;
        let next_id = slide_ctx.next_shape_id()?;
        let xml = String::from_utf8(w.finish()?).unwrap();
        Ok((xml, next_id))
    }

    #[test]
    fn subpath_parser_handles_empty_drops_and_post_close_continuation() {
        let cmds = vec![
            // Empty MoveTo-only subpath dropped.
            PathCommand::MoveTo(p(1.0, 2.0)),
            // Empty MoveTo + Close dropped, sets post-close start to (3, 4).
            PathCommand::MoveTo(p(3.0, 4.0)),
            PathCommand::Close,
            // Post-Close LineTo continues from (3, 4).
            PathCommand::LineTo(p(10.0, 4.0)),
            PathCommand::LineTo(p(10.0, 12.0)),
            PathCommand::Close,
            // Another post-Close segment continues from (3, 4).
            PathCommand::CubicTo {
                ctrl1: p(5.0, 20.0),
                ctrl2: p(10.0, 20.0),
                to: p(15.0, 20.0),
            },
        ];
        let parsed = parse_subpaths(&cmds, NodeId::new(0)).unwrap();
        assert_eq!(parsed.len(), 2);
        assert_eq!(
            parsed[0],
            Subpath {
                start: (3.0, 4.0),
                segments: vec![PathSeg::Line((10.0, 4.0)), PathSeg::Line((10.0, 12.0))],
                closed: true,
            }
        );
        assert_eq!(
            parsed[1],
            Subpath {
                start: (3.0, 4.0),
                segments: vec![PathSeg::Cubic {
                    ctrl1: (5.0, 20.0),
                    ctrl2: (10.0, 20.0),
                    to: (15.0, 20.0),
                }],
                closed: false,
            }
        );

        // MoveTo-only returns empty.
        assert!(
            parse_subpaths(&[PathCommand::MoveTo(p(0.0, 0.0))], NodeId::new(0))
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn bezier_flattening_is_deterministic_and_within_flatness_tolerance() {
        // Cubic S-curve from (0,0) ctrl1=(20,80) ctrl2=(80,-80) to=(100,0).
        let cubic = Subpath {
            start: (0.0, 0.0),
            segments: vec![PathSeg::Cubic {
                ctrl1: (20.0, 80.0),
                ctrl2: (80.0, -80.0),
                to: (100.0, 0.0),
            }],
            closed: false,
        };
        let c1 = flatten_subpath(&cubic);
        let c2 = flatten_subpath(&cubic);
        assert_eq!(c1, c2);
        assert!(
            c1.len() > 8,
            "curved cubic must subdivide, got {}",
            c1.len()
        );
        assert_eq!(c1.first(), Some(&(0.0, 0.0)));
        assert_eq!(c1.last(), Some(&(100.0, 0.0)));

        // Collinear cubic stays flat (2 points: start + end).
        let straight = Subpath {
            start: (0.0, 0.0),
            segments: vec![PathSeg::Cubic {
                ctrl1: (10.0, 0.0),
                ctrl2: (20.0, 0.0),
                to: (30.0, 0.0),
            }],
            closed: false,
        };
        assert_eq!(flatten_subpath(&straight), vec![(0.0, 0.0), (30.0, 0.0)]);
    }

    #[test]
    fn sutherland_hodgman_clips_interior_straddling_and_drops_outside_and_slivers() {
        let clip = Aabb::from_ltrb(10.0, 10.0, 50.0, 50.0);

        // Strictly inside triangle preserved identically.
        let inside = vec![(20.0, 20.0), (40.0, 20.0), (30.0, 40.0)];
        let res_in = clip_polygon_sutherland_hodgman(&inside, clip).unwrap();
        assert_eq!(res_in.len(), 3);

        // Straddling square [0..30, 0..30] clips to [10..30, 10..30] (area = 400).
        let straddle = vec![(0.0, 0.0), (30.0, 0.0), (30.0, 30.0), (0.0, 30.0)];
        let res_str = clip_polygon_sutherland_hodgman(&straddle, clip).unwrap();
        assert_eq!(res_str.len(), 4);
        for &(x, y) in &res_str {
            assert!((10.0..=30.0).contains(&x) && (10.0..=30.0).contains(&y));
        }

        // Boundary-only tangent triangle touching x = 10 -> zero area -> discarded.
        let tangent = vec![(0.0, 15.0), (10.0, 20.0), (10.0, 40.0), (0.0, 45.0)];
        assert!(clip_polygon_sutherland_hodgman(&tangent, clip).is_none());

        // Strictly outside polygon -> discarded.
        let outside = vec![(60.0, 60.0), (80.0, 60.0), (70.0, 80.0)];
        assert!(clip_polygon_sutherland_hodgman(&outside, clip).is_none());

        // Collinear degenerate polygon -> discarded.
        let collinear = vec![(15.0, 20.0), (25.0, 20.0), (35.0, 20.0)];
        assert!(clip_polygon_sutherland_hodgman(&collinear, clip).is_none());
    }

    #[test]
    fn polyline_clipper_splits_reentry_without_gap_bridges_and_handles_hollow_rings() {
        let clip = Aabb::from_ltrb(10.0, 10.0, 90.0, 90.0);

        // Open polyline enters, exits right, loops outside, re-enters right, exits top, re-enters top.
        let zig = vec![
            (0.0, 30.0),
            (50.0, 30.0),
            (110.0, 30.0),
            (110.0, 60.0),
            (50.0, 60.0),
            (50.0, 0.0),
            (70.0, 0.0),
            (70.0, 50.0),
        ];
        let runs = clip_polyline_segments(&zig, false, clip);
        assert_eq!(runs.len(), 3, "expected 3 disconnected runs, got {runs:?}");
        assert_eq!(runs[0], vec![(10.0, 30.0), (50.0, 30.0), (90.0, 30.0)]);
        assert_eq!(runs[1], vec![(90.0, 60.0), (50.0, 60.0), (50.0, 10.0)]);
        assert_eq!(runs[2], vec![(70.0, 10.0), (70.0, 50.0)]);

        // Hollow closed box straddling left & right edges splits into 2 horizontal bars (zero vertical chords).
        let wide_ring = vec![(0.0, 20.0), (100.0, 20.0), (100.0, 80.0), (0.0, 80.0)];
        let ring_runs = clip_polyline_segments(&wide_ring, true, clip);
        assert_eq!(ring_runs.len(), 2, "got {ring_runs:?}");
        assert_eq!(ring_runs[0], vec![(10.0, 20.0), (90.0, 20.0)]);
        assert_eq!(ring_runs[1], vec![(90.0, 80.0), (10.0, 80.0)]);

        // Hollow closed box clipped only on right edge stitches wrap-around seam into 1 U-run.
        let right_clipped_ring = vec![(20.0, 20.0), (110.0, 20.0), (110.0, 80.0), (20.0, 80.0)];
        let u_runs = clip_polyline_segments(&right_clipped_ring, true, clip);
        assert_eq!(
            u_runs.len(),
            1,
            "expected 1 continuous U-run, got {u_runs:?}"
        );
        assert_eq!(
            u_runs[0],
            vec![(90.0, 80.0), (20.0, 80.0), (20.0, 20.0), (90.0, 20.0)]
        );
    }

    #[test]
    fn empty_zero_size_and_fully_clipped_charts_emit_nothing_and_consume_zero_ids() {
        let fonts = latin_fonts();
        let font_map = ValidatedFontMap::parse(&PptxOptions::default()).unwrap();
        let vp = ChartViewport::new(pt(200.0), pt(100.0)).unwrap();
        let plot_box = Rect::new(pt(10.0), pt(10.0), pt(180.0), pt(80.0)).unwrap();
        let normal_rect = Rect::new(pt(20.0), pt(20.0), pt(200.0), pt(100.0)).unwrap();

        let make_scene = |primitives| ChartScene {
            viewport: vp,
            plot_box,
            font_families: vec!["Instrument Sans".to_owned()],
            primitives,
            zero_baseline: None,
            compact_mode: ChartCompactMode::Regular,
            clip_state: ChartClipState::Unclipped,
            domains: None,
            category_ticks: None,
            legend: None,
            value_labels: None,
            segment_labels: None,
            end_labels: None,
            stacked_area: None,
            polar: None,
            sankey: None,
            treemap: None,
        };

        // 1. Empty primitives.
        let (xml, next_id) =
            render_scene_xml(&fonts, &font_map, normal_rect, &make_scene(Vec::new()), 1.0).unwrap();
        assert!(!xml.contains("p:grpSp"));
        assert_eq!(next_id, 2, "must not consume any shape ID");

        // 2. Zero-width or zero-height chart slot.
        let non_empty = make_scene(vec![ChartPrimitive::Rect {
            rect: Rect::new(pt(10.0), pt(10.0), pt(20.0), pt(20.0)).unwrap(),
            radius: Pt::ZERO,
            fill: Some(BLUE),
            stroke: None,
        }]);
        for zero_rect in [
            Rect::new(pt(20.0), pt(20.0), Pt::ZERO, pt(100.0)).unwrap(),
            Rect::new(pt(20.0), pt(20.0), pt(200.0), Pt::ZERO).unwrap(),
        ] {
            let (xml, next_id) =
                render_scene_xml(&fonts, &font_map, zero_rect, &non_empty, 1.0).unwrap();
            assert!(!xml.contains("p:grpSp"));
            assert_eq!(next_id, 2);
        }

        // 3. All children clipped out (disjoint nested ClipRect + zero-area ClipRect + degenerate primitives).
        let all_dropped = make_scene(vec![
            ChartPrimitive::ClipRect {
                rect: Rect::new(pt(10.0), pt(10.0), pt(50.0), pt(50.0)).unwrap(),
                children: vec![
                    ChartPrimitive::Rect {
                        rect: Rect::new(pt(100.0), pt(100.0), pt(20.0), pt(20.0)).unwrap(),
                        radius: Pt::ZERO,
                        fill: Some(BLUE),
                        stroke: None,
                    },
                    ChartPrimitive::ClipRect {
                        rect: Rect::new(pt(70.0), pt(10.0), pt(20.0), pt(20.0)).unwrap(),
                        children: vec![ChartPrimitive::Circle {
                            center: p(80.0, 20.0),
                            radius: pt(5.0),
                            fill: Some(BLUE),
                            stroke: None,
                        }],
                    },
                ],
            },
            ChartPrimitive::ClipRect {
                rect: Rect::new(pt(10.0), pt(10.0), Pt::ZERO, pt(50.0)).unwrap(),
                children: vec![ChartPrimitive::Rect {
                    rect: Rect::new(pt(10.0), pt(10.0), pt(20.0), pt(20.0)).unwrap(),
                    radius: Pt::ZERO,
                    fill: Some(BLUE),
                    stroke: None,
                }],
            },
            ChartPrimitive::Polygon {
                points: vec![p(0.0, 0.0), p(10.0, 10.0)],
                fill: Some(BLUE),
                stroke: None,
            },
            ChartPrimitive::Line {
                start: p(5.0, 5.0),
                end: p(5.0, 5.0),
                stroke: solid_stroke(1.0),
            },
            ChartPrimitive::Circle {
                center: p(20.0, 20.0),
                radius: Pt::ZERO,
                fill: Some(BLUE),
                stroke: None,
            },
            ChartPrimitive::Path {
                commands: vec![
                    PathCommand::MoveTo(p(10.0, 10.0)),
                    PathCommand::LineTo(p(10.0, 10.0)),
                ],
                fill: None,
                stroke: Some(solid_stroke(1.0)),
            },
        ]);
        let (xml, next_id) =
            render_scene_xml(&fonts, &font_map, normal_rect, &all_dropped, 1.0).unwrap();
        assert!(!xml.contains("p:grpSp"));
        assert_eq!(next_id, 2);
    }

    #[test]
    fn fail_fast_guards_reject_non_finite_overflow_negative_radius_bad_stroke_and_xml_char() {
        let fonts = latin_fonts();
        let font_map = ValidatedFontMap::parse(&PptxOptions::default()).unwrap();
        let vp = ChartViewport::new(pt(200.0), pt(100.0)).unwrap();
        let plot_box = Rect::new(pt(10.0), pt(10.0), pt(180.0), pt(80.0)).unwrap();
        let normal_rect = Rect::new(pt(20.0), pt(20.0), pt(200.0), pt(100.0)).unwrap();

        // Direct f64 finiteness guard.
        for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            let err = validate_finite_f64("coord", bad, NodeId::new(1)).unwrap_err();
            assert_eq!(err.code(), ErrorCode::PptxEmitFailed);
            assert_eq!(err.ast_path(), None);
        }

        let make_scene = |primitives| ChartScene {
            viewport: vp,
            plot_box,
            font_families: vec!["Instrument Sans".to_owned()],
            primitives,
            zero_baseline: None,
            compact_mode: ChartCompactMode::Regular,
            clip_state: ChartClipState::Unclipped,
            domains: None,
            category_ticks: None,
            legend: None,
            value_labels: None,
            segment_labels: None,
            end_labels: None,
            stacked_area: None,
            polar: None,
            sankey: None,
            treemap: None,
        };

        // Overflowing chart origin & viewport.
        let overflow_origin = Rect::new(pt(f32::MAX), pt(0.0), pt(100.0), pt(100.0)).unwrap();
        let err = render_scene_xml(&fonts, &font_map, overflow_origin, &make_scene(vec![]), 1.0)
            .unwrap_err();
        assert_eq!(err.code(), ErrorCode::PptxEmitFailed);
        assert_eq!(err.ast_path(), None);

        let overflow_vp = ChartScene {
            viewport: ChartViewport::new(pt(f32::MAX), pt(100.0)).unwrap(),
            ..make_scene(vec![])
        };
        let err = render_scene_xml(&fonts, &font_map, normal_rect, &overflow_vp, 1.0).unwrap_err();
        assert_eq!(err.code(), ErrorCode::PptxEmitFailed);

        // Primitive-level fail-fast cases.
        let bad_primitives: Vec<(&str, ChartPrimitive)> = vec![
            (
                "negative circle radius",
                ChartPrimitive::Circle {
                    center: p(50.0, 50.0),
                    radius: pt(-2.0),
                    fill: Some(BLUE),
                    stroke: None,
                },
            ),
            (
                "zero stroke width on line",
                ChartPrimitive::Line {
                    start: p(10.0, 10.0),
                    end: p(50.0, 50.0),
                    stroke: ChartStroke {
                        color: INK,
                        width: Pt::ZERO,
                        style: StrokeStyle::Solid,
                    },
                },
            ),
            (
                "negative stroke width on rect",
                ChartPrimitive::Rect {
                    rect: Rect::new(pt(10.0), pt(10.0), pt(20.0), pt(20.0)).unwrap(),
                    radius: Pt::ZERO,
                    fill: None,
                    stroke: Some(ChartStroke {
                        color: INK,
                        width: pt(-0.5),
                        style: StrokeStyle::Solid,
                    }),
                },
            ),
            (
                "stroke width > 1584pt on path (even outside clip)",
                ChartPrimitive::ClipRect {
                    rect: Rect::new(pt(10.0), pt(10.0), pt(50.0), pt(50.0)).unwrap(),
                    children: vec![ChartPrimitive::Path {
                        commands: vec![
                            PathCommand::MoveTo(p(200.0, 200.0)),
                            PathCommand::LineTo(p(210.0, 210.0)),
                        ],
                        fill: None,
                        stroke: Some(ChartStroke {
                            color: INK,
                            width: pt(1585.0),
                            style: StrokeStyle::Solid,
                        }),
                    }],
                },
            ),
            (
                "overflowing rect x",
                ChartPrimitive::Rect {
                    rect: Rect::new(pt(f32::MAX), pt(10.0), pt(10.0), pt(10.0)).unwrap(),
                    radius: Pt::ZERO,
                    fill: Some(BLUE),
                    stroke: None,
                },
            ),
            (
                "overflowing line endpoint",
                ChartPrimitive::Line {
                    start: p(10.0, 10.0),
                    end: p(f32::MAX, 20.0),
                    stroke: solid_stroke(1.0),
                },
            ),
            (
                "overflowing circle center",
                ChartPrimitive::Circle {
                    center: p(f32::MAX, 20.0),
                    radius: pt(5.0),
                    fill: Some(BLUE),
                    stroke: None,
                },
            ),
            (
                "overflowing polygon vertex",
                ChartPrimitive::Polygon {
                    points: vec![p(0.0, 0.0), p(f32::MAX, 0.0), p(10.0, 10.0)],
                    fill: Some(BLUE),
                    stroke: None,
                },
            ),
            (
                "overflowing path vertex",
                ChartPrimitive::Path {
                    commands: vec![
                        PathCommand::MoveTo(p(0.0, 0.0)),
                        PathCommand::LineTo(p(f32::MAX, 10.0)),
                    ],
                    fill: None,
                    stroke: Some(solid_stroke(1.0)),
                },
            ),
            (
                "overflowing clip rect",
                ChartPrimitive::ClipRect {
                    rect: Rect::new(pt(f32::MAX), pt(0.0), pt(20.0), pt(20.0)).unwrap(),
                    children: vec![],
                },
            ),
            (
                "overflowing text position",
                ChartPrimitive::Text(ChartText {
                    content: "Hi".to_owned(),
                    position: p(f32::MAX, 10.0),
                    anchor: ChartTextAnchor::Start,
                    baseline: ChartTextBaseline::Alphabetic,
                    size: pt(10.0),
                    weight: 400,
                    italic: false,
                    tnum: false,
                    color: INK,
                    numeric: None,
                }),
            ),
            (
                "illegal XML 1.0 character in ChartText (U+000B)",
                ChartPrimitive::Text(ChartText {
                    content: "Bad\u{000B}Label".to_owned(),
                    position: p(20.0, 20.0),
                    anchor: ChartTextAnchor::Start,
                    baseline: ChartTextBaseline::Alphabetic,
                    size: pt(10.0),
                    weight: 400,
                    italic: false,
                    tnum: false,
                    color: INK,
                    numeric: None,
                }),
            ),
            (
                "illegal XML 1.0 character in ChartText (U+FFFE)",
                ChartPrimitive::Text(ChartText {
                    content: "Bad\u{FFFE}Label".to_owned(),
                    position: p(20.0, 20.0),
                    anchor: ChartTextAnchor::Start,
                    baseline: ChartTextBaseline::Alphabetic,
                    size: pt(10.0),
                    weight: 400,
                    italic: false,
                    tnum: false,
                    color: INK,
                    numeric: None,
                }),
            ),
        ];

        for (label, prim) in bad_primitives {
            let err =
                render_scene_xml(&fonts, &font_map, normal_rect, &make_scene(vec![prim]), 1.0)
                    .unwrap_err();
            assert_eq!(
                err.code(),
                ErrorCode::PptxEmitFailed,
                "expected PptxEmitFailed for `{label}`, got {err:?}"
            );
            assert_eq!(err.ast_path(), None, "unexpected ast_path for `{label}`");
        }
    }

    fn build_synthetic_chart_host(
        fonts: &FontSet,
        box_opacity: Option<f32>,
        extra_fonts: &[&str],
    ) -> (
        crate::compiler::bind::BoundDocument,
        crate::compiler::layout::LaidOutDocument,
        usize,
    ) {
        use serde_json::json;

        let mut stack: Vec<&str> = vec!["Instrument Sans"];
        stack.extend_from_slice(extra_fonts);

        let chart_node = json!({
            "type": "chart",
            "spec": {
                "type": "timelineBars",
                "categories": ["Q1"],
                "values": [10.0],
                "legendLoc": "none"
            }
        });
        let root = if let Some(opacity) = box_opacity {
            json!({
                "type": "box",
                "width": 340.0,
                "height": 220.0,
                "padding": { "top": 30.0, "right": 40.0, "bottom": 30.0, "left": 40.0 },
                "opacity": opacity,
                "align": "stretch",
                "valign": "stretch",
                "child": chart_node
            })
        } else {
            json!({
                "type": "box",
                "width": 340.0,
                "height": 220.0,
                "padding": { "top": 30.0, "right": 40.0, "bottom": 30.0, "left": 40.0 },
                "align": "stretch",
                "valign": "stretch",
                "child": chart_node
            })
        };

        let spec = json!({
            "defaultPageSize": { "width": 960.0, "height": 540.0 },
            "themes": {
                "light": {
                    "colors": { "ink": "#111827", "bg": "#ffffff", "muted": "#64748b", "accent": "#2563eb" },
                    "fonts": { "sans": stack },
                    "textStyles": {
                        "body": { "fontRole": "sans", "size": 10.0, "weight": 400, "leading": 14.0, "color": "ink" }
                    },
                    "tableStyles": {},
                    "chart": {
                        "fontRole": "sans",
                        "series": ["#2563eb"],
                        "actualColor": "accent",
                        "forecastColor": "muted",
                        "positiveColor": "accent",
                        "negativeColor": "ink",
                        "mutedBarColor": "muted",
                        "axisColor": "ink",
                        "gridColor": "muted",
                        "labelColor": "ink",
                        "mutedLabelColor": "muted",
                        "forecastZoneFill": "bg",
                        "legendCardFill": "bg",
                        "legendCardBorder": "muted",
                        "calloutFill": "bg",
                        "referenceLineColor": "ink",
                        "markerHaloColor": "bg",
                        "compactThresholds": { "narrowWidth": 150.0, "shortHeight": 100.0 },
                        "minPlotSize": { "width": 40.0, "height": 30.0 },
                        "typography": {
                            "regular": { "tickSize": 8.0, "axisLabelSize": 9.0, "valueSize": 9.0, "legendSize": 8.0 },
                            "compact": { "tickSize": 7.0, "axisLabelSize": 8.0, "valueSize": 8.0, "legendSize": 7.0 }
                        }
                    }
                }
            },
            "defaultTheme": "light",
            "pages": [{ "type": "page", "root": root }]
        });
        let validated =
            crate::compiler::ingest::ingest_json(&serde_json::to_string(&spec).unwrap()).unwrap();
        let bound = crate::compiler::bind::bind_document(
            validated,
            fonts,
            &crate::images::ImageAssets::new(),
        )
        .unwrap();
        let laid = crate::compiler::layout::layout_document(&bound, fonts).unwrap();
        assert!(laid.diagnostics.is_empty());
        let chart_idx = laid
            .layout
            .nodes()
            .iter()
            .position(|n| matches!(n.kind, crate::compiler::layout::LaidOutNodeKind::Chart(_)))
            .unwrap();
        (bound, laid.layout, chart_idx)
    }

    fn assert_all_children_inside_group(grp: &crate::pptx_inspector::XmlElement) {
        let g = grp.grp_sp_xfrm().unwrap();
        assert_eq!(g.x, g.ch_x, "group off.x must equal chOff.x");
        assert_eq!(g.y, g.ch_y, "group off.y must equal chOff.y");
        assert_eq!(g.cx, g.ch_cx, "group ext.cx must equal chExt.cx");
        assert_eq!(g.cy, g.ch_cy, "group ext.cy must equal chExt.cy");
        assert!(g.cx >= 1 && g.cy >= 1);
        for child in grp.group_children() {
            let (cx, cy, cw, ch) = child.sp_pr_xfrm().unwrap();
            let half = child
                .child("p:spPr")
                .and_then(|sp| sp.child("a:ln"))
                .and_then(|ln| ln.attr("w"))
                .and_then(|w| w.parse::<i64>().ok())
                .map_or(0, |w| (w + 1) / 2);
            assert!(
                cx - half >= g.x,
                "child left {} - half {half} < group x {}",
                cx,
                g.x
            );
            assert!(
                cy - half >= g.y,
                "child top {} - half {half} < group y {}",
                cy,
                g.y
            );
            assert!(
                cx + cw + half <= g.x + g.cx,
                "child right {} + half {half} > group right {}",
                cx + cw,
                g.x + g.cx
            );
            assert!(
                cy + ch + half <= g.y + g.cy,
                "child bottom {} + half {half} > group bottom {}",
                cy + ch,
                g.y + g.cy
            );
        }
    }

    #[test]
    fn scenario_1_all_seven_primitives_group_frame_and_degenerate_guards() {
        use crate::compiler::emit::pptx::{emit_pptx, validate_pptx_options};
        use crate::compiler::layout::LaidOutNodeKind;
        use crate::pptx_inspector::ParsedPptx;

        let fonts = latin_fonts();
        let (bound, mut layout, chart_idx) = build_synthetic_chart_host(&fonts, None, &[]);
        // Chart slot is at (40, 30) with size (260, 160).
        let vp = ChartViewport::new(pt(260.0), pt(160.0)).unwrap();
        let plot_box = Rect::new(pt(20.0), pt(20.0), pt(220.0), pt(120.0)).unwrap();

        let scene = ChartScene {
            viewport: vp,
            plot_box,
            font_families: vec!["Instrument Sans".to_owned()],
            zero_baseline: None,
            compact_mode: ChartCompactMode::Regular,
            clip_state: ChartClipState::Unclipped,
            domains: None,
            category_ticks: None,
            legend: None,
            value_labels: None,
            segment_labels: None,
            end_labels: None,
            stacked_area: None,
            polar: None,
            sankey: None,
            treemap: None,
            primitives: vec![
                // 0: Square rect, stroked (StrokeAlign::Center -> no `algn="in"`).
                ChartPrimitive::Rect {
                    rect: Rect::new(pt(0.0), pt(0.0), pt(30.0), pt(20.0)).unwrap(),
                    radius: Pt::ZERO,
                    fill: Some(BLUE),
                    stroke: Some(ChartStroke {
                        color: INK,
                        width: pt(4.0),
                        style: StrokeStyle::Solid,
                    }),
                },
                // 1: Rounded rect.
                ChartPrimitive::Rect {
                    rect: Rect::new(pt(40.0), pt(10.0), pt(40.0), pt(20.0)).unwrap(),
                    radius: pt(6.0),
                    fill: Some(BLUE),
                    stroke: None,
                },
                // 2..=5: All 4 diagonal quadrants across Solid/Dashed/Dotted.
                ChartPrimitive::Line {
                    start: p(10.0, 40.0),
                    end: p(50.0, 60.0),
                    stroke: ChartStroke {
                        color: INK,
                        width: pt(1.0),
                        style: StrokeStyle::Solid,
                    },
                },
                ChartPrimitive::Line {
                    start: p(50.0, 40.0),
                    end: p(10.0, 60.0),
                    stroke: ChartStroke {
                        color: INK,
                        width: pt(1.0),
                        style: StrokeStyle::Dashed,
                    },
                },
                ChartPrimitive::Line {
                    start: p(10.0, 60.0),
                    end: p(50.0, 40.0),
                    stroke: ChartStroke {
                        color: INK,
                        width: pt(1.0),
                        style: StrokeStyle::Dotted,
                    },
                },
                ChartPrimitive::Line {
                    start: p(50.0, 60.0),
                    end: p(10.0, 40.0),
                    stroke: solid_stroke(1.0),
                },
                // 6..=9: Horizontal (L->R, R->L) and Vertical (T->B, B->T).
                ChartPrimitive::Line {
                    start: p(20.0, 48.0),
                    end: p(80.0, 48.0),
                    stroke: solid_stroke(1.0),
                },
                ChartPrimitive::Line {
                    start: p(80.0, 52.0),
                    end: p(20.0, 52.0),
                    stroke: solid_stroke(1.0),
                },
                ChartPrimitive::Line {
                    start: p(88.0, 20.0),
                    end: p(88.0, 80.0),
                    stroke: solid_stroke(1.0),
                },
                ChartPrimitive::Line {
                    start: p(92.0, 80.0),
                    end: p(92.0, 20.0),
                    stroke: solid_stroke(1.0),
                },
                // 10: Circle -> native ellipse.
                ChartPrimitive::Circle {
                    center: p(120.0, 40.0),
                    radius: pt(10.0),
                    fill: Some(BLUE),
                    stroke: Some(solid_stroke(1.0)),
                },
                // 11: Filled + stroked Polygon.
                ChartPrimitive::Polygon {
                    points: vec![p(150.0, 20.0), p(180.0, 20.0), p(165.0, 45.0)],
                    fill: Some(BLUE),
                    stroke: Some(solid_stroke(0.75)),
                },
                // 12: Hollow stroked Polygon (`<a:path fill="none">`).
                ChartPrimitive::Polygon {
                    points: vec![p(190.0, 20.0), p(220.0, 20.0), p(205.0, 45.0)],
                    fill: None,
                    stroke: Some(solid_stroke(0.75)),
                },
                // Skipped: Degenerate `< 3`-vertex Polygon.
                ChartPrimitive::Polygon {
                    points: vec![p(5.0, 5.0), p(15.0, 15.0)],
                    fill: Some(BLUE),
                    stroke: None,
                },
                // 13: Native Path exercising MoveTo/LineTo/CubicTo/Close.
                ChartPrimitive::Path {
                    commands: vec![
                        PathCommand::MoveTo(p(110.0, 70.0)),
                        PathCommand::LineTo(p(140.0, 70.0)),
                        PathCommand::CubicTo {
                            ctrl1: p(155.0, 80.0),
                            ctrl2: p(155.0, 90.0),
                            to: p(140.0, 100.0),
                        },
                        PathCommand::CubicTo {
                            ctrl1: p(130.0, 110.0),
                            ctrl2: p(120.0, 110.0),
                            to: p(110.0, 100.0),
                        },
                        PathCommand::Close,
                    ],
                    fill: Some(BLUE),
                    stroke: Some(solid_stroke(1.0)),
                },
                // 14: Open multi-subpath stroked Path (`fill="none"`).
                ChartPrimitive::Path {
                    commands: vec![
                        PathCommand::MoveTo(p(160.0, 70.0)),
                        PathCommand::LineTo(p(180.0, 80.0)),
                        PathCommand::MoveTo(p(190.0, 70.0)),
                        PathCommand::LineTo(p(210.0, 90.0)),
                    ],
                    fill: None,
                    stroke: Some(solid_stroke(1.0)),
                },
                // 15: Flat horizontal 0-height Path -> clamped to `h == 1` EMU.
                ChartPrimitive::Path {
                    commands: vec![
                        PathCommand::MoveTo(p(20.0, 105.0)),
                        PathCommand::LineTo(p(70.0, 105.0)),
                    ],
                    fill: None,
                    stroke: Some(solid_stroke(1.0)),
                },
                // 16: Flat vertical 0-width Path -> clamped to `w == 1` EMU.
                ChartPrimitive::Path {
                    commands: vec![
                        PathCommand::MoveTo(p(80.0, 95.0)),
                        PathCommand::LineTo(p(80.0, 125.0)),
                    ],
                    fill: None,
                    stroke: Some(solid_stroke(1.0)),
                },
                // 17: Overhanging Text extending past right/bottom of viewport.
                ChartPrimitive::Text(ChartText {
                    content: "Overhang Label".to_owned(),
                    position: p(245.0, 165.0),
                    anchor: ChartTextAnchor::Start,
                    baseline: ChartTextBaseline::Hanging,
                    size: pt(10.0),
                    weight: 600,
                    italic: false,
                    tnum: false,
                    color: INK,
                    numeric: None,
                }),
                // 18: Transparent `a == 0` text preserved.
                ChartPrimitive::Text(ChartText {
                    content: "Transparent".to_owned(),
                    position: p(20.0, 130.0),
                    anchor: ChartTextAnchor::Start,
                    baseline: ChartTextBaseline::Alphabetic,
                    size: pt(9.0),
                    weight: 400,
                    italic: false,
                    tnum: false,
                    color: Rgba {
                        r: 0,
                        g: 0,
                        b: 0,
                        a: 0,
                    },
                    numeric: None,
                }),
                // 19: ClipRect with one visible child.
                ChartPrimitive::ClipRect {
                    rect: Rect::new(pt(10.0), pt(135.0), pt(40.0), pt(20.0)).unwrap(),
                    children: vec![ChartPrimitive::Rect {
                        rect: Rect::new(pt(0.0), pt(130.0), pt(60.0), pt(30.0)).unwrap(),
                        radius: Pt::ZERO,
                        fill: Some(BLUE),
                        stroke: None,
                    }],
                },
            ],
        };

        layout.nodes_mut()[chart_idx].kind = LaidOutNodeKind::Chart(Box::new(scene));
        let font_map = validate_pptx_options(&PptxOptions::default()).unwrap();
        let bytes = emit_pptx(&bound, &layout, &fonts, &font_map).unwrap();
        let parsed = ParsedPptx::parse_and_validate(&bytes).unwrap();
        let slide1_entry = parsed.entries_map().get("ppt/slides/slide1.xml").unwrap();
        assert_ne!(slide1_entry.crc32, 0);
        assert!(parsed.xml("ppt/presentation.xml").is_ok());

        let groups = parsed.slide_groups(1).unwrap();
        assert_eq!(groups.len(), 1);
        let grp = groups[0];
        assert_all_children_inside_group(grp);

        // Verify group frame expanded left/top for 4pt stroke on (0,0) rect AND right/bottom for overhanging text!
        let g = grp.grp_sp_xfrm().unwrap();
        let vp_origin_x = (40.0 * 12_700.0) as i64;
        let vp_origin_y = (30.0 * 12_700.0) as i64;
        let vp_right = (300.0 * 12_700.0) as i64;
        let vp_bottom = (190.0 * 12_700.0) as i64;
        assert!(
            g.x < vp_origin_x,
            "expected stroke half-width expansion left"
        );
        assert!(
            g.y < vp_origin_y,
            "expected stroke half-width expansion top"
        );
        assert!(
            g.x + g.cx > vp_right,
            "expected overhanging text expansion right"
        );
        assert!(
            g.y + g.cy > vp_bottom,
            "expected overhanging text expansion bottom"
        );

        let children = grp.group_children();
        assert_eq!(children.len(), 20);

        // Zero `algn="in"` anywhere inside chart group (all chart strokes use `StrokeAlign::Center`).
        for ln in grp.descendants_named("a:ln") {
            assert_ne!(ln.attr("algn"), Some("in"));
        }

        // Check `rect` and `roundRect`.
        assert_eq!(
            children[0]
                .child("p:spPr")
                .unwrap()
                .child("a:prstGeom")
                .unwrap()
                .attr("prst"),
            Some("rect")
        );
        assert_eq!(
            children[1]
                .child("p:spPr")
                .unwrap()
                .child("a:prstGeom")
                .unwrap()
                .attr("prst"),
            Some("roundRect")
        );

        // Check all 4 diagonal quadrants + 2 horizontal + 2 vertical `flipH`/`flipV` and dash presets.
        assert_eq!(children[2].sp_pr_xfrm_flips().unwrap(), (false, false));
        assert_eq!(children[3].sp_pr_xfrm_flips().unwrap(), (true, false));
        assert_eq!(children[4].sp_pr_xfrm_flips().unwrap(), (false, true));
        assert_eq!(children[5].sp_pr_xfrm_flips().unwrap(), (true, true));
        assert_eq!(children[6].sp_pr_xfrm_flips().unwrap(), (false, false));
        assert_eq!(children[7].sp_pr_xfrm_flips().unwrap(), (true, false));
        assert_eq!(children[8].sp_pr_xfrm_flips().unwrap(), (false, false));
        assert_eq!(children[9].sp_pr_xfrm_flips().unwrap(), (false, true));
        let dash_of = |el: &crate::pptx_inspector::XmlElement| {
            el.child("p:spPr")
                .unwrap()
                .child("a:ln")
                .unwrap()
                .child("a:prstDash")
                .unwrap()
                .attr("val")
                .unwrap()
                .to_owned()
        };
        assert_eq!(dash_of(children[2]), "solid");
        assert_eq!(dash_of(children[3]), "dash");
        assert_eq!(dash_of(children[4]), "sysDot");

        // Circle -> native ellipse.
        assert_eq!(
            children[10]
                .child("p:spPr")
                .unwrap()
                .child("a:prstGeom")
                .unwrap()
                .attr("prst"),
            Some("ellipse")
        );

        // Filled vs hollow polygons.
        fn poly_path(el: &crate::pptx_inspector::XmlElement) -> &crate::pptx_inspector::XmlElement {
            el.child("p:spPr")
                .unwrap()
                .child("a:custGeom")
                .unwrap()
                .child("a:pathLst")
                .unwrap()
                .child("a:path")
                .unwrap()
        }
        assert_eq!(poly_path(children[11]).attr("fill"), None);
        assert_eq!(poly_path(children[12]).attr("fill"), Some("none"));
        assert!(
            children[12]
                .child("p:spPr")
                .unwrap()
                .child("a:noFill")
                .is_some()
        );

        // Native Bezier Path preserves cubicBezTo & close.
        let p13 = poly_path(children[13]);
        assert_eq!(p13.children_named("a:cubicBezTo").len(), 2);
        assert_eq!(p13.children_named("a:close").len(), 1);

        // Open multi-subpath stroked path has 2 moveTo and fill="none".
        let p14 = poly_path(children[14]);
        assert_eq!(p14.attr("fill"), Some("none"));
        assert_eq!(p14.children_named("a:moveTo").len(), 2);
        assert_eq!(p14.children_named("a:close").len(), 0);

        // Flat horizontal & vertical paths clamp 0-dimension to 1 EMU matching `ext`.
        let p15 = poly_path(children[15]);
        assert_eq!(p15.attr("h"), Some("1"));
        assert_eq!(children[15].sp_pr_xfrm().unwrap().3, 1);
        let p16 = poly_path(children[16]);
        assert_eq!(p16.attr("w"), Some("1"));
        assert_eq!(children[16].sp_pr_xfrm().unwrap().2, 1);

        // Transparent `a == 0` text preserved with `<a:alpha val="0"/>`.
        assert_eq!(children[18].text_content(), "Transparent");
        assert_eq!(
            children[18].descendants_named("a:alpha")[0].attr("val"),
            Some("0")
        );

        // Clipped rect inside ClipRect has exact clipped size 40x20pt at (40+10, 30+135).
        assert_eq!(
            children[19].sp_pr_xfrm().unwrap(),
            (50 * 12_700, 165 * 12_700, 40 * 12_700, 20 * 12_700)
        );

        // Full emit_pptx verification that empty / zero-size / fully-clipped charts emit 0 `<p:grpSp>`.
        for skipped_layout in [
            {
                let mut l = layout.clone();
                l.nodes_mut()[chart_idx].kind = LaidOutNodeKind::Chart(Box::new(ChartScene {
                    viewport: vp,
                    plot_box,
                    font_families: vec!["Instrument Sans".to_owned()],
                    primitives: Vec::new(),
                    zero_baseline: None,
                    compact_mode: ChartCompactMode::Regular,
                    clip_state: ChartClipState::Unclipped,
                    domains: None,
                    category_ticks: None,
                    legend: None,
                    value_labels: None,
                    segment_labels: None,
                    end_labels: None,
                    stacked_area: None,
                    polar: None,
                    sankey: None,
                    treemap: None,
                }));
                l
            },
            {
                let mut l = layout.clone();
                l.nodes_mut()[chart_idx].rect =
                    Rect::new(pt(40.0), pt(30.0), Pt::ZERO, pt(160.0)).unwrap();
                l
            },
            {
                let mut l = layout.clone();
                l.nodes_mut()[chart_idx].kind = LaidOutNodeKind::Chart(Box::new(ChartScene {
                    viewport: vp,
                    plot_box,
                    font_families: vec!["Instrument Sans".to_owned()],
                    primitives: vec![ChartPrimitive::ClipRect {
                        rect: Rect::new(pt(10.0), pt(10.0), pt(20.0), pt(20.0)).unwrap(),
                        children: vec![ChartPrimitive::Rect {
                            rect: Rect::new(pt(100.0), pt(100.0), pt(10.0), pt(10.0)).unwrap(),
                            radius: Pt::ZERO,
                            fill: Some(BLUE),
                            stroke: None,
                        }],
                    }],
                    compact_mode: ChartCompactMode::Regular,
                    zero_baseline: None,
                    clip_state: ChartClipState::Clipped,
                    domains: None,
                    category_ticks: None,
                    legend: None,
                    value_labels: None,
                    segment_labels: None,
                    end_labels: None,
                    stacked_area: None,
                    polar: None,
                    sankey: None,
                    treemap: None,
                }));
                l
            },
        ] {
            let skipped_bytes = emit_pptx(&bound, &skipped_layout, &fonts, &font_map).unwrap();
            let skipped_parsed = ParsedPptx::parse_and_validate(&skipped_bytes).unwrap();
            assert!(skipped_parsed.slide_groups(1).unwrap().is_empty());
            assert!(skipped_parsed.slide_shapes(1).unwrap().is_empty());
        }

        // Layout kind mismatch (`BoundNode::Chart` vs `LaidOutNodeKind::Rule`) fails fast.
        let mut bad_layout = layout.clone();
        bad_layout.nodes_mut()[chart_idx].kind = LaidOutNodeKind::Rule;
        let err = emit_pptx(&bound, &bad_layout, &fonts, &font_map).unwrap_err();
        assert_eq!(err.code(), ErrorCode::PptxEmitFailed);
        assert_eq!(err.ast_path(), None);
    }

    #[test]
    fn scenario_2_clip_rect_preclipper_all_primitives_and_nested_clips() {
        use crate::compiler::emit::pptx::{emit_pptx, validate_pptx_options};
        use crate::compiler::layout::LaidOutNodeKind;
        use crate::pptx_inspector::ParsedPptx;

        let fonts = latin_fonts();
        let (bound, mut layout, chart_idx) = build_synthetic_chart_host(&fonts, None, &[]);
        // Chart origin = (40, 30), viewport = (260, 160).
        // Nested intersecting ClipRect: [20..180, 20..140] ∩ [40..160, 40..120] = [40..160, 40..120].
        let scene = ChartScene {
            viewport: ChartViewport::new(pt(260.0), pt(160.0)).unwrap(),
            plot_box: Rect::new(pt(40.0), pt(40.0), pt(120.0), pt(80.0)).unwrap(),
            font_families: vec!["Instrument Sans".to_owned()],
            zero_baseline: None,
            compact_mode: ChartCompactMode::Regular,
            clip_state: ChartClipState::Clipped,
            domains: None,
            category_ticks: None,
            legend: None,
            value_labels: None,
            segment_labels: None,
            end_labels: None,
            stacked_area: None,
            polar: None,
            sankey: None,
            treemap: None,
            primitives: vec![ChartPrimitive::ClipRect {
                rect: Rect::new(pt(20.0), pt(20.0), pt(160.0), pt(120.0)).unwrap(),
                children: vec![ChartPrimitive::ClipRect {
                    rect: Rect::new(pt(40.0), pt(40.0), pt(120.0), pt(80.0)).unwrap(),
                    children: vec![
                        // 0: Straddling roundRect clipped to [40..80, 40..60]; radius clamped to 10.
                        ChartPrimitive::Rect {
                            rect: Rect::new(pt(20.0), pt(20.0), pt(60.0), pt(40.0)).unwrap(),
                            radius: pt(15.0),
                            fill: Some(BLUE),
                            stroke: None,
                        },
                        // Dropped: strictly outside rect & boundary-tangent rect.
                        ChartPrimitive::Rect {
                            rect: Rect::new(pt(160.0), pt(40.0), pt(20.0), pt(20.0)).unwrap(),
                            radius: Pt::ZERO,
                            fill: Some(BLUE),
                            stroke: None,
                        },
                        // 1: Straddling diagonal line clipped via liang_barsky_clip (flipV=true).
                        ChartPrimitive::Line {
                            start: p(20.0, 140.0),
                            end: p(180.0, 20.0),
                            stroke: solid_stroke(1.0),
                        },
                        // Dropped: corner point-touch line through (40, 40) from outside.
                        ChartPrimitive::Line {
                            start: p(20.0, 60.0),
                            end: p(60.0, 20.0),
                            stroke: solid_stroke(1.0),
                        },
                        // 2: Inside circle -> stays native ellipse.
                        ChartPrimitive::Circle {
                            center: p(100.0, 80.0),
                            radius: pt(10.0),
                            fill: Some(BLUE),
                            stroke: None,
                        },
                        // 3: Straddling circle -> 32-gon Sutherland-Hodgman custGeom.
                        ChartPrimitive::Circle {
                            center: p(160.0, 80.0),
                            radius: pt(15.0),
                            fill: Some(BLUE),
                            stroke: Some(solid_stroke(1.0)),
                        },
                        // Dropped: boundary-tangent outside circle.
                        ChartPrimitive::Circle {
                            center: p(30.0, 80.0),
                            radius: pt(10.0),
                            fill: Some(BLUE),
                            stroke: None,
                        },
                        // 4: Straddling polygon clipped via Sutherland-Hodgman.
                        ChartPrimitive::Polygon {
                            points: vec![p(30.0, 90.0), p(80.0, 90.0), p(55.0, 140.0)],
                            fill: Some(BLUE),
                            stroke: None,
                        },
                        // Dropped: boundary-tangent zero-area polygon sliver on x=40.
                        ChartPrimitive::Polygon {
                            points: vec![p(20.0, 60.0), p(40.0, 70.0), p(40.0, 90.0)],
                            fill: Some(BLUE),
                            stroke: None,
                        },
                        // 5: Inside cubic Bezier Path -> native curves preserved!
                        ChartPrimitive::Path {
                            commands: vec![
                                PathCommand::MoveTo(p(50.0, 50.0)),
                                PathCommand::CubicTo {
                                    ctrl1: p(65.0, 45.0),
                                    ctrl2: p(75.0, 45.0),
                                    to: p(90.0, 50.0),
                                },
                                PathCommand::CubicTo {
                                    ctrl1: p(100.0, 55.0),
                                    ctrl2: p(110.0, 65.0),
                                    to: p(120.0, 60.0),
                                },
                            ],
                            fill: None,
                            stroke: Some(solid_stroke(1.0)),
                        },
                        // 6: Straddling cubic Bezier stroked Path -> subdivided & clipped (`a:lnTo`).
                        ChartPrimitive::Path {
                            commands: vec![
                                PathCommand::MoveTo(p(20.0, 70.0)),
                                PathCommand::CubicTo {
                                    ctrl1: p(70.0, 10.0),
                                    ctrl2: p(130.0, 150.0),
                                    to: p(180.0, 70.0),
                                },
                            ],
                            fill: None,
                            stroke: Some(solid_stroke(1.0)),
                        },
                        // 7: Second straddling cubic Bezier arch stroked Path -> subdivided & clipped (`a:lnTo`).
                        ChartPrimitive::Path {
                            commands: vec![
                                PathCommand::MoveTo(p(20.0, 80.0)),
                                PathCommand::CubicTo {
                                    ctrl1: p(75.0, 20.0),
                                    ctrl2: p(125.0, 20.0),
                                    to: p(180.0, 80.0),
                                },
                            ],
                            fill: None,
                            stroke: Some(solid_stroke(1.0)),
                        },
                        // 8: Open stroked polyline exiting & re-entering twice -> 3 `<a:moveTo>` runs.
                        ChartPrimitive::Path {
                            commands: vec![
                                PathCommand::MoveTo(p(50.0, 50.0)),
                                PathCommand::LineTo(p(180.0, 50.0)),
                                PathCommand::LineTo(p(180.0, 70.0)),
                                PathCommand::LineTo(p(100.0, 70.0)),
                                PathCommand::LineTo(p(100.0, 20.0)),
                                PathCommand::LineTo(p(130.0, 20.0)),
                                PathCommand::LineTo(p(130.0, 90.0)),
                            ],
                            fill: None,
                            stroke: Some(solid_stroke(1.0)),
                        },
                        // 9: Hollow closed path straddling left & right -> 2 open runs, zero clip-edge chords.
                        ChartPrimitive::Path {
                            commands: vec![
                                PathCommand::MoveTo(p(20.0, 65.0)),
                                PathCommand::LineTo(p(180.0, 65.0)),
                                PathCommand::LineTo(p(180.0, 95.0)),
                                PathCommand::LineTo(p(20.0, 95.0)),
                                PathCommand::Close,
                            ],
                            fill: None,
                            stroke: Some(solid_stroke(1.0)),
                        },
                        // 10: Closed filled+stroked path straddling clip -> 1 clipped polygon shape.
                        ChartPrimitive::Path {
                            commands: vec![
                                PathCommand::MoveTo(p(140.0, 90.0)),
                                PathCommand::LineTo(p(190.0, 90.0)),
                                PathCommand::LineTo(p(190.0, 140.0)),
                                PathCommand::LineTo(p(140.0, 140.0)),
                                PathCommand::Close,
                            ],
                            fill: Some(BLUE),
                            stroke: Some(solid_stroke(1.0)),
                        },
                        // 11 & 12: Open filled+stroked path straddling clip -> fill-only polygon + open stroke-only polyline.
                        ChartPrimitive::Path {
                            commands: vec![
                                PathCommand::MoveTo(p(20.0, 100.0)),
                                PathCommand::LineTo(p(180.0, 100.0)),
                                PathCommand::LineTo(p(180.0, 130.0)),
                            ],
                            fill: Some(BLUE),
                            stroke: Some(solid_stroke(1.0)),
                        },
                        // 13: Text fully inside clip -> kept.
                        ChartPrimitive::Text(ChartText {
                            content: "Inside".to_owned(),
                            position: p(60.0, 80.0),
                            anchor: ChartTextAnchor::Start,
                            baseline: ChartTextBaseline::Alphabetic,
                            size: pt(9.0),
                            weight: 400,
                            italic: false,
                            tnum: false,
                            color: INK,
                            numeric: None,
                        }),
                        // 14: Straddling text with anchor outside clip.left (x=30 < 40) whose AABB overlaps clip -> kept.
                        ChartPrimitive::Text(ChartText {
                            content: "Straddling".to_owned(),
                            position: p(30.0, 95.0),
                            anchor: ChartTextAnchor::Start,
                            baseline: ChartTextBaseline::Alphabetic,
                            size: pt(9.0),
                            weight: 400,
                            italic: false,
                            tnum: false,
                            color: INK,
                            numeric: None,
                        }),
                        // Dropped: Boundary-tangent text touching clip.right (x=160, zero overlap area).
                        ChartPrimitive::Text(ChartText {
                            content: "Tangent".to_owned(),
                            position: p(160.0, 95.0),
                            anchor: ChartTextAnchor::Start,
                            baseline: ChartTextBaseline::Alphabetic,
                            size: pt(9.0),
                            weight: 400,
                            italic: false,
                            tnum: false,
                            color: INK,
                            numeric: None,
                        }),
                        // Dropped: Text strictly outside clip.
                        ChartPrimitive::Text(ChartText {
                            content: "Outside".to_owned(),
                            position: p(200.0, 80.0),
                            anchor: ChartTextAnchor::Start,
                            baseline: ChartTextBaseline::Alphabetic,
                            size: pt(9.0),
                            weight: 400,
                            italic: false,
                            tnum: false,
                            color: INK,
                            numeric: None,
                        }),
                        // Dropped: Nested disjoint ClipRect & zero-area ClipRect.
                        ChartPrimitive::ClipRect {
                            rect: Rect::new(pt(200.0), pt(40.0), pt(30.0), pt(30.0)).unwrap(),
                            children: vec![ChartPrimitive::Rect {
                                rect: Rect::new(pt(205.0), pt(45.0), pt(10.0), pt(10.0)).unwrap(),
                                radius: Pt::ZERO,
                                fill: Some(BLUE),
                                stroke: None,
                            }],
                        },
                        ChartPrimitive::ClipRect {
                            rect: Rect::new(pt(50.0), pt(50.0), Pt::ZERO, pt(20.0)).unwrap(),
                            children: vec![ChartPrimitive::Rect {
                                rect: Rect::new(pt(50.0), pt(50.0), pt(10.0), pt(10.0)).unwrap(),
                                radius: Pt::ZERO,
                                fill: Some(BLUE),
                                stroke: None,
                            }],
                        },
                    ],
                }],
            }],
        };

        layout.nodes_mut()[chart_idx].kind = LaidOutNodeKind::Chart(Box::new(scene));
        let font_map = validate_pptx_options(&PptxOptions::default()).unwrap();
        let bytes = emit_pptx(&bound, &layout, &fonts, &font_map).unwrap();
        let parsed = ParsedPptx::parse_and_validate(&bytes).unwrap();

        let grp = parsed.slide_groups(1).unwrap()[0];
        assert_all_children_inside_group(grp);
        let children = grp.group_children();
        assert_eq!(children.len(), 17);

        // Clip bounds in slide-space EMU: [40+40 .. 40+160] x [30+40 .. 30+120] = [80..200] x [70..150] pt.
        let clip_l = 80 * 12_700;
        let clip_t = 70 * 12_700;
        let clip_r = 200 * 12_700;
        let clip_b = 150 * 12_700;

        // Every emitted vector shape (0..15) must stay strictly inside [clip_l..clip_r] x [clip_t..clip_b].
        for (idx, child) in children[..15].iter().enumerate() {
            let (x, y, cx, cy) = child.sp_pr_xfrm().unwrap();
            assert!(
                x >= clip_l && y >= clip_t && x + cx <= clip_r && y + cy <= clip_b,
                "clipped child {idx} ({x}, {y}, {cx}, {cy}) escaped clip ({clip_l}..{clip_r}, {clip_t}..{clip_b})"
            );
        }

        // 0: Clipped roundRect is 40x20pt with adj=50000 (radius 15 clamped to 10/20 = 50%).
        assert_eq!(
            children[0].sp_pr_xfrm().unwrap(),
            (clip_l, clip_t, 40 * 12_700, 20 * 12_700)
        );
        assert_eq!(
            children[0].descendants_named("a:gd")[0].attr("fmla"),
            Some("val 50000")
        );
        // 1: Clipped diagonal line (20,140)->(180,20) intersects clip [40..160]x[40..120] at
        // t0=1/6 (46.6667, 120) and t1=5/6 (153.3333, 40); in slide-space (+40, +30):
        // x1=round((86+2/3)*12700)=1_100_667, x2=round((193+1/3)*12700)=2_455_333,
        // y_min=70*12700=889_000, y_max=150*12700=1_905_000; preserves flipV=true, flipH=false.
        assert_eq!(
            children[1].sp_pr_xfrm().unwrap(),
            (1_100_667, clip_t, 2_455_333 - 1_100_667, 80 * 12_700)
        );
        assert_eq!(children[1].sp_pr_xfrm_flips().unwrap(), (false, true));
        // 2: Inside circle stays native ellipse; 3 & 4: Straddling circle splits into borderless
        // fill custGeom + open stroke custGeom with zero `a:close` (no cut-edge stroke).
        assert_eq!(
            children[2]
                .child("p:spPr")
                .unwrap()
                .child("a:prstGeom")
                .unwrap()
                .attr("prst"),
            Some("ellipse")
        );
        assert!(
            children[3]
                .child("p:spPr")
                .unwrap()
                .child("a:custGeom")
                .is_some()
        );
        assert!(
            children[3]
                .child("p:spPr")
                .unwrap()
                .child("a:solidFill")
                .is_some()
        );
        assert!(
            children[3]
                .child("p:spPr")
                .unwrap()
                .child("a:ln")
                .unwrap()
                .child("a:noFill")
                .is_some()
        );
        assert!(
            children[4]
                .child("p:spPr")
                .unwrap()
                .child("a:noFill")
                .is_some()
        );
        assert!(
            children[4]
                .child("p:spPr")
                .unwrap()
                .child("a:ln")
                .unwrap()
                .attr("w")
                .is_some()
        );
        let p4 = children[4].descendants_named("a:path")[0];
        assert_eq!(p4.attr("fill"), Some("none"));
        assert_eq!(p4.children_named("a:close").len(), 0);
        // 6: Inside Bezier preserves native cubicBezTo.
        let p6 = children[6].descendants_named("a:path")[0];
        assert_eq!(p6.children_named("a:cubicBezTo").len(), 2);
        // 7: Straddling cubic Bezier flattened to `a:lnTo` (no cubicBezTo).
        let p7 = children[7].descendants_named("a:path")[0];
        assert_eq!(p7.children_named("a:cubicBezTo").len(), 0);
        assert!(!p7.children_named("a:lnTo").is_empty());
        // 8: Second straddling cubic Bezier arch flattened to `a:lnTo` (no cubicBezTo).
        let p8 = children[8].descendants_named("a:path")[0];
        assert_eq!(p8.attr("fill"), Some("none"));
        assert_eq!(p8.children_named("a:cubicBezTo").len(), 0);
        assert!(!p8.children_named("a:lnTo").is_empty());
        // 9: Open polyline exiting & re-entering twice -> 3 disconnected `a:moveTo` runs.
        let p9 = children[9].descendants_named("a:path")[0];
        assert_eq!(p9.attr("fill"), Some("none"));
        assert_eq!(p9.children_named("a:moveTo").len(), 3);
        // 10: Hollow closed path straddling left & right -> 2 horizontal runs, zero `a:close`.
        let p10 = children[10].descendants_named("a:path")[0];
        assert_eq!(p10.attr("fill"), Some("none"));
        assert_eq!(p10.children_named("a:moveTo").len(), 2);
        assert_eq!(p10.children_named("a:close").len(), 0);
        // 11 & 12: Closed filled+stroked path straddling clip splits into borderless fill polygon
        // (`a:close`, `a:solidFill`, `a:ln/a:noFill`) + open stroke polyline (`a:noFill`, 0 `a:close`).
        assert_eq!(
            children[11].descendants_named("a:path")[0]
                .children_named("a:close")
                .len(),
            1
        );
        assert!(
            children[11]
                .child("p:spPr")
                .unwrap()
                .child("a:solidFill")
                .is_some()
        );
        assert!(
            children[11]
                .child("p:spPr")
                .unwrap()
                .child("a:ln")
                .unwrap()
                .child("a:noFill")
                .is_some()
        );
        assert!(
            children[12]
                .child("p:spPr")
                .unwrap()
                .child("a:noFill")
                .is_some()
        );
        assert!(
            children[12]
                .child("p:spPr")
                .unwrap()
                .child("a:ln")
                .unwrap()
                .attr("w")
                .is_some()
        );
        let p12 = children[12].descendants_named("a:path")[0];
        assert_eq!(p12.attr("fill"), Some("none"));
        assert_eq!(p12.children_named("a:close").len(), 0);
        // 13 & 14: Open filled+stroked path split into fill-only polygon + stroke-only open polyline.
        assert!(
            children[13]
                .child("p:spPr")
                .unwrap()
                .child("a:solidFill")
                .is_some()
        );
        assert!(
            children[13]
                .child("p:spPr")
                .unwrap()
                .child("a:ln")
                .unwrap()
                .child("a:noFill")
                .is_some()
        );
        assert!(
            children[14]
                .child("p:spPr")
                .unwrap()
                .child("a:noFill")
                .is_some()
        );
        let p14 = children[14].descendants_named("a:path")[0];
        assert_eq!(p14.attr("fill"), Some("none"));
        assert_eq!(p14.children_named("a:close").len(), 0);
        assert_eq!(p14.children_named("a:moveTo").len(), 1);
        // 15 & 16: "Inside" and anchor-outside "Straddling" text survived; "Tangent" & "Outside" dropped.
        assert_eq!(children[15].text_content(), "Inside");
        assert_eq!(children[16].text_content(), "Straddling");
        let (straddle_x, _, straddle_cx, _) = children[16].sp_pr_xfrm().unwrap();
        assert!(
            straddle_x < clip_l && straddle_x + straddle_cx > clip_l,
            "straddling text ({straddle_x}..{}) must cross clip_l ({clip_l}) with anchor outside clip",
            straddle_x + straddle_cx
        );
        let all_texts: Vec<String> = children.iter().map(|c| c.text_content()).collect();
        assert!(!all_texts.iter().any(|t| t == "Tangent" || t == "Outside"));
    }

    #[test]
    fn scenario_3_chart_text_anchors_baselines_scripts_font_map_and_opacity() {
        use indexmap::IndexMap;

        use crate::charts::scene::{TextBoxMetrics, chart_text_aabb};
        use crate::compiler::emit::pptx::{emit_pptx, validate_pptx_options};
        use crate::compiler::layout::LaidOutNodeKind;
        use crate::pptx_inspector::ParsedPptx;
        use crate::test_support::font_fixtures::{
            build_format4_cmap, build_sfnt, build_synthetic_cjk_font, build_utf16_name_table,
            read_sfnt_tables, strip_variation_tables,
        };
        use crate::text::{FontMeasurer, TextMeasureStyle, TextShaper};

        let mut fonts = latin_fonts();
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

        let (bound, mut layout, chart_idx) =
            build_synthetic_chart_host(&fonts, Some(0.5), &["Test CJK", "Test Arabic"]);

        let anchors = [
            (ChartTextAnchor::Start, "l"),
            (ChartTextAnchor::Middle, "ctr"),
            (ChartTextAnchor::End, "r"),
        ];
        let baselines = [
            ChartTextBaseline::Alphabetic,
            ChartTextBaseline::CapCenter,
            ChartTextBaseline::Hanging,
        ];

        let mut primitives = Vec::new();
        // 0..9: All 3x3 anchor x baseline combinations, alternating weight/italic.
        for (a_idx, &(anchor, _)) in anchors.iter().enumerate() {
            for (b_idx, &baseline) in baselines.iter().enumerate() {
                let idx = a_idx * 3 + b_idx;
                primitives.push(ChartPrimitive::Text(ChartText {
                    content: format!("L{idx}"),
                    position: p(60.0 + (a_idx as f32) * 60.0, 30.0 + (b_idx as f32) * 30.0),
                    anchor,
                    baseline,
                    size: pt(9.0),
                    weight: if idx % 2 == 0 { 500 } else { 600 },
                    italic: idx % 3 == 1,
                    tnum: true,
                    color: INK,
                    numeric: None,
                }));
            }
        }
        // 9: CJK label.
        primitives.push(ChartPrimitive::Text(ChartText {
            content: "Q1 \u{4E2D}\u{6587}".to_owned(),
            position: p(80.0, 120.0),
            anchor: ChartTextAnchor::Start,
            baseline: ChartTextBaseline::Alphabetic,
            size: pt(10.0),
            weight: 400,
            italic: false,
            tnum: false,
            color: INK,
            numeric: None,
        }));
        // 10: Arabic RTL label.
        primitives.push(ChartPrimitive::Text(ChartText {
            content: "\u{0627}\u{0628}\u{062A}".to_owned(),
            position: p(180.0, 120.0),
            anchor: ChartTextAnchor::End,
            baseline: ChartTextBaseline::Alphabetic,
            size: pt(10.0),
            weight: 700,
            italic: false,
            tnum: false,
            color: INK,
            numeric: None,
        }));
        // 11: Filled + stroked rect with semi-transparent fill (`a=128`) under `opacity=0.5` -> alpha=25098.
        primitives.push(ChartPrimitive::Rect {
            rect: Rect::new(pt(20.0), pt(130.0), pt(40.0), pt(15.0)).unwrap(),
            radius: Pt::ZERO,
            fill: Some(Rgba {
                r: 37,
                g: 99,
                b: 235,
                a: 128,
            }),
            stroke: Some(solid_stroke(1.0)),
        });

        let families = vec![
            "Instrument Sans".to_owned(),
            "Test CJK".to_owned(),
            "Test Arabic".to_owned(),
        ];
        let scene = ChartScene {
            viewport: ChartViewport::new(pt(260.0), pt(160.0)).unwrap(),
            plot_box: Rect::new(pt(10.0), pt(10.0), pt(240.0), pt(140.0)).unwrap(),
            font_families: families.clone(),
            primitives,
            zero_baseline: None,
            compact_mode: ChartCompactMode::Regular,
            clip_state: ChartClipState::Unclipped,
            domains: None,
            category_ticks: None,
            legend: None,
            value_labels: None,
            segment_labels: None,
            end_labels: None,
            stacked_area: None,
            polar: None,
            sankey: None,
            treemap: None,
        };
        layout.nodes_mut()[chart_idx].kind = LaidOutNodeKind::Chart(Box::new(scene));

        let mut map = IndexMap::new();
        map.insert("Instrument Sans".to_owned(), "Calibri".to_owned());
        map.insert("Test CJK".to_owned(), "Microsoft YaHei".to_owned());
        map.insert("Test Arabic".to_owned(), "Tahoma".to_owned());
        let font_map = validate_pptx_options(&PptxOptions { font_map: map }).unwrap();

        let bytes = emit_pptx(&bound, &layout, &fonts, &font_map).unwrap();
        let parsed = ParsedPptx::parse_and_validate(&bytes).unwrap();
        let grp = parsed.slide_groups(1).unwrap()[0];
        assert_all_children_inside_group(grp);
        let children = grp.group_children();
        assert_eq!(children.len(), 12);

        // Verify exact `chart_text_aabb` coordinates, bodyPr, algn, bold/italic, omitted a:lnSpc,
        // explicit a:endParaRPr, and inherited opacity 0.5 -> alpha="50000" on all 9 anchor x baseline labels.
        let shaper = TextShaper::new(&fonts);
        let fam_refs: Vec<&str> = families.iter().map(String::as_str).collect();
        for (a_idx, &(anchor, expected_algn)) in anchors.iter().enumerate() {
            for (b_idx, &baseline) in baselines.iter().enumerate() {
                let idx = a_idx * 3 + b_idx;
                let shape = children[idx];
                let pos = p(60.0 + (a_idx as f32) * 60.0, 30.0 + (b_idx as f32) * 30.0);
                let measured = shaper.measure_text(
                    &format!("L{idx}"),
                    &TextMeasureStyle {
                        families: &fam_refs,
                        size: pt(9.0),
                        weight: if idx % 2 == 0 { 500 } else { 600 },
                        italic: idx % 3 == 1,
                        letter_spacing: Pt::ZERO,
                        tnum: true,
                    },
                );
                let expected_aabb = chart_text_aabb(
                    pos,
                    anchor,
                    baseline,
                    TextBoxMetrics::from_measured(&measured),
                )
                .unwrap();
                let exp_x = ((40.0 + f64::from(expected_aabb.x().get())) * 12_700.0).round() as i64;
                let exp_y = ((30.0 + f64::from(expected_aabb.y().get())) * 12_700.0).round() as i64;
                let exp_cx = (f64::from(expected_aabb.width().get()) * 12_700.0).round() as i64;
                let exp_cy = (f64::from(expected_aabb.height().get()) * 12_700.0).round() as i64;
                assert_eq!(shape.sp_pr_xfrm().unwrap(), (exp_x, exp_y, exp_cx, exp_cy));

                assert_eq!(
                    shape
                        .child("p:nvSpPr")
                        .unwrap()
                        .child("p:cNvSpPr")
                        .unwrap()
                        .attr("txBox"),
                    Some("1")
                );
                let tx_body = shape.child("p:txBody").unwrap();
                let bp = tx_body.child("a:bodyPr").unwrap();
                assert_eq!(bp.attr("wrap"), Some("none"));
                assert_eq!(bp.attr("lIns"), Some("0"));
                assert_eq!(bp.attr("tIns"), Some("0"));
                assert_eq!(bp.attr("rIns"), Some("0"));
                assert_eq!(bp.attr("bIns"), Some("0"));
                assert_eq!(bp.attr("anchor"), Some("ctr"));
                assert!(bp.child("a:noAutofit").is_some());

                let para = tx_body.child("a:p").unwrap();
                let ppr = para.child("a:pPr").unwrap();
                assert_eq!(ppr.attr("algn"), Some(expected_algn));
                assert!(ppr.child("a:lnSpc").is_none());

                let rpr = para.child("a:r").unwrap().child("a:rPr").unwrap();
                assert_eq!(rpr.attr("b"), Some(if idx % 2 == 0 { "0" } else { "1" }));
                assert_eq!(rpr.attr("i"), Some(if idx % 3 == 1 { "1" } else { "0" }));
                assert_eq!(
                    rpr.descendants_named("a:alpha")[0].attr("val"),
                    Some("50000")
                );
                assert_eq!(
                    rpr.child("a:latin").unwrap().attr("typeface"),
                    Some("Calibri")
                );
                assert!(para.child("a:endParaRPr").is_some());
            }
        }

        // CJK label resolves `<a:latin>` = Calibri and `<a:ea>` = Microsoft YaHei.
        let cjk_rpr = children[9].descendants_named("a:rPr")[0];
        assert_eq!(
            cjk_rpr.child("a:latin").unwrap().attr("typeface"),
            Some("Calibri")
        );
        assert_eq!(
            cjk_rpr.child("a:ea").unwrap().attr("typeface"),
            Some("Microsoft YaHei")
        );

        // Arabic RTL label emits `rtl="1"` and `<a:cs>` = Tahoma.
        let rtl_ppr = children[10].descendants_named("a:pPr")[0];
        assert_eq!(rtl_ppr.attr("rtl"), Some("1"));
        assert_eq!(rtl_ppr.attr("algn"), Some("r"));
        let rtl_rpr = children[10].descendants_named("a:rPr")[0];
        assert_eq!(
            rtl_rpr.child("a:cs").unwrap().attr("typeface"),
            Some("Tahoma")
        );
        assert_eq!(rtl_rpr.attr("b"), Some("1"));

        // Rect fill alpha = (128/255)*0.5 = 25098, stroke alpha = 50000.
        let rect_sp_pr = children[11].child("p:spPr").unwrap();
        assert_eq!(
            rect_sp_pr
                .child("a:solidFill")
                .unwrap()
                .descendants_named("a:alpha")[0]
                .attr("val"),
            Some("25098")
        );
        assert_eq!(
            rect_sp_pr
                .child("a:ln")
                .unwrap()
                .descendants_named("a:alpha")[0]
                .attr("val"),
            Some("50000")
        );
    }

    #[test]
    fn lower_clip_rect_preserves_f32_rounded_right_and_bottom_boundary_lines() {
        use crate::compiler::emit::pptx::{emit_pptx, validate_pptx_options};
        use crate::compiler::layout::LaidOutNodeKind;
        use crate::pptx_inspector::ParsedPptx;

        let fonts = latin_fonts();
        let font_map = validate_pptx_options(&PptxOptions::default()).unwrap();

        // Rounding-UP f32 sum: f64::from(x + w) > f64::from(x) + f64::from(w).
        let x_up = 32.0_f32 + 2.0_f32.powi(-16) + 2.0_f32.powi(-18);
        let w_up = 256.0_f32;
        assert!(f64::from(x_up + w_up) > f64::from(x_up) + f64::from(w_up));

        // Rounding-DOWN f32 sum: f64::from(x + w) < f64::from(x) + f64::from(w).
        let x_dn = 32.0_f32 + 2.0_f32.powi(-17);
        let w_dn = 256.0_f32;
        assert!(f64::from(x_dn + w_dn) < f64::from(x_dn) + f64::from(w_dn));

        let vert_color = Rgba {
            r: 0xE1,
            g: 0x1D,
            b: 0x48,
            a: 255,
        };
        let horiz_color = Rgba {
            r: 0x0D,
            g: 0x94,
            b: 0x88,
            a: 255,
        };
        let outside_color = Rgba {
            r: 0x7C,
            g: 0x3A,
            b: 0xED,
            a: 255,
        };

        for (label, origin_f32, span_f32) in
            [("rounding-up", x_up, w_up), ("rounding-down", x_dn, w_dn)]
        {
            let (bound, mut layout, chart_idx) = build_synthetic_chart_host(&fonts, None, &[]);
            let clip_rect =
                Rect::new(pt(origin_f32), pt(origin_f32), pt(span_f32), pt(span_f32)).unwrap();
            let right_pt = clip_rect.right().unwrap();
            let bottom_pt = clip_rect.bottom().unwrap();
            let outside_x = pt(right_pt.get() + 1.0);
            let scene = ChartScene {
                viewport: ChartViewport::new(pt(340.0), pt(340.0)).unwrap(),
                plot_box: clip_rect,
                font_families: vec!["Instrument Sans".to_owned()],
                zero_baseline: None,
                compact_mode: ChartCompactMode::Regular,
                clip_state: ChartClipState::Unclipped,
                domains: None,
                category_ticks: None,
                legend: None,
                value_labels: None,
                segment_labels: None,
                end_labels: None,
                stacked_area: None,
                polar: None,
                sankey: None,
                treemap: None,
                primitives: vec![ChartPrimitive::ClipRect {
                    rect: clip_rect,
                    children: vec![
                        // Outer-right vertical line at Rect::right().
                        ChartPrimitive::Line {
                            start: Point {
                                x: right_pt,
                                y: clip_rect.y(),
                            },
                            end: Point {
                                x: right_pt,
                                y: bottom_pt,
                            },
                            stroke: ChartStroke {
                                color: vert_color,
                                width: pt(1.0),
                                style: StrokeStyle::Dashed,
                            },
                        },
                        // Outer-bottom horizontal line at Rect::bottom().
                        ChartPrimitive::Line {
                            start: Point {
                                x: clip_rect.x(),
                                y: bottom_pt,
                            },
                            end: Point {
                                x: right_pt,
                                y: bottom_pt,
                            },
                            stroke: ChartStroke {
                                color: horiz_color,
                                width: pt(1.0),
                                style: StrokeStyle::Dotted,
                            },
                        },
                        // Strictly outside right edge: must still be clipped out.
                        ChartPrimitive::Line {
                            start: Point {
                                x: outside_x,
                                y: clip_rect.y(),
                            },
                            end: Point {
                                x: outside_x,
                                y: bottom_pt,
                            },
                            stroke: ChartStroke {
                                color: outside_color,
                                width: pt(1.0),
                                style: StrokeStyle::Solid,
                            },
                        },
                    ],
                }],
            };
            layout.nodes_mut()[chart_idx].kind = LaidOutNodeKind::Chart(Box::new(scene));

            let bytes = emit_pptx(&bound, &layout, &fonts, &font_map).unwrap();
            let parsed = ParsedPptx::parse_and_validate(&bytes).unwrap();
            let grp = parsed.slide_groups(1).unwrap()[0];
            let cxns = grp.descendants_named("p:cxnSp");
            assert_eq!(
                cxns.len(),
                2,
                "{label}: expected both right and bottom boundary lines to survive ClipRect (and strictly outside line dropped), got {} connectors",
                cxns.len()
            );
            let colors: Vec<&str> = cxns
                .iter()
                .filter_map(|c| {
                    c.descendants_named("a:srgbClr")
                        .first()
                        .and_then(|n| n.attr("val"))
                })
                .collect();
            assert_eq!(colors, vec!["E11D48", "0D9488"], "{label}");
        }
    }

    #[test]
    fn clipped_closed_chart_primitives_split_fill_and_open_stroke_without_cut_edge_strokes() {
        use crate::compile;
        use crate::compiler::emit::pptx::{emit_pptx, validate_pptx_options};
        use crate::compiler::layout::LaidOutNodeKind;
        use crate::images::ImageAssets;
        use crate::pptx_inspector::{ParsedPptx, XmlElement};
        use serde_json::json;

        let fonts = latin_fonts();
        let font_map = validate_pptx_options(&PptxOptions::default()).unwrap();

        let emit_scene_shapes = |primitives: Vec<ChartPrimitive>| -> Vec<u8> {
            let (bound, mut layout, chart_idx) = build_synthetic_chart_host(&fonts, None, &[]);
            let scene = ChartScene {
                viewport: ChartViewport::new(pt(240.0), pt(160.0)).unwrap(),
                plot_box: Rect::new(pt(40.0), pt(40.0), pt(120.0), pt(80.0)).unwrap(),
                font_families: vec!["Instrument Sans".to_owned()],
                zero_baseline: None,
                compact_mode: ChartCompactMode::Regular,
                clip_state: ChartClipState::Clipped,
                domains: None,
                category_ticks: None,
                legend: None,
                value_labels: None,
                segment_labels: None,
                end_labels: None,
                stacked_area: None,
                polar: None,
                sankey: None,
                treemap: None,
                primitives,
            };
            layout.nodes_mut()[chart_idx].kind = LaidOutNodeKind::Chart(Box::new(scene));
            emit_pptx(&bound, &layout, &fonts, &font_map).unwrap()
        };

        let clip = Rect::new(pt(40.0), pt(40.0), pt(120.0), pt(80.0)).unwrap();
        let clip_l = 80 * 12_700; // origin (40, 30) + clip [40..160, 40..120]
        let clip_t = 70 * 12_700;
        let clip_r = 200 * 12_700;
        let clip_b = 150 * 12_700;

        let assert_borderless_fill = |sh: &XmlElement, label: &str| {
            let sp = sh.child("p:spPr").unwrap();
            assert!(
                sp.child("a:solidFill").is_some(),
                "{label}: fill shape must have a:solidFill"
            );
            assert!(
                sp.child("a:ln").unwrap().child("a:noFill").is_some(),
                "{label}: fill shape must have borderless <a:ln><a:noFill/></a:ln>"
            );
        };

        let assert_open_stroke_no_cut_chord =
            |sh: &XmlElement, cut_axis_is_x: bool, cut_emu: i64, label: &str| {
                let sp = sh.child("p:spPr").unwrap();
                assert!(
                    sp.child("a:noFill").is_some(),
                    "{label}: stroke shape must have a:noFill"
                );
                assert!(
                    sp.child("a:ln").unwrap().attr("w").is_some(),
                    "{label}: stroke shape must have a:ln w=..."
                );
                let path = sh.descendants_named("a:path")[0];
                assert_eq!(path.attr("fill"), Some("none"), "{label}: fill=none");
                assert_eq!(
                    path.children_named("a:close").len(),
                    0,
                    "{label}: stroke shape must have zero <a:close/>"
                );
                let (ox, oy, _, _) = sh.sp_pr_xfrm().unwrap();
                let mut cur: Option<(i64, i64)> = None;
                for cmd in path.child_elements() {
                    match cmd.name.as_str() {
                        "a:moveTo" => {
                            let pt_el = cmd.child("a:pt").unwrap();
                            let x = ox + pt_el.attr("x").unwrap().parse::<i64>().unwrap();
                            let y = oy + pt_el.attr("y").unwrap().parse::<i64>().unwrap();
                            cur = Some((x, y));
                        }
                        "a:lnTo" => {
                            let pt_el = cmd.child("a:pt").unwrap();
                            let nx = ox + pt_el.attr("x").unwrap().parse::<i64>().unwrap();
                            let ny = oy + pt_el.attr("y").unwrap().parse::<i64>().unwrap();
                            if let Some((px, py)) = cur {
                                let on_cut = if cut_axis_is_x {
                                    (px - cut_emu).abs() <= 2 && (nx - cut_emu).abs() <= 2
                                } else {
                                    (py - cut_emu).abs() <= 2 && (ny - cut_emu).abs() <= 2
                                };
                                assert!(
                                    !on_cut,
                                    "{label}: stroke shape drew a phantom cut-edge chord ({px},{py})->({nx},{ny}) on cut={cut_emu}"
                                );
                            }
                            cur = Some((nx, ny));
                        }
                        _ => {}
                    }
                }
            };

        // 1. Unclipped Rect, Circle, Polygon, closed Path with fill+stroke stay single shapes.
        {
            let bytes = emit_scene_shapes(vec![ChartPrimitive::ClipRect {
                rect: clip,
                children: vec![
                    ChartPrimitive::Rect {
                        rect: Rect::new(pt(50.0), pt(50.0), pt(20.0), pt(20.0)).unwrap(),
                        radius: pt(4.0),
                        fill: Some(BLUE),
                        stroke: Some(solid_stroke(1.0)),
                    },
                    ChartPrimitive::Circle {
                        center: p(90.0, 80.0),
                        radius: pt(10.0),
                        fill: Some(BLUE),
                        stroke: Some(solid_stroke(1.0)),
                    },
                    ChartPrimitive::Polygon {
                        points: vec![p(110.0, 60.0), p(130.0, 60.0), p(120.0, 80.0)],
                        fill: Some(BLUE),
                        stroke: Some(solid_stroke(1.0)),
                    },
                    ChartPrimitive::Path {
                        commands: vec![
                            PathCommand::MoveTo(p(135.0, 60.0)),
                            PathCommand::LineTo(p(150.0, 60.0)),
                            PathCommand::LineTo(p(150.0, 80.0)),
                            PathCommand::Close,
                        ],
                        fill: Some(BLUE),
                        stroke: Some(solid_stroke(1.0)),
                    },
                ],
            }]);
            let parsed = ParsedPptx::parse_and_validate(&bytes).unwrap();
            let ch = parsed.slide_groups(1).unwrap()[0].group_children();
            assert_eq!(ch.len(), 4, "unclipped primitives must stay 1 shape each");
            assert_eq!(
                ch[0].descendants_named("a:prstGeom")[0].attr("prst"),
                Some("roundRect")
            );
            assert_eq!(
                ch[1].descendants_named("a:prstGeom")[0].attr("prst"),
                Some("ellipse")
            );
            assert_eq!(ch[2].descendants_named("a:close").len(), 1);
            assert_eq!(ch[3].descendants_named("a:close").len(), 1);
        }

        // 2. Clipped sharp & rounded Rect, Circle, Polygon, closed Path (filled+stroked & stroke-only).
        {
            let bytes = emit_scene_shapes(vec![ChartPrimitive::ClipRect {
                rect: clip,
                children: vec![
                    // 0..1: Clipped sharp filled+stroked Rect straddling left clip edge x=40.
                    ChartPrimitive::Rect {
                        rect: Rect::new(pt(20.0), pt(50.0), pt(40.0), pt(30.0)).unwrap(),
                        radius: Pt::ZERO,
                        fill: Some(BLUE),
                        stroke: Some(solid_stroke(1.5)),
                    },
                    // 2: Clipped sharp stroke-only Rect straddling left clip edge x=40.
                    ChartPrimitive::Rect {
                        rect: Rect::new(pt(20.0), pt(50.0), pt(40.0), pt(30.0)).unwrap(),
                        radius: Pt::ZERO,
                        fill: None,
                        stroke: Some(solid_stroke(1.5)),
                    },
                    // 3..4: Clipped rounded filled+stroked Rect (radius=10 on 40x30) straddling right clip edge x=160.
                    ChartPrimitive::Rect {
                        rect: Rect::new(pt(140.0), pt(50.0), pt(40.0), pt(30.0)).unwrap(),
                        radius: pt(10.0),
                        fill: Some(BLUE),
                        stroke: Some(solid_stroke(1.5)),
                    },
                    // 5..6: Clipped Circle straddling right clip edge x=160.
                    ChartPrimitive::Circle {
                        center: p(160.0, 80.0),
                        radius: pt(15.0),
                        fill: Some(BLUE),
                        stroke: Some(solid_stroke(1.5)),
                    },
                    // 7..8: Clipped Polygon straddling bottom clip edge y=120.
                    ChartPrimitive::Polygon {
                        points: vec![p(70.0, 100.0), p(110.0, 100.0), p(90.0, 140.0)],
                        fill: Some(BLUE),
                        stroke: Some(solid_stroke(1.5)),
                    },
                    // 9: Clipped stroke-only Polygon straddling bottom clip edge y=120.
                    ChartPrimitive::Polygon {
                        points: vec![p(70.0, 100.0), p(110.0, 100.0), p(90.0, 140.0)],
                        fill: None,
                        stroke: Some(solid_stroke(1.5)),
                    },
                    // 10..11: Clipped closed Path straddling top clip edge y=40.
                    ChartPrimitive::Path {
                        commands: vec![
                            PathCommand::MoveTo(p(70.0, 20.0)),
                            PathCommand::LineTo(p(110.0, 20.0)),
                            PathCommand::LineTo(p(110.0, 60.0)),
                            PathCommand::LineTo(p(70.0, 60.0)),
                            PathCommand::Close,
                        ],
                        fill: Some(BLUE),
                        stroke: Some(solid_stroke(1.5)),
                    },
                ],
            }]);
            let parsed = ParsedPptx::parse_and_validate(&bytes).unwrap();
            let ch = parsed.slide_groups(1).unwrap()[0].group_children();
            assert_eq!(ch.len(), 12);

            // Sharp rect fill is native `rect`, stroke is open custGeom with no chord on clip_l.
            assert_borderless_fill(ch[0], "sharp rect fill");
            assert_eq!(
                ch[0].descendants_named("a:prstGeom")[0].attr("prst"),
                Some("rect")
            );
            assert_open_stroke_no_cut_chord(ch[1], true, clip_l, "sharp rect stroke");
            assert_open_stroke_no_cut_chord(ch[2], true, clip_l, "sharp rect stroke-only");

            // Rounded rect splits into borderless custGeom fill + open stroke with no chord on clip_r.
            assert_borderless_fill(ch[3], "rounded rect fill");
            assert_open_stroke_no_cut_chord(ch[4], true, clip_r, "rounded rect stroke");

            // Circle splits into borderless custGeom fill + open stroke with no chord on clip_r.
            assert_borderless_fill(ch[5], "circle fill");
            assert_open_stroke_no_cut_chord(ch[6], true, clip_r, "circle stroke");

            // Polygon filled+stroked and stroke-only omit bottom clip_b cut chord.
            assert_borderless_fill(ch[7], "polygon fill");
            assert_open_stroke_no_cut_chord(ch[8], false, clip_b, "polygon stroke");
            assert_open_stroke_no_cut_chord(ch[9], false, clip_b, "polygon stroke-only");

            // Closed path omits top clip_t cut chord.
            assert_borderless_fill(ch[10], "closed path fill");
            assert_open_stroke_no_cut_chord(ch[11], false, clip_t, "closed path stroke");
        }

        // 3. Cubic Bezier closed Path whose control points exit ClipRect while curve stays inside
        //    emits a SINGLE flattened closed shape strictly inside ClipRect.
        {
            let bytes = emit_scene_shapes(vec![ChartPrimitive::ClipRect {
                rect: clip,
                children: vec![ChartPrimitive::Path {
                    commands: vec![
                        PathCommand::MoveTo(p(70.0, 55.0)),
                        // Control points at y=35 (< clip.top=40), curve apex at y = 55 - 0.75*20 = 40 -> use 36 so curve min y = 40.75 > 40!
                        PathCommand::CubicTo {
                            ctrl1: p(85.0, 36.0),
                            ctrl2: p(115.0, 36.0),
                            to: p(130.0, 55.0),
                        },
                        PathCommand::LineTo(p(130.0, 100.0)),
                        PathCommand::LineTo(p(70.0, 100.0)),
                        PathCommand::Close,
                    ],
                    fill: Some(BLUE),
                    stroke: Some(solid_stroke(1.5)),
                }],
            }]);
            let parsed = ParsedPptx::parse_and_validate(&bytes).unwrap();
            let ch = parsed.slide_groups(1).unwrap()[0].group_children();
            assert_eq!(
                ch.len(),
                1,
                "control-point-straddling curve staying inside clip must emit 1 flattened closed shape"
            );
            let (x, y, cx, cy) = ch[0].sp_pr_xfrm().unwrap();
            assert!(
                x >= clip_l && y >= clip_t && x + cx <= clip_r && y + cy <= clip_b,
                "flattened curve xfrm ({x},{y},{cx},{cy}) must stay inside clip ({clip_l}..{clip_r}, {clip_t}..{clip_b})"
            );
            let path = ch[0].descendants_named("a:path")[0];
            assert_eq!(path.children_named("a:cubicBezTo").len(), 0);
            assert_eq!(path.children_named("a:close").len(), 1);
            assert!(
                ch[0]
                    .child("p:spPr")
                    .unwrap()
                    .child("a:solidFill")
                    .is_some()
            );
            assert!(
                ch[0]
                    .child("p:spPr")
                    .unwrap()
                    .child("a:ln")
                    .unwrap()
                    .attr("w")
                    .is_some()
            );
        }

        // 4. Primitives completely surrounding ClipRect emit ONLY borderless fill (or 0 shapes for stroke-only).
        {
            let bytes = emit_scene_shapes(vec![ChartPrimitive::ClipRect {
                rect: clip,
                children: vec![
                    ChartPrimitive::Rect {
                        rect: Rect::new(pt(10.0), pt(10.0), pt(200.0), pt(140.0)).unwrap(),
                        radius: Pt::ZERO,
                        fill: Some(BLUE),
                        stroke: Some(solid_stroke(2.0)),
                    },
                    ChartPrimitive::Rect {
                        rect: Rect::new(pt(10.0), pt(10.0), pt(200.0), pt(140.0)).unwrap(),
                        radius: Pt::ZERO,
                        fill: None,
                        stroke: Some(solid_stroke(2.0)),
                    },
                    ChartPrimitive::Circle {
                        center: p(100.0, 80.0),
                        radius: pt(120.0),
                        fill: Some(BLUE),
                        stroke: Some(solid_stroke(2.0)),
                    },
                    ChartPrimitive::Circle {
                        center: p(100.0, 80.0),
                        radius: pt(120.0),
                        fill: None,
                        stroke: Some(solid_stroke(2.0)),
                    },
                    ChartPrimitive::Polygon {
                        points: vec![p(0.0, 0.0), p(240.0, 0.0), p(240.0, 160.0), p(0.0, 160.0)],
                        fill: None,
                        stroke: Some(solid_stroke(2.0)),
                    },
                ],
            }]);
            let parsed = ParsedPptx::parse_and_validate(&bytes).unwrap();
            let ch = parsed.slide_groups(1).unwrap()[0].group_children();
            assert_eq!(
                ch.len(),
                2,
                "surrounding primitives must emit only the 2 borderless fill shapes and zero stroke shapes"
            );
            assert_borderless_fill(ch[0], "surrounding rect fill");
            assert_borderless_fill(ch[1], "surrounding circle fill");
        }

        // 5. Real compiled `bubble` chart with point at `x = 0` straddling `plot_box.left`:
        //    emits borderless clipped bubble fill + open clipped halo stroke with zero cut-edge chord.
        {
            let doc_spec = json!({
                "defaultPageSize": { "width": 400.0, "height": 260.0 },
                "themes": {
                    "light": {
                        "colors": { "bg": "#ffffff", "ink": "#111827" },
                        "fonts": { "sans": ["Instrument Sans"] },
                        "textStyles": {
                            "body": { "fontRole": "sans", "size": 10.0, "weight": 400, "leading": 14.0, "color": "ink" }
                        },
                        "tableStyles": {},
                        "chart": {
                            "fontRole": "sans",
                            "series": ["#2563eb"],
                            "actualColor": "#2563eb",
                            "forecastColor": "#93c5fd",
                            "positiveColor": "#16a34a",
                            "negativeColor": "#dc2626",
                            "mutedBarColor": "#94a3b8",
                            "axisColor": "#111827",
                            "gridColor": "#d1d5db",
                            "labelColor": "#111827",
                            "mutedLabelColor": "#6b7280",
                            "forecastZoneFill": "#f3f4f6",
                            "legendCardFill": "#ffffff",
                            "legendCardBorder": "#111827",
                            "calloutFill": "#fffbeb",
                            "referenceLineColor": "#dc2626",
                            "markerHaloColor": "#ff00ff",
                            "compactThresholds": { "narrowWidth": 150.0, "shortHeight": 90.0 },
                            "minPlotSize": { "width": 50.0, "height": 30.0 },
                            "typography": {
                                "regular": { "tickSize": 8.0, "axisLabelSize": 8.5, "valueSize": 8.0, "legendSize": 8.0 },
                                "compact": { "tickSize": 7.0, "axisLabelSize": 7.5, "valueSize": 7.0, "legendSize": 7.0 }
                            }
                        }
                    }
                },
                "defaultTheme": "light",
                "pages": [{
                    "type": "page",
                    "root": {
                        "type": "box",
                        "width": 400.0,
                        "height": 260.0,
                        "child": {
                            "type": "chart",
                            "spec": {
                                "type": "bubble",
                                "series": [{
                                    "name": "S",
                                    "color": "#2563eb",
                                    "points": [
                                        { "x": 0.0, "y": 50.0, "size": 100.0 },
                                        { "x": 50.0, "y": 50.0, "size": 100.0 }
                                    ]
                                }],
                                "xLim": [0.0, 100.0],
                                "yLim": [0.0, 100.0],
                                "legendLoc": "none",
                                "sizeLegendLoc": "none"
                            }
                        }
                    }
                }]
            });
            let compiled = compile(&doc_spec.to_string(), &fonts, &ImageAssets::new()).unwrap();
            assert!(!compiled.has_errors());
            let pptx_bytes = compiled.emit_pptx(&PptxOptions::default()).unwrap();
            let parsed = ParsedPptx::parse_and_validate(&pptx_bytes).unwrap();
            let grp = parsed.slide_groups(1).unwrap()[0];
            let children = grp.group_children();
            // Find the clipped bubble fill (`#2563EB` custGeom with `a:solidFill` + borderless
            // `a:ln/a:noFill`) and its open stroke (`#2563EB` custGeom with `a:noFill`, `fill="none"`,
            // and `0` `a:close`).
            let bubble_cust_shapes: Vec<&&XmlElement> = children
                .iter()
                .filter(|sh| {
                    sh.child("p:spPr")
                        .is_some_and(|sp| sp.child("a:custGeom").is_some())
                        && sh
                            .descendants_named("a:srgbClr")
                            .iter()
                            .any(|c| c.attr("val") == Some("2563EB"))
                })
                .collect();
            let clipped_fills: Vec<&&XmlElement> = bubble_cust_shapes
                .iter()
                .copied()
                .filter(|sh| {
                    sh.child("p:spPr")
                        .is_some_and(|sp| sp.child("a:solidFill").is_some())
                })
                .collect();
            assert_eq!(
                clipped_fills.len(),
                1,
                "expected 1 clipped bubble custGeom fill for x=0 point"
            );
            assert_borderless_fill(clipped_fills[0], "bubble x=0 clipped fill");

            let clipped_strokes: Vec<&&XmlElement> = bubble_cust_shapes
                .iter()
                .copied()
                .filter(|sh| {
                    sh.child("p:spPr")
                        .is_some_and(|sp| sp.child("a:noFill").is_some())
                })
                .collect();
            assert_eq!(
                clipped_strokes.len(),
                1,
                "expected 1 clipped bubble open stroke for x=0 point"
            );
            let (fill_x, _, _, _) = clipped_fills[0].sp_pr_xfrm().unwrap();
            assert_open_stroke_no_cut_chord(
                clipped_strokes[0],
                true,
                fill_x,
                "bubble x=0 clipped stroke",
            );
        }
    }
}
