//! Pure-Rust animated SVG rasterizer supporting whole-SVG `StrokeReveal` and per-`SvgElement`
//! `opacity`, `transform`, and `stroke_reveal` with fallible `clipPath`/`mask`/`Paint`/`Pattern`
//! rendering, anonymous wrapper hoisting, dynamic isolated group bounds, and `0 px` dash drift.

use indexmap::IndexMap;
use tiny_skia::{
    BlendMode, Color, FillRule, FilterQuality, GradientStop, LineCap, LineJoin, LinearGradient,
    Mask, MaskType, Paint, PathBuilder, PathSegment, Pixmap, PixmapMut, PixmapPaint,
    RadialGradient, SpreadMode, Stroke, Transform,
};

use crate::compiler::emit::frame::{
    StrokeReveal, SvgDrawFillMode, SvgDrawOrder, ValidatedSvgOverrides, ValidatedTargetOverride,
};
use crate::compiler::emit::raster::paint::{
    RenderTarget, SvgViewport, build_transform_2d, resolve_anchor_point, transform_bbox_corners,
};
use crate::compiler::emit::raster::stroke::{
    DashedPathCache, STUB_EPS_PT, append_revealed_subpath, parse_path,
};
use crate::compiler::emit::{MAX_RASTER_CANVAS_BYTES, MAX_RASTER_EDGE_PX};
use crate::error::F10Error;
use crate::geometry::Rect;
use crate::images::{is_svg_image_wrapper_group, svg_element_page_rect};
use crate::spec::ImageFit;

/// End of the SVG stroke draw-on phase on mixed/trace-then-fill targets.
const SVG_STROKE_PHASE_END: f32 = 0.75;

/// Start of the SVG fill/image fade-in phase on mixed/trace-then-fill targets.
const SVG_FILL_PHASE_START: f32 = 0.55;

/// Maximum synthetic trace stroke width in page `pt`.
const SVG_TRACE_MAX_PT: f32 = 0.85;

/// Minimum synthetic trace stroke width in page `pt`.
const SVG_TRACE_MIN_PT: f32 = 0.35;

/// Fraction of a fill-only shape's minor page-space dimension used for synthetic trace width.
const SVG_TRACE_BBOX_RATIO: f32 = 0.12;

/// Borrowed draw request for animated SVG rasterization.
pub(super) struct AnimatedSvgDrawRequest<'a> {
    pub asset_key: &'a str,
    pub tree: &'a usvg::Tree,
    pub has_visible_content: bool,
    pub fit: ImageFit,
    pub slot_rect: Rect,
    pub draw_rect: Rect,
    pub node_stroke_reveal: Option<StrokeReveal>,
    pub svg_overrides: Option<&'a ValidatedSvgOverrides>,
}

/// Renders an animated `usvg::Tree` into an isolated tight-bbox viewport `Pixmap` matching
/// `paint_svg_image`'s exact placement and outer viewport clipping, then composites onto `target`.
pub(super) fn paint_animated_svg_image(
    target: &mut RenderTarget<'_>,
    dashed_paths: &mut DashedPathCache,
    req: AnimatedSvgDrawRequest<'_>,
) -> Result<(), F10Error> {
    if !req.has_visible_content {
        return Ok(());
    }
    if req.node_stroke_reveal.is_some_and(|sr| sr.progress <= 0.0) {
        return Ok(());
    }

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

    let dx = req.draw_rect.x().get();
    let dy = req.draw_rect.y().get();
    let dw = req.draw_rect.width().get();
    let dh = req.draw_rect.height().get();
    let svg_to_page = Transform::from_translate(dx, dy).pre_scale(dw / tree_w, dh / tree_h);
    if !svg_to_page.is_finite() {
        return Err(F10Error::RasterEmitFailed {
            reason: format!("SVG `{}` placement transform overflows f32", req.asset_key),
        });
    }

    let root_reveal = match req.node_stroke_reveal {
        Some(sr) if !sr.is_resting_identity() => {
            let plan = build_reveal_plan_for_group(
                req.tree.root(),
                Transform::identity(),
                svg_to_page,
                sr,
                req.svg_overrides,
                OverrideCheckMode::Apply,
            );
            if plan.is_empty() {
                return Ok(());
            }
            Some(plan)
        }
        Some(_) | None => None,
    };

    let slot_rect = [
        req.slot_rect.x().get(),
        req.slot_rect.y().get(),
        req.slot_rect.width().get(),
        req.slot_rect.height().get(),
    ];
    let draw_rect = [dx, dy, dw, dh];
    let Some(viewport) = SvgViewport::prepare(target, req.fit, slot_rect, draw_rect) else {
        return Ok(());
    };

    let mut svg_pixmap =
        Pixmap::new(viewport.width, viewport.height).ok_or_else(|| F10Error::RasterEmitFailed {
            reason: format!(
                "failed to allocate animated SVG offscreen pixmap ({}x{}) for `{}`",
                viewport.width, viewport.height, req.asset_key
            ),
        })?;

    let has_active_element_reveal = req.svg_overrides.is_some_and(|ov| {
        ov.element_overrides.values().any(|o| {
            !is_override_culled(o) && o.stroke_reveal.is_some_and(|sr| !sr.is_resting_identity())
        })
    });

    let mut painter = SvgAnimatedPainter {
        asset_key: req.asset_key,
        tree: req.tree,
        fit: req.fit,
        slot_rect: req.slot_rect,
        draw_rect: req.draw_rect,
        svg_to_page,
        viewport_origin: (viewport.ix0, viewport.iy0),
        svg_overrides: req.svg_overrides,
        has_active_element_reveal,
        dashed_paths,
    };

    let root_ctx = SvgWalkCtx {
        cur_page_ts: target.page_transform(),
        local_svg_ts: Transform::identity(),
        dst_origin: (0, 0),
        active_reveal: root_reveal.as_ref(),
    };
    painter.paint_group_children(
        req.tree.root(),
        root_ctx,
        &mut svg_pixmap.as_mut(),
        HoistState::None,
    )?;

    viewport.blit(target, &svg_pixmap)
}

/// Approximate isotropic page-space scale factor for an SVG-to-page transform `M`.
fn affine_approx_scale(m: Transform) -> f32 {
    let s = 0.5 * (m.sx.hypot(m.ky) + m.kx.hypot(m.sy));
    if s.is_finite() && s > 0.0 { s } else { 1.0 }
}

/// Upper bound on axis scale factor for an affine transform `M`.
fn max_axis_scale(m: Transform) -> f32 {
    let s = m.sx.hypot(m.ky).max(m.kx.hypot(m.sy));
    if s.is_finite() && s > 0.0 { s } else { 1.0 }
}

fn is_override_culled(ov: &ValidatedTargetOverride) -> bool {
    ov.opacity.is_some_and(|op| op <= 0.0)
        || ov.transform.is_some_and(|t| t.is_singular())
        || ov.stroke_reveal.is_some_and(|sr| sr.progress <= 0.0)
}

fn active_override_for<'a>(
    svg_overrides: Option<&'a ValidatedSvgOverrides>,
    id: &str,
) -> Option<&'a ValidatedTargetOverride> {
    if id.is_empty() {
        return None;
    }
    svg_overrides
        .and_then(|ov| ov.element_overrides.get(id))
        .filter(|o| !o.is_resting_identity())
}

/// Controls whether `RevealScanner` checks `svg_overrides` culling while descending a group.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum OverrideCheckMode {
    Apply,
    SkipTextFlattened,
}

/// Tracks whether a single uniquely-named child's transform/opacity/cull was hoisted onto its
/// synthetic anonymous parent `Group { id: "" }`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum HoistState {
    None,
    HoistedToParent,
}

/// Distinguishes ordinary SVG groups from `usvg::Text::flattened()` subtrees.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum GroupOrigin {
    TreeGroup,
    FlattenedText,
}

/// Selects isolated sub-pixmap AA padding: resting `2 px` vs active synthetic-trace rim padding.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TracePadMode {
    Resting,
    ActiveReveal,
}

/// Detects `usvg 0.47` synthetic anonymous single-child wrapper `Group { id: "" }` around a
/// uniquely-named `Path`, `Text`, or `SvgElementKind::Image` wrapper `Group` carrying an active
/// override.
fn hoisted_single_child_override<'a, 'b>(
    svg_overrides: Option<&'a ValidatedSvgOverrides>,
    group: &'b usvg::Group,
) -> Option<(&'b usvg::Node, &'a ValidatedTargetOverride)> {
    if !group.id().is_empty() {
        return None;
    }
    let [child] = group.children() else {
        return None;
    };
    match child {
        usvg::Node::Path(p) => active_override_for(svg_overrides, p.id()).map(|ov| (child, ov)),
        usvg::Node::Text(t) => active_override_for(svg_overrides, t.id()).map(|ov| (child, ov)),
        usvg::Node::Group(inner) if !inner.id().is_empty() && is_svg_image_wrapper_group(inner) => {
            active_override_for(svg_overrides, inner.id()).map(|ov| (child, ov))
        }
        usvg::Node::Group(_) | usvg::Node::Image(_) => None,
    }
}

fn effective_authored_stroke(path: &usvg::Path) -> Option<&usvg::Stroke> {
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

fn effective_drawable_fill(path: &usvg::Path) -> Option<&usvg::Fill> {
    let fill = path.fill().filter(|f| f.opacity().get() > 0.0)?;
    let bounds = path.data().bounds();
    if bounds.width() <= 0.0 || bounds.height() <= 0.0 {
        return None;
    }
    path_has_enclosed_area(path.data()).then_some(fill)
}

fn is_radial_zero_edge_glow(fill: &usvg::Fill) -> bool {
    match fill.paint() {
        usvg::Paint::RadialGradient(rg) => rg
            .stops()
            .last()
            .is_some_and(|stop| stop.offset().get() >= 1.0 && stop.opacity().get() == 0.0),
        usvg::Paint::Color(_) | usvg::Paint::LinearGradient(_) | usvg::Paint::Pattern(_) => false,
    }
}

#[derive(Debug, Clone, Copy)]
enum SvgRevealPathKind {
    AuthoredStroke,
    SyntheticTrace { width_local: f32 },
}

#[derive(Debug, Clone, Copy)]
struct SvgPathRevealEntry {
    kind: SvgRevealPathKind,
    local_len: f64,
    local_budget: f64,
}

#[derive(Debug)]
struct SvgRevealPlan {
    entries: IndexMap<usize, SvgPathRevealEntry>,
    fill_alpha: f32,
    trace_alpha: f32,
    is_empty: bool,
}

impl SvgRevealPlan {
    fn is_empty(&self) -> bool {
        self.is_empty
    }

    fn entry_for(&self, path: &usvg::Path) -> Option<SvgPathRevealEntry> {
        let key = std::ptr::from_ref(path) as usize;
        self.entries.get(&key).copied()
    }
}

struct ScannedPath {
    ptr: usize,
    kind: SvgRevealPathKind,
    local_len: f64,
    visual_len: f64,
}

struct RevealScanner<'a> {
    svg_to_page: Transform,
    svg_overrides: Option<&'a ValidatedSvgOverrides>,
    fill_mode: SvgDrawFillMode,
    participating: Vec<ScannedPath>,
    has_fills_or_images: bool,
}

impl<'a> RevealScanner<'a> {
    fn scan_path(&mut self, path: &usvg::Path, local_svg_ts: Transform) {
        if !path.is_visible() {
            return;
        }
        let authored_stroke = effective_authored_stroke(path);
        let drawable_fill = effective_drawable_fill(path);
        if drawable_fill.is_some() {
            self.has_fills_or_images = true;
        }

        let m = self.svg_to_page.pre_concat(local_svg_ts);
        let scale = affine_approx_scale(m);
        let ptr = std::ptr::from_ref(path) as usize;

        if authored_stroke.is_some() {
            let parsed = parse_path(path.data());
            if parsed.total_len > 0.0 {
                self.participating.push(ScannedPath {
                    ptr,
                    kind: SvgRevealPathKind::AuthoredStroke,
                    local_len: parsed.total_len,
                    visual_len: parsed.total_len * f64::from(scale),
                });
            }
        } else if let Some(fill) = drawable_fill
            && self.fill_mode == SvgDrawFillMode::TraceThenFill
            && !is_radial_zero_edge_glow(fill)
        {
            let parsed = parse_path(path.data());
            if parsed.total_len > 0.0 {
                let b = path.data().bounds();
                let bbox_min_dim_pt =
                    transform_bbox_corners(m, [b.left(), b.top(), b.right(), b.bottom()])
                        .map(|[x0, y0, x1, y1]| (x1 - x0).min(y1 - y0).max(0.0))
                        .unwrap_or(0.0);
                let trace_pt = (bbox_min_dim_pt * SVG_TRACE_BBOX_RATIO)
                    .min(SVG_TRACE_MAX_PT)
                    .clamp(SVG_TRACE_MIN_PT, SVG_TRACE_MAX_PT);
                let width_local = trace_pt / scale;
                if width_local.is_finite() && width_local > 0.0 {
                    self.participating.push(ScannedPath {
                        ptr,
                        kind: SvgRevealPathKind::SyntheticTrace { width_local },
                        local_len: parsed.total_len,
                        visual_len: parsed.total_len * f64::from(scale),
                    });
                }
            }
        }
    }

    fn scan_group_children(
        &mut self,
        group: &usvg::Group,
        local_svg_ts: Transform,
        override_mode: OverrideCheckMode,
    ) {
        let check_overrides = match override_mode {
            OverrideCheckMode::Apply => true,
            OverrideCheckMode::SkipTextFlattened => false,
        };
        for child in group.children() {
            match child {
                usvg::Node::Group(g) => {
                    if check_overrides {
                        if let Some(ov) = active_override_for(self.svg_overrides, g.id())
                            && is_override_culled(ov)
                        {
                            continue;
                        }
                        if let Some((_, ov)) = hoisted_single_child_override(self.svg_overrides, g)
                            && is_override_culled(ov)
                        {
                            continue;
                        }
                    }
                    let next_ts = local_svg_ts.pre_concat(g.transform());
                    self.scan_group_children(g, next_ts, override_mode);
                }
                usvg::Node::Path(path) => {
                    if check_overrides
                        && let Some(ov) = active_override_for(self.svg_overrides, path.id())
                        && is_override_culled(ov)
                    {
                        continue;
                    }
                    self.scan_path(path, local_svg_ts);
                }
                usvg::Node::Text(text) => {
                    if check_overrides
                        && let Some(ov) = active_override_for(self.svg_overrides, text.id())
                        && is_override_culled(ov)
                    {
                        continue;
                    }
                    let flat = text.flattened();
                    let next_ts = local_svg_ts.pre_concat(flat.transform());
                    // `text.flattened()` clones `text.id()` in `usvg`, so skip override checks inside it.
                    self.scan_group_children(flat, next_ts, OverrideCheckMode::SkipTextFlattened);
                }
                usvg::Node::Image(img) => {
                    if !img.is_visible() {
                        continue;
                    }
                    if check_overrides
                        && let Some(ov) = active_override_for(self.svg_overrides, img.id())
                        && is_override_culled(ov)
                    {
                        continue;
                    }
                    self.has_fills_or_images = true;
                }
            }
        }
    }

    fn finish(self, reveal: StrokeReveal) -> SvgRevealPlan {
        let has_participating = !self.participating.is_empty();
        let has_fills_or_images = self.has_fills_or_images;
        if !has_participating && !has_fills_or_images {
            return SvgRevealPlan {
                entries: IndexMap::new(),
                fill_alpha: 0.0,
                trace_alpha: 0.0,
                is_empty: true,
            };
        }

        let progress = reveal.progress.clamp(0.0, 1.0);
        let (stroke_p, fill_alpha, trace_alpha) = match (has_participating, has_fills_or_images) {
            (true, false) => (progress, 1.0, 0.0),
            (true, true) => {
                let sp = (progress / SVG_STROKE_PHASE_END).clamp(0.0, 1.0);
                let fa = ((progress - SVG_FILL_PHASE_START) / (1.0 - SVG_FILL_PHASE_START))
                    .clamp(0.0, 1.0);
                let ta = (1.0 - fa).clamp(0.0, 1.0);
                (sp, fa, ta)
            }
            (false, true) => (0.0, progress, 0.0),
            (false, false) => (0.0, 0.0, 0.0),
        };

        let order = reveal.order.unwrap_or_default();
        let mut entries: IndexMap<usize, SvgPathRevealEntry> =
            IndexMap::with_capacity(self.participating.len());

        match order {
            SvgDrawOrder::Sequential => {
                let total_visual: f64 = self.participating.iter().map(|p| p.visual_len).sum();
                let mut rem_visual = f64::from(stroke_p) * total_visual;
                for p in self.participating {
                    let local_budget = if rem_visual <= 0.0 || p.visual_len <= 0.0 {
                        0.0
                    } else if rem_visual >= p.visual_len {
                        rem_visual = (rem_visual - p.visual_len).max(0.0);
                        p.local_len
                    } else {
                        let frac = (rem_visual / p.visual_len).clamp(0.0, 1.0);
                        rem_visual = 0.0;
                        frac * p.local_len
                    };
                    entries.insert(
                        p.ptr,
                        SvgPathRevealEntry {
                            kind: p.kind,
                            local_len: p.local_len,
                            local_budget,
                        },
                    );
                }
            }
            SvgDrawOrder::Parallel => {
                for p in self.participating {
                    entries.insert(
                        p.ptr,
                        SvgPathRevealEntry {
                            kind: p.kind,
                            local_len: p.local_len,
                            local_budget: f64::from(stroke_p) * p.local_len,
                        },
                    );
                }
            }
        }

        SvgRevealPlan {
            entries,
            fill_alpha,
            trace_alpha,
            is_empty: false,
        }
    }
}

fn build_reveal_plan_for_group(
    group: &usvg::Group,
    local_svg_ts: Transform,
    svg_to_page: Transform,
    reveal: StrokeReveal,
    svg_overrides: Option<&ValidatedSvgOverrides>,
    override_mode: OverrideCheckMode,
) -> SvgRevealPlan {
    let mut scanner = RevealScanner {
        svg_to_page,
        svg_overrides,
        fill_mode: reveal.fill_mode.unwrap_or_default(),
        participating: Vec::new(),
        has_fills_or_images: false,
    };
    scanner.scan_group_children(group, local_svg_ts, override_mode);
    scanner.finish(reveal)
}

fn build_reveal_plan_for_path(
    path: &usvg::Path,
    local_svg_ts: Transform,
    svg_to_page: Transform,
    reveal: StrokeReveal,
) -> SvgRevealPlan {
    let mut scanner = RevealScanner {
        svg_to_page,
        svg_overrides: None,
        fill_mode: reveal.fill_mode.unwrap_or_default(),
        participating: Vec::new(),
        has_fills_or_images: false,
    };
    scanner.scan_path(path, local_svg_ts);
    scanner.finish(reveal)
}

/// Mutable pixel-space AABB accumulator for sizing tight isolated sub-pixmaps.
#[derive(Debug, Clone, Copy)]
struct PixelBounds {
    min_x: f32,
    min_y: f32,
    max_x: f32,
    max_y: f32,
}

impl PixelBounds {
    const fn new() -> Self {
        Self {
            min_x: f32::INFINITY,
            min_y: f32::INFINITY,
            max_x: f32::NEG_INFINITY,
            max_y: f32::NEG_INFINITY,
        }
    }

    fn include_transformed_rect(&mut self, ts: Transform, rect: usvg::Rect) {
        if let Some([x0, y0, x1, y1]) =
            transform_bbox_corners(ts, [rect.left(), rect.top(), rect.right(), rect.bottom()])
        {
            self.min_x = self.min_x.min(x0);
            self.min_y = self.min_y.min(y0);
            self.max_x = self.max_x.max(x1);
            self.max_y = self.max_y.max(y1);
        }
    }

    fn clamp_to_pixmap(&self, dst_w: u32, dst_h: u32, pad_px: f32) -> Option<(i32, i32, u32, u32)> {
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

#[derive(Clone, Copy)]
struct SvgWalkCtx<'r> {
    cur_page_ts: Transform,
    local_svg_ts: Transform,
    dst_origin: (i32, i32),
    active_reveal: Option<&'r SvgRevealPlan>,
}

impl<'r> SvgWalkCtx<'r> {
    const fn with_page_ts(mut self, cur_page_ts: Transform) -> Self {
        self.cur_page_ts = cur_page_ts;
        self
    }

    const fn with_local_ts(mut self, local_svg_ts: Transform) -> Self {
        self.local_svg_ts = local_svg_ts;
        self
    }

    const fn with_origin(mut self, dst_origin: (i32, i32)) -> Self {
        self.dst_origin = dst_origin;
        self
    }

    const fn with_reveal<'n>(self, active_reveal: Option<&'n SvgRevealPlan>) -> SvgWalkCtx<'n> {
        SvgWalkCtx {
            cur_page_ts: self.cur_page_ts,
            local_svg_ts: self.local_svg_ts,
            dst_origin: self.dst_origin,
            active_reveal,
        }
    }
}

struct GroupBodyOpts {
    extra_opacity: f32,
    child_hoist: HoistState,
    origin: GroupOrigin,
}

struct PathPassesInput<'a> {
    drawable_fill: Option<&'a usvg::Fill>,
    authored_stroke: Option<&'a usvg::Stroke>,
    fill_alpha: f32,
    trace_alpha: f32,
    reveal_entry: Option<SvgPathRevealEntry>,
    trace_width_local: Option<f32>,
    path_alpha_scale: f32,
    pixel_ts: Transform,
}

struct PaintConvertOpts {
    base_opacity: f32,
    alpha_scale: f32,
    blend_mode: BlendMode,
    anti_alias: bool,
    pixel_ts: Transform,
}

struct IsolatedLayerBounds {
    bounds: PixelBounds,
    max_page_scale: f32,
}

struct SvgAnimatedPainter<'a> {
    asset_key: &'a str,
    tree: &'a usvg::Tree,
    fit: ImageFit,
    slot_rect: Rect,
    draw_rect: Rect,
    svg_to_page: Transform,
    viewport_origin: (i32, i32),
    svg_overrides: Option<&'a ValidatedSvgOverrides>,
    has_active_element_reveal: bool,
    dashed_paths: &'a mut DashedPathCache,
}

impl<'a> SvgAnimatedPainter<'a> {
    fn active_override(&self, id: &str) -> Option<&'a ValidatedTargetOverride> {
        active_override_for(self.svg_overrides, id)
    }

    fn dst_pixel_ts(
        &self,
        cur_page_ts: Transform,
        local_svg_ts: Transform,
        dst_origin: (i32, i32),
    ) -> Transform {
        let total_ox = (self.viewport_origin.0 + dst_origin.0) as f32;
        let total_oy = (self.viewport_origin.1 + dst_origin.1) as f32;
        Transform::from_translate(-total_ox, -total_oy)
            .pre_concat(cur_page_ts)
            .pre_concat(self.svg_to_page)
            .pre_concat(local_svg_ts)
    }

    fn apply_override_transform(
        &self,
        cur_page_ts: Transform,
        node: &usvg::Node,
        ov: &ValidatedTargetOverride,
    ) -> Transform {
        let Some(tr) = ov.transform else {
            return cur_page_ts;
        };
        let page_rect =
            svg_element_page_rect(self.tree, node, self.fit, self.slot_rect, self.draw_rect);
        let bbox = [
            page_rect.x().get(),
            page_rect.y().get(),
            page_rect.x().get() + page_rect.width().get(),
            page_rect.y().get() + page_rect.height().get(),
        ];
        let anchor = resolve_anchor_point(tr.anchor, bbox, None);
        match build_transform_2d(tr, anchor) {
            Some(local) => cur_page_ts.pre_concat(local),
            None => cur_page_ts,
        }
    }

    fn isolated_aa_pad(max_page_scale: f32, pad_mode: TracePadMode) -> f32 {
        match pad_mode {
            TracePadMode::Resting => 2.0,
            TracePadMode::ActiveReveal => 2.0 + (SVG_TRACE_MAX_PT * max_page_scale).ceil(),
        }
    }

    /// Recursively expands `acc.bounds` by the transformed pixel-space rects of any descendant
    /// carrying a `Transform2D` override and tracks `acc.max_page_scale` across all visited
    /// non-culled descendants so an isolated ancestor never clips moving or traced children.
    fn include_descendant_override_bounds(
        &self,
        group: &usvg::Group,
        ctx: SvgWalkCtx<'_>,
        hoist_state: HoistState,
        acc: &mut IsolatedLayerBounds,
    ) {
        if self.svg_overrides.is_none_or(|ov| !ov.has_active) {
            return;
        }
        for child in group.children() {
            match child {
                usvg::Node::Group(g) => {
                    let (ov_node, ov, child_hoist) = match hoist_state {
                        HoistState::HoistedToParent => (None, None, HoistState::None),
                        HoistState::None => {
                            if let Some(direct) = self.active_override(g.id()) {
                                (Some(child), Some(direct), HoistState::None)
                            } else if let Some((h_node, h_ov)) =
                                hoisted_single_child_override(self.svg_overrides, g)
                            {
                                (Some(h_node), Some(h_ov), HoistState::HoistedToParent)
                            } else {
                                (None, None, HoistState::None)
                            }
                        }
                    };

                    if ov.is_some_and(is_override_culled) {
                        continue;
                    }
                    let next_page_ts = match (ov_node, ov) {
                        (Some(n), Some(o)) => self.apply_override_transform(ctx.cur_page_ts, n, o),
                        _ => ctx.cur_page_ts,
                    };
                    acc.max_page_scale = acc.max_page_scale.max(max_axis_scale(next_page_ts));
                    let next_local_ts = ctx.local_svg_ts.pre_concat(g.transform());
                    if next_page_ts != ctx.cur_page_ts {
                        let px_ts = self.dst_pixel_ts(next_page_ts, next_local_ts, ctx.dst_origin);
                        acc.bounds
                            .include_transformed_rect(px_ts, g.layer_bounding_box().to_rect());
                    }
                    self.include_descendant_override_bounds(
                        g,
                        ctx.with_page_ts(next_page_ts).with_local_ts(next_local_ts),
                        child_hoist,
                        acc,
                    );
                }
                usvg::Node::Path(p) => {
                    if hoist_state == HoistState::HoistedToParent {
                        continue;
                    }
                    let Some(ov) = self.active_override(p.id()) else {
                        continue;
                    };
                    if is_override_culled(ov) {
                        continue;
                    }
                    let next_page_ts = self.apply_override_transform(ctx.cur_page_ts, child, ov);
                    acc.max_page_scale = acc.max_page_scale.max(max_axis_scale(next_page_ts));
                    if next_page_ts != ctx.cur_page_ts {
                        let px_ts =
                            self.dst_pixel_ts(next_page_ts, ctx.local_svg_ts, ctx.dst_origin);
                        acc.bounds
                            .include_transformed_rect(px_ts, p.stroke_bounding_box());
                    }
                }
                usvg::Node::Text(t) => {
                    if hoist_state == HoistState::HoistedToParent {
                        continue;
                    }
                    let Some(ov) = self.active_override(t.id()) else {
                        continue;
                    };
                    if is_override_culled(ov) {
                        continue;
                    }
                    let next_page_ts = self.apply_override_transform(ctx.cur_page_ts, child, ov);
                    acc.max_page_scale = acc.max_page_scale.max(max_axis_scale(next_page_ts));
                    if next_page_ts != ctx.cur_page_ts {
                        let flat = t.flattened();
                        let px_ts = self.dst_pixel_ts(
                            next_page_ts,
                            ctx.local_svg_ts.pre_concat(flat.transform()),
                            ctx.dst_origin,
                        );
                        acc.bounds
                            .include_transformed_rect(px_ts, flat.layer_bounding_box().to_rect());
                    }
                }
                usvg::Node::Image(img) => {
                    let Some(ov) = self.active_override(img.id()) else {
                        continue;
                    };
                    if is_override_culled(ov) {
                        continue;
                    }
                    let next_page_ts = self.apply_override_transform(ctx.cur_page_ts, child, ov);
                    acc.max_page_scale = acc.max_page_scale.max(max_axis_scale(next_page_ts));
                    if next_page_ts != ctx.cur_page_ts {
                        let px_ts =
                            self.dst_pixel_ts(next_page_ts, ctx.local_svg_ts, ctx.dst_origin);
                        acc.bounds
                            .include_transformed_rect(px_ts, img.bounding_box());
                    }
                }
            }
        }
    }

    fn paint_group_children(
        &mut self,
        parent: &usvg::Group,
        ctx: SvgWalkCtx<'_>,
        dst: &mut PixmapMut<'_>,
        hoist_state: HoistState,
    ) -> Result<(), F10Error> {
        for child in parent.children() {
            match child {
                usvg::Node::Group(group) => {
                    self.paint_group_node(child, group, ctx, dst, hoist_state)?;
                }
                usvg::Node::Path(path) => {
                    self.paint_path_node(child, path, ctx, dst, hoist_state)?;
                }
                usvg::Node::Text(text) => {
                    self.paint_text_node(child, text, ctx, dst, hoist_state)?;
                }
                usvg::Node::Image(image) => {
                    self.paint_image_node(child, image, ctx, dst)?;
                }
            }
        }
        Ok(())
    }

    fn paint_group_node(
        &mut self,
        node: &usvg::Node,
        group: &usvg::Group,
        ctx: SvgWalkCtx<'_>,
        dst: &mut PixmapMut<'_>,
        hoist_state: HoistState,
    ) -> Result<(), F10Error> {
        let direct_ov = self.active_override(group.id());
        let (eff_page_ts, extra_opacity, local_reveal_opt, child_hoist) = match hoist_state {
            HoistState::HoistedToParent => {
                // Transform, opacity, and culling were already hoisted onto the anonymous parent
                // wrapper; retain only `stroke_reveal` on this element.
                (
                    ctx.cur_page_ts,
                    1.0,
                    direct_ov.and_then(|ov| ov.stroke_reveal),
                    HoistState::None,
                )
            }
            HoistState::None => {
                if let Some(ov) = direct_ov {
                    if is_override_culled(ov) {
                        return Ok(());
                    }
                    let next_ts = self.apply_override_transform(ctx.cur_page_ts, node, ov);
                    let op = ov.opacity.unwrap_or(1.0);
                    (next_ts, op, ov.stroke_reveal, HoistState::None)
                } else if let Some((h_node, h_ov)) =
                    hoisted_single_child_override(self.svg_overrides, group)
                {
                    if is_override_culled(h_ov) {
                        return Ok(());
                    }
                    let next_ts = self.apply_override_transform(ctx.cur_page_ts, h_node, h_ov);
                    let op = h_ov.opacity.unwrap_or(1.0);
                    // Keep `stroke_reveal` on the single child (`Path`/`Text`/`Image` wrapper) so
                    // its exact single-element plan runs inside the wrapper's clip/mask/opacity scope.
                    (next_ts, op, None, HoistState::HoistedToParent)
                } else {
                    (ctx.cur_page_ts, 1.0, None, HoistState::None)
                }
            }
        };

        let next_local_ts = ctx.local_svg_ts.pre_concat(group.transform());
        let local_plan = match local_reveal_opt {
            Some(sr) if !sr.is_resting_identity() => {
                let plan = build_reveal_plan_for_group(
                    group,
                    next_local_ts,
                    self.svg_to_page,
                    sr,
                    self.svg_overrides,
                    OverrideCheckMode::Apply,
                );
                if plan.is_empty() {
                    return Ok(());
                }
                Some(plan)
            }
            Some(_) | None => None,
        };
        let eff_reveal = local_plan.as_ref().or(ctx.active_reveal);
        let body_ctx = ctx
            .with_page_ts(eff_page_ts)
            .with_local_ts(next_local_ts)
            .with_reveal(eff_reveal);

        self.paint_group_body(
            group,
            body_ctx,
            dst,
            GroupBodyOpts {
                extra_opacity,
                child_hoist,
                origin: GroupOrigin::TreeGroup,
            },
        )
    }

    fn paint_group_body(
        &mut self,
        group: &usvg::Group,
        ctx: SvgWalkCtx<'_>,
        dst: &mut PixmapMut<'_>,
        opts: GroupBodyOpts,
    ) -> Result<(), F10Error> {
        let combined_opacity = (group.opacity().get() * opts.extra_opacity).clamp(0.0, 1.0);
        if combined_opacity <= 0.0 {
            return Ok(());
        }

        let needs_isolate = group.should_isolate() || opts.extra_opacity < 1.0;
        if !needs_isolate {
            return self.paint_group_children(group, ctx, dst, opts.child_hoist);
        }

        let mut acc = IsolatedLayerBounds {
            bounds: PixelBounds::new(),
            max_page_scale: max_axis_scale(ctx.cur_page_ts),
        };
        let base_px_ts = self.dst_pixel_ts(ctx.cur_page_ts, ctx.local_svg_ts, ctx.dst_origin);
        acc.bounds
            .include_transformed_rect(base_px_ts, group.layer_bounding_box().to_rect());
        match opts.origin {
            GroupOrigin::TreeGroup => {
                self.include_descendant_override_bounds(group, ctx, opts.child_hoist, &mut acc);
            }
            GroupOrigin::FlattenedText => {}
        }

        let pad_mode = if ctx.active_reveal.is_some() || self.has_active_element_reveal {
            TracePadMode::ActiveReveal
        } else {
            TracePadMode::Resting
        };
        let pad_px = Self::isolated_aa_pad(acc.max_page_scale, pad_mode);
        let Some((sub_x0, sub_y0, sub_w, sub_h)) =
            acc.bounds
                .clamp_to_pixmap(dst.width(), dst.height(), pad_px)
        else {
            return Ok(());
        };

        let mut sub_pixmap =
            Pixmap::new(sub_w, sub_h).ok_or_else(|| F10Error::RasterEmitFailed {
                reason: format!(
                    "failed to allocate isolated SVG group layer ({sub_w}x{sub_h}) for `{}`",
                    self.asset_key
                ),
            })?;
        let sub_origin = (ctx.dst_origin.0 + sub_x0, ctx.dst_origin.1 + sub_y0);
        let sub_ctx = ctx.with_origin(sub_origin);

        self.paint_group_children(group, sub_ctx, &mut sub_pixmap.as_mut(), opts.child_hoist)?;

        let sub_px_ts = self.dst_pixel_ts(ctx.cur_page_ts, ctx.local_svg_ts, sub_origin);
        if let Some(clip_path) = group.clip_path() {
            apply_clip_path(clip_path, sub_px_ts, &mut sub_pixmap, self.asset_key)?;
        }
        if let Some(mask) = group.mask() {
            apply_mask(mask, sub_px_ts, &mut sub_pixmap, self.asset_key)?;
        }

        let composite_paint = PixmapPaint {
            opacity: combined_opacity,
            blend_mode: convert_blend_mode(group.blend_mode()),
            quality: FilterQuality::Nearest,
        };
        dst.draw_pixmap(
            sub_x0,
            sub_y0,
            sub_pixmap.as_ref(),
            &composite_paint,
            Transform::identity(),
            None,
        );
        Ok(())
    }

    fn paint_text_node(
        &mut self,
        node: &usvg::Node,
        text: &usvg::Text,
        ctx: SvgWalkCtx<'_>,
        dst: &mut PixmapMut<'_>,
        hoist_state: HoistState,
    ) -> Result<(), F10Error> {
        let ov = self.active_override(text.id());
        let (eff_page_ts, extra_opacity) = match hoist_state {
            HoistState::HoistedToParent => (ctx.cur_page_ts, 1.0),
            HoistState::None => {
                if let Some(o) = ov {
                    if is_override_culled(o) {
                        return Ok(());
                    }
                    (
                        self.apply_override_transform(ctx.cur_page_ts, node, o),
                        o.opacity.unwrap_or(1.0),
                    )
                } else {
                    (ctx.cur_page_ts, 1.0)
                }
            }
        };

        let flat = text.flattened();
        let flat_local_ts = ctx.local_svg_ts.pre_concat(flat.transform());
        let local_plan = match ov.and_then(|o| o.stroke_reveal) {
            Some(sr) if !sr.is_resting_identity() => {
                if sr.progress <= 0.0 {
                    return Ok(());
                }
                let plan = build_reveal_plan_for_group(
                    flat,
                    flat_local_ts,
                    self.svg_to_page,
                    sr,
                    None,
                    OverrideCheckMode::SkipTextFlattened,
                );
                if plan.is_empty() {
                    return Ok(());
                }
                Some(plan)
            }
            Some(_) | None => None,
        };
        let eff_reveal = local_plan.as_ref().or(ctx.active_reveal);
        let body_ctx = ctx
            .with_page_ts(eff_page_ts)
            .with_local_ts(flat_local_ts)
            .with_reveal(eff_reveal);

        // Render `text.flattened()` directly via `paint_group_body` so `svg_overrides` is never
        // looked up again on `flat.id()` (which `usvg` clones from `text.id()`).
        self.paint_group_body(
            flat,
            body_ctx,
            dst,
            GroupBodyOpts {
                extra_opacity,
                child_hoist: HoistState::None,
                origin: GroupOrigin::FlattenedText,
            },
        )
    }

    fn paint_image_node(
        &mut self,
        node: &usvg::Node,
        image: &usvg::Image,
        ctx: SvgWalkCtx<'_>,
        dst: &mut PixmapMut<'_>,
    ) -> Result<(), F10Error> {
        if !image.is_visible() {
            return Ok(());
        }
        let ov = self.active_override(image.id());
        let (eff_page_ts, ov_opacity) = if let Some(o) = ov {
            if is_override_culled(o) {
                return Ok(());
            }
            (
                self.apply_override_transform(ctx.cur_page_ts, node, o),
                o.opacity.unwrap_or(1.0),
            )
        } else {
            (ctx.cur_page_ts, 1.0)
        };

        let reveal_alpha = match ov.and_then(|o| o.stroke_reveal) {
            Some(sr) if !sr.is_resting_identity() => sr.progress.clamp(0.0, 1.0),
            Some(_) | None => ctx.active_reveal.map_or(1.0, |p| p.fill_alpha),
        };
        let eff_alpha = (ov_opacity * reveal_alpha).clamp(0.0, 1.0);
        if eff_alpha <= 0.0 {
            return Ok(());
        }

        let pixel_ts = self.dst_pixel_ts(eff_page_ts, ctx.local_svg_ts, ctx.dst_origin);
        let needs_subpixmap = eff_alpha < 1.0 || matches!(image.kind(), usvg::ImageKind::SVG(_));
        if !needs_subpixmap {
            render_usvg_image_leaf(node, image, pixel_ts, dst);
            return Ok(());
        }

        let mut bounds = PixelBounds::new();
        bounds.include_transformed_rect(pixel_ts, image.bounding_box());
        if let usvg::ImageKind::SVG(sub_tree) = image.kind() {
            bounds.include_transformed_rect(
                pixel_ts,
                sub_tree.root().abs_layer_bounding_box().to_rect(),
            );
        }
        let Some((sub_x0, sub_y0, sub_w, sub_h)) =
            bounds.clamp_to_pixmap(dst.width(), dst.height(), 2.0)
        else {
            return Ok(());
        };
        let mut sub_pixmap =
            Pixmap::new(sub_w, sub_h).ok_or_else(|| F10Error::RasterEmitFailed {
                reason: format!(
                    "failed to allocate SVG nested image layer ({sub_w}x{sub_h}) for `{}`",
                    self.asset_key
                ),
            })?;
        let sub_ts =
            Transform::from_translate(-(sub_x0 as f32), -(sub_y0 as f32)).pre_concat(pixel_ts);
        render_usvg_image_leaf(node, image, sub_ts, &mut sub_pixmap.as_mut());

        let paint = PixmapPaint {
            opacity: eff_alpha,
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

    fn paint_path_node(
        &mut self,
        node: &usvg::Node,
        path: &usvg::Path,
        ctx: SvgWalkCtx<'_>,
        dst: &mut PixmapMut<'_>,
        hoist_state: HoistState,
    ) -> Result<(), F10Error> {
        if !path.is_visible() {
            return Ok(());
        }

        let ov = self.active_override(path.id());
        let (eff_page_ts, ov_opacity) = match hoist_state {
            HoistState::HoistedToParent => (ctx.cur_page_ts, 1.0),
            HoistState::None => {
                if let Some(o) = ov {
                    if is_override_culled(o) {
                        return Ok(());
                    }
                    (
                        self.apply_override_transform(ctx.cur_page_ts, node, o),
                        o.opacity.unwrap_or(1.0),
                    )
                } else {
                    (ctx.cur_page_ts, 1.0)
                }
            }
        };

        let local_plan = match ov.and_then(|o| o.stroke_reveal) {
            Some(sr) if !sr.is_resting_identity() => {
                if sr.progress <= 0.0 {
                    return Ok(());
                }
                let plan = build_reveal_plan_for_path(path, ctx.local_svg_ts, self.svg_to_page, sr);
                if plan.is_empty() {
                    return Ok(());
                }
                Some(plan)
            }
            Some(_) | None => None,
        };
        let eff_reveal = local_plan.as_ref().or(ctx.active_reveal);

        let drawable_fill = effective_drawable_fill(path);
        let authored_stroke = effective_authored_stroke(path);
        let fill_alpha = eff_reveal.map_or(1.0, |p| p.fill_alpha);
        let trace_alpha = eff_reveal.map_or(0.0, |p| p.trace_alpha);
        let reveal_entry = eff_reveal.and_then(|p| p.entry_for(path));

        let will_fill = drawable_fill.is_some() && fill_alpha > 0.0;
        let will_stroke = authored_stroke.is_some()
            && match (eff_reveal, reveal_entry) {
                (None, _) => true,
                (Some(_), Some(entry)) => {
                    matches!(entry.kind, SvgRevealPathKind::AuthoredStroke)
                        && entry.local_budget > STUB_EPS_PT
                }
                (Some(_), None) => false,
            };
        let trace_width_local = match (eff_reveal, reveal_entry) {
            (Some(plan), Some(entry))
                if plan.trace_alpha > 0.0 && entry.local_budget > STUB_EPS_PT =>
            {
                match entry.kind {
                    SvgRevealPathKind::SyntheticTrace { width_local } => Some(width_local),
                    SvgRevealPathKind::AuthoredStroke => None,
                }
            }
            _ => None,
        };
        let will_trace = drawable_fill.is_some() && trace_width_local.is_some();

        let pass_count = u8::from(will_fill) + u8::from(will_stroke) + u8::from(will_trace);
        if pass_count == 0 {
            return Ok(());
        }

        let pixel_ts = self.dst_pixel_ts(eff_page_ts, ctx.local_svg_ts, ctx.dst_origin);

        // Multi-pass paths with `ov_opacity < 1.0` isolate atomically so fill never bleeds through
        // translucent stroke / synthetic trace contours.
        if ov_opacity < 1.0 && pass_count > 1 {
            let mut bounds = PixelBounds::new();
            bounds.include_transformed_rect(pixel_ts, path.stroke_bounding_box());
            let pad_mode = if will_trace {
                TracePadMode::ActiveReveal
            } else {
                TracePadMode::Resting
            };
            let pad_px = Self::isolated_aa_pad(max_axis_scale(eff_page_ts), pad_mode);
            let Some((sub_x0, sub_y0, sub_w, sub_h)) =
                bounds.clamp_to_pixmap(dst.width(), dst.height(), pad_px)
            else {
                return Ok(());
            };
            let mut sub_pixmap =
                Pixmap::new(sub_w, sub_h).ok_or_else(|| F10Error::RasterEmitFailed {
                    reason: format!(
                        "failed to allocate isolated SVG path layer ({sub_w}x{sub_h}) for `{}`",
                        self.asset_key
                    ),
                })?;
            let sub_ts =
                Transform::from_translate(-(sub_x0 as f32), -(sub_y0 as f32)).pre_concat(pixel_ts);
            self.paint_path_passes(
                path,
                PathPassesInput {
                    drawable_fill,
                    authored_stroke,
                    fill_alpha,
                    trace_alpha,
                    reveal_entry,
                    trace_width_local,
                    path_alpha_scale: 1.0,
                    pixel_ts: sub_ts,
                },
                &mut sub_pixmap.as_mut(),
            )?;
            let composite = PixmapPaint {
                opacity: ov_opacity,
                blend_mode: BlendMode::SourceOver,
                quality: FilterQuality::Nearest,
            };
            dst.draw_pixmap(
                sub_x0,
                sub_y0,
                sub_pixmap.as_ref(),
                &composite,
                Transform::identity(),
                None,
            );
            return Ok(());
        }

        self.paint_path_passes(
            path,
            PathPassesInput {
                drawable_fill,
                authored_stroke,
                fill_alpha,
                trace_alpha,
                reveal_entry,
                trace_width_local,
                path_alpha_scale: ov_opacity,
                pixel_ts,
            },
            dst,
        )
    }

    fn paint_path_passes(
        &mut self,
        path: &usvg::Path,
        input: PathPassesInput<'_>,
        dst: &mut PixmapMut<'_>,
    ) -> Result<(), F10Error> {
        let anti_alias = path.rendering_mode().use_shape_antialiasing();
        let paint_fill = |dst: &mut PixmapMut<'_>| -> Result<(), F10Error> {
            let Some(fill) = input.drawable_fill else {
                return Ok(());
            };
            let eff_scale = (input.fill_alpha * input.path_alpha_scale).clamp(0.0, 1.0);
            if eff_scale <= 0.0 {
                return Ok(());
            }
            let mut pattern_slot: Option<Pixmap> = None;
            let Some(paint) = convert_usvg_paint(
                fill.paint(),
                PaintConvertOpts {
                    base_opacity: fill.opacity().get(),
                    alpha_scale: eff_scale,
                    blend_mode: BlendMode::SourceOver,
                    anti_alias,
                    pixel_ts: input.pixel_ts,
                },
                &mut pattern_slot,
                self.asset_key,
            )?
            else {
                return Ok(());
            };
            dst.fill_path(
                path.data(),
                &paint,
                convert_fill_rule(fill.rule()),
                input.pixel_ts,
                None,
            );
            Ok(())
        };

        let mut paint_authored_stroke = |dst: &mut PixmapMut<'_>| -> Result<(), F10Error> {
            let Some(stroke) = input.authored_stroke else {
                return Ok(());
            };
            let eff_scale = input.path_alpha_scale.clamp(0.0, 1.0);
            if eff_scale <= 0.0 {
                return Ok(());
            }
            let mut pattern_slot: Option<Pixmap> = None;
            let Some(paint) = convert_usvg_paint(
                stroke.paint(),
                PaintConvertOpts {
                    base_opacity: stroke.opacity().get(),
                    alpha_scale: eff_scale,
                    blend_mode: BlendMode::SourceOver,
                    anti_alias,
                    pixel_ts: input.pixel_ts,
                },
                &mut pattern_slot,
                self.asset_key,
            )?
            else {
                return Ok(());
            };

            match input.reveal_entry {
                None => {
                    dst.stroke_path(
                        path.data(),
                        &paint,
                        &stroke.to_tiny_skia(),
                        input.pixel_ts,
                        None,
                    );
                }
                Some(entry) => {
                    if !matches!(entry.kind, SvgRevealPathKind::AuthoredStroke)
                        || entry.local_budget <= STUB_EPS_PT
                    {
                        return Ok(());
                    }
                    if entry.local_budget >= entry.local_len - STUB_EPS_PT {
                        dst.stroke_path(
                            path.data(),
                            &paint,
                            &stroke.to_tiny_skia(),
                            input.pixel_ts,
                            None,
                        );
                    } else {
                        let dash = stroke.dasharray().map(|arr| (arr, stroke.dashoffset()));
                        let parsed = parse_path(path.data());
                        let mut pb = PathBuilder::new();
                        let mut rem = entry.local_budget;
                        for sp in &parsed.subpaths {
                            if rem <= STUB_EPS_PT {
                                break;
                            }
                            let sp_budget = rem.min(sp.total_len);
                            append_revealed_subpath(
                                sp,
                                sp_budget,
                                dash,
                                &input.pixel_ts,
                                self.dashed_paths,
                                &mut pb,
                            );
                            rem = (rem - sp.total_len).max(0.0);
                        }
                        if let Some(partial) = pb.finish() {
                            let mut skia_stroke = stroke.to_tiny_skia();
                            if dash.is_some() {
                                skia_stroke.dash = None;
                            }
                            dst.stroke_path(&partial, &paint, &skia_stroke, input.pixel_ts, None);
                        }
                    }
                }
            }
            Ok(())
        };

        match path.paint_order() {
            usvg::PaintOrder::FillAndStroke => {
                paint_fill(dst)?;
                paint_authored_stroke(dst)?;
            }
            usvg::PaintOrder::StrokeAndFill => {
                paint_authored_stroke(dst)?;
                paint_fill(dst)?;
            }
        }

        // Synthetic trace paints over the cross-fading fill so the dissolving outline never
        // darkens beneath an opaque fill.
        if let (Some(fill), Some(width_local), Some(entry)) = (
            input.drawable_fill,
            input.trace_width_local,
            input.reveal_entry,
        ) {
            let eff_scale = (input.trace_alpha * input.path_alpha_scale).clamp(0.0, 1.0);
            if eff_scale > 0.0 && entry.local_budget > STUB_EPS_PT {
                let mut pattern_slot: Option<Pixmap> = None;
                if let Some(paint) = convert_usvg_paint(
                    fill.paint(),
                    PaintConvertOpts {
                        base_opacity: fill.opacity().get(),
                        alpha_scale: eff_scale,
                        blend_mode: BlendMode::SourceOver,
                        anti_alias,
                        pixel_ts: input.pixel_ts,
                    },
                    &mut pattern_slot,
                    self.asset_key,
                )? {
                    let trace_stroke = Stroke {
                        width: width_local,
                        line_cap: LineCap::Round,
                        line_join: LineJoin::Round,
                        ..Stroke::default()
                    };
                    if entry.local_budget >= entry.local_len - STUB_EPS_PT {
                        dst.stroke_path(path.data(), &paint, &trace_stroke, input.pixel_ts, None);
                    } else {
                        let parsed = parse_path(path.data());
                        let mut pb = PathBuilder::new();
                        let mut rem = entry.local_budget;
                        for sp in &parsed.subpaths {
                            if rem <= STUB_EPS_PT {
                                break;
                            }
                            let sp_budget = rem.min(sp.total_len);
                            append_revealed_subpath(
                                sp,
                                sp_budget,
                                None,
                                &input.pixel_ts,
                                self.dashed_paths,
                                &mut pb,
                            );
                            rem = (rem - sp.total_len).max(0.0);
                        }
                        if let Some(partial) = pb.finish() {
                            dst.stroke_path(&partial, &paint, &trace_stroke, input.pixel_ts, None);
                        }
                    }
                }
            }
        }

        Ok(())
    }
}

fn render_usvg_image_leaf(
    node: &usvg::Node,
    image: &usvg::Image,
    pixel_ts: Transform,
    dst: &mut PixmapMut<'_>,
) {
    match image.kind() {
        usvg::ImageKind::SVG(sub_tree) => {
            resvg::render(sub_tree, pixel_ts, dst);
        }
        usvg::ImageKind::JPEG(_)
        | usvg::ImageKind::PNG(_)
        | usvg::ImageKind::GIF(_)
        | usvg::ImageKind::WEBP(_) => {
            if let Some(bbox) = node.abs_layer_bounding_box() {
                let adjusted_ts = pixel_ts.pre_translate(bbox.x(), bbox.y());
                let _ = resvg::render_node(node, adjusted_ts, dst);
            }
        }
    }
}

const fn convert_fill_rule(rule: usvg::FillRule) -> FillRule {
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

const fn convert_blend_mode(mode: usvg::BlendMode) -> BlendMode {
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

fn convert_usvg_paint<'p>(
    paint_server: &usvg::Paint,
    opts: PaintConvertOpts,
    pattern_storage: &'p mut Option<Pixmap>,
    asset_key: &str,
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
                render_pattern_pixmap(pattern, opts.pixel_ts, asset_key)?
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
        return Err(F10Error::RasterEmitFailed {
            reason: format!(
                "SVG `<pattern>` tile ({w_f}x{h_f}) exceeds raster limit for `{asset_key}`"
            ),
        });
    }

    let pw = w_f as u32;
    let ph = h_f as u32;
    let total_bytes = u64::from(pw)
        .checked_mul(u64::from(ph))
        .and_then(|pixels| pixels.checked_mul(4));
    if total_bytes.is_none_or(|bytes| bytes > MAX_RASTER_CANVAS_BYTES as u64) {
        return Err(F10Error::RasterEmitFailed {
            reason: format!(
                "SVG `<pattern>` tile ({pw}x{ph}) exceeds raster byte limit ({MAX_RASTER_CANVAS_BYTES} bytes) for `{asset_key}`"
            ),
        });
    }
    let mut pixmap = Pixmap::new(pw, ph).ok_or_else(|| F10Error::RasterEmitFailed {
        reason: format!("failed to allocate SVG `<pattern>` pixmap ({pw}x{ph}) for `{asset_key}`"),
    })?;

    render_static_group_nodes(
        pattern.root(),
        Transform::from_scale(sx, sy),
        &mut pixmap.as_mut(),
        asset_key,
    )?;

    let pat_ts = Transform::identity()
        .pre_concat(pattern.transform())
        .pre_translate(rect.x(), rect.y())
        .pre_scale(1.0 / sx, 1.0 / sy);
    Ok(Some((pixmap, pat_ts)))
}

fn render_static_group_nodes(
    parent: &usvg::Group,
    transform: Transform,
    dst: &mut PixmapMut<'_>,
    asset_key: &str,
) -> Result<(), F10Error> {
    for child in parent.children() {
        match child {
            usvg::Node::Group(group) => {
                render_static_group(group, transform, dst, asset_key)?;
            }
            usvg::Node::Path(path) => {
                render_static_path(path, BlendMode::SourceOver, transform, dst, asset_key)?;
            }
            usvg::Node::Text(text) => {
                render_static_group(text.flattened(), transform, dst, asset_key)?;
            }
            usvg::Node::Image(image) => {
                if image.is_visible() {
                    render_usvg_image_leaf(child, image, transform, dst);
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
) -> Result<(), F10Error> {
    let ts = transform.pre_concat(group.transform());
    if !group.should_isolate() {
        return render_static_group_nodes(group, ts, dst, asset_key);
    }

    let mut bounds = PixelBounds::new();
    bounds.include_transformed_rect(ts, group.layer_bounding_box().to_rect());
    let Some((sub_x0, sub_y0, sub_w, sub_h)) =
        bounds.clamp_to_pixmap(dst.width(), dst.height(), 2.0)
    else {
        return Ok(());
    };

    let mut sub_pixmap = Pixmap::new(sub_w, sub_h).ok_or_else(|| F10Error::RasterEmitFailed {
        reason: format!(
            "failed to allocate SVG static group layer ({sub_w}x{sub_h}) for `{asset_key}`"
        ),
    })?;
    let sub_ts = Transform::from_translate(-(sub_x0 as f32), -(sub_y0 as f32)).pre_concat(ts);

    render_static_group_nodes(group, sub_ts, &mut sub_pixmap.as_mut(), asset_key)?;
    if let Some(clip_path) = group.clip_path() {
        apply_clip_path(clip_path, sub_ts, &mut sub_pixmap, asset_key)?;
    }
    if let Some(mask) = group.mask() {
        apply_mask(mask, sub_ts, &mut sub_pixmap, asset_key)?;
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
) -> Result<(), F10Error> {
    if !path.is_visible() {
        return Ok(());
    }
    match path.paint_order() {
        usvg::PaintOrder::FillAndStroke => {
            fill_static_path(path, blend_mode, transform, dst, asset_key)?;
            stroke_static_path(path, blend_mode, transform, dst, asset_key)?;
        }
        usvg::PaintOrder::StrokeAndFill => {
            stroke_static_path(path, blend_mode, transform, dst, asset_key)?;
            fill_static_path(path, blend_mode, transform, dst, asset_key)?;
        }
    }
    Ok(())
}

/// Fallible mirror of `resvg::clip::apply` supporting nested `clip_path` and `clip_group`.
fn apply_clip_path(
    clip: &usvg::ClipPath,
    transform: Transform,
    pixmap: &mut Pixmap,
    asset_key: &str,
) -> Result<(), F10Error> {
    let w = pixmap.width();
    let h = pixmap.height();
    let mut clip_pixmap = Pixmap::new(w, h).ok_or_else(|| F10Error::RasterEmitFailed {
        reason: format!("failed to allocate SVG `<clipPath>` pixmap ({w}x{h}) for `{asset_key}`"),
    })?;
    clip_pixmap.fill(Color::BLACK);

    draw_clip_children(
        clip.root(),
        BlendMode::Clear,
        transform.pre_concat(clip.transform()),
        &mut clip_pixmap.as_mut(),
        asset_key,
    )?;

    if let Some(nested) = clip.clip_path() {
        apply_clip_path(nested, transform, pixmap, asset_key)?;
    }

    let mut mask = Mask::from_pixmap(clip_pixmap.as_ref(), MaskType::Alpha);
    mask.invert();
    pixmap.apply_mask(&mask);
    Ok(())
}

fn draw_clip_children(
    parent: &usvg::Group,
    mode: BlendMode,
    transform: Transform,
    dst: &mut PixmapMut<'_>,
    asset_key: &str,
) -> Result<(), F10Error> {
    for child in parent.children() {
        match child {
            usvg::Node::Path(path) => {
                if path.is_visible() {
                    fill_static_path(path, mode, transform, dst, asset_key)?;
                }
            }
            usvg::Node::Text(text) => {
                draw_clip_children(text.flattened(), mode, transform, dst, asset_key)?;
            }
            usvg::Node::Group(group) => {
                let ts = transform.pre_concat(group.transform());
                if let Some(nested_clip) = group.clip_path() {
                    apply_clip_group(group, nested_clip, ts, dst, asset_key)?;
                } else {
                    draw_clip_children(group, mode, ts, dst, asset_key)?;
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
    transform: Transform,
    dst: &mut PixmapMut<'_>,
    asset_key: &str,
) -> Result<(), F10Error> {
    let w = dst.width();
    let h = dst.height();
    let mut clip_pixmap = Pixmap::new(w, h).ok_or_else(|| F10Error::RasterEmitFailed {
        reason: format!("failed to allocate SVG nested clip group ({w}x{h}) for `{asset_key}`"),
    })?;
    draw_clip_children(
        children,
        BlendMode::SourceOver,
        transform,
        &mut clip_pixmap.as_mut(),
        asset_key,
    )?;
    apply_clip_path(clip, transform, &mut clip_pixmap, asset_key)?;

    let paint = PixmapPaint {
        blend_mode: BlendMode::Xor,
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

/// Fallible mirror of `resvg::mask::apply` supporting `Luminance`/`Alpha`, `mask.rect()`,
/// and nested `mask`.
fn apply_mask(
    mask: &usvg::Mask,
    transform: Transform,
    pixmap: &mut Pixmap,
    asset_key: &str,
) -> Result<(), F10Error> {
    if mask.root().children().is_empty() {
        pixmap.fill(Color::TRANSPARENT);
        return Ok(());
    }

    let w = pixmap.width();
    let h = pixmap.height();
    let mut mask_pixmap = Pixmap::new(w, h).ok_or_else(|| F10Error::RasterEmitFailed {
        reason: format!("failed to allocate SVG `<mask>` pixmap ({w}x{h}) for `{asset_key}`"),
    })?;

    let mut alpha_mask = Mask::new(w, h).ok_or_else(|| F10Error::RasterEmitFailed {
        reason: format!("failed to allocate SVG `<mask>` region ({w}x{h}) for `{asset_key}`"),
    })?;
    alpha_mask.fill_path(
        &PathBuilder::from_rect(mask.rect().to_rect()),
        FillRule::Winding,
        true,
        transform,
    );

    render_static_group_nodes(mask.root(), transform, &mut mask_pixmap.as_mut(), asset_key)?;
    mask_pixmap.apply_mask(&alpha_mask);

    if let Some(nested) = mask.mask() {
        apply_mask(nested, transform, pixmap, asset_key)?;
    }

    let mask_type = match mask.kind() {
        usvg::MaskType::Luminance => MaskType::Luminance,
        usvg::MaskType::Alpha => MaskType::Alpha,
    };
    let skia_mask = Mask::from_pixmap(mask_pixmap.as_ref(), mask_type);
    pixmap.apply_mask(&skia_mask);
    Ok(())
}
