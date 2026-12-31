//! Pass 4 `ChartScene -> krilla` vector and text PDF renderer.

use krilla::geom::{Path, PathBuilder, Rect as KrillaRect, Transform};
use krilla::paint::{FillRule, Stroke};
use krilla::surface::Surface;
use krilla::text::KrillaGlyph;

use crate::charts::{
    ChartPrimitive, ChartScene, ChartStroke, ChartText, ChartTextAnchor, PathCommand,
    resolve_baseline_y,
};
use crate::compiler::bind::BoundStrokeSide;
use crate::compiler::emit::pdf::{
    GlyphRunDrawArgs, VariableFontCache, circle_path, draw_shaped_glyph_run, make_stroke,
    offset_ltrb_rect, rounded_rect_path, solid_fill, union_page_bbox,
};
use crate::error::F10Error;
use crate::fonts::FontSet;
use crate::geometry::{Point, Pt, Rect};
use crate::id::NodeId;
use crate::spec::{Rgba, TextAlign};
use crate::text::{
    FontMeasurer, ParagraphSpec, ShapingRun, ShapingRunStyle, TextMeasureStyle, TextShaper,
    TextWidthConstraint,
};

pub(super) struct ChartDrawContext<'f, 'a, 's> {
    pub surface: &'a mut Surface<'s>,
    pub fonts: &'f FontSet,
    pub shaper: &'a TextShaper<'f>,
    pub variable_fonts: &'a mut VariableFontCache,
    pub page_bbox: &'a mut KrillaRect,
    pub page_flip: Transform,
    pub offset_x: f32,
    pub offset_y: f32,
}

#[derive(Clone, Copy)]
struct ChartOrigin {
    node_id: NodeId,
    ox: f64,
    oy: f64,
}

enum VectorClipCheck {
    Visible(KrillaRect),
    OutsideClip,
}

struct ChartPaintState<'f, 'a, 's> {
    surface: &'a mut Surface<'s>,
    fonts: &'f FontSet,
    shaper: &'a TextShaper<'f>,
    variable_fonts: &'a mut VariableFontCache,
    page_bbox: &'a mut KrillaRect,
    active_clip: Option<KrillaRect>,
    page_flip: Transform,
    offset_x: f32,
    offset_y: f32,
}

/// Paints a laid-out `ChartScene` translated to page-local `(origin_x, origin_y)`.
pub(super) fn paint_chart_scene(
    ctx: &mut ChartDrawContext<'_, '_, '_>,
    node_id: NodeId,
    origin_x: f32,
    origin_y: f32,
    scene: &ChartScene,
) -> Result<(), F10Error> {
    if !origin_x.is_finite() || !origin_y.is_finite() {
        return Err(F10Error::PdfEmitFailed {
            reason: format!("non-finite chart origin ({origin_x}, {origin_y}) for node {node_id}"),
        });
    }
    if !scene.viewport.width().get().is_finite() || !scene.viewport.height().get().is_finite() {
        return Err(F10Error::PdfEmitFailed {
            reason: format!("non-finite chart viewport for node {node_id}"),
        });
    }
    if scene.primitives.is_empty() {
        return Ok(());
    }

    let origin = ChartOrigin {
        node_id,
        ox: f64::from(origin_x),
        oy: f64::from(origin_y),
    };
    let families: Vec<&str> = scene.font_families.iter().map(String::as_str).collect();
    let mut glyph_buf = Vec::new();
    let mut state = ChartPaintState {
        surface: ctx.surface,
        fonts: ctx.fonts,
        shaper: ctx.shaper,
        variable_fonts: ctx.variable_fonts,
        page_bbox: ctx.page_bbox,
        active_clip: None,
        page_flip: ctx.page_flip,
        offset_x: ctx.offset_x,
        offset_y: ctx.offset_y,
    };

    paint_primitives(
        &mut state,
        origin,
        &families,
        &scene.primitives,
        &mut glyph_buf,
    )
}

fn paint_primitives(
    ctx: &mut ChartPaintState<'_, '_, '_>,
    origin: ChartOrigin,
    families: &[&str],
    primitives: &[ChartPrimitive],
    glyph_buf: &mut Vec<KrillaGlyph>,
) -> Result<(), F10Error> {
    for primitive in primitives {
        match primitive {
            ChartPrimitive::Rect {
                rect,
                radius,
                fill,
                stroke,
            } => {
                paint_chart_rect(ctx, origin, *rect, *radius, *fill, *stroke)?;
            }
            ChartPrimitive::Line { start, end, stroke } => {
                paint_chart_line(ctx, origin, *start, *end, *stroke)?;
            }
            ChartPrimitive::Path {
                commands,
                fill,
                stroke,
            } => {
                paint_chart_path(ctx, origin, commands, *fill, *stroke)?;
            }
            ChartPrimitive::Polygon {
                points,
                fill,
                stroke,
            } => {
                paint_chart_polygon(ctx, origin, points, *fill, *stroke)?;
            }
            ChartPrimitive::Circle {
                center,
                radius,
                fill,
                stroke,
            } => {
                paint_chart_circle(ctx, origin, *center, *radius, *fill, *stroke)?;
            }
            ChartPrimitive::ClipRect { rect, children } => {
                paint_chart_clip_rect(ctx, origin, *rect, families, children, glyph_buf)?;
            }
            ChartPrimitive::Text(chart_text) => {
                paint_chart_text(ctx, origin, families, chart_text, glyph_buf)?;
            }
            ChartPrimitive::Tagged { tag: _, children } => {
                paint_primitives(ctx, origin, families, children, glyph_buf)?;
            }
        }
    }
    Ok(())
}

fn paint_chart_rect(
    ctx: &mut ChartPaintState<'_, '_, '_>,
    origin: ChartOrigin,
    rect: Rect,
    radius: Pt,
    fill: Option<Rgba>,
    stroke: Option<ChartStroke>,
) -> Result<(), F10Error> {
    let x = (origin.ox + f64::from(rect.x().get())) as f32;
    let y = (origin.oy + f64::from(rect.y().get())) as f32;
    let w = rect.width().get();
    let h = rect.height().get();
    let r = radius.get();
    if !x.is_finite() || !y.is_finite() || !w.is_finite() || !h.is_finite() || !r.is_finite() {
        return Err(F10Error::PdfEmitFailed {
            reason: format!(
                "chart rect ({x}, {y}, {w} x {h}) for node {} overflows PDF coordinate space",
                origin.node_id
            ),
        });
    }
    if w <= 0.0 || h <= 0.0 || (fill.is_none() && stroke.is_none()) {
        return Ok(());
    }

    let krilla_stroke = make_optional_chart_stroke(stroke)?;
    let pad = stroke.map_or(0.0, |s| f64::from(s.width.get()) * 0.5);
    let label = format!("chart rect (node {})", origin.node_id);
    let VectorClipCheck::Visible(bbox_rect) = check_vector_ltrb(
        ctx,
        [
            f64::from(x) - pad,
            f64::from(y) - pad,
            f64::from(x) + f64::from(w) + pad,
            f64::from(y) + f64::from(h) + pad,
        ],
        &label,
    )?
    else {
        return Ok(());
    };

    let Some(path) = rounded_rect_path(x, y, w, h, r) else {
        return Err(F10Error::PdfEmitFailed {
            reason: format!(
                "failed to build chart rect path ({x}, {y}, {w} x {h}) for node {}",
                origin.node_id
            ),
        });
    };
    commit_page_bbox(ctx, bbox_rect, &label)?;
    draw_filled_and_stroked_path(ctx.surface, &path, fill, krilla_stroke);
    Ok(())
}

fn paint_chart_line(
    ctx: &mut ChartPaintState<'_, '_, '_>,
    origin: ChartOrigin,
    start: Point,
    end: Point,
    stroke: ChartStroke,
) -> Result<(), F10Error> {
    let label = format!("chart line (node {})", origin.node_id);
    let (x1, y1) = translate_point(origin, start, &label)?;
    let (x2, y2) = translate_point(origin, end, &label)?;
    let krilla_stroke = make_chart_stroke(stroke)?;
    if x1 == x2 && y1 == y2 {
        return Ok(());
    }
    let half_w = f64::from(stroke.width.get()) * 0.5;
    let VectorClipCheck::Visible(bbox_rect) = check_vector_ltrb(
        ctx,
        [
            f64::from(x1.min(x2)) - half_w,
            f64::from(y1.min(y2)) - half_w,
            f64::from(x1.max(x2)) + half_w,
            f64::from(y1.max(y2)) + half_w,
        ],
        &label,
    )?
    else {
        return Ok(());
    };
    let mut pb = PathBuilder::new();
    pb.move_to(x1, y1);
    pb.line_to(x2, y2);
    let Some(path) = pb.finish() else {
        return Err(F10Error::PdfEmitFailed {
            reason: format!(
                "failed to build chart line path for node {}",
                origin.node_id
            ),
        });
    };
    commit_page_bbox(ctx, bbox_rect, &label)?;
    ctx.surface.set_fill(None);
    ctx.surface.set_stroke(Some(krilla_stroke));
    ctx.surface.draw_path(&path);
    Ok(())
}

fn paint_chart_path(
    ctx: &mut ChartPaintState<'_, '_, '_>,
    origin: ChartOrigin,
    commands: &[PathCommand],
    fill: Option<Rgba>,
    stroke: Option<ChartStroke>,
) -> Result<(), F10Error> {
    if commands.is_empty() || (fill.is_none() && stroke.is_none()) {
        return Ok(());
    }

    let label = format!("chart path (node {})", origin.node_id);
    let krilla_stroke = make_optional_chart_stroke(stroke)?;
    let half_w = stroke.map_or(0.0, |s| f64::from(s.width.get()) * 0.5);

    let mut pb = PathBuilder::new();
    let mut bounds = PointBounds::new();

    for cmd in commands {
        match *cmd {
            PathCommand::MoveTo(pt) => {
                let (x, y) = translate_point(origin, pt, &label)?;
                bounds.include(x, y);
                pb.move_to(x, y);
            }
            PathCommand::LineTo(pt) => {
                let (x, y) = translate_point(origin, pt, &label)?;
                bounds.include(x, y);
                pb.line_to(x, y);
            }
            PathCommand::CubicTo { ctrl1, ctrl2, to } => {
                let (c1x, c1y) = translate_point(origin, ctrl1, &label)?;
                let (c2x, c2y) = translate_point(origin, ctrl2, &label)?;
                let (tx, ty) = translate_point(origin, to, &label)?;
                bounds.include(c1x, c1y);
                bounds.include(c2x, c2y);
                bounds.include(tx, ty);
                pb.cubic_to(c1x, c1y, c2x, c2y, tx, ty);
            }
            PathCommand::Close => {
                pb.close();
            }
        }
    }

    let Some([l, t, r, b]) = bounds.finish() else {
        return Ok(());
    };
    let VectorClipCheck::Visible(bbox_rect) = check_vector_ltrb(
        ctx,
        [
            f64::from(l) - half_w,
            f64::from(t) - half_w,
            f64::from(r) + half_w,
            f64::from(b) + half_w,
        ],
        &label,
    )?
    else {
        return Ok(());
    };

    let Some(path) = pb.finish() else {
        return Ok(());
    };
    commit_page_bbox(ctx, bbox_rect, &label)?;
    draw_filled_and_stroked_path(ctx.surface, &path, fill, krilla_stroke);
    Ok(())
}

fn paint_chart_polygon(
    ctx: &mut ChartPaintState<'_, '_, '_>,
    origin: ChartOrigin,
    points: &[Point],
    fill: Option<Rgba>,
    stroke: Option<ChartStroke>,
) -> Result<(), F10Error> {
    if points.is_empty() || (fill.is_none() && stroke.is_none()) {
        return Ok(());
    }

    let label = format!("chart polygon (node {})", origin.node_id);
    let krilla_stroke = make_optional_chart_stroke(stroke)?;
    let half_w = stroke.map_or(0.0, |s| f64::from(s.width.get()) * 0.5);

    let mut pb = PathBuilder::new();
    let mut bounds = PointBounds::new();
    for (idx, &pt) in points.iter().enumerate() {
        let (x, y) = translate_point(origin, pt, &label)?;
        bounds.include(x, y);
        if idx == 0 {
            pb.move_to(x, y);
        } else {
            pb.line_to(x, y);
        }
    }
    if points.len() < 3 {
        return Ok(());
    }
    let Some([l, t, r, b]) = bounds.finish() else {
        return Ok(());
    };
    let VectorClipCheck::Visible(bbox_rect) = check_vector_ltrb(
        ctx,
        [
            f64::from(l) - half_w,
            f64::from(t) - half_w,
            f64::from(r) + half_w,
            f64::from(b) + half_w,
        ],
        &label,
    )?
    else {
        return Ok(());
    };

    pb.close();
    let Some(path) = pb.finish() else {
        return Ok(());
    };
    commit_page_bbox(ctx, bbox_rect, &label)?;
    draw_filled_and_stroked_path(ctx.surface, &path, fill, krilla_stroke);
    Ok(())
}

fn paint_chart_circle(
    ctx: &mut ChartPaintState<'_, '_, '_>,
    origin: ChartOrigin,
    center: Point,
    radius: Pt,
    fill: Option<Rgba>,
    stroke: Option<ChartStroke>,
) -> Result<(), F10Error> {
    let label = format!("chart circle (node {})", origin.node_id);
    let (cx, cy) = translate_point(origin, center, &label)?;
    let r = radius.get();
    if !r.is_finite() || r < 0.0 {
        return Err(F10Error::PdfEmitFailed {
            reason: format!(
                "invalid chart circle radius ({r}) for node {}",
                origin.node_id
            ),
        });
    }
    if r == 0.0 || (fill.is_none() && stroke.is_none()) {
        return Ok(());
    }

    let krilla_stroke = make_optional_chart_stroke(stroke)?;
    let pad = f64::from(r) + stroke.map_or(0.0, |s| f64::from(s.width.get()) * 0.5);
    let VectorClipCheck::Visible(bbox_rect) = check_vector_ltrb(
        ctx,
        [
            f64::from(cx) - pad,
            f64::from(cy) - pad,
            f64::from(cx) + pad,
            f64::from(cy) + pad,
        ],
        &label,
    )?
    else {
        return Ok(());
    };

    let Some(path) = circle_path(cx, cy, r) else {
        return Err(F10Error::PdfEmitFailed {
            reason: format!(
                "failed to build chart circle path ({cx}, {cy}, r={r}) for node {}",
                origin.node_id
            ),
        });
    };
    commit_page_bbox(ctx, bbox_rect, &label)?;
    draw_filled_and_stroked_path(ctx.surface, &path, fill, krilla_stroke);
    Ok(())
}

fn paint_chart_clip_rect(
    ctx: &mut ChartPaintState<'_, '_, '_>,
    origin: ChartOrigin,
    rect: Rect,
    families: &[&str],
    children: &[ChartPrimitive],
    glyph_buf: &mut Vec<KrillaGlyph>,
) -> Result<(), F10Error> {
    let x = (origin.ox + f64::from(rect.x().get())) as f32;
    let y = (origin.oy + f64::from(rect.y().get())) as f32;
    let w = rect.width().get();
    let h = rect.height().get();
    if !x.is_finite() || !y.is_finite() || !w.is_finite() || !h.is_finite() {
        return Err(F10Error::PdfEmitFailed {
            reason: format!(
                "chart clip rect ({x}, {y}, {w} x {h}) for node {} overflows PDF coordinate space",
                origin.node_id
            ),
        });
    }
    if w <= 0.0 || h <= 0.0 {
        return Ok(());
    }
    let label = format!("chart clip rect (node {})", origin.node_id);
    let r = x + w;
    let b = y + h;
    let Some(clip_bbox) = offset_ltrb_rect(x, y, r, b, ctx.offset_x, ctx.offset_y)
        .filter(|rect| rect.transform(ctx.page_flip).is_some())
    else {
        return Err(F10Error::PdfEmitFailed {
            reason: format!("{label} ({x}, {y}, {w} x {h}) overflows PDF coordinate space"),
        });
    };
    let effective_clip = match ctx.active_clip {
        None => {
            let _ = union_page_bbox(*ctx.page_bbox, clip_bbox, ctx.page_flip, &label)?;
            clip_bbox
        }
        Some(outer) => {
            let _ = union_page_bbox(outer, clip_bbox, ctx.page_flip, &label)?;
            let Some(inter) = intersect_krilla_rects(outer, clip_bbox) else {
                return Ok(());
            };
            inter
        }
    };
    let Some(clip_path) = rounded_rect_path(x, y, w, h, 0.0) else {
        return Err(F10Error::PdfEmitFailed {
            reason: format!(
                "failed to build chart clip rect path ({x}, {y}, {w} x {h}) for node {}",
                origin.node_id
            ),
        });
    };
    ctx.surface.push_clip_path(&clip_path, &FillRule::NonZero);
    let prev_clip = ctx.active_clip;
    ctx.active_clip = Some(effective_clip);
    let result = paint_primitives(ctx, origin, families, children, glyph_buf);
    ctx.active_clip = prev_clip;
    ctx.surface.pop();
    result
}

fn paint_chart_text(
    ctx: &mut ChartPaintState<'_, '_, '_>,
    origin: ChartOrigin,
    families: &[&str],
    chart_text: &ChartText,
    glyph_buf: &mut Vec<KrillaGlyph>,
) -> Result<(), F10Error> {
    let label = format!("chart text (node {})", origin.node_id);
    let _ = translate_point(origin, chart_text.position, &label)?;
    if chart_text.content.is_empty() || !chart_text.size.is_positive() {
        return Ok(());
    }

    let measure_style = TextMeasureStyle {
        families,
        size: chart_text.size,
        weight: chart_text.weight,
        italic: chart_text.italic,
        letter_spacing: Pt::ZERO,
        tnum: chart_text.tnum,
    };
    let cap_h = ctx.shaper.cap_height_pt(&measure_style);
    let local_baseline_y = resolve_baseline_y(chart_text.position.y, cap_h, chart_text.baseline);
    let baseline_y_f64 = origin.oy + f64::from(local_baseline_y.get());

    let run_style = ShapingRunStyle {
        families,
        size: chart_text.size,
        weight: chart_text.weight,
        italic: chart_text.italic,
        letter_spacing: Pt::ZERO,
        tnum: chart_text.tnum,
        superscript: false,
    };
    let runs = [ShapingRun {
        text: chart_text.content.as_str(),
        style: run_style,
        run_index: 0,
        link_index: None,
    }];
    let spec = ParagraphSpec {
        base_style: run_style,
        leading: chart_text.size,
        align: TextAlign::Start,
        runs: &runs,
    };
    let shaped = ctx
        .shaper
        .shape_paragraph(&spec, TextWidthConstraint::Unbounded);

    let text_w_f64 = f64::from(shaped.width.get());
    let anchor_x_f64 = origin.ox + f64::from(chart_text.position.x.get());
    let start_x_f64 = match chart_text.anchor {
        ChartTextAnchor::Start => anchor_x_f64,
        ChartTextAnchor::Middle => anchor_x_f64 - 0.5 * text_w_f64,
        ChartTextAnchor::End => anchor_x_f64 - text_w_f64,
    };
    let first_baseline_f64 = shaped
        .first_baseline()
        .map_or(0.0_f64, |b| f64::from(b.get()));

    for line in &shaped.lines {
        for glyph_run in &line.glyph_runs {
            if glyph_run.glyphs.is_empty() || !glyph_run.font_size.is_positive() {
                continue;
            }
            let run_x = (start_x_f64 + f64::from(glyph_run.x.get())) as f32;
            let run_y = (baseline_y_f64 + f64::from(glyph_run.baseline_y.get())
                - first_baseline_f64) as f32;
            if !run_x.is_finite() || !run_y.is_finite() {
                return Err(F10Error::PdfEmitFailed {
                    reason: format!(
                        "{label} origin ({run_x}, {run_y}) overflows PDF coordinate space"
                    ),
                });
            }
            let run_w = f64::from(glyph_run.advance.get().max(1.0));
            let run_h = f64::from(glyph_run.font_size.get().max(1.0));
            // Never cull glyph runs inside `ClipRect` on approximate metrics so deep descenders
            // or negative left sidebearings near the clip edge rely on the PDF clip path.
            let bbox_rect = validate_ltrb_rect(
                ctx,
                [
                    f64::from(run_x),
                    f64::from(run_y) - run_h,
                    f64::from(run_x) + run_w,
                    f64::from(run_y) + run_h * 0.25,
                ],
                &label,
            )?;
            commit_page_bbox(ctx, bbox_rect, &label)?;

            draw_shaped_glyph_run(
                ctx.surface,
                GlyphRunDrawArgs {
                    fonts: ctx.fonts,
                    paragraph_text: &shaped.text,
                    glyph_run,
                    origin_x: run_x,
                    origin_y: run_y,
                    offset_x: ctx.offset_x,
                    offset_y: ctx.offset_y,
                    color: chart_text.color,
                },
                ctx.variable_fonts,
                glyph_buf,
            )?;
        }
    }

    Ok(())
}

fn draw_filled_and_stroked_path(
    surface: &mut Surface<'_>,
    path: &Path,
    fill: Option<Rgba>,
    stroke: Option<Stroke>,
) {
    if let Some(fill_rgba) = fill {
        surface.set_stroke(None);
        surface.set_fill(Some(solid_fill(fill_rgba)));
        surface.draw_path(path);
    }
    if let Some(krilla_stroke) = stroke {
        surface.set_fill(None);
        surface.set_stroke(Some(krilla_stroke));
        surface.draw_path(path);
    }
}

fn make_chart_stroke(stroke: ChartStroke) -> Result<Stroke, F10Error> {
    make_stroke(BoundStrokeSide {
        weight: stroke.width,
        color: stroke.color,
        style: stroke.style,
    })
}

fn make_optional_chart_stroke(stroke: Option<ChartStroke>) -> Result<Option<Stroke>, F10Error> {
    match stroke {
        Some(s) => Ok(Some(make_chart_stroke(s)?)),
        None => Ok(None),
    }
}

fn translate_point(origin: ChartOrigin, point: Point, label: &str) -> Result<(f32, f32), F10Error> {
    let x = (origin.ox + f64::from(point.x.get())) as f32;
    let y = (origin.oy + f64::from(point.y.get())) as f32;
    if !x.is_finite() || !y.is_finite() {
        return Err(F10Error::PdfEmitFailed {
            reason: format!("{label} coordinate ({x}, {y}) overflows PDF coordinate space"),
        });
    }
    Ok((x, y))
}

fn intersect_krilla_rects(a: KrillaRect, b: KrillaRect) -> Option<KrillaRect> {
    let left = a.left().max(b.left());
    let top = a.top().max(b.top());
    let right = a.right().min(b.right());
    let bottom = a.bottom().min(b.bottom());
    if right <= left || bottom <= top {
        return None;
    }
    KrillaRect::from_ltrb(left, top, right, bottom)
}

fn validate_ltrb_rect(
    ctx: &ChartPaintState<'_, '_, '_>,
    ltrb: [f64; 4],
    label: &str,
) -> Result<KrillaRect, F10Error> {
    let [left_f64, top_f64, right_f64, bottom_f64] = ltrb;
    if !left_f64.is_finite()
        || !top_f64.is_finite()
        || !right_f64.is_finite()
        || !bottom_f64.is_finite()
    {
        return Err(F10Error::PdfEmitFailed {
            reason: format!(
                "{label} bounds ({left_f64}, {top_f64}, {right_f64}, {bottom_f64}) overflow PDF coordinate space"
            ),
        });
    }

    let left = left_f64 as f32;
    let top = top_f64 as f32;
    let right = right_f64 as f32;
    let bottom = bottom_f64 as f32;
    if !left.is_finite() || !top.is_finite() || !right.is_finite() || !bottom.is_finite() {
        return Err(F10Error::PdfEmitFailed {
            reason: format!(
                "{label} bounds ({left}, {top}, {right}, {bottom}) overflow PDF coordinate space"
            ),
        });
    }
    let adj_right = if right <= left { left + 1.0 } else { right };
    let adj_bottom = if bottom <= top { top + 1.0 } else { bottom };
    if !adj_right.is_finite() || !adj_bottom.is_finite() {
        return Err(F10Error::PdfEmitFailed {
            reason: format!(
                "{label} bounds ({left}, {top}, {adj_right}, {adj_bottom}) overflow PDF coordinate space"
            ),
        });
    }
    offset_ltrb_rect(left, top, adj_right, adj_bottom, ctx.offset_x, ctx.offset_y)
        .filter(|r| r.transform(ctx.page_flip).is_some())
        .ok_or_else(|| F10Error::PdfEmitFailed {
            reason: format!(
                "{label} bounds ({left}, {top}, {adj_right}, {adj_bottom}) overflow PDF coordinate space"
            ),
        })
}

fn check_vector_ltrb(
    ctx: &ChartPaintState<'_, '_, '_>,
    ltrb: [f64; 4],
    label: &str,
) -> Result<VectorClipCheck, F10Error> {
    let bbox_rect = validate_ltrb_rect(ctx, ltrb, label)?;
    if let Some(clip_bbox) = ctx.active_clip {
        let _ = union_page_bbox(clip_bbox, bbox_rect, ctx.page_flip, label)?;
        if intersect_krilla_rects(clip_bbox, bbox_rect).is_none() {
            return Ok(VectorClipCheck::OutsideClip);
        }
    }
    Ok(VectorClipCheck::Visible(bbox_rect))
}

fn commit_page_bbox(
    ctx: &mut ChartPaintState<'_, '_, '_>,
    bbox_rect: KrillaRect,
    label: &str,
) -> Result<(), F10Error> {
    *ctx.page_bbox = union_page_bbox(*ctx.page_bbox, bbox_rect, ctx.page_flip, label)?;
    Ok(())
}

struct PointBounds {
    min_x: f32,
    min_y: f32,
    max_x: f32,
    max_y: f32,
    has_point: bool,
}

impl PointBounds {
    const fn new() -> Self {
        Self {
            min_x: f32::INFINITY,
            min_y: f32::INFINITY,
            max_x: f32::NEG_INFINITY,
            max_y: f32::NEG_INFINITY,
            has_point: false,
        }
    }

    fn include(&mut self, x: f32, y: f32) {
        self.min_x = self.min_x.min(x);
        self.min_y = self.min_y.min(y);
        self.max_x = self.max_x.max(x);
        self.max_y = self.max_y.max(y);
        self.has_point = true;
    }

    const fn finish(self) -> Option<[f32; 4]> {
        if self.has_point {
            Some([self.min_x, self.min_y, self.max_x, self.max_y])
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use f10_fonts::DEFAULT_LATIN_FONTS;
    use krilla::Document as KrillaDocument;
    use krilla::geom::{Rect as KrillaRect, Transform};
    use krilla::page::PageSettings;

    use crate::charts::{
        ChartClipState, ChartCompactMode, ChartPrimitive, ChartScene, ChartStroke, ChartText,
        ChartTextAnchor, ChartTextBaseline, ChartViewport, PathCommand,
    };
    use crate::compiler::emit::pdf::VariableFontCache;
    use crate::compiler::emit::pdf::chart::{ChartDrawContext, paint_chart_scene};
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

    fn run_scene(
        fonts: &FontSet,
        primitives: Vec<ChartPrimitive>,
    ) -> Result<(KrillaRect, Vec<u8>), crate::error::F10Error> {
        let shaper = TextShaper::new(fonts);
        let page_w = 200.0_f32;
        let page_h = 150.0_f32;
        let clip_rect = Rect::new(pt(20.0), pt(20.0), pt(160.0), pt(100.0)).unwrap();
        let scene = ChartScene {
            viewport: ChartViewport::new(pt(page_w), pt(page_h)).unwrap(),
            plot_box: clip_rect,
            font_families: vec!["Instrument Sans".to_owned()],
            primitives,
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
        };
        let mut pdf = KrillaDocument::new();
        let mut page = pdf.start_page_with(PageSettings::from_wh(page_w, page_h).unwrap());
        let mut page_bbox = KrillaRect::from_xywh(0.0, 0.0, page_w, page_h).unwrap();
        let mut variable_fonts = VariableFontCache::new();
        let res = {
            let mut surface = page.surface();
            let mut ctx = ChartDrawContext {
                surface: &mut surface,
                fonts,
                shaper: &shaper,
                variable_fonts: &mut variable_fonts,
                page_bbox: &mut page_bbox,
                page_flip: Transform::from_row(1.0, 0.0, 0.0, -1.0, 0.0, page_h),
                offset_x: 0.0,
                offset_y: 0.0,
            };
            let paint_res = paint_chart_scene(&mut ctx, NodeId::new(0), 0.0, 0.0, &scene);
            surface.finish();
            paint_res
        };
        res?;
        page.finish();
        let bytes = pdf
            .finish()
            .map_err(|err| crate::error::F10Error::PdfEmitFailed {
                reason: err.to_string(),
            })?;
        Ok((page_bbox, bytes))
    }

    #[test]
    fn polish_scenario_13_clipped_child_does_not_inflate_page_bbox() {
        let fonts = FontSet::new();
        let blue = Rgba {
            r: 30,
            g: 58,
            b: 138,
            a: 255,
        };
        let red = Rgba {
            r: 180,
            g: 40,
            b: 40,
            a: 255,
        };
        let clip_rect = Rect::new(pt(20.0), pt(20.0), pt(160.0), pt(100.0)).unwrap();

        // (a) Strictly disjoint extreme clipped vector primitives (both signs) + empty nested clip
        //     leave `*page_bbox` unchanged and skip drawing cleanly.
        let (bbox_disjoint, bytes_disjoint) = run_scene(
            &fonts,
            vec![ChartPrimitive::ClipRect {
                rect: clip_rect,
                children: vec![
                    ChartPrimitive::Rect {
                        rect: Rect::new(pt(2.0e38), pt(20.0), pt(1.0e38), pt(50.0)).unwrap(),
                        radius: Pt::ZERO,
                        fill: Some(red),
                        stroke: None,
                    },
                    ChartPrimitive::Rect {
                        rect: Rect::new(pt(-2.0e38), pt(20.0), pt(1.0e38), pt(50.0)).unwrap(),
                        radius: Pt::ZERO,
                        fill: Some(blue),
                        stroke: None,
                    },
                    ChartPrimitive::ClipRect {
                        rect: Rect::new(pt(300.0), pt(20.0), pt(50.0), pt(50.0)).unwrap(),
                        children: vec![ChartPrimitive::Rect {
                            rect: Rect::new(pt(305.0), pt(25.0), pt(40.0), pt(40.0)).unwrap(),
                            radius: Pt::ZERO,
                            fill: Some(red),
                            stroke: None,
                        }],
                    },
                ],
            }],
        )
        .unwrap();
        let (bbox_empty_clip, bytes_empty_clip) = run_scene(
            &fonts,
            vec![ChartPrimitive::ClipRect {
                rect: clip_rect,
                children: Vec::new(),
            }],
        )
        .unwrap();
        assert_eq!(
            bbox_disjoint,
            KrillaRect::from_xywh(0.0, 0.0, 200.0, 150.0).unwrap()
        );
        assert_eq!(bbox_disjoint, bbox_empty_clip);
        assert_eq!(
            bytes_disjoint, bytes_empty_clip,
            "disjoint clipped vectors must skip drawing identically to empty ClipRect"
        );

        // (b) Empty/degenerate primitives (zero-length Line, Polygon < 3 pts, MoveTo-only Path)
        //     leave `*page_bbox` unchanged.
        let (bbox_degen, _) = run_scene(
            &fonts,
            vec![
                ChartPrimitive::Line {
                    start: p(5_000.0, 5_000.0),
                    end: p(5_000.0, 5_000.0),
                    stroke: ChartStroke {
                        color: blue,
                        width: pt(1.0),
                        style: StrokeStyle::Solid,
                    },
                },
                ChartPrimitive::Polygon {
                    points: vec![p(5_000.0, 5_000.0), p(6_000.0, 6_000.0)],
                    fill: Some(blue),
                    stroke: None,
                },
                ChartPrimitive::Path {
                    commands: vec![PathCommand::MoveTo(p(5_000.0, 5_000.0))],
                    fill: Some(blue),
                    stroke: None,
                },
            ],
        )
        .unwrap();
        assert_eq!(
            bbox_degen,
            KrillaRect::from_xywh(0.0, 0.0, 200.0, 150.0).unwrap()
        );

        // (c) Two opposite-signed extreme *visible* clipped rects return Err(PdfEmitFailed) cleanly
        //     with balanced surface.pop() instead of triggering a krilla double-panic SIGABRT.
        let err_clipped_pair = run_scene(
            &fonts,
            vec![ChartPrimitive::ClipRect {
                rect: clip_rect,
                children: vec![
                    ChartPrimitive::Rect {
                        rect: Rect::new(pt(-2.0e38), pt(20.0), pt(2.1e38), pt(50.0)).unwrap(),
                        radius: Pt::ZERO,
                        fill: Some(blue),
                        stroke: None,
                    },
                    ChartPrimitive::Rect {
                        rect: Rect::new(pt(50.0), pt(20.0), pt(2.0e38), pt(50.0)).unwrap(),
                        radius: Pt::ZERO,
                        fill: Some(red),
                        stroke: None,
                    },
                ],
            }],
        )
        .unwrap_err();
        assert_eq!(err_clipped_pair.code(), ErrorCode::PdfEmitFailed);

        // (d) One visible extreme clipped rect + one opposite-signed unclipped sibling rect
        //     return Err(PdfEmitFailed) cleanly with zero panic/abort.
        let err_mixed_pair = run_scene(
            &fonts,
            vec![
                ChartPrimitive::ClipRect {
                    rect: clip_rect,
                    children: vec![ChartPrimitive::Rect {
                        rect: Rect::new(pt(-2.0e38), pt(20.0), pt(2.1e38), pt(50.0)).unwrap(),
                        radius: Pt::ZERO,
                        fill: Some(blue),
                        stroke: None,
                    }],
                },
                ChartPrimitive::Rect {
                    rect: Rect::new(pt(50.0), pt(20.0), pt(2.0e38), pt(50.0)).unwrap(),
                    radius: Pt::ZERO,
                    fill: Some(red),
                    stroke: None,
                },
            ],
        )
        .unwrap_err();
        assert_eq!(err_mixed_pair.code(), ErrorCode::PdfEmitFailed);

        // (e) Text inside ClipRect is NOT culled on approximate metric box (relying on PDF clip path).
        let mut latin_fonts = FontSet::new();
        for bundled in DEFAULT_LATIN_FONTS {
            latin_fonts.register(bundled.bytes).unwrap();
        }
        let (bbox_text, bytes_text) = run_scene(
            &latin_fonts,
            vec![ChartPrimitive::ClipRect {
                rect: Rect::new(pt(20.0), pt(20.0), pt(50.0), pt(50.0)).unwrap(),
                children: vec![ChartPrimitive::Text(ChartText {
                    content: "gj".to_owned(),
                    position: p(250.0, 40.0),
                    size: pt(10.0),
                    weight: 400,
                    italic: false,
                    color: blue,
                    anchor: ChartTextAnchor::Start,
                    baseline: ChartTextBaseline::Alphabetic,
                    tnum: false,
                    numeric: None,
                })],
            }],
        )
        .unwrap();
        assert!(bbox_text.right() > 250.0, "clipped text must not be culled");
        assert_ne!(bytes_text, bytes_empty_clip);
    }

    #[test]
    fn chart_text_instances_variable_font_at_non_default_weight() {
        let var_ttf = crate::test_support::font_fixtures::build_variable_ttf(
            &crate::test_support::font_fixtures::VariableTtfSpec {
                base_bytes: DEFAULT_LATIN_FONTS[0].bytes,
                family: "Var Chart",
                postscript: "VarChart-Regular",
                os2_weight: Some(400),
                axes: &[crate::test_support::font_fixtures::VariableAxisSpec {
                    tag: *b"wght",
                    min: 100.0,
                    default: 400.0,
                    max: 900.0,
                }],
                wght_advance_delta: 200,
                wght_outline_dx: 90,
                slant_shear_dx: 0,
                mvar_cpht_delta: None,
            },
        );
        let mut fonts = FontSet::new();
        fonts.register(var_ttf).unwrap();

        let shaper = TextShaper::new(&fonts);
        let page_w = 240.0_f32;
        let page_h = 120.0_f32;
        let ink = Rgba {
            r: 17,
            g: 24,
            b: 39,
            a: 255,
        };
        let scene = ChartScene {
            viewport: ChartViewport::new(pt(page_w), pt(page_h)).unwrap(),
            plot_box: Rect::new(pt(10.0), pt(10.0), pt(220.0), pt(100.0)).unwrap(),
            font_families: vec!["Var Chart".to_owned()],
            primitives: vec![
                ChartPrimitive::Text(ChartText {
                    content: "REG".to_owned(),
                    position: p(20.0, 40.0),
                    size: pt(12.0),
                    weight: 400,
                    italic: false,
                    color: ink,
                    anchor: ChartTextAnchor::Start,
                    baseline: ChartTextBaseline::Alphabetic,
                    tnum: false,
                    numeric: None,
                }),
                ChartPrimitive::Text(ChartText {
                    content: "BOLD".to_owned(),
                    position: p(20.0, 80.0),
                    size: pt(12.0),
                    weight: 700,
                    italic: false,
                    color: ink,
                    anchor: ChartTextAnchor::Start,
                    baseline: ChartTextBaseline::Alphabetic,
                    tnum: false,
                    numeric: None,
                }),
            ],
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

        let mut pdf = KrillaDocument::new();
        let mut page = pdf.start_page_with(PageSettings::from_wh(page_w, page_h).unwrap());
        let mut page_bbox = KrillaRect::from_xywh(0.0, 0.0, page_w, page_h).unwrap();
        let mut variable_fonts = VariableFontCache::new();
        {
            let mut surface = page.surface();
            let mut ctx = ChartDrawContext {
                surface: &mut surface,
                fonts: &fonts,
                shaper: &shaper,
                variable_fonts: &mut variable_fonts,
                page_bbox: &mut page_bbox,
                page_flip: Transform::from_row(1.0, 0.0, 0.0, -1.0, 0.0, page_h),
                offset_x: 0.0,
                offset_y: 0.0,
            };
            paint_chart_scene(&mut ctx, NodeId::new(0), 0.0, 0.0, &scene).unwrap();
            surface.finish();
        }
        page.finish();
        assert_eq!(
            variable_fonts.len(),
            1,
            "default weight 400 reuses FontSet cache; weight 700 caches 1 variable instance"
        );
        let bytes = pdf.finish().unwrap();
        let parsed = crate::test_support::pdf_inspector::ParsedPdf::parse(&bytes);
        let cids = parsed.cid_font_streams();
        assert_eq!(cids.len(), 2, "expected 2 distinct CIDFonts (400 and 700)");
        assert_ne!(cids[0].2, cids[1].2);
        let text = parsed.extract_page_text(parsed.page_ids()[0]);
        assert!(text.contains("REG"));
        assert!(text.contains("BOLD"));
    }
}
