//! Low-level `tiny-skia` paint primitives, pooled clip masks, isolated opacity layers,
//! cached premultiplied raster image blitting (EXIF `1..=8`), and isolated `resvg` SVG blitting.

use std::fmt;

use indexmap::IndexMap;
use tiny_skia::{
    BlendMode, Color, ColorU8, FillRule, FilterQuality, GradientStop, LineCap, LineJoin,
    LinearGradient, Mask, Paint, Path, PathBuilder, Pixmap, PixmapPaint, Point as SkiaPoint,
    Rect as SkiaRect, Shader, SpreadMode, Stroke, StrokeDash, Transform,
};

use crate::compiler::bind::{
    BoundBoxStroke, BoundFill, BoundImageAsset, BoundStrokeSide, ImageAssetId,
};
use crate::compiler::emit::common::{
    ClassifiedFill, KAPPA, clamp_radius, classify_fill, exif_image_transform,
    is_degenerate_uniform_stroke, stroke_dash_pattern, trim_arrowed_segment,
    trim_connector_polyline,
};
use crate::error::{EmitTarget, F10Error};
use crate::geometry::Point;
use crate::images::{
    DecodedPixelFormat, DecodedRasterPixels, ExifOrientation, ImageFormat, decode_jpeg_pixels,
    decode_png_pixels, decode_webp_pixels,
};
use crate::spec::{ArrowHead, ImageFit, Rgba};

/// Upper bound on pooled clip masks retained per `RasterSession`.
const MAX_POOLED_MASKS: usize = 8;

/// Reusable `tiny-skia` clip mask pool avoiding repeated full-canvas zero allocations.
#[derive(Default)]
pub(super) struct MaskPool {
    masks: Vec<Mask>,
}

impl fmt::Debug for MaskPool {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MaskPool")
            .field("pooled_count", &self.masks.len())
            .finish()
    }
}

impl MaskPool {
    pub(super) fn new() -> Self {
        Self { masks: Vec::new() }
    }

    pub(super) fn acquire(&mut self, width: u32, height: u32) -> Result<Mask, F10Error> {
        if let Some(idx) = self
            .masks
            .iter()
            .position(|mask| mask.width() == width && mask.height() == height)
        {
            let mut mask = self.masks.swap_remove(idx);
            mask.clear();
            return Ok(mask);
        }
        Mask::new(width, height).ok_or_else(|| F10Error::RasterEmitFailed {
            reason: format!("failed to allocate clip mask ({width}x{height})"),
        })
    }

    pub(super) fn release(&mut self, mask: Mask) {
        if self.masks.len() >= MAX_POOLED_MASKS {
            self.masks.remove(0);
        }
        self.masks.push(mask);
    }

    #[cfg(test)]
    pub(super) fn pooled_sizes(&self) -> Vec<(u32, u32)> {
        self.masks
            .iter()
            .map(|mask| (mask.width(), mask.height()))
            .collect()
    }
}

/// Exact `tiny-skia` `premultiply_u8` formula for intersecting two 8-bit coverage masks.
#[inline]
fn premultiply_u8(c: u8, a: u8) -> u8 {
    let prod = u32::from(c) * u32::from(a) + 128;
    ((prod + (prod >> 8)) >> 8) as u8
}

/// Layer-local cumulative clip mask stack matching the target `Pixmap` dimensions.
pub(super) struct ClipStack {
    masks: Vec<Mask>,
}

impl ClipStack {
    pub(super) fn new() -> Self {
        Self { masks: Vec::new() }
    }

    pub(super) fn active(&self) -> Option<&Mask> {
        self.masks.last()
    }

    pub(super) fn push_path(
        &mut self,
        pool: &mut MaskPool,
        width: u32,
        height: u32,
        path: &Path,
        fill_rule: FillRule,
        transform: Transform,
    ) -> Result<(), F10Error> {
        let mut next = pool.acquire(width, height)?;
        next.fill_path(path, fill_rule, true, transform);
        if let Some(parent) = self.masks.last() {
            for (dst, &src) in next.data_mut().iter_mut().zip(parent.data().iter()) {
                *dst = premultiply_u8(*dst, src);
            }
        }
        self.masks.push(next);
        Ok(())
    }

    pub(super) fn pop(&mut self, pool: &mut MaskPool) {
        if let Some(mask) = self.masks.pop() {
            pool.release(mask);
        }
    }

    pub(super) fn drain_to_pool(&mut self, pool: &mut MaskPool) {
        while let Some(mask) = self.masks.pop() {
            pool.release(mask);
        }
    }
}

/// Active raster painting surface pairing a `Pixmap`, layer-local `ClipStack`, mask pool,
/// and page-`pt` -> pixel affine mapping (`scale`, `offset_x`, `offset_y`).
pub(super) struct RenderTarget<'a> {
    pub(super) pixmap: &'a mut Pixmap,
    pub(super) clips: ClipStack,
    pub(super) mask_pool: &'a mut MaskPool,
    pub(super) scale: f32,
    pub(super) offset_x: f32,
    pub(super) offset_y: f32,
}

impl<'a> RenderTarget<'a> {
    pub(super) fn new(
        pixmap: &'a mut Pixmap,
        mask_pool: &'a mut MaskPool,
        scale: f32,
        offset_x: f32,
        offset_y: f32,
    ) -> Self {
        Self {
            pixmap,
            clips: ClipStack::new(),
            mask_pool,
            scale,
            offset_x,
            offset_y,
        }
    }

    pub(super) fn finish(mut self) {
        self.clips.drain_to_pool(self.mask_pool);
    }

    pub(super) fn page_transform(&self) -> Transform {
        Transform::from_row(
            self.scale,
            0.0,
            0.0,
            self.scale,
            self.offset_x,
            self.offset_y,
        )
    }

    pub(super) fn with_clip_path<F>(
        &mut self,
        path: &Path,
        fill_rule: FillRule,
        transform: Transform,
        f: F,
    ) -> Result<(), F10Error>
    where
        F: FnOnce(&mut Self) -> Result<(), F10Error>,
    {
        let width = self.pixmap.width();
        let height = self.pixmap.height();
        self.clips
            .push_path(self.mask_pool, width, height, path, fill_rule, transform)?;
        let result = f(self);
        self.clips.pop(self.mask_pool);
        result
    }

    /// Executes `f` inside a tight-bbox transparent offscreen `Pixmap` covering `page_bbox`
    /// (`[min_x, min_y, max_x, max_y]` in page `pt`) expanded by `+2px` AA margin, then composites
    /// once onto `self` with `opacity` and `BlendMode::SourceOver`.
    pub(super) fn with_opacity_layer<F>(
        &mut self,
        opacity: f32,
        page_bbox: [f32; 4],
        f: F,
    ) -> Result<(), F10Error>
    where
        F: FnOnce(&mut RenderTarget<'_>) -> Result<(), F10Error>,
    {
        let [min_x, min_y, max_x, max_y] = page_bbox;
        if !min_x.is_finite()
            || !min_y.is_finite()
            || !max_x.is_finite()
            || !max_y.is_finite()
            || max_x <= min_x
            || max_y <= min_y
        {
            return Ok(());
        }

        let target_w = self.pixmap.width() as f32;
        let target_h = self.pixmap.height() as f32;
        let lx0 = ((self.offset_x + min_x * self.scale).floor() - 2.0).clamp(0.0, target_w) as i32;
        let ly0 = ((self.offset_y + min_y * self.scale).floor() - 2.0).clamp(0.0, target_h) as i32;
        let lx1 = ((self.offset_x + max_x * self.scale).ceil() + 2.0).clamp(0.0, target_w) as i32;
        let ly1 = ((self.offset_y + max_y * self.scale).ceil() + 2.0).clamp(0.0, target_h) as i32;
        if lx1 <= lx0 || ly1 <= ly0 {
            return Ok(());
        }

        let lw = (lx1 - lx0) as u32;
        let lh = (ly1 - ly0) as u32;
        let mut layer_pixmap = Pixmap::new(lw, lh).ok_or_else(|| F10Error::RasterEmitFailed {
            reason: format!("failed to allocate offscreen opacity layer ({lw}x{lh})"),
        })?;

        let result = {
            let mut child = RenderTarget::new(
                &mut layer_pixmap,
                self.mask_pool,
                self.scale,
                self.offset_x - (lx0 as f32),
                self.offset_y - (ly0 as f32),
            );
            let res = f(&mut child);
            child.finish();
            res
        };
        result?;

        let composite_paint = PixmapPaint {
            opacity,
            blend_mode: BlendMode::SourceOver,
            quality: FilterQuality::Nearest,
        };
        self.pixmap.draw_pixmap(
            lx0,
            ly0,
            layer_pixmap.as_ref(),
            &composite_paint,
            Transform::identity(),
            self.clips.active(),
        );
        Ok(())
    }

    pub(super) fn fill_path_in_page(
        &mut self,
        path: &Path,
        paint: &Paint<'_>,
        fill_rule: FillRule,
    ) {
        self.pixmap.fill_path(
            path,
            paint,
            fill_rule,
            self.page_transform(),
            self.clips.active(),
        );
    }

    pub(super) fn stroke_path_in_page(&mut self, path: &Path, paint: &Paint<'_>, stroke: &Stroke) {
        self.pixmap.stroke_path(
            path,
            paint,
            stroke,
            self.page_transform(),
            self.clips.active(),
        );
    }
}

pub(super) fn solid_paint(color: Rgba) -> Paint<'static> {
    Paint {
        shader: Shader::SolidColor(Color::from_rgba8(color.r, color.g, color.b, color.a)),
        blend_mode: BlendMode::SourceOver,
        anti_alias: true,
        ..Paint::default()
    }
}

pub(super) fn make_fill_paint(
    fill: &BoundFill,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
) -> Option<Paint<'static>> {
    match classify_fill(fill, w, h) {
        ClassifiedFill::None => None,
        ClassifiedFill::Solid(rgba) => Some(solid_paint(rgba)),
        ClassifiedFill::LinearGradient { start, end, stops } => {
            let x1 = x + start.x * w;
            let y1 = y + start.y * h;
            let x2 = x + end.x * w;
            let y2 = y + end.y * h;
            if !x1.is_finite() || !y1.is_finite() || !x2.is_finite() || !y2.is_finite() {
                return None;
            }
            if x1 == x2 && y1 == y2 {
                return stops.last().map(|stop| solid_paint(stop.color));
            }
            let skia_stops: Vec<GradientStop> = stops
                .iter()
                .map(|stop| {
                    let pos = if stop.offset.is_finite() {
                        stop.offset.clamp(0.0, 1.0)
                    } else {
                        0.0
                    };
                    GradientStop::new(
                        pos,
                        Color::from_rgba8(stop.color.r, stop.color.g, stop.color.b, stop.color.a),
                    )
                })
                .collect();
            let shader = LinearGradient::new(
                SkiaPoint::from_xy(x1, y1),
                SkiaPoint::from_xy(x2, y2),
                skia_stops,
                SpreadMode::Pad,
                Transform::identity(),
            )?;
            Some(Paint {
                shader,
                blend_mode: BlendMode::SourceOver,
                anti_alias: true,
                ..Paint::default()
            })
        }
    }
}

/// Paints `Page.fill` across the full destination pixel viewport `(vx, vy, vw, vh)` with
/// `LinearGradient` start/end anchored to the placed page rect `(offset_x, offset_y, placed_w, placed_h)`.
pub(super) fn paint_page_fill(
    pixmap: &mut Pixmap,
    dest_rect: SkiaRect,
    placed_rect: [f32; 4],
    fill: &BoundFill,
) {
    let [px, py, pw, ph] = placed_rect;
    let Some(mut paint) = make_fill_paint(fill, px, py, pw, ph) else {
        return;
    };
    paint.anti_alias = false;
    pixmap.fill_rect(dest_rect, &paint, Transform::identity(), None);
}

pub(super) fn make_skia_stroke(side: BoundStrokeSide) -> Result<Stroke, F10Error> {
    let w = side.weight.get();
    if !w.is_finite() || w <= 0.0 {
        return Err(F10Error::RasterEmitFailed {
            reason: format!("invalid non-finite or non-positive stroke weight ({w})"),
        });
    }
    let dash = stroke_dash_pattern(side.style, w, EmitTarget::Raster)?
        .and_then(|pattern| StrokeDash::new(pattern.to_vec(), 0.0));
    Ok(Stroke {
        width: w,
        miter_limit: 10.0,
        line_cap: LineCap::Butt,
        line_join: LineJoin::Miter,
        dash,
    })
}

pub(super) fn rounded_rect_path(x: f32, y: f32, w: f32, h: f32, radius: f32) -> Option<Path> {
    if !x.is_finite() || !y.is_finite() || !w.is_finite() || !h.is_finite() || w <= 0.0 || h <= 0.0
    {
        return None;
    }
    let r = clamp_radius(radius, w, h);
    let mut pb = PathBuilder::new();
    if r == 0.0 {
        let rect = SkiaRect::from_xywh(x, y, w, h)?;
        pb.push_rect(rect);
        return pb.finish();
    }

    let x0 = x;
    let y0 = y;
    let x1 = x + w;
    let y1 = y + h;
    if !x1.is_finite() || !y1.is_finite() {
        return None;
    }
    let k = r * KAPPA;

    pb.move_to(x0 + r, y0);
    if x1 - r > x0 + r {
        pb.line_to(x1 - r, y0);
    }
    pb.cubic_to(x1 - r + k, y0, x1, y0 + r - k, x1, y0 + r);
    if y1 - r > y0 + r {
        pb.line_to(x1, y1 - r);
    }
    pb.cubic_to(x1, y1 - r + k, x1 - r + k, y1, x1 - r, y1);
    if x1 - r > x0 + r {
        pb.line_to(x0 + r, y1);
    }
    pb.cubic_to(x0 + r - k, y1, x0, y1 - r + k, x0, y1 - r);
    if y1 - r > y0 + r {
        pb.line_to(x0, y0 + r);
    }
    pb.cubic_to(x0, y0 + r - k, x0 + r - k, y0, x0 + r, y0);
    pb.close();
    pb.finish()
}

pub(super) fn circle_path(cx: f32, cy: f32, radius: f32) -> Option<Path> {
    if !cx.is_finite() || !cy.is_finite() || !radius.is_finite() || radius <= 0.0 {
        return None;
    }
    let left = cx - radius;
    let right = cx + radius;
    let top = cy - radius;
    let bottom = cy + radius;
    let k = radius * KAPPA;
    if !left.is_finite()
        || !right.is_finite()
        || !top.is_finite()
        || !bottom.is_finite()
        || !k.is_finite()
        || !(cx + k).is_finite()
        || !(cx - k).is_finite()
        || !(cy + k).is_finite()
        || !(cy - k).is_finite()
    {
        return None;
    }
    let mut pb = PathBuilder::new();
    pb.move_to(cx, top);
    pb.cubic_to(cx + k, top, right, cy - k, right, cy);
    pb.cubic_to(right, cy + k, cx + k, bottom, cx, bottom);
    pb.cubic_to(cx - k, bottom, left, cy + k, left, cy);
    pb.cubic_to(left, cy - k, cx - k, top, cx, top);
    pb.close();
    pb.finish()
}

pub(super) fn paint_rect_fill(
    target: &mut RenderTarget<'_>,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    clamped_radius: f32,
    fill: &BoundFill,
) {
    if w <= 0.0 || h <= 0.0 {
        return;
    }
    let Some(path) = rounded_rect_path(x, y, w, h, clamped_radius) else {
        return;
    };
    let Some(paint) = make_fill_paint(fill, x, y, w, h) else {
        return;
    };
    target.fill_path_in_page(&path, &paint, FillRule::Winding);
}

pub(super) fn paint_box_stroke(
    target: &mut RenderTarget<'_>,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    clamped_radius: f32,
    stroke: &BoundBoxStroke,
) -> Result<(), F10Error> {
    match stroke {
        BoundBoxStroke::Uniform(side) => {
            let weight = side.weight.get();
            if !weight.is_finite() || weight <= 0.0 || w <= 0.0 || h <= 0.0 {
                return Ok(());
            }
            if is_degenerate_uniform_stroke(weight, w, h) {
                if let Some(outer_path) = rounded_rect_path(x, y, w, h, clamped_radius) {
                    let paint = solid_paint(side.color);
                    target.fill_path_in_page(&outer_path, &paint, FillRule::Winding);
                }
                return Ok(());
            }
            let half = weight * 0.5;
            let iw = w - weight;
            let ih = h - weight;
            let inner_radius = (clamped_radius - half).max(0.0);
            if let Some(inner_path) = rounded_rect_path(x + half, y + half, iw, ih, inner_radius) {
                let skia_stroke = make_skia_stroke(*side)?;
                let paint = solid_paint(side.color);
                target.stroke_path_in_page(&inner_path, &paint, &skia_stroke);
            }
            Ok(())
        }
        BoundBoxStroke::PerSide(sides) => {
            if let Some(top) = sides.top
                && w > 0.0
                && top.weight.is_positive()
            {
                let y_line = y + top.weight.get() * 0.5;
                draw_line_segment(target, (x, y_line), (x + w, y_line), top)?;
            }
            if let Some(right) = sides.right
                && h > 0.0
                && right.weight.is_positive()
            {
                let x_line = x + w - right.weight.get() * 0.5;
                draw_line_segment(target, (x_line, y), (x_line, y + h), right)?;
            }
            if let Some(bottom) = sides.bottom
                && w > 0.0
                && bottom.weight.is_positive()
            {
                let y_line = y + h - bottom.weight.get() * 0.5;
                draw_line_segment(target, (x, y_line), (x + w, y_line), bottom)?;
            }
            if let Some(left) = sides.left
                && h > 0.0
                && left.weight.is_positive()
            {
                let x_line = x + left.weight.get() * 0.5;
                draw_line_segment(target, (x_line, y), (x_line, y + h), left)?;
            }
            Ok(())
        }
    }
}

pub(super) fn draw_line_segment(
    target: &mut RenderTarget<'_>,
    start: (f32, f32),
    end: (f32, f32),
    side: BoundStrokeSide,
) -> Result<(), F10Error> {
    let (x1, y1) = start;
    let (x2, y2) = end;
    if !side.weight.is_positive()
        || !x1.is_finite()
        || !y1.is_finite()
        || !x2.is_finite()
        || !y2.is_finite()
    {
        return Ok(());
    }
    if x1 == x2 && y1 == y2 {
        return Ok(());
    }
    let skia_stroke = make_skia_stroke(side)?;
    let mut pb = PathBuilder::new();
    pb.move_to(x1, y1);
    pb.line_to(x2, y2);
    let Some(path) = pb.finish() else {
        return Ok(());
    };
    let paint = solid_paint(side.color);
    target.stroke_path_in_page(&path, &paint, &skia_stroke);
    Ok(())
}

pub(super) fn draw_arrowed_segment(
    target: &mut RenderTarget<'_>,
    start: (f32, f32),
    end: (f32, f32),
    side: BoundStrokeSide,
    start_arrow: ArrowHead,
    end_arrow: ArrowHead,
) -> Result<(), F10Error> {
    if start_arrow.is_none() && end_arrow.is_none() {
        return draw_line_segment(target, start, end, side);
    }
    if !side.weight.is_positive() {
        return Ok(());
    }

    let trimmed = trim_arrowed_segment(
        start,
        end,
        side.weight.get(),
        start_arrow,
        end_arrow,
        EmitTarget::Raster,
    )?;

    if let Some((s, e)) = trimmed.shaft {
        draw_line_segment(target, s, e, side)?;
    }
    if let Some(tri) = trimmed.start_head {
        draw_triangle_vertices(target, tri, side.color);
    }
    if let Some(tri) = trimmed.end_head {
        draw_triangle_vertices(target, tri, side.color);
    }
    Ok(())
}

pub(super) fn paint_connector_polyline(
    target: &mut RenderTarget<'_>,
    render_points: &[Point],
    side: BoundStrokeSide,
    start_arrow: ArrowHead,
    end_arrow: ArrowHead,
) -> Result<(), F10Error> {
    if !side.weight.is_positive() || render_points.len() < 2 {
        return Ok(());
    }
    if let [p0, p1] = render_points {
        return draw_arrowed_segment(
            target,
            (p0.x.get(), p0.y.get()),
            (p1.x.get(), p1.y.get()),
            side,
            start_arrow,
            end_arrow,
        );
    }

    let trimmed = trim_connector_polyline(
        render_points,
        side.weight.get(),
        start_arrow,
        end_arrow,
        EmitTarget::Raster,
    )?;

    if let [first, rest @ ..] = trimmed.shaft_points.as_slice()
        && !rest.is_empty()
    {
        let skia_stroke = make_skia_stroke(side)?;
        let mut pb = PathBuilder::new();
        pb.move_to(first.0, first.1);
        for &(x, y) in rest {
            pb.line_to(x, y);
        }
        if let Some(path) = pb.finish() {
            let paint = solid_paint(side.color);
            target.stroke_path_in_page(&path, &paint, &skia_stroke);
        }
    }

    if let Some(tri) = trimmed.start_head {
        draw_triangle_vertices(target, tri, side.color);
    }
    if let Some(tri) = trimmed.end_head {
        draw_triangle_vertices(target, tri, side.color);
    }
    Ok(())
}

fn draw_triangle_vertices(target: &mut RenderTarget<'_>, verts: [(f32, f32); 3], color: Rgba) {
    let [(v0x, v0y), (v1x, v1y), (v2x, v2y)] = verts;
    let mut pb = PathBuilder::new();
    pb.move_to(v0x, v0y);
    pb.line_to(v1x, v1y);
    pb.line_to(v2x, v2y);
    pb.close();
    let Some(path) = pb.finish() else {
        return;
    };
    let paint = solid_paint(color);
    target.fill_path_in_page(&path, &paint, FillRule::Winding);
}

fn build_premultiplied_pixmap(decoded: &DecodedRasterPixels) -> Result<Pixmap, F10Error> {
    let mut pixmap =
        Pixmap::new(decoded.width, decoded.height).ok_or_else(|| F10Error::RasterEmitFailed {
            reason: format!(
                "failed to allocate decoded raster pixmap ({}x{})",
                decoded.width, decoded.height
            ),
        })?;

    let dst = pixmap.pixels_mut();
    let pixel_count = dst.len();
    match decoded.format {
        DecodedPixelFormat::Gray8 => {
            if decoded.pixels.len() != pixel_count {
                return Err(F10Error::RasterEmitFailed {
                    reason: format!(
                        "decoded Gray8 pixel length ({}) does not match {}x{}",
                        decoded.pixels.len(),
                        decoded.width,
                        decoded.height
                    ),
                });
            }
            for (out, &g) in dst.iter_mut().zip(&decoded.pixels) {
                *out = ColorU8::from_rgba(g, g, g, 255).premultiply();
            }
        }
        DecodedPixelFormat::Rgb8 => {
            if decoded.pixels.len() != pixel_count.saturating_mul(3) {
                return Err(F10Error::RasterEmitFailed {
                    reason: format!(
                        "decoded Rgb8 pixel length ({}) does not match {}x{}x3",
                        decoded.pixels.len(),
                        decoded.width,
                        decoded.height
                    ),
                });
            }
            for (out, &[r, g, b]) in dst.iter_mut().zip(decoded.pixels.as_chunks::<3>().0) {
                *out = ColorU8::from_rgba(r, g, b, 255).premultiply();
            }
        }
        DecodedPixelFormat::Rgba8 => {
            if decoded.pixels.len() != pixel_count.saturating_mul(4) {
                return Err(F10Error::RasterEmitFailed {
                    reason: format!(
                        "decoded Rgba8 pixel length ({}) does not match {}x{}x4",
                        decoded.pixels.len(),
                        decoded.width,
                        decoded.height
                    ),
                });
            }
            for (out, &[r, g, b, a]) in dst.iter_mut().zip(decoded.pixels.as_chunks::<4>().0) {
                *out = ColorU8::from_rgba(r, g, b, a).premultiply();
            }
        }
    }

    Ok(pixmap)
}

fn decode_raster_asset_pixmap(asset: &BoundImageAsset) -> Result<Pixmap, F10Error> {
    let raw = asset.raw_bytes.as_ref();
    let decoded = match asset.format {
        ImageFormat::Png => decode_png_pixels(raw),
        ImageFormat::Jpeg => decode_jpeg_pixels(raw),
        ImageFormat::Webp => decode_webp_pixels(raw),
        ImageFormat::Svg => Err("SVG asset dispatched to raster image decoder".to_owned()),
    }
    .map_err(|reason| F10Error::RasterEmitFailed {
        reason: format!("failed to decode image `{}`: {reason}", asset.key),
    })?;
    build_premultiplied_pixmap(&decoded)
}

/// Borrowed draw request for blitting a cached raster image asset.
pub(super) struct RasterImageDrawRequest<'a> {
    pub asset_id: ImageAssetId,
    pub asset: &'a BoundImageAsset,
    pub orientation: ExifOrientation,
    pub fit: ImageFit,
    pub slot_rect: [f32; 4],
    pub draw_rect: [f32; 4],
}

/// Blits a raster `BoundImageAsset` using a lazy `ImageAssetId -> Option<Pixmap>` cache,
/// EXIF `1..=8` orientation matrix parity, `FilterQuality::Bilinear`, and `fit: "cover"` clipping.
pub(super) fn paint_raster_image(
    target: &mut RenderTarget<'_>,
    raster_images: &mut IndexMap<ImageAssetId, Option<Pixmap>>,
    req: RasterImageDrawRequest<'_>,
) -> Result<(), F10Error> {
    if !raster_images.contains_key(&req.asset_id) {
        let pixmap = decode_raster_asset_pixmap(req.asset)?;
        raster_images.insert(req.asset_id, Some(pixmap));
    }

    let Some(src_pixmap) = raster_images.get(&req.asset_id).and_then(Option::as_ref) else {
        return Ok(());
    };

    let [rx, ry, rw, rh] = req.slot_rect;
    let [dx, dy, dw, dh] = req.draw_rect;

    let exif = exif_image_transform(req.orientation, dx, dy, dw, dh);
    let exif_ts = Transform::from_row(exif.sx, exif.ky, exif.kx, exif.sy, exif.tx, exif.ty);
    let img_scale = Transform::from_scale(
        exif.raw_w / (src_pixmap.width() as f32),
        exif.raw_h / (src_pixmap.height() as f32),
    );
    let full_ts = target
        .page_transform()
        .pre_concat(exif_ts)
        .pre_concat(img_scale);
    if !full_ts.is_finite() {
        return Err(F10Error::RasterEmitFailed {
            reason: format!(
                "image `{}` transform ({dx}, {dy}, {dw} x {dh}) overflows coordinate space",
                req.asset.key
            ),
        });
    }

    let paint = PixmapPaint {
        opacity: 1.0,
        blend_mode: BlendMode::SourceOver,
        quality: FilterQuality::Bilinear,
    };

    match req.fit {
        ImageFit::Cover => {
            let Some(clip_path) = rounded_rect_path(rx, ry, rw, rh, 0.0) else {
                return Err(F10Error::RasterEmitFailed {
                    reason: format!("failed to build cover clip path ({rx}, {ry}, {rw} x {rh})"),
                });
            };
            let page_ts = target.page_transform();
            target.with_clip_path(&clip_path, FillRule::Winding, page_ts, |t| {
                t.pixmap
                    .draw_pixmap(0, 0, src_pixmap.as_ref(), &paint, full_ts, t.clips.active());
                Ok(())
            })
        }
        ImageFit::Contain | ImageFit::Fill => {
            target.pixmap.draw_pixmap(
                0,
                0,
                src_pixmap.as_ref(),
                &paint,
                full_ts,
                target.clips.active(),
            );
            Ok(())
        }
    }
}

/// Borrowed draw request for rendering an isolated external SVG image via `resvg`.
#[cfg(feature = "svg")]
pub(super) struct SvgImageDrawRequest<'a> {
    pub asset_key: &'a str,
    pub tree: &'a usvg::Tree,
    pub has_visible_content: bool,
    pub fit: ImageFit,
    pub slot_rect: [f32; 4],
    pub draw_rect: [f32; 4],
}

/// Renders an external `usvg::Tree` via `resvg::render` into a tight-bbox isolated transparent
/// offscreen `Pixmap` and composites it onto `target` with viewport + `fit: "cover"` + active
/// rounded-clip parity.
#[cfg(feature = "svg")]
pub(super) fn paint_svg_image(
    target: &mut RenderTarget<'_>,
    req: SvgImageDrawRequest<'_>,
) -> Result<(), F10Error> {
    if !req.has_visible_content {
        return Ok(());
    }

    let [rx, ry, rw, rh] = req.slot_rect;
    let [dx, dy, dw, dh] = req.draw_rect;
    let tree_w = req.tree.size().width();
    let tree_h = req.tree.size().height();
    if !tree_w.is_finite() || !tree_h.is_finite() || tree_w <= 0.0 || tree_h <= 0.0 {
        return Err(F10Error::RasterEmitFailed {
            reason: format!(
                "SVG `{}` has invalid size ({tree_w} x {tree_h})",
                req.asset_key
            ),
        });
    }

    let px_l = target.offset_x + dx * target.scale;
    let px_t = target.offset_y + dy * target.scale;
    let px_r = target.offset_x + (dx + dw) * target.scale;
    let px_b = target.offset_y + (dy + dh) * target.scale;

    let (clip_l, clip_t, clip_r, clip_b) = match req.fit {
        ImageFit::Cover => {
            let slot_l = target.offset_x + rx * target.scale;
            let slot_t = target.offset_y + ry * target.scale;
            let slot_r = target.offset_x + (rx + rw) * target.scale;
            let slot_b = target.offset_y + (ry + rh) * target.scale;
            (
                px_l.max(slot_l),
                px_t.max(slot_t),
                px_r.min(slot_r),
                px_b.min(slot_b),
            )
        }
        ImageFit::Contain | ImageFit::Fill => (px_l, px_t, px_r, px_b),
    };

    if !clip_l.is_finite()
        || !clip_t.is_finite()
        || !clip_r.is_finite()
        || !clip_b.is_finite()
        || clip_r <= clip_l
        || clip_b <= clip_t
    {
        return Ok(());
    }

    let target_w = target.pixmap.width() as f32;
    let target_h = target.pixmap.height() as f32;
    let ix0 = clip_l.floor().clamp(0.0, target_w) as i32;
    let iy0 = clip_t.floor().clamp(0.0, target_h) as i32;
    let ix1 = clip_r.ceil().clamp(0.0, target_w) as i32;
    let iy1 = clip_b.ceil().clamp(0.0, target_h) as i32;
    if ix1 <= ix0 || iy1 <= iy0 {
        return Ok(());
    }

    let pw = (ix1 - ix0) as u32;
    let ph = (iy1 - iy0) as u32;
    let mut svg_pixmap = Pixmap::new(pw, ph).ok_or_else(|| F10Error::RasterEmitFailed {
        reason: format!(
            "failed to allocate SVG offscreen pixmap ({pw}x{ph}) for `{}`",
            req.asset_key
        ),
    })?;

    let svg_sx = dw * target.scale / tree_w;
    let svg_sy = dh * target.scale / tree_h;
    let svg_ts = Transform::from_row(
        svg_sx,
        0.0,
        0.0,
        svg_sy,
        px_l - (ix0 as f32),
        px_t - (iy0 as f32),
    );
    if !svg_ts.is_finite() {
        return Err(F10Error::RasterEmitFailed {
            reason: format!("SVG `{}` placement transform overflows f32", req.asset_key),
        });
    }

    resvg::render(req.tree, svg_ts, &mut svg_pixmap.as_mut());

    let paint = PixmapPaint {
        opacity: 1.0,
        blend_mode: BlendMode::SourceOver,
        quality: FilterQuality::Nearest,
    };

    let exact_integer_aligned = clip_l == (ix0 as f32)
        && clip_t == (iy0 as f32)
        && clip_r == (ix1 as f32)
        && clip_b == (iy1 as f32);

    if exact_integer_aligned {
        target.pixmap.draw_pixmap(
            ix0,
            iy0,
            svg_pixmap.as_ref(),
            &paint,
            Transform::identity(),
            target.clips.active(),
        );
        Ok(())
    } else {
        let Some(clip_path) =
            rounded_rect_path(clip_l, clip_t, clip_r - clip_l, clip_b - clip_t, 0.0)
        else {
            return Ok(());
        };
        target.with_clip_path(&clip_path, FillRule::Winding, Transform::identity(), |t| {
            t.pixmap.draw_pixmap(
                ix0,
                iy0,
                svg_pixmap.as_ref(),
                &paint,
                Transform::identity(),
                t.clips.active(),
            );
            Ok(())
        })
    }
}
