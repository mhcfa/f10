//! Pass 4 `ChartScene -> tiny-skia` rasterizer with per-`NodeId` `PreShapedChartText` caching.

use indexmap::IndexMap;
use tiny_skia::{FillRule, Path, PathBuilder, Stroke};

use crate::charts::{
    ChartPrimitive, ChartScene, ChartStroke, ChartText, ChartTextAnchor, PathCommand,
    resolve_baseline_y,
};
use crate::compiler::bind::BoundStrokeSide;
use crate::compiler::emit::raster::paint::{
    RenderTarget, circle_path, make_skia_stroke, rounded_rect_path, solid_paint,
};
use crate::compiler::emit::raster::text::{GlyphOutlineCache, draw_shaped_glyph_run};
use crate::error::F10Error;
use crate::fonts::FontSet;
use crate::geometry::{Point, Pt, Rect};
use crate::id::NodeId;
use crate::spec::{Rgba, TextAlign};
use crate::text::{
    FontMeasurer as _, ParagraphSpec, ShapedParagraph, ShapingRun, ShapingRunStyle,
    TextMeasureStyle, TextShaper, TextWidthConstraint,
};

/// Cached shaped paragraph and baseline alignment metrics for a single `ChartPrimitive::Text`.
#[derive(Debug)]
pub(super) struct PreShapedChartText {
    pub shaped: ShapedParagraph,
    pub local_baseline_y: f64,
    pub start_x_offset: f64,
    pub first_baseline: f64,
}

#[derive(Clone, Copy)]
struct ChartOrigin {
    node_id: NodeId,
    ox: f64,
    oy: f64,
}

/// Borrowed paint context for rendering a single `ChartScene` into a `RenderTarget`.
pub(super) struct ChartRasterContext<'a> {
    pub fonts: &'a FontSet,
    pub glyph_cache: &'a mut GlyphOutlineCache,
    pub chart_texts: &'a mut IndexMap<NodeId, Vec<Option<PreShapedChartText>>>,
}

struct ChartDrawState<'a> {
    fonts: &'a FontSet,
    glyph_cache: &'a mut GlyphOutlineCache,
    pre_shaped: &'a [Option<PreShapedChartText>],
    text_cursor: usize,
    origin: ChartOrigin,
}

/// Paints a laid-out `ChartScene` translated to page-local `(origin_x, origin_y)`, lazily
/// caching pre-shaped `ChartText` leaves per `NodeId` on `ctx.chart_texts`.
pub(super) fn paint_chart_scene(
    target: &mut RenderTarget<'_>,
    ctx: &mut ChartRasterContext<'_>,
    node_id: NodeId,
    origin_x: f32,
    origin_y: f32,
    scene: &ChartScene,
) -> Result<(), F10Error> {
    if !origin_x.is_finite() || !origin_y.is_finite() {
        return Err(F10Error::RasterEmitFailed {
            reason: format!("non-finite chart origin ({origin_x}, {origin_y}) for node {node_id}"),
        });
    }
    if !scene.viewport.width().get().is_finite() || !scene.viewport.height().get().is_finite() {
        return Err(F10Error::RasterEmitFailed {
            reason: format!("non-finite chart viewport for node {node_id}"),
        });
    }
    if scene.primitives.is_empty() {
        return Ok(());
    }

    if !ctx.chart_texts.contains_key(&node_id) {
        let preshaped = preshape_chart_scene(scene, ctx.fonts);
        ctx.chart_texts.insert(node_id, preshaped);
    }

    let pre_shaped = ctx
        .chart_texts
        .get(&node_id)
        .map(Vec::as_slice)
        .unwrap_or(&[]);
    let mut state = ChartDrawState {
        fonts: ctx.fonts,
        glyph_cache: ctx.glyph_cache,
        pre_shaped,
        text_cursor: 0,
        origin: ChartOrigin {
            node_id,
            ox: f64::from(origin_x),
            oy: f64::from(origin_y),
        },
    };

    paint_primitives(target, &mut state, &scene.primitives)
}

fn preshape_chart_scene(scene: &ChartScene, fonts: &FontSet) -> Vec<Option<PreShapedChartText>> {
    let total_texts = count_chart_texts(&scene.primitives);
    if total_texts == 0 {
        return Vec::new();
    }
    let families: Vec<&str> = scene.font_families.iter().map(String::as_str).collect();
    let shaper = TextShaper::new(fonts);
    let mut out = Vec::with_capacity(total_texts);
    collect_preshaped_texts(&shaper, &families, &scene.primitives, &mut out);
    out
}

fn collect_preshaped_texts(
    shaper: &TextShaper<'_>,
    families: &[&str],
    primitives: &[ChartPrimitive],
    out: &mut Vec<Option<PreShapedChartText>>,
) {
    for primitive in primitives {
        match primitive {
            ChartPrimitive::Rect { .. }
            | ChartPrimitive::Line { .. }
            | ChartPrimitive::Path { .. }
            | ChartPrimitive::Polygon { .. }
            | ChartPrimitive::Circle { .. } => {}
            ChartPrimitive::ClipRect { children, .. } | ChartPrimitive::Tagged { children, .. } => {
                collect_preshaped_texts(shaper, families, children, out);
            }
            ChartPrimitive::Text(chart_text) => {
                out.push(preshape_single_chart_text(shaper, families, chart_text));
            }
        }
    }
}

fn preshape_single_chart_text(
    shaper: &TextShaper<'_>,
    families: &[&str],
    chart_text: &ChartText,
) -> Option<PreShapedChartText> {
    if chart_text.content.is_empty() || !chart_text.size.is_positive() {
        return None;
    }

    let measure_style = TextMeasureStyle {
        families,
        size: chart_text.size,
        weight: chart_text.weight,
        italic: chart_text.italic,
        letter_spacing: Pt::ZERO,
        tnum: chart_text.tnum,
    };
    let cap_h = shaper.cap_height_pt(&measure_style);
    let local_baseline_y =
        f64::from(resolve_baseline_y(chart_text.position.y, cap_h, chart_text.baseline).get());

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
    let shaped = shaper.shape_paragraph(&spec, TextWidthConstraint::Unbounded);
    let text_w_f64 = f64::from(shaped.width.get());
    let pos_x = f64::from(chart_text.position.x.get());
    let start_x_offset = match chart_text.anchor {
        ChartTextAnchor::Start => pos_x,
        ChartTextAnchor::Middle => pos_x - 0.5 * text_w_f64,
        ChartTextAnchor::End => pos_x - text_w_f64,
    };
    let first_baseline = shaped
        .first_baseline()
        .map_or(0.0_f64, |b| f64::from(b.get()));

    Some(PreShapedChartText {
        shaped,
        local_baseline_y,
        start_x_offset,
        first_baseline,
    })
}

fn count_chart_texts(primitives: &[ChartPrimitive]) -> usize {
    let mut count = 0_usize;
    for primitive in primitives {
        match primitive {
            ChartPrimitive::Rect { .. }
            | ChartPrimitive::Line { .. }
            | ChartPrimitive::Path { .. }
            | ChartPrimitive::Polygon { .. }
            | ChartPrimitive::Circle { .. } => {}
            ChartPrimitive::ClipRect { children, .. } | ChartPrimitive::Tagged { children, .. } => {
                count += count_chart_texts(children);
            }
            ChartPrimitive::Text(_) => {
                count += 1;
            }
        }
    }
    count
}

fn paint_primitives(
    target: &mut RenderTarget<'_>,
    state: &mut ChartDrawState<'_>,
    primitives: &[ChartPrimitive],
) -> Result<(), F10Error> {
    let origin = state.origin;
    for primitive in primitives {
        match primitive {
            ChartPrimitive::Rect {
                rect,
                radius,
                fill,
                stroke,
            } => {
                paint_chart_rect(target, origin, *rect, *radius, *fill, *stroke)?;
            }
            ChartPrimitive::Line { start, end, stroke } => {
                paint_chart_line(target, origin, *start, *end, *stroke)?;
            }
            ChartPrimitive::Path {
                commands,
                fill,
                stroke,
            } => {
                paint_chart_path(target, origin, commands, *fill, *stroke)?;
            }
            ChartPrimitive::Polygon {
                points,
                fill,
                stroke,
            } => {
                paint_chart_polygon(target, origin, points, *fill, *stroke)?;
            }
            ChartPrimitive::Circle {
                center,
                radius,
                fill,
                stroke,
            } => {
                paint_chart_circle(target, origin, *center, *radius, *fill, *stroke)?;
            }
            ChartPrimitive::ClipRect { rect, children } => {
                paint_chart_clip_rect(target, state, *rect, children)?;
            }
            ChartPrimitive::Text(chart_text) => {
                let slot_idx = state.text_cursor;
                state.text_cursor += 1;
                let pre = state.pre_shaped.get(slot_idx).and_then(Option::as_ref);
                paint_chart_text(
                    target,
                    state.fonts,
                    state.glyph_cache,
                    origin,
                    chart_text,
                    pre,
                )?;
            }
            ChartPrimitive::Tagged { tag: _, children } => {
                paint_primitives(target, state, children)?;
            }
        }
    }
    Ok(())
}

fn paint_chart_rect(
    target: &mut RenderTarget<'_>,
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
        return Err(F10Error::RasterEmitFailed {
            reason: format!(
                "chart rect ({x}, {y}, {w} x {h}) for node {} overflows coordinate space",
                origin.node_id
            ),
        });
    }
    if w <= 0.0 || h <= 0.0 || (fill.is_none() && stroke.is_none()) {
        return Ok(());
    }

    let skia_stroke = make_optional_chart_stroke(stroke)?;
    let Some(path) = rounded_rect_path(x, y, w, h, r) else {
        return Err(F10Error::RasterEmitFailed {
            reason: format!(
                "failed to build chart rect path ({x}, {y}, {w} x {h}) for node {}",
                origin.node_id
            ),
        });
    };
    draw_filled_and_stroked_path(target, &path, fill, skia_stroke);
    Ok(())
}

fn paint_chart_line(
    target: &mut RenderTarget<'_>,
    origin: ChartOrigin,
    start: Point,
    end: Point,
    stroke: ChartStroke,
) -> Result<(), F10Error> {
    let label = format!("chart line (node {})", origin.node_id);
    let (x1, y1) = translate_point(origin, start, &label)?;
    let (x2, y2) = translate_point(origin, end, &label)?;
    let (skia_stroke, stroke_color) = make_chart_stroke(stroke)?;
    if x1 == x2 && y1 == y2 {
        return Ok(());
    }
    let mut pb = PathBuilder::new();
    pb.move_to(x1, y1);
    pb.line_to(x2, y2);
    let Some(path) = pb.finish() else {
        return Err(F10Error::RasterEmitFailed {
            reason: format!(
                "failed to build chart line path for node {}",
                origin.node_id
            ),
        });
    };
    let paint = solid_paint(stroke_color);
    target.stroke_path_in_page(&path, &paint, &skia_stroke);
    Ok(())
}

fn paint_chart_path(
    target: &mut RenderTarget<'_>,
    origin: ChartOrigin,
    commands: &[PathCommand],
    fill: Option<Rgba>,
    stroke: Option<ChartStroke>,
) -> Result<(), F10Error> {
    if commands.is_empty() || (fill.is_none() && stroke.is_none()) {
        return Ok(());
    }

    let label = format!("chart path (node {})", origin.node_id);
    let skia_stroke = make_optional_chart_stroke(stroke)?;
    let mut pb = PathBuilder::new();

    for cmd in commands {
        match *cmd {
            PathCommand::MoveTo(pt) => {
                let (x, y) = translate_point(origin, pt, &label)?;
                pb.move_to(x, y);
            }
            PathCommand::LineTo(pt) => {
                let (x, y) = translate_point(origin, pt, &label)?;
                pb.line_to(x, y);
            }
            PathCommand::CubicTo { ctrl1, ctrl2, to } => {
                let (c1x, c1y) = translate_point(origin, ctrl1, &label)?;
                let (c2x, c2y) = translate_point(origin, ctrl2, &label)?;
                let (tx, ty) = translate_point(origin, to, &label)?;
                pb.cubic_to(c1x, c1y, c2x, c2y, tx, ty);
            }
            PathCommand::Close => {
                pb.close();
            }
        }
    }

    let Some(path) = pb.finish() else {
        return Ok(());
    };
    draw_filled_and_stroked_path(target, &path, fill, skia_stroke);
    Ok(())
}

fn paint_chart_polygon(
    target: &mut RenderTarget<'_>,
    origin: ChartOrigin,
    points: &[Point],
    fill: Option<Rgba>,
    stroke: Option<ChartStroke>,
) -> Result<(), F10Error> {
    if points.is_empty() || (fill.is_none() && stroke.is_none()) {
        return Ok(());
    }

    let label = format!("chart polygon (node {})", origin.node_id);
    let skia_stroke = make_optional_chart_stroke(stroke)?;
    let mut pb = PathBuilder::new();
    for (idx, &pt) in points.iter().enumerate() {
        let (x, y) = translate_point(origin, pt, &label)?;
        if idx == 0 {
            pb.move_to(x, y);
        } else {
            pb.line_to(x, y);
        }
    }
    if points.len() < 3 {
        return Ok(());
    }
    pb.close();
    let Some(path) = pb.finish() else {
        return Ok(());
    };
    draw_filled_and_stroked_path(target, &path, fill, skia_stroke);
    Ok(())
}

fn paint_chart_circle(
    target: &mut RenderTarget<'_>,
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
        return Err(F10Error::RasterEmitFailed {
            reason: format!(
                "invalid chart circle radius ({r}) for node {}",
                origin.node_id
            ),
        });
    }
    if r == 0.0 || (fill.is_none() && stroke.is_none()) {
        return Ok(());
    }

    let skia_stroke = make_optional_chart_stroke(stroke)?;
    let Some(path) = circle_path(cx, cy, r) else {
        return Err(F10Error::RasterEmitFailed {
            reason: format!(
                "failed to build chart circle path ({cx}, {cy}, r={r}) for node {}",
                origin.node_id
            ),
        });
    };
    draw_filled_and_stroked_path(target, &path, fill, skia_stroke);
    Ok(())
}

fn paint_chart_clip_rect(
    target: &mut RenderTarget<'_>,
    state: &mut ChartDrawState<'_>,
    rect: Rect,
    children: &[ChartPrimitive],
) -> Result<(), F10Error> {
    let origin = state.origin;
    let x = (origin.ox + f64::from(rect.x().get())) as f32;
    let y = (origin.oy + f64::from(rect.y().get())) as f32;
    let w = rect.width().get();
    let h = rect.height().get();
    if !x.is_finite() || !y.is_finite() || !w.is_finite() || !h.is_finite() {
        return Err(F10Error::RasterEmitFailed {
            reason: format!(
                "chart clip rect ({x}, {y}, {w} x {h}) for node {} overflows coordinate space",
                origin.node_id
            ),
        });
    }
    if w <= 0.0 || h <= 0.0 {
        state.text_cursor += count_chart_texts(children);
        return Ok(());
    }
    let Some(clip_path) = rounded_rect_path(x, y, w, h, 0.0) else {
        return Err(F10Error::RasterEmitFailed {
            reason: format!(
                "failed to build chart clip rect path ({x}, {y}, {w} x {h}) for node {}",
                origin.node_id
            ),
        });
    };
    let page_ts = target.page_transform();
    target.with_clip_path(&clip_path, FillRule::Winding, page_ts, |t| {
        paint_primitives(t, state, children)
    })
}

fn paint_chart_text(
    target: &mut RenderTarget<'_>,
    fonts: &FontSet,
    glyph_cache: &mut GlyphOutlineCache,
    origin: ChartOrigin,
    chart_text: &ChartText,
    pre_shaped: Option<&PreShapedChartText>,
) -> Result<(), F10Error> {
    let label = format!("chart text (node {})", origin.node_id);
    let _ = translate_point(origin, chart_text.position, &label)?;
    let Some(pre) = pre_shaped else {
        return Ok(());
    };

    let start_x_f64 = origin.ox + pre.start_x_offset;
    let baseline_y_f64 = origin.oy + pre.local_baseline_y;

    for line in &pre.shaped.lines {
        for glyph_run in &line.glyph_runs {
            if glyph_run.glyphs.is_empty() || !glyph_run.font_size.is_positive() {
                continue;
            }
            let run_x = (start_x_f64 + f64::from(glyph_run.x.get())) as f32;
            let run_y = (baseline_y_f64 + f64::from(glyph_run.baseline_y.get())
                - pre.first_baseline) as f32;
            if !run_x.is_finite() || !run_y.is_finite() {
                return Err(F10Error::RasterEmitFailed {
                    reason: format!("{label} origin ({run_x}, {run_y}) overflows coordinate space"),
                });
            }
            draw_shaped_glyph_run(
                target,
                fonts,
                glyph_cache,
                glyph_run,
                run_x,
                run_y,
                chart_text.color,
            )?;
        }
    }

    Ok(())
}

fn draw_filled_and_stroked_path(
    target: &mut RenderTarget<'_>,
    path: &Path,
    fill: Option<Rgba>,
    stroke: Option<(Stroke, Rgba)>,
) {
    if let Some(fill_rgba) = fill {
        let paint = solid_paint(fill_rgba);
        target.fill_path_in_page(path, &paint, FillRule::Winding);
    }
    if let Some((skia_stroke, stroke_rgba)) = stroke {
        let paint = solid_paint(stroke_rgba);
        target.stroke_path_in_page(path, &paint, &skia_stroke);
    }
}

fn make_chart_stroke(stroke: ChartStroke) -> Result<(Stroke, Rgba), F10Error> {
    let skia_stroke = make_skia_stroke(BoundStrokeSide {
        weight: stroke.width,
        color: stroke.color,
        style: stroke.style,
    })?;
    Ok((skia_stroke, stroke.color))
}

fn make_optional_chart_stroke(
    stroke: Option<ChartStroke>,
) -> Result<Option<(Stroke, Rgba)>, F10Error> {
    match stroke {
        Some(s) => Ok(Some(make_chart_stroke(s)?)),
        None => Ok(None),
    }
}

fn translate_point(origin: ChartOrigin, point: Point, label: &str) -> Result<(f32, f32), F10Error> {
    let x = (origin.ox + f64::from(point.x.get())) as f32;
    let y = (origin.oy + f64::from(point.y.get())) as f32;
    if !x.is_finite() || !y.is_finite() {
        return Err(F10Error::RasterEmitFailed {
            reason: format!("{label} coordinate ({x}, {y}) overflows coordinate space"),
        });
    }
    Ok((x, y))
}

/// Expands conservative page-space bounds `[min_x, min_y, max_x, max_y]` to cover a `ChartScene`
/// when computing tight offscreen layer bounds for `box(opacity < 1.0, clip: false)`.
pub(super) fn include_chart_bounds(
    origin_x: f32,
    origin_y: f32,
    scene: &ChartScene,
    include_rect: &mut impl FnMut(f32, f32, f32, f32),
) {
    include_rect(
        origin_x,
        origin_y,
        scene.viewport.width().get(),
        scene.viewport.height().get(),
    );
    include_chart_primitives_bounds(origin_x, origin_y, &scene.primitives, include_rect);
}

fn include_chart_primitives_bounds(
    ox: f32,
    oy: f32,
    primitives: &[ChartPrimitive],
    include_rect: &mut impl FnMut(f32, f32, f32, f32),
) {
    for primitive in primitives {
        match primitive {
            ChartPrimitive::Rect { rect, stroke, .. } => {
                let pad = stroke.map_or(0.0, |s| s.width.get() * 0.5);
                include_rect(
                    ox + rect.x().get() - pad,
                    oy + rect.y().get() - pad,
                    rect.width().get() + pad * 2.0,
                    rect.height().get() + pad * 2.0,
                );
            }
            ChartPrimitive::Line { start, end, stroke } => {
                let pad = stroke.width.get() * 0.5;
                let x0 = ox + start.x.get().min(end.x.get()) - pad;
                let y0 = oy + start.y.get().min(end.y.get()) - pad;
                let x1 = ox + start.x.get().max(end.x.get()) + pad;
                let y1 = oy + start.y.get().max(end.y.get()) + pad;
                include_rect(x0, y0, x1 - x0, y1 - y0);
            }
            ChartPrimitive::Path {
                commands, stroke, ..
            } => {
                let pad = stroke.map_or(0.0, |s| s.width.get() * 0.5);
                for cmd in commands {
                    match *cmd {
                        PathCommand::MoveTo(pt) | PathCommand::LineTo(pt) => {
                            include_rect(
                                ox + pt.x.get() - pad,
                                oy + pt.y.get() - pad,
                                pad * 2.0,
                                pad * 2.0,
                            );
                        }
                        PathCommand::CubicTo { ctrl1, ctrl2, to } => {
                            for pt in [ctrl1, ctrl2, to] {
                                include_rect(
                                    ox + pt.x.get() - pad,
                                    oy + pt.y.get() - pad,
                                    pad * 2.0,
                                    pad * 2.0,
                                );
                            }
                        }
                        PathCommand::Close => {}
                    }
                }
            }
            ChartPrimitive::Polygon { points, stroke, .. } => {
                let pad = stroke.map_or(0.0, |s| s.width.get() * 0.5);
                for pt in points {
                    include_rect(
                        ox + pt.x.get() - pad,
                        oy + pt.y.get() - pad,
                        pad * 2.0,
                        pad * 2.0,
                    );
                }
            }
            ChartPrimitive::Circle {
                center,
                radius,
                stroke,
                ..
            } => {
                let r = radius.get() + stroke.map_or(0.0, |s| s.width.get() * 0.5);
                include_rect(
                    ox + center.x.get() - r,
                    oy + center.y.get() - r,
                    r * 2.0,
                    r * 2.0,
                );
            }
            ChartPrimitive::ClipRect { rect, .. } => {
                // Children cannot paint outside ClipRect; including ClipRect suffices.
                include_rect(
                    ox + rect.x().get(),
                    oy + rect.y().get(),
                    rect.width().get(),
                    rect.height().get(),
                );
            }
            ChartPrimitive::Text(chart_text) => {
                let sz = chart_text.size.get().max(1.0);
                let est_w = (chart_text.content.chars().count() as f32) * sz * 0.8 + sz;
                let px = ox + chart_text.position.x.get();
                let py = oy + chart_text.position.y.get();
                let left = match chart_text.anchor {
                    ChartTextAnchor::Start => px - sz * 0.5,
                    ChartTextAnchor::Middle => px - est_w * 0.5,
                    ChartTextAnchor::End => px - est_w,
                };
                include_rect(left, py - sz * 1.5, est_w + sz, sz * 3.0);
            }
            ChartPrimitive::Tagged { children, .. } => {
                include_chart_primitives_bounds(ox, oy, children, include_rect);
            }
        }
    }
}
