//! Shared fallible static `usvg::Tree -> tiny_skia::PixmapMut` rasterizer and SVG paint/clip/mask
//! helpers reused across static raster SVGs (`raster/paint.rs`), animated raster SVGs
//! (`raster/svg.rs`), nested `ImageKind::SVG` leaves, and PPTX SVG fallback PNGs (`pptx/image.rs`).

use tiny_skia::{
    BlendMode, Color, FillRule, FilterQuality, GradientStop, LinearGradient, Mask, MaskType, Paint,
    PathBuilder, PathSegment, Pixmap, PixmapMut, PixmapPaint, Point as SkiaPoint, RadialGradient,
    SpreadMode, Transform,
};

use crate::compiler::emit::common::emit_failed;
use crate::compiler::emit::{MAX_RASTER_CANVAS_BYTES, MAX_RASTER_EDGE_PX};
use crate::error::{EmitTarget, F10Error};

/// Mutable pixel-space AABB accumulator for sizing tight isolated sub-pixmaps.
#[derive(Debug, Clone, Copy)]
pub(super) struct PixelBounds {
    min_x: f32,
    min_y: f32,
    max_x: f32,
    max_y: f32,
}

impl PixelBounds {
    pub(super) const fn new() -> Self {
        Self {
            min_x: f32::INFINITY,
            min_y: f32::INFINITY,
            max_x: f32::NEG_INFINITY,
            max_y: f32::NEG_INFINITY,
        }
    }

    pub(super) fn include_transformed_rect(&mut self, ts: Transform, rect: usvg::Rect) {
        let mut pts = [
            SkiaPoint::from_xy(rect.left(), rect.top()),
            SkiaPoint::from_xy(rect.right(), rect.top()),
            SkiaPoint::from_xy(rect.left(), rect.bottom()),
            SkiaPoint::from_xy(rect.right(), rect.bottom()),
        ];
        ts.map_points(&mut pts);
        let mut x0 = f32::INFINITY;
        let mut y0 = f32::INFINITY;
        let mut x1 = f32::NEG_INFINITY;
        let mut y1 = f32::NEG_INFINITY;
        for pt in pts {
            if !pt.x.is_finite() || !pt.y.is_finite() {
                return;
            }
            x0 = x0.min(pt.x);
            y0 = y0.min(pt.y);
            x1 = x1.max(pt.x);
            y1 = y1.max(pt.y);
        }
        self.min_x = self.min_x.min(x0);
        self.min_y = self.min_y.min(y0);
        self.max_x = self.max_x.max(x1);
        self.max_y = self.max_y.max(y1);
    }

    pub(super) fn clamp_to_pixmap(
        &self,
        dst_w: u32,
        dst_h: u32,
        pad_px: f32,
    ) -> Option<(i32, i32, u32, u32)> {
        if !self.min_x.is_finite()
            || !self.min_y.is_finite()
            || !self.max_x.is_finite()
            || !self.max_y.is_finite()
            || self.max_x < self.min_x
            || self.max_y < self.min_y
        {
            return None;
        }
        let max_w = dst_w as f32;
        let max_h = dst_h as f32;
        let x0 = (self.min_x.floor() - pad_px).clamp(0.0, max_w) as i32;
        let y0 = (self.min_y.floor() - pad_px).clamp(0.0, max_h) as i32;
        let x1 = (self.max_x.ceil() + pad_px).clamp(0.0, max_w) as i32;
        let y1 = (self.max_y.ceil() + pad_px).clamp(0.0, max_h) as i32;
        if x1 <= x0 || y1 <= y0 {
            return None;
        }
        Some((x0, y0, (x1 - x0) as u32, (y1 - y0) as u32))
    }
}

/// Parameters controlling `usvg::Paint -> tiny_skia::Paint` conversion.
pub(super) struct PaintConvertOpts {
    pub(super) base_opacity: f32,
    pub(super) alpha_scale: f32,
    pub(super) blend_mode: BlendMode,
    pub(super) anti_alias: bool,
    pub(super) pixel_ts: Transform,
}

#[derive(Clone, Copy)]
enum ClipDrawMode {
    Clear,
    SourceOver,
}

impl ClipDrawMode {
    const fn path_blend_mode(self) -> BlendMode {
        match self {
            Self::Clear => BlendMode::Clear,
            Self::SourceOver => BlendMode::SourceOver,
        }
    }

    const fn group_blend_mode(self) -> BlendMode {
        match self {
            Self::Clear => BlendMode::DestinationOut,
            Self::SourceOver => BlendMode::SourceOver,
        }
    }
}

/// Renders a static `usvg::Tree` onto `dst` under `transform`, fixing nested `<clipPath>` union
/// compositing (`DestinationOut` / `SourceOver` instead of `Xor`) uniformly across raster and PPTX.
pub(super) fn render_static_svg_tree(
    tree: &usvg::Tree,
    transform: Transform,
    dst: &mut PixmapMut<'_>,
    asset_key: &str,
    target: EmitTarget,
) -> Result<(), F10Error> {
    render_static_group(tree.root(), transform, dst, asset_key, target)
}

pub(super) fn effective_authored_stroke(path: &usvg::Path) -> Option<&usvg::Stroke> {
    path.stroke().filter(|s| s.opacity().get() > 0.0)
}

/// Returns `true` when at least one subpath has non-collinear vertices or curve control points
/// (i.e. can enclose non-zero area under `fill_path`). Rejects zero-area diagonal `<line>`s and
/// collinear polylines while preserving self-intersecting shapes (e.g. bowties with zero signed
/// shoelace area) and single-curve lenses.
fn path_has_enclosed_area(path: &tiny_skia::Path) -> bool {
    const COLLINEAR_REL_EPS: f64 = 1e-9;

    fn check_point(
        start: Option<(f64, f64)>,
        ref_vec: &mut Option<(f64, f64)>,
        p: tiny_skia::Point,
    ) -> bool {
        let Some((sx, sy)) = start else {
            return false;
        };
        let vx = f64::from(p.x) - sx;
        let vy = f64::from(p.y) - sy;
        let v_len = vx.hypot(vy);
        if !v_len.is_finite() || v_len == 0.0 {
            return false;
        }
        let Some((ux, uy)) = *ref_vec else {
            *ref_vec = Some((vx, vy));
            return false;
        };
        let u_len = ux.hypot(uy);
        let cross = (ux * vy - uy * vx).abs();
        cross > COLLINEAR_REL_EPS * u_len * v_len
    }

    let mut start: Option<(f64, f64)> = None;
    let mut ref_vec: Option<(f64, f64)> = None;

    for seg in path.segments() {
        match seg {
            PathSegment::MoveTo(p) => {
                start = Some((f64::from(p.x), f64::from(p.y)));
                ref_vec = None;
            }
            PathSegment::LineTo(p) => {
                if check_point(start, &mut ref_vec, p) {
                    return true;
                }
            }
            PathSegment::QuadTo(p1, p2) => {
                if check_point(start, &mut ref_vec, p1) || check_point(start, &mut ref_vec, p2) {
                    return true;
                }
            }
            PathSegment::CubicTo(p1, p2, p3) => {
                if check_point(start, &mut ref_vec, p1)
                    || check_point(start, &mut ref_vec, p2)
                    || check_point(start, &mut ref_vec, p3)
                {
                    return true;
                }
            }
            PathSegment::Close => {
                ref_vec = None;
            }
        }
    }
    false
}

pub(super) fn effective_drawable_fill(path: &usvg::Path) -> Option<&usvg::Fill> {
    let fill = path.fill().filter(|f| f.opacity().get() > 0.0)?;
    let bounds = path.data().bounds();
    if bounds.width() <= 0.0 || bounds.height() <= 0.0 {
        return None;
    }
    path_has_enclosed_area(path.data()).then_some(fill)
}

pub(super) const fn convert_fill_rule(rule: usvg::FillRule) -> FillRule {
    match rule {
        usvg::FillRule::NonZero => FillRule::Winding,
        usvg::FillRule::EvenOdd => FillRule::EvenOdd,
    }
}

const fn convert_spread_mode(mode: usvg::SpreadMethod) -> SpreadMode {
    match mode {
        usvg::SpreadMethod::Pad => SpreadMode::Pad,
        usvg::SpreadMethod::Reflect => SpreadMode::Reflect,
        usvg::SpreadMethod::Repeat => SpreadMode::Repeat,
    }
}

pub(super) const fn convert_blend_mode(mode: usvg::BlendMode) -> BlendMode {
    match mode {
        usvg::BlendMode::Normal => BlendMode::SourceOver,
        usvg::BlendMode::Multiply => BlendMode::Multiply,
        usvg::BlendMode::Screen => BlendMode::Screen,
        usvg::BlendMode::Overlay => BlendMode::Overlay,
        usvg::BlendMode::Darken => BlendMode::Darken,
        usvg::BlendMode::Lighten => BlendMode::Lighten,
        usvg::BlendMode::ColorDodge => BlendMode::ColorDodge,
        usvg::BlendMode::ColorBurn => BlendMode::ColorBurn,
        usvg::BlendMode::HardLight => BlendMode::HardLight,
        usvg::BlendMode::SoftLight => BlendMode::SoftLight,
        usvg::BlendMode::Difference => BlendMode::Difference,
        usvg::BlendMode::Exclusion => BlendMode::Exclusion,
        usvg::BlendMode::Hue => BlendMode::Hue,
        usvg::BlendMode::Saturation => BlendMode::Saturation,
        usvg::BlendMode::Color => BlendMode::Color,
        usvg::BlendMode::Luminosity => BlendMode::Luminosity,
    }
}

fn convert_gradient_stops(gradient: &usvg::BaseGradient, eff_opacity: f32) -> Vec<GradientStop> {
    let mut stops = Vec::with_capacity(gradient.stops().len());
    for stop in gradient.stops() {
        let alpha = (stop.opacity().get() * eff_opacity).clamp(0.0, 1.0);
        let alpha_u8 = (alpha * 255.0).round().clamp(0.0, 255.0) as u8;
        let color = Color::from_rgba8(
            stop.color().red,
            stop.color().green,
            stop.color().blue,
            alpha_u8,
        );
        stops.push(GradientStop::new(stop.offset().get(), color));
    }
    stops
}

pub(super) fn convert_usvg_paint<'p>(
    paint_server: &usvg::Paint,
    opts: PaintConvertOpts,
    pattern_storage: &'p mut Option<Pixmap>,
    asset_key: &str,
    target: EmitTarget,
) -> Result<Option<Paint<'p>>, F10Error> {
    let eff_opacity = (opts.base_opacity * opts.alpha_scale).clamp(0.0, 1.0);
    if !eff_opacity.is_finite() || eff_opacity <= 0.0 {
        return Ok(None);
    }

    let mut paint = Paint {
        blend_mode: opts.blend_mode,
        anti_alias: opts.anti_alias,
        ..Paint::default()
    };

    match paint_server {
        usvg::Paint::Color(c) => {
            let alpha_u8 = (eff_opacity * 255.0).round().clamp(0.0, 255.0) as u8;
            paint.set_color_rgba8(c.red, c.green, c.blue, alpha_u8);
            Ok(Some(paint))
        }
        usvg::Paint::LinearGradient(lg) => {
            let stops = convert_gradient_stops(lg, eff_opacity);
            let Some(shader) = LinearGradient::new(
                (lg.x1(), lg.y1()).into(),
                (lg.x2(), lg.y2()).into(),
                stops,
                convert_spread_mode(lg.spread_method()),
                lg.transform(),
            ) else {
                return Ok(None);
            };
            paint.shader = shader;
            Ok(Some(paint))
        }
        usvg::Paint::RadialGradient(rg) => {
            let stops = convert_gradient_stops(rg, eff_opacity);
            let Some(shader) = RadialGradient::new(
                (rg.fx(), rg.fy()).into(),
                rg.fr().get(),
                (rg.cx(), rg.cy()).into(),
                rg.r().get(),
                stops,
                convert_spread_mode(rg.spread_method()),
                rg.transform(),
            ) else {
                return Ok(None);
            };
            paint.shader = shader;
            Ok(Some(paint))
        }
        usvg::Paint::Pattern(pattern) => {
            let Some((pat_pixmap, pat_ts)) =
                render_pattern_pixmap(pattern, opts.pixel_ts, asset_key, target)?
            else {
                return Ok(None);
            };
            let stored = pattern_storage.insert(pat_pixmap);
            paint.shader = tiny_skia::Pattern::new(
                stored.as_ref(),
                SpreadMode::Repeat,
                FilterQuality::Bicubic,
                eff_opacity,
                pat_ts,
            );
            Ok(Some(paint))
        }
    }
}

fn render_pattern_pixmap(
    pattern: &usvg::Pattern,
    pixel_ts: Transform,
    asset_key: &str,
    target: EmitTarget,
) -> Result<Option<(Pixmap, Transform)>, F10Error> {
    let ts2 = pixel_ts.pre_concat(pattern.transform());
    let (sx, sy) = ts2.get_scale();
    if !sx.is_finite() || !sy.is_finite() || sx <= 0.0 || sy <= 0.0 {
        return Ok(None);
    }

    let rect = pattern.rect();
    let w_f = (rect.width() * sx).round();
    let h_f = (rect.height() * sy).round();
    if !w_f.is_finite() || !h_f.is_finite() || w_f < 1.0 || h_f < 1.0 {
        return Ok(None);
    }
    if w_f > MAX_RASTER_EDGE_PX as f32 || h_f > MAX_RASTER_EDGE_PX as f32 {
        return Err(emit_failed(
            target,
            format!("SVG `<pattern>` tile ({w_f}x{h_f}) exceeds raster limit for `{asset_key}`"),
        ));
    }

    let pw = w_f as u32;
    let ph = h_f as u32;
    let total_bytes = u64::from(pw)
        .checked_mul(u64::from(ph))
        .and_then(|pixels| pixels.checked_mul(4));
    if total_bytes.is_none_or(|bytes| bytes > MAX_RASTER_CANVAS_BYTES as u64) {
        return Err(emit_failed(
            target,
            format!(
                "SVG `<pattern>` tile ({pw}x{ph}) exceeds raster byte limit ({MAX_RASTER_CANVAS_BYTES} bytes) for `{asset_key}`"
            ),
        ));
    }
    let mut pixmap = Pixmap::new(pw, ph).ok_or_else(|| {
        emit_failed(
            target,
            format!("failed to allocate SVG `<pattern>` pixmap ({pw}x{ph}) for `{asset_key}`"),
        )
    })?;

    render_static_group_nodes(
        pattern.root(),
        Transform::from_scale(sx, sy),
        &mut pixmap.as_mut(),
        asset_key,
        target,
    )?;

    let pat_ts = Transform::identity()
        .pre_concat(pattern.transform())
        .pre_translate(rect.x(), rect.y())
        .pre_scale(1.0 / sx, 1.0 / sy);
    Ok(Some((pixmap, pat_ts)))
}

pub(super) fn render_usvg_image_leaf(
    node: &usvg::Node,
    image: &usvg::Image,
    pixel_ts: Transform,
    dst: &mut PixmapMut<'_>,
    asset_key: &str,
    target: EmitTarget,
) -> Result<(), F10Error> {
    match image.kind() {
        usvg::ImageKind::SVG(sub_tree) => {
            let mut bounds = PixelBounds::new();
            bounds.include_transformed_rect(pixel_ts, image.bounding_box());
            bounds.include_transformed_rect(
                pixel_ts,
                sub_tree.root().abs_layer_bounding_box().to_rect(),
            );
            let Some((sub_x0, sub_y0, sub_w, sub_h)) =
                bounds.clamp_to_pixmap(dst.width(), dst.height(), 2.0)
            else {
                return Ok(());
            };
            let mut sub_pixmap = Pixmap::new(sub_w, sub_h).ok_or_else(|| {
                emit_failed(
                    target,
                    format!(
                        "failed to allocate SVG nested image layer ({sub_w}x{sub_h}) for `{asset_key}`"
                    ),
                )
            })?;
            let sub_ts =
                Transform::from_translate(-(sub_x0 as f32), -(sub_y0 as f32)).pre_concat(pixel_ts);
            render_static_svg_tree(
                sub_tree,
                sub_ts,
                &mut sub_pixmap.as_mut(),
                asset_key,
                target,
            )?;
            let paint = PixmapPaint {
                opacity: 1.0,
                blend_mode: BlendMode::SourceOver,
                quality: FilterQuality::Nearest,
            };
            dst.draw_pixmap(
                sub_x0,
                sub_y0,
                sub_pixmap.as_ref(),
                &paint,
                Transform::identity(),
                None,
            );
            Ok(())
        }
        usvg::ImageKind::JPEG(_)
        | usvg::ImageKind::PNG(_)
        | usvg::ImageKind::GIF(_)
        | usvg::ImageKind::WEBP(_) => {
            if let Some(bbox) = node.abs_layer_bounding_box() {
                let adjusted_ts = pixel_ts.pre_translate(bbox.x(), bbox.y());
                let _ = resvg::render_node(node, adjusted_ts, dst);
            }
            Ok(())
        }
    }
}

fn render_static_group_nodes(
    parent: &usvg::Group,
    transform: Transform,
    dst: &mut PixmapMut<'_>,
    asset_key: &str,
    target: EmitTarget,
) -> Result<(), F10Error> {
    for child in parent.children() {
        match child {
            usvg::Node::Group(group) => {
                render_static_group(group, transform, dst, asset_key, target)?;
            }
            usvg::Node::Path(path) => {
                render_static_path(
                    path,
                    BlendMode::SourceOver,
                    transform,
                    dst,
                    asset_key,
                    target,
                )?;
            }
            usvg::Node::Text(text) => {
                render_static_group(text.flattened(), transform, dst, asset_key, target)?;
            }
            usvg::Node::Image(image) => {
                if image.is_visible() {
                    render_usvg_image_leaf(child, image, transform, dst, asset_key, target)?;
                }
            }
        }
    }
    Ok(())
}

fn render_static_group(
    group: &usvg::Group,
    transform: Transform,
    dst: &mut PixmapMut<'_>,
    asset_key: &str,
    target: EmitTarget,
) -> Result<(), F10Error> {
    if group.opacity().get() <= 0.0 {
        return Ok(());
    }
    let ts = transform.pre_concat(group.transform());
    if !group.should_isolate() {
        return render_static_group_nodes(group, ts, dst, asset_key, target);
    }

    let mut bounds = PixelBounds::new();
    bounds.include_transformed_rect(ts, group.layer_bounding_box().to_rect());
    let Some((sub_x0, sub_y0, sub_w, sub_h)) =
        bounds.clamp_to_pixmap(dst.width(), dst.height(), 2.0)
    else {
        return Ok(());
    };

    let mut sub_pixmap = Pixmap::new(sub_w, sub_h).ok_or_else(|| {
        emit_failed(
            target,
            format!(
                "failed to allocate SVG static group layer ({sub_w}x{sub_h}) for `{asset_key}`"
            ),
        )
    })?;
    let sub_ts = Transform::from_translate(-(sub_x0 as f32), -(sub_y0 as f32)).pre_concat(ts);

    render_static_group_nodes(group, sub_ts, &mut sub_pixmap.as_mut(), asset_key, target)?;
    if let Some(clip_path) = group.clip_path() {
        apply_clip_path(clip_path, sub_ts, &mut sub_pixmap, asset_key, target)?;
    }
    if let Some(mask) = group.mask() {
        apply_mask(mask, sub_ts, &mut sub_pixmap, asset_key, target)?;
    }

    let paint = PixmapPaint {
        opacity: group.opacity().get(),
        blend_mode: convert_blend_mode(group.blend_mode()),
        quality: FilterQuality::Nearest,
    };
    dst.draw_pixmap(
        sub_x0,
        sub_y0,
        sub_pixmap.as_ref(),
        &paint,
        Transform::identity(),
        None,
    );
    Ok(())
}

fn fill_static_path(
    path: &usvg::Path,
    blend_mode: BlendMode,
    transform: Transform,
    dst: &mut PixmapMut<'_>,
    asset_key: &str,
    target: EmitTarget,
) -> Result<(), F10Error> {
    let Some(fill) = effective_drawable_fill(path) else {
        return Ok(());
    };
    let mut pattern_slot: Option<Pixmap> = None;
    let Some(paint) = convert_usvg_paint(
        fill.paint(),
        PaintConvertOpts {
            base_opacity: fill.opacity().get(),
            alpha_scale: 1.0,
            blend_mode,
            anti_alias: path.rendering_mode().use_shape_antialiasing(),
            pixel_ts: transform,
        },
        &mut pattern_slot,
        asset_key,
        target,
    )?
    else {
        return Ok(());
    };
    dst.fill_path(
        path.data(),
        &paint,
        convert_fill_rule(fill.rule()),
        transform,
        None,
    );
    Ok(())
}

fn stroke_static_path(
    path: &usvg::Path,
    blend_mode: BlendMode,
    transform: Transform,
    dst: &mut PixmapMut<'_>,
    asset_key: &str,
    target: EmitTarget,
) -> Result<(), F10Error> {
    let Some(stroke) = effective_authored_stroke(path) else {
        return Ok(());
    };
    let mut pattern_slot: Option<Pixmap> = None;
    let Some(paint) = convert_usvg_paint(
        stroke.paint(),
        PaintConvertOpts {
            base_opacity: stroke.opacity().get(),
            alpha_scale: 1.0,
            blend_mode,
            anti_alias: path.rendering_mode().use_shape_antialiasing(),
            pixel_ts: transform,
        },
        &mut pattern_slot,
        asset_key,
        target,
    )?
    else {
        return Ok(());
    };
    dst.stroke_path(path.data(), &paint, &stroke.to_tiny_skia(), transform, None);
    Ok(())
}

fn render_static_path(
    path: &usvg::Path,
    blend_mode: BlendMode,
    transform: Transform,
    dst: &mut PixmapMut<'_>,
    asset_key: &str,
    target: EmitTarget,
) -> Result<(), F10Error> {
    if !path.is_visible() {
        return Ok(());
    }
    match path.paint_order() {
        usvg::PaintOrder::FillAndStroke => {
            fill_static_path(path, blend_mode, transform, dst, asset_key, target)?;
            stroke_static_path(path, blend_mode, transform, dst, asset_key, target)?;
        }
        usvg::PaintOrder::StrokeAndFill => {
            stroke_static_path(path, blend_mode, transform, dst, asset_key, target)?;
            fill_static_path(path, blend_mode, transform, dst, asset_key, target)?;
        }
    }
    Ok(())
}

/// Fallible SVG `<clipPath>` applier supporting chained `clip.clip_path()` intersections and
/// arbitrarily nested `<use clip-path="...">` union groups without `BlendMode::Xor` overlap holes.
pub(super) fn apply_clip_path(
    clip: &usvg::ClipPath,
    transform: Transform,
    pixmap: &mut Pixmap,
    asset_key: &str,
    target: EmitTarget,
) -> Result<(), F10Error> {
    let w = pixmap.width();
    let h = pixmap.height();
    let mut clip_pixmap = Pixmap::new(w, h).ok_or_else(|| {
        emit_failed(
            target,
            format!("failed to allocate SVG `<clipPath>` pixmap ({w}x{h}) for `{asset_key}`"),
        )
    })?;
    clip_pixmap.fill(Color::BLACK);

    draw_clip_children(
        clip.root(),
        ClipDrawMode::Clear,
        transform.pre_concat(clip.transform()),
        &mut clip_pixmap.as_mut(),
        asset_key,
        target,
    )?;

    if let Some(nested) = clip.clip_path() {
        apply_clip_path(nested, transform, pixmap, asset_key, target)?;
    }

    let mut mask = Mask::from_pixmap(clip_pixmap.as_ref(), MaskType::Alpha);
    mask.invert();
    pixmap.apply_mask(&mask);
    Ok(())
}

fn draw_clip_children(
    parent: &usvg::Group,
    mode: ClipDrawMode,
    transform: Transform,
    dst: &mut PixmapMut<'_>,
    asset_key: &str,
    target: EmitTarget,
) -> Result<(), F10Error> {
    for child in parent.children() {
        match child {
            usvg::Node::Path(path) => {
                if path.is_visible() {
                    fill_static_path(
                        path,
                        mode.path_blend_mode(),
                        transform,
                        dst,
                        asset_key,
                        target,
                    )?;
                }
            }
            usvg::Node::Text(text) => {
                let flat = text.flattened();
                let ts = transform.pre_concat(flat.transform());
                draw_clip_children(flat, mode, ts, dst, asset_key, target)?;
            }
            usvg::Node::Group(group) => {
                let ts = transform.pre_concat(group.transform());
                if let Some(nested_clip) = group.clip_path() {
                    apply_clip_group(group, nested_clip, mode, ts, dst, asset_key, target)?;
                } else {
                    draw_clip_children(group, mode, ts, dst, asset_key, target)?;
                }
            }
            usvg::Node::Image(_) => {}
        }
    }
    Ok(())
}

fn apply_clip_group(
    children: &usvg::Group,
    clip: &usvg::ClipPath,
    mode: ClipDrawMode,
    transform: Transform,
    dst: &mut PixmapMut<'_>,
    asset_key: &str,
    target: EmitTarget,
) -> Result<(), F10Error> {
    let w = dst.width();
    let h = dst.height();
    let mut clip_pixmap = Pixmap::new(w, h).ok_or_else(|| {
        emit_failed(
            target,
            format!("failed to allocate SVG nested clip group ({w}x{h}) for `{asset_key}`"),
        )
    })?;
    draw_clip_children(
        children,
        ClipDrawMode::SourceOver,
        transform,
        &mut clip_pixmap.as_mut(),
        asset_key,
        target,
    )?;
    apply_clip_path(clip, transform, &mut clip_pixmap, asset_key, target)?;

    let paint = PixmapPaint {
        blend_mode: mode.group_blend_mode(),
        ..PixmapPaint::default()
    };
    dst.draw_pixmap(
        0,
        0,
        clip_pixmap.as_ref(),
        &paint,
        Transform::identity(),
        None,
    );
    Ok(())
}

/// Fallible SVG `<mask>` applier supporting `Luminance`/`Alpha`, `mask.rect()`, and nested masks.
pub(super) fn apply_mask(
    mask: &usvg::Mask,
    transform: Transform,
    pixmap: &mut Pixmap,
    asset_key: &str,
    target: EmitTarget,
) -> Result<(), F10Error> {
    if mask.root().children().is_empty() {
        pixmap.fill(Color::TRANSPARENT);
        return Ok(());
    }

    let w = pixmap.width();
    let h = pixmap.height();
    let mut mask_pixmap = Pixmap::new(w, h).ok_or_else(|| {
        emit_failed(
            target,
            format!("failed to allocate SVG `<mask>` pixmap ({w}x{h}) for `{asset_key}`"),
        )
    })?;

    let mut alpha_mask = Mask::new(w, h).ok_or_else(|| {
        emit_failed(
            target,
            format!("failed to allocate SVG `<mask>` region ({w}x{h}) for `{asset_key}`"),
        )
    })?;
    alpha_mask.fill_path(
        &PathBuilder::from_rect(mask.rect().to_rect()),
        FillRule::Winding,
        true,
        transform,
    );

    render_static_group_nodes(
        mask.root(),
        transform,
        &mut mask_pixmap.as_mut(),
        asset_key,
        target,
    )?;
    mask_pixmap.apply_mask(&alpha_mask);

    if let Some(nested) = mask.mask() {
        apply_mask(nested, transform, pixmap, asset_key, target)?;
    }

    let mask_type = match mask.kind() {
        usvg::MaskType::Luminance => MaskType::Luminance,
        usvg::MaskType::Alpha => MaskType::Alpha,
    };
    let skia_mask = Mask::from_pixmap(mask_pixmap.as_ref(), mask_type);
    pixmap.apply_mask(&skia_mask);
    Ok(())
}
