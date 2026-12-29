//! Low-level `tiny-skia` paint primitives, pooled clip masks, isolated opacity layers,
//! cached premultiplied raster image blitting (EXIF `1..=8`), and isolated `resvg` SVG blitting.

use std::fmt;

use indexmap::IndexMap;
use tiny_skia::{
    BlendMode, Color, ColorU8, FillRule, FilterQuality, GradientStop, LineCap, LineJoin,
    LinearGradient, Mask, Paint, Path, PathBuilder, Pixmap, PixmapPaint, Point as SkiaPoint,
    Rect as SkiaRect, Shader, SpreadMode, Stroke, StrokeDash, Transform,
};

use crate::charts::tag::ChartGeometryAnchor;
use crate::compiler::bind::{
    BoundBoxStroke, BoundFill, BoundImageAsset, BoundStrokeSide, ImageAssetId,
};
use crate::compiler::emit::common::{
    ClassifiedFill, KAPPA, clamp_radius, classify_fill, exif_image_transform,
    is_degenerate_uniform_stroke, stroke_dash_pattern, trim_arrowed_segment,
    trim_connector_polyline,
};
use crate::compiler::emit::frame::{EmphasisFillBlend, Transform2D, TransformAnchor};
use crate::compiler::emit::{MAX_RASTER_CANVAS_BYTES, MAX_RASTER_EDGE_PX};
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
pub(super) fn premultiply_u8(c: u8, a: u8) -> u8 {
    let prod = u32::from(c) * u32::from(a) + 128;
    ((prod + (prod >> 8)) >> 8) as u8
}

/// Pre-blends `color` over opaque `#FFFFFF` using `tiny-skia`'s exact `SourceOver` rounding.
#[inline]
pub(super) fn preblend_rgba_over_white(color: Rgba) -> Rgba {
    if color.a == 255 {
        return color;
    }
    let inv = 255 - color.a;
    Rgba {
        r: premultiply_u8(color.r, color.a).saturating_add(inv),
        g: premultiply_u8(color.g, color.a).saturating_add(inv),
        b: premultiply_u8(color.b, color.a).saturating_add(inv),
        a: 255,
    }
}

fn srgb_channel_to_linear(c: f64) -> f64 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

fn srgb_relative_luminance(r_srgb: f64, g_srgb: f64, b_srgb: f64) -> f64 {
    let r = srgb_channel_to_linear(r_srgb.clamp(0.0, 1.0));
    let g = srgb_channel_to_linear(g_srgb.clamp(0.0, 1.0));
    let b = srgb_channel_to_linear(b_srgb.clamp(0.0, 1.0));
    0.2126 * r + 0.7152 * g + 0.0722 * b
}

/// Resolves `EmphasisFillBlend` to a deterministic `tiny_skia::BlendMode`.
///
/// `Auto` computes WCAG sRGB relative luminance `L` in `f64` from `page_fill` pre-blended over
/// `#FFFFFF` (`None` -> `#FFFFFF`; `LinearGradient` -> mean pre-blended stop RGB):
/// `L < 0.5` -> `BlendMode::Screen`, `L >= 0.5` -> `BlendMode::Multiply`.
pub(super) fn resolve_emphasis_fill_blend(
    fill_blend: EmphasisFillBlend,
    page_fill: Option<&BoundFill>,
) -> BlendMode {
    match fill_blend {
        EmphasisFillBlend::Multiply => BlendMode::Multiply,
        EmphasisFillBlend::Screen => BlendMode::Screen,
        EmphasisFillBlend::SourceOver => BlendMode::SourceOver,
        EmphasisFillBlend::Auto => {
            let (r, g, b) = match page_fill {
                None => (1.0_f64, 1.0_f64, 1.0_f64),
                Some(BoundFill::Solid(rgba)) => {
                    let c = preblend_rgba_over_white(*rgba);
                    (
                        f64::from(c.r) / 255.0,
                        f64::from(c.g) / 255.0,
                        f64::from(c.b) / 255.0,
                    )
                }
                Some(BoundFill::LinearGradient { stops, .. }) => {
                    if stops.is_empty() {
                        (1.0_f64, 1.0_f64, 1.0_f64)
                    } else {
                        let n = stops.len() as f64;
                        let mut sr = 0.0_f64;
                        let mut sg = 0.0_f64;
                        let mut sb = 0.0_f64;
                        for stop in stops {
                            let c = preblend_rgba_over_white(stop.color);
                            sr += f64::from(c.r) / 255.0;
                            sg += f64::from(c.g) / 255.0;
                            sb += f64::from(c.b) / 255.0;
                        }
                        (sr / n, sg / n, sb / n)
                    }
                }
            };
            if srgb_relative_luminance(r, g, b) < 0.5 {
                BlendMode::Screen
            } else {
                BlendMode::Multiply
            }
        }
    }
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

    pub(super) fn push_mask(&mut self, mask: Mask) {
        self.masks.push(mask);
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
/// resting `base_scale`, cumulative page-`pt` -> pixel affine `page_transform`, and baseline-Y snap flag.
pub(super) struct RenderTarget<'a> {
    pub(super) pixmap: &'a mut Pixmap,
    pub(super) clips: ClipStack,
    pub(super) mask_pool: &'a mut MaskPool,
    pub(super) base_scale: f32,
    pub(super) page_transform: Transform,
    pub(super) snap_baseline_y: bool,
}

impl<'a> RenderTarget<'a> {
    #[cfg(test)]
    pub(super) fn new(
        pixmap: &'a mut Pixmap,
        mask_pool: &'a mut MaskPool,
        base_scale: f32,
        offset_x: f32,
        offset_y: f32,
    ) -> Self {
        Self::with_transform(
            pixmap,
            mask_pool,
            base_scale,
            Transform::from_row(base_scale, 0.0, 0.0, base_scale, offset_x, offset_y),
            true,
        )
    }

    pub(super) fn with_transform(
        pixmap: &'a mut Pixmap,
        mask_pool: &'a mut MaskPool,
        base_scale: f32,
        page_transform: Transform,
        snap_baseline_y: bool,
    ) -> Self {
        Self {
            pixmap,
            clips: ClipStack::new(),
            mask_pool,
            base_scale,
            page_transform,
            snap_baseline_y,
        }
    }

    pub(super) fn finish(mut self) {
        self.clips.drain_to_pool(self.mask_pool);
    }

    pub(super) fn page_transform(&self) -> Transform {
        self.page_transform
    }

    /// Returns `true` when `page_transform` has zero rotation/skew and matches resting `base_scale`.
    pub(super) fn is_axis_aligned_unscaled(&self) -> bool {
        self.page_transform.sx == self.base_scale
            && self.page_transform.sy == self.base_scale
            && self.page_transform.kx == 0.0
            && self.page_transform.ky == 0.0
    }

    pub(super) fn with_page_transform<F>(
        &mut self,
        local: Transform,
        unsnap_baseline_y: bool,
        f: F,
    ) -> Result<(), F10Error>
    where
        F: FnOnce(&mut Self) -> Result<(), F10Error>,
    {
        let prev_ts = self.page_transform;
        let prev_snap = self.snap_baseline_y;
        self.page_transform = prev_ts.pre_concat(local);
        if unsnap_baseline_y {
            self.snap_baseline_y = false;
        }
        let result = f(self);
        self.page_transform = prev_ts;
        self.snap_baseline_y = prev_snap;
        result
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

    /// Pushes a precomputed clip `Mask` (already intersected with any parent clip) onto the
    /// active `ClipStack`, popping and returning it to `mask_pool` on both `Ok` and `Err`.
    pub(super) fn with_clip_mask<F>(&mut self, mask: Mask, f: F) -> Result<(), F10Error>
    where
        F: FnOnce(&mut Self) -> Result<(), F10Error>,
    {
        self.clips.push_mask(mask);
        let result = f(self);
        self.clips.pop(self.mask_pool);
        result
    }

    /// Executes `f` inside a tight-bbox transparent offscreen `Pixmap` covering all 4 transformed
    /// corners of `page_bbox` (`[min_x, min_y, max_x, max_y]` in page `pt`) expanded by `+2px` AA
    /// margin, then composites once onto `self` with `opacity` and `BlendMode::SourceOver`.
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

        let Some([px_min_x, px_min_y, px_max_x, px_max_y]) =
            transform_bbox_corners(self.page_transform, page_bbox)
        else {
            return Ok(());
        };

        let target_w = self.pixmap.width() as f32;
        let target_h = self.pixmap.height() as f32;
        let lx0 = (px_min_x.floor() - 2.0).clamp(0.0, target_w) as i32;
        let ly0 = (px_min_y.floor() - 2.0).clamp(0.0, target_h) as i32;
        let lx1 = (px_max_x.ceil() + 2.0).clamp(0.0, target_w) as i32;
        let ly1 = (px_max_y.ceil() + 2.0).clamp(0.0, target_h) as i32;
        if lx1 <= lx0 || ly1 <= ly0 {
            return Ok(());
        }

        let lw = (lx1 - lx0) as u32;
        let lh = (ly1 - ly0) as u32;
        let mut layer_pixmap = Pixmap::new(lw, lh).ok_or_else(|| F10Error::RasterEmitFailed {
            reason: format!("failed to allocate offscreen opacity layer ({lw}x{lh})"),
        })?;

        let child_ts = self
            .page_transform
            .post_translate(-(lx0 as f32), -(ly0 as f32));
        let result = {
            let mut child = RenderTarget::with_transform(
                &mut layer_pixmap,
                self.mask_pool,
                self.base_scale,
                child_ts,
                self.snap_baseline_y,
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

/// Maps all 4 corners of `bbox = [min_x, min_y, max_x, max_y]` through `ts`, returning their tight AABB.
pub(super) fn transform_bbox_corners(ts: Transform, bbox: [f32; 4]) -> Option<[f32; 4]> {
    let [min_x, min_y, max_x, max_y] = bbox;
    let mut pts = [
        SkiaPoint::from_xy(min_x, min_y),
        SkiaPoint::from_xy(max_x, min_y),
        SkiaPoint::from_xy(min_x, max_y),
        SkiaPoint::from_xy(max_x, max_y),
    ];
    ts.map_points(&mut pts);
    let mut x0 = f32::INFINITY;
    let mut y0 = f32::INFINITY;
    let mut x1 = f32::NEG_INFINITY;
    let mut y1 = f32::NEG_INFINITY;
    for pt in pts {
        if !pt.x.is_finite() || !pt.y.is_finite() {
            return None;
        }
        x0 = x0.min(pt.x);
        y0 = y0.min(pt.y);
        x1 = x1.max(pt.x);
        y1 = y1.max(pt.y);
    }
    Some([x0, y0, x1, y1])
}

/// Resolves the page-space `(ax, ay)` pivot for `TransformAnchor` given resting `bbox` and optional chart anchor.
pub(super) fn resolve_anchor_point(
    anchor: TransformAnchor,
    bbox: [f32; 4],
    chart_anchor: Option<(ChartGeometryAnchor, f32, f32)>,
) -> (f32, f32) {
    let [min_x, min_y, max_x, max_y] = bbox;
    let bbox_cx = (min_x + max_x) * 0.5;
    let bbox_cy = (min_y + max_y) * 0.5;
    match anchor {
        TransformAnchor::Center {} => match chart_anchor {
            Some((ChartGeometryAnchor::Center(pt), ox, oy)) => (ox + pt.x.get(), oy + pt.y.get()),
            Some((ChartGeometryAnchor::BaselineY(_) | ChartGeometryAnchor::BaselineX(_), _, _))
            | None => (bbox_cx, bbox_cy),
        },
        TransformAnchor::Baseline {} => match chart_anchor {
            Some((ChartGeometryAnchor::BaselineY(y), _, oy)) => (bbox_cx, oy + y.get()),
            Some((ChartGeometryAnchor::BaselineX(x), ox, _)) => (ox + x.get(), bbox_cy),
            Some((ChartGeometryAnchor::Center(pt), ox, oy)) => (ox + pt.x.get(), oy + pt.y.get()),
            None => (bbox_cx, max_y),
        },
    }
}

/// Builds the axis-aligned page-space affine matrix `T(tx + ax, ty + ay) * S(sx, sy) * T(-ax, -ay)`.
///
/// Returns `None` when `t.is_identity()` to avoid `ax - ax` floating-point drift at rest.
pub(super) fn build_transform_2d(t: Transform2D, anchor_pt: (f32, f32)) -> Option<Transform> {
    if t.is_identity() {
        return None;
    }
    if t.scale_x == 1.0 && t.scale_y == 1.0 {
        return Some(Transform::from_translate(t.translate_x, t.translate_y));
    }
    let (ax, ay) = anchor_pt;
    let ts = Transform::from_translate(t.translate_x + ax, t.translate_y + ay)
        .pre_scale(t.scale_x, t.scale_y)
        .pre_translate(-ax, -ay);
    Some(ts)
}

/// Conservative page-space padding covering stroke half-width and any start/end arrowheads.
pub(super) fn arrow_extent_pad(weight: f32, start_arrow: ArrowHead, end_arrow: ArrowHead) -> f32 {
    let w64 = f64::from(weight.max(0.0));
    let mut pad = w64 * 0.5;
    for head in [start_arrow, end_arrow] {
        if let Some(dims) = head.dimensions(w64) {
            pad = pad.max(dims.width * 0.5).max(dims.length);
        }
    }
    pad as f32
}

/// Parameters for `with_override_scope`, separating resting `anchor_bbox` (used for
/// `TransformAnchor` pivot resolution) from expanded `layer_bbox` (used for tight-bbox
/// `with_opacity_layer` allocation so transformed descendants are never clipped).
#[derive(Clone, Copy)]
pub(super) struct OverrideScope {
    pub opacity: f32,
    pub transform: Option<Transform2D>,
    pub anchor_bbox: [f32; 4],
    pub layer_bbox: [f32; 4],
}

impl OverrideScope {
    pub(super) const fn uniform(
        opacity: f32,
        transform: Option<Transform2D>,
        bbox: [f32; 4],
    ) -> Self {
        Self {
            opacity,
            transform,
            anchor_bbox: bbox,
            layer_bbox: bbox,
        }
    }
}

/// Applies `Transform2D -> opacity` in canonical order.
pub(super) fn with_override_scope<F>(
    target: &mut RenderTarget<'_>,
    scope: OverrideScope,
    draw: F,
) -> Result<(), F10Error>
where
    F: FnOnce(&mut RenderTarget<'_>) -> Result<(), F10Error>,
{
    if scope.opacity <= 0.0 || scope.transform.is_some_and(|t| t.is_singular()) {
        return Ok(());
    }

    let apply_opacity = |t: &mut RenderTarget<'_>| -> Result<(), F10Error> {
        if scope.opacity < 1.0 {
            t.with_opacity_layer(scope.opacity, scope.layer_bbox, draw)
        } else {
            draw(t)
        }
    };

    if let Some(tr) = scope.transform {
        let anchor_pt = resolve_anchor_point(tr.anchor, scope.anchor_bbox, None);
        if let Some(local_ts) = build_transform_2d(tr, anchor_pt) {
            return target.with_page_transform(local_ts, tr.unsnaps_baseline_y(), apply_opacity);
        }
    }
    apply_opacity(target)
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
    mask: Option<&Mask>,
) {
    let [px, py, pw, ph] = placed_rect;
    let Some(mut paint) = make_fill_paint(fill, px, py, pw, ph) else {
        return;
    };
    paint.anti_alias = false;
    pixmap.fill_rect(dest_rect, &paint, Transform::identity(), mask);
}

/// Builds an opaque `Paint` matching the effective page background (`Page.fill` pre-blended over
/// `#FFFFFF`, or `#FFFFFF` when `Page.fill` is `None`), with `LinearGradient` anchored to
/// `placed_rect` (camera-mapped when zoomed).
pub(super) fn make_effective_page_fill_paint(
    fill: Option<&BoundFill>,
    placed_rect: [f32; 4],
) -> Paint<'static> {
    let opaque_white = || Paint {
        shader: Shader::SolidColor(Color::WHITE),
        blend_mode: BlendMode::SourceOver,
        anti_alias: false,
        ..Paint::default()
    };
    let Some(fill) = fill else {
        return opaque_white();
    };
    let [px, py, pw, ph] = placed_rect;
    match classify_fill(fill, pw, ph) {
        ClassifiedFill::None => opaque_white(),
        ClassifiedFill::Solid(rgba) => {
            let mut paint = solid_paint(preblend_rgba_over_white(rgba));
            paint.anti_alias = false;
            paint
        }
        ClassifiedFill::LinearGradient { start, end, stops } => {
            let x1 = px + start.x * pw;
            let y1 = py + start.y * ph;
            let x2 = px + end.x * pw;
            let y2 = py + end.y * ph;
            if !x1.is_finite() || !y1.is_finite() || !x2.is_finite() || !y2.is_finite() {
                return opaque_white();
            }
            if x1 == x2 && y1 == y2 {
                return stops.last().map_or_else(opaque_white, |stop| {
                    let mut paint = solid_paint(preblend_rgba_over_white(stop.color));
                    paint.anti_alias = false;
                    paint
                });
            }
            let skia_stops: Vec<GradientStop> = stops
                .iter()
                .map(|stop| {
                    let pos = if stop.offset.is_finite() {
                        stop.offset.clamp(0.0, 1.0)
                    } else {
                        0.0
                    };
                    let c = preblend_rgba_over_white(stop.color);
                    GradientStop::new(pos, Color::from_rgba8(c.r, c.g, c.b, c.a))
                })
                .collect();
            let Some(shader) = LinearGradient::new(
                SkiaPoint::from_xy(x1, y1),
                SkiaPoint::from_xy(x2, y2),
                skia_stops,
                SpreadMode::Pad,
                Transform::identity(),
            ) else {
                return opaque_white();
            };
            Paint {
                shader,
                blend_mode: BlendMode::SourceOver,
                anti_alias: false,
                ..Paint::default()
            }
        }
    }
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

pub(super) fn push_rounded_rect(
    pb: &mut PathBuilder,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    radius: f32,
) -> bool {
    if !x.is_finite() || !y.is_finite() || !w.is_finite() || !h.is_finite() || w <= 0.0 || h <= 0.0
    {
        return false;
    }
    let r = clamp_radius(radius, w, h);
    if r == 0.0 {
        let Some(rect) = SkiaRect::from_xywh(x, y, w, h) else {
            return false;
        };
        pb.push_rect(rect);
        return true;
    }

    let x0 = x;
    let y0 = y;
    let x1 = x + w;
    let y1 = y + h;
    if !x1.is_finite() || !y1.is_finite() {
        return false;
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
    true
}

pub(super) fn rounded_rect_path(x: f32, y: f32, w: f32, h: f32, radius: f32) -> Option<Path> {
    let mut pb = PathBuilder::new();
    if push_rounded_rect(&mut pb, x, y, w, h, radius) {
        pb.finish()
    } else {
        None
    }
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

pub(super) fn draw_triangle_vertices(
    target: &mut RenderTarget<'_>,
    verts: [(f32, f32); 3],
    color: Rgba,
) {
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

pub(super) fn build_premultiplied_pixmap(
    decoded: &DecodedRasterPixels,
) -> Result<Pixmap, F10Error> {
    if decoded.width > MAX_RASTER_EDGE_PX || decoded.height > MAX_RASTER_EDGE_PX {
        return Err(F10Error::RasterEmitFailed {
            reason: format!(
                "decoded raster image ({}x{}) exceeds raster limit ({MAX_RASTER_EDGE_PX}px max edge)",
                decoded.width, decoded.height
            ),
        });
    }
    let rgba_bytes = u64::from(decoded.width)
        .checked_mul(u64::from(decoded.height))
        .and_then(|pixels| pixels.checked_mul(4));
    if rgba_bytes.is_none_or(|bytes| bytes > MAX_RASTER_CANVAS_BYTES as u64) {
        return Err(F10Error::RasterEmitFailed {
            reason: format!(
                "decoded raster image ({}x{}) exceeds raster byte limit ({MAX_RASTER_CANVAS_BYTES} bytes)",
                decoded.width, decoded.height
            ),
        });
    }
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
/// EXIF `1..=8` orientation matrix parity, `FilterQuality::Bilinear`, and strict `slot_rect`
/// clipping under `fit: "cover"`.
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

    let needs_slot_clip = match req.fit {
        ImageFit::Cover => true,
        ImageFit::Contain | ImageFit::Fill => false,
    };
    if needs_slot_clip {
        let Some(clip_path) = rounded_rect_path(rx, ry, rw, rh, 0.0) else {
            return Err(F10Error::RasterEmitFailed {
                reason: format!("failed to build cover clip path ({rx}, {ry}, {rw} x {rh})"),
            });
        };
        let clip_ts = target.page_transform();
        target.with_clip_path(&clip_path, FillRule::Winding, clip_ts, |t| {
            t.pixmap
                .draw_pixmap(0, 0, src_pixmap.as_ref(), &paint, full_ts, t.clips.active());
            Ok(())
        })
    } else {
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

/// Shared tight-bbox offscreen viewport & outer clip contract for both static (`paint_svg_image`)
/// and animated (`paint_animated_svg_image`) SVG rasterization.
#[cfg(feature = "svg")]
enum SvgViewportClip {
    /// Axis-aligned unscaled exact integer pixel rect (no extra clip mask needed).
    AxisAlignedExact,
    /// Axis-aligned unscaled subpixel clip rect in device pixel space.
    AxisAlignedSubpixel([f32; 4]),
    /// General affine clip rect in page `pt` space under `page_ts`.
    AffinePageRect { rect: [f32; 4], page_ts: Transform },
}

#[cfg(feature = "svg")]
pub(super) struct SvgViewport {
    pub(super) ix0: i32,
    pub(super) iy0: i32,
    pub(super) width: u32,
    pub(super) height: u32,
    clip: SvgViewportClip,
}

#[cfg(feature = "svg")]
impl SvgViewport {
    pub(super) fn prepare(
        target: &RenderTarget<'_>,
        fit: ImageFit,
        slot_rect: [f32; 4],
        draw_rect: [f32; 4],
    ) -> Option<Self> {
        let [rx, ry, rw, rh] = slot_rect;
        let [dx, dy, dw, dh] = draw_rect;

        if target.is_axis_aligned_unscaled() {
            let ts = target.page_transform();
            let scale = target.base_scale;
            let px_l = ts.tx + dx * scale;
            let px_t = ts.ty + dy * scale;
            let px_r = ts.tx + (dx + dw) * scale;
            let px_b = ts.ty + (dy + dh) * scale;

            let (clip_l, clip_t, clip_r, clip_b) = match fit {
                ImageFit::Cover => {
                    let slot_l = ts.tx + rx * scale;
                    let slot_t = ts.ty + ry * scale;
                    let slot_r = ts.tx + (rx + rw) * scale;
                    let slot_b = ts.ty + (ry + rh) * scale;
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
                return None;
            }

            let target_w = target.pixmap.width() as f32;
            let target_h = target.pixmap.height() as f32;
            let ix0 = clip_l.floor().clamp(0.0, target_w) as i32;
            let iy0 = clip_t.floor().clamp(0.0, target_h) as i32;
            let ix1 = clip_r.ceil().clamp(0.0, target_w) as i32;
            let iy1 = clip_b.ceil().clamp(0.0, target_h) as i32;
            if ix1 <= ix0 || iy1 <= iy0 {
                return None;
            }

            let exact = clip_l == (ix0 as f32)
                && clip_t == (iy0 as f32)
                && clip_r == (ix1 as f32)
                && clip_b == (iy1 as f32);
            let clip = if exact {
                SvgViewportClip::AxisAlignedExact
            } else {
                SvgViewportClip::AxisAlignedSubpixel([
                    clip_l,
                    clip_t,
                    clip_r - clip_l,
                    clip_b - clip_t,
                ])
            };

            return Some(Self {
                ix0,
                iy0,
                width: (ix1 - ix0) as u32,
                height: (iy1 - iy0) as u32,
                clip,
            });
        }

        let [crx, cry, crw, crh] = match fit {
            ImageFit::Cover => [rx, ry, rw, rh],
            ImageFit::Contain | ImageFit::Fill => [dx, dy, dw, dh],
        };
        if crw <= 0.0 || crh <= 0.0 {
            return None;
        }

        let page_ts = target.page_transform();
        let [clip_l, clip_t, clip_r, clip_b] =
            transform_bbox_corners(page_ts, [crx, cry, crx + crw, cry + crh])?;
        if clip_r <= clip_l || clip_b <= clip_t {
            return None;
        }

        let target_w = target.pixmap.width() as f32;
        let target_h = target.pixmap.height() as f32;
        let ix0 = clip_l.floor().clamp(0.0, target_w) as i32;
        let iy0 = clip_t.floor().clamp(0.0, target_h) as i32;
        let ix1 = clip_r.ceil().clamp(0.0, target_w) as i32;
        let iy1 = clip_b.ceil().clamp(0.0, target_h) as i32;
        if ix1 <= ix0 || iy1 <= iy0 {
            return None;
        }

        Some(Self {
            ix0,
            iy0,
            width: (ix1 - ix0) as u32,
            height: (iy1 - iy0) as u32,
            clip: SvgViewportClip::AffinePageRect {
                rect: [crx, cry, crw, crh],
                page_ts,
            },
        })
    }

    pub(super) fn blit(
        self,
        target: &mut RenderTarget<'_>,
        svg_pixmap: &Pixmap,
    ) -> Result<(), F10Error> {
        let paint = PixmapPaint {
            opacity: 1.0,
            blend_mode: BlendMode::SourceOver,
            quality: FilterQuality::Nearest,
        };
        match self.clip {
            SvgViewportClip::AxisAlignedExact => {
                target.pixmap.draw_pixmap(
                    self.ix0,
                    self.iy0,
                    svg_pixmap.as_ref(),
                    &paint,
                    Transform::identity(),
                    target.clips.active(),
                );
                Ok(())
            }
            SvgViewportClip::AxisAlignedSubpixel([x, y, w, h]) => {
                let Some(clip_path) = rounded_rect_path(x, y, w, h, 0.0) else {
                    return Ok(());
                };
                target.with_clip_path(&clip_path, FillRule::Winding, Transform::identity(), |t| {
                    t.pixmap.draw_pixmap(
                        self.ix0,
                        self.iy0,
                        svg_pixmap.as_ref(),
                        &paint,
                        Transform::identity(),
                        t.clips.active(),
                    );
                    Ok(())
                })
            }
            SvgViewportClip::AffinePageRect {
                rect: [x, y, w, h],
                page_ts,
            } => {
                let Some(clip_path) = rounded_rect_path(x, y, w, h, 0.0) else {
                    return Ok(());
                };
                target.with_clip_path(&clip_path, FillRule::Winding, page_ts, |t| {
                    t.pixmap.draw_pixmap(
                        self.ix0,
                        self.iy0,
                        svg_pixmap.as_ref(),
                        &paint,
                        Transform::identity(),
                        t.clips.active(),
                    );
                    Ok(())
                })
            }
        }
    }
}

/// Renders an external `usvg::Tree` via `resvg::render` into a tight-bbox isolated transparent
/// offscreen `Pixmap` and composites it onto `target` with axis-aligned `page_transform`
/// and `slot_rect` clipping parity.
#[cfg(feature = "svg")]
pub(super) fn paint_svg_image(
    target: &mut RenderTarget<'_>,
    req: SvgImageDrawRequest<'_>,
) -> Result<(), F10Error> {
    if !req.has_visible_content {
        return Ok(());
    }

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

    let Some(viewport) = SvgViewport::prepare(target, req.fit, req.slot_rect, req.draw_rect) else {
        return Ok(());
    };

    let mut svg_pixmap =
        Pixmap::new(viewport.width, viewport.height).ok_or_else(|| F10Error::RasterEmitFailed {
            reason: format!(
                "failed to allocate SVG offscreen pixmap ({}x{}) for `{}`",
                viewport.width, viewport.height, req.asset_key
            ),
        })?;

    let svg_ts = if target.is_axis_aligned_unscaled() {
        let ts = target.page_transform();
        let scale = target.base_scale;
        let px_l = ts.tx + dx * scale;
        let px_t = ts.ty + dy * scale;
        let svg_sx = dw * scale / tree_w;
        let svg_sy = dh * scale / tree_h;
        Transform::from_row(
            svg_sx,
            0.0,
            0.0,
            svg_sy,
            px_l - (viewport.ix0 as f32),
            px_t - (viewport.iy0 as f32),
        )
    } else {
        let page_ts = target.page_transform();
        let svg_to_page = Transform::from_translate(dx, dy).pre_scale(dw / tree_w, dh / tree_h);
        Transform::from_translate(-(viewport.ix0 as f32), -(viewport.iy0 as f32))
            .pre_concat(page_ts)
            .pre_concat(svg_to_page)
    };
    if !svg_ts.is_finite() {
        return Err(F10Error::RasterEmitFailed {
            reason: format!("SVG `{}` placement transform overflows f32", req.asset_key),
        });
    }

    resvg::render(req.tree, svg_ts, &mut svg_pixmap.as_mut());
    viewport.blit(target, &svg_pixmap)
}
