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
    GlyphRunDrawArgs, circle_path, draw_shaped_glyph_run, make_stroke, offset_ltrb_rect,
    rounded_rect_path, solid_fill, union_page_bbox,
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

    paint_primitives(ctx, origin, &families, &scene.primitives, &mut glyph_buf)
}

fn paint_primitives(
    ctx: &mut ChartDrawContext<'_, '_, '_>,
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
        }
    }
    Ok(())
}

fn paint_chart_rect(
    ctx: &mut ChartDrawContext<'_, '_, '_>,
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
    let pad = stroke.map_or(0.0, |s| s.width.get() * 0.5);
    check_and_union_ltrb(
        ctx,
        [x - pad, y - pad, x + w + pad, y + h + pad],
        &format!("chart rect (node {})", origin.node_id),
    )?;

    let Some(path) = rounded_rect_path(x, y, w, h, r) else {
        return Err(F10Error::PdfEmitFailed {
            reason: format!(
                "failed to build chart rect path ({x}, {y}, {w} x {h}) for node {}",
                origin.node_id
            ),
        });
    };
    draw_filled_and_stroked_path(ctx.surface, &path, fill, krilla_stroke);
    Ok(())
}

fn paint_chart_line(
    ctx: &mut ChartDrawContext<'_, '_, '_>,
    origin: ChartOrigin,
    start: Point,
    end: Point,
    stroke: ChartStroke,
) -> Result<(), F10Error> {
    let label = format!("chart line (node {})", origin.node_id);
    let (x1, y1) = translate_point(origin, start, &label)?;
    let (x2, y2) = translate_point(origin, end, &label)?;
    let krilla_stroke = make_chart_stroke(stroke)?;
    let half_w = stroke.width.get() * 0.5;
    check_and_union_ltrb(
        ctx,
        [
            x1.min(x2) - half_w,
            y1.min(y2) - half_w,
            x1.max(x2) + half_w,
            y1.max(y2) + half_w,
        ],
        &label,
    )?;

    if x1 == x2 && y1 == y2 {
        return Ok(());
    }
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
    ctx.surface.set_fill(None);
    ctx.surface.set_stroke(Some(krilla_stroke));
    ctx.surface.draw_path(&path);
    Ok(())
}

fn paint_chart_path(
    ctx: &mut ChartDrawContext<'_, '_, '_>,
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
    let half_w = stroke.map_or(0.0, |s| s.width.get() * 0.5);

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
            PathCommand::QuadTo { ctrl, to } => {
                let (cx, cy) = translate_point(origin, ctrl, &label)?;
                let (tx, ty) = translate_point(origin, to, &label)?;
                bounds.include(cx, cy);
                bounds.include(tx, ty);
                pb.quad_to(cx, cy, tx, ty);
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

    if let Some([l, t, r, b]) = bounds.finish() {
        check_and_union_ltrb(
            ctx,
            [l - half_w, t - half_w, r + half_w, b + half_w],
            &label,
        )?;
    }

    if let Some(path) = pb.finish() {
        draw_filled_and_stroked_path(ctx.surface, &path, fill, krilla_stroke);
    }
    Ok(())
}

fn paint_chart_polygon(
    ctx: &mut ChartDrawContext<'_, '_, '_>,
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
    let half_w = stroke.map_or(0.0, |s| s.width.get() * 0.5);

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
    if let Some([l, t, r, b]) = bounds.finish() {
        check_and_union_ltrb(
            ctx,
            [l - half_w, t - half_w, r + half_w, b + half_w],
            &label,
        )?;
    }

    if points.len() < 3 {
        return Ok(());
    }

    pb.close();
    if let Some(path) = pb.finish() {
        draw_filled_and_stroked_path(ctx.surface, &path, fill, krilla_stroke);
    }
    Ok(())
}

fn paint_chart_circle(
    ctx: &mut ChartDrawContext<'_, '_, '_>,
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
    let pad = r + stroke.map_or(0.0, |s| s.width.get() * 0.5);
    check_and_union_ltrb(ctx, [cx - pad, cy - pad, cx + pad, cy + pad], &label)?;

    let Some(path) = circle_path(cx, cy, r) else {
        return Err(F10Error::PdfEmitFailed {
            reason: format!(
                "failed to build chart circle path ({cx}, {cy}, r={r}) for node {}",
                origin.node_id
            ),
        });
    };
    draw_filled_and_stroked_path(ctx.surface, &path, fill, krilla_stroke);
    Ok(())
}

fn paint_chart_clip_rect(
    ctx: &mut ChartDrawContext<'_, '_, '_>,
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
    let _ = union_page_bbox(*ctx.page_bbox, clip_bbox, ctx.page_flip, &label)?;
    let Some(clip_path) = rounded_rect_path(x, y, w, h, 0.0) else {
        return Err(F10Error::PdfEmitFailed {
            reason: format!(
                "failed to build chart clip rect path ({x}, {y}, {w} x {h}) for node {}",
                origin.node_id
            ),
        });
    };
    ctx.surface.push_clip_path(&clip_path, &FillRule::NonZero);
    let result = paint_primitives(ctx, origin, families, children, glyph_buf);
    ctx.surface.pop();
    result
}

fn paint_chart_text(
    ctx: &mut ChartDrawContext<'_, '_, '_>,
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
            let run_w = glyph_run.advance.get().max(1.0);
            let run_h = glyph_run.font_size.get().max(1.0);
            check_and_union_ltrb(
                ctx,
                [run_x, run_y - run_h, run_x + run_w, run_y + run_h * 0.25],
                &label,
            )?;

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

fn check_and_union_ltrb(
    ctx: &mut ChartDrawContext<'_, '_, '_>,
    ltrb: [f32; 4],
    label: &str,
) -> Result<(), F10Error> {
    let [left, top, right, bottom] = ltrb;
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
    let Some(bbox_rect) =
        offset_ltrb_rect(left, top, adj_right, adj_bottom, ctx.offset_x, ctx.offset_y)
            .filter(|r| r.transform(ctx.page_flip).is_some())
    else {
        return Err(F10Error::PdfEmitFailed {
            reason: format!(
                "{label} bounds ({left}, {top}, {adj_right}, {adj_bottom}) overflow PDF coordinate space"
            ),
        });
    };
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
