//! Progressive geometric arc-length stroke reveal engine (`LineTo`, adaptive 5-point
//! Gauss-Legendre + De Casteljau `QuadTo`/`CubicTo`, `Close`), cached `Path::dash` pre-dashing
//! (`0 px` dash drift), `LaidOutConnector::Bus` junction-split fan-out, and arrowhead/marker helpers.

use indexmap::IndexMap;
use tiny_skia::{Path, PathBuilder, PathSegment, PathStroker, StrokeDash, Transform};

use crate::compiler::bind::{BoundBusConnector, BoundStrokeSide};
use crate::compiler::emit::common::{
    stroke_dash_pattern, triangle_arrowhead_vertices, trim_arrowed_segment, trim_connector_polyline,
};
use crate::compiler::emit::frame::{
    ArrowheadReveal, StrokeReveal, StrokeRevealMode, ValidatedTargetOverride,
};
use crate::compiler::emit::raster::paint::{
    OverrideScope, RenderTarget, arrow_extent_pad, draw_arrowed_segment, draw_triangle_vertices,
    make_skia_stroke, paint_connector_polyline, solid_paint, with_override_scope,
};
use crate::error::{EmitTarget, F10Error};
use crate::geometry::{Point, Pt};
use crate::spec::{ArrowDimensions, ArrowHead, PortSide, Rgba};

/// 2D point or vector in page-space `pt`.
type Point2 = (f64, f64);

/// Active stroke tip `(point, unit_tangent)` in page-space `pt`.
type StrokeTip = (Point2, Point2);

/// Quadratic Bézier control triple `(p0, p1, p2)`.
type QuadCtrl = (Point2, Point2, Point2);

/// Cubic Bézier control quadruple `(p0, p1, p2, p3)`.
type CubicCtrl = (Point2, Point2, Point2, Point2);

/// Maximum cached pre-dashed resting paths retained per `RasterSession` (guards against scale churn).
const MAX_DASHED_CACHE_ENTRIES: usize = 4096;

/// Adaptive Gauss-Legendre arc-length tolerance in `pt`.
const ARC_LEN_TOL_PT: f64 = 1e-4;

/// Maximum De Casteljau recursion depth for adaptive arc-length integration.
const ARC_LEN_MAX_DEPTH: u8 = 8;

/// Maximum bisection iterations for curved Bézier arc-length inversion.
const BISECTION_MAX_STEPS: u8 = 24;

/// Minimum remaining arc length in `pt` emitted as a trailing segment (suppresses rogue miter spikes).
const STUB_EPS_PT: f64 = 1e-6;

/// 5-point Gauss-Legendre quadrature nodes mapped from `[-1, 1]` to `[0, 1]`.
const GL5_T: [f64; 5] = [
    0.046_910_077_030_668_004,
    0.230_765_344_947_158_45,
    0.5,
    0.769_234_655_052_841_5,
    0.953_089_922_969_331_9,
];

/// 5-point Gauss-Legendre quadrature weights mapped from `[-1, 1]` to `[0, 1]`.
const GL5_W: [f64; 5] = [
    0.118_463_442_528_094_54,
    0.239_314_335_249_683_24,
    0.284_444_444_444_444_44,
    0.239_314_335_249_683_24,
    0.118_463_442_528_094_54,
];

/// Deterministic cache key for a pre-dashed resting subpath (`Send + Sync + 'static`).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(super) struct DashedPathKey {
    verbs: Vec<u8>,
    coords: Vec<u32>,
    dash_on_bits: u32,
    dash_off_bits: u32,
    res_scale_bits: u32,
}

impl DashedPathKey {
    fn from_path(path: &Path, pattern: [f32; 2], res_scale: f32) -> Self {
        let mut verbs = Vec::new();
        let mut coords = Vec::new();
        let norm = |v: f32| -> u32 {
            if v == 0.0 {
                0.0_f32.to_bits()
            } else {
                v.to_bits()
            }
        };
        for seg in path.segments() {
            match seg {
                PathSegment::MoveTo(p) => {
                    verbs.push(0);
                    coords.push(norm(p.x));
                    coords.push(norm(p.y));
                }
                PathSegment::LineTo(p) => {
                    verbs.push(1);
                    coords.push(norm(p.x));
                    coords.push(norm(p.y));
                }
                PathSegment::QuadTo(p1, p2) => {
                    verbs.push(2);
                    coords.push(norm(p1.x));
                    coords.push(norm(p1.y));
                    coords.push(norm(p2.x));
                    coords.push(norm(p2.y));
                }
                PathSegment::CubicTo(p1, p2, p3) => {
                    verbs.push(3);
                    coords.push(norm(p1.x));
                    coords.push(norm(p1.y));
                    coords.push(norm(p2.x));
                    coords.push(norm(p2.y));
                    coords.push(norm(p3.x));
                    coords.push(norm(p3.y));
                }
                PathSegment::Close => {
                    verbs.push(4);
                }
            }
        }
        Self {
            verbs,
            coords,
            dash_on_bits: norm(pattern[0]),
            dash_off_bits: norm(pattern[1]),
            res_scale_bits: norm(res_scale),
        }
    }
}

/// Capped per-session cache of pre-dashed resting subpaths (`IndexMap`, max `4096` entries).
#[derive(Debug, Default)]
pub(super) struct DashedPathCache {
    entries: IndexMap<DashedPathKey, Option<Path>>,
    #[cfg(test)]
    hit_count: usize,
}

impl DashedPathCache {
    pub(super) fn new() -> Self {
        Self {
            entries: IndexMap::new(),
            #[cfg(test)]
            hit_count: 0,
        }
    }

    pub(super) fn get_or_dash(
        &mut self,
        resting: &Path,
        pattern: [f32; 2],
        page_transform: &Transform,
    ) -> Option<&Path> {
        let res_scale = PathStroker::compute_resolution_scale(page_transform);
        let key = DashedPathKey::from_path(resting, pattern, res_scale);
        if self.entries.contains_key(&key) {
            #[cfg(test)]
            {
                self.hit_count += 1;
            }
            return self.entries.get(&key).and_then(Option::as_ref);
        }

        let dashed =
            StrokeDash::new(pattern.to_vec(), 0.0).and_then(|dash| resting.dash(&dash, res_scale));
        if self.entries.len() >= MAX_DASHED_CACHE_ENTRIES {
            self.entries.shift_remove_index(0);
        }
        self.entries.insert(key.clone(), dashed);
        self.entries.get(&key).and_then(Option::as_ref)
    }

    #[cfg(test)]
    pub(super) fn len(&self) -> usize {
        self.entries.len()
    }

    #[cfg(test)]
    pub(super) fn hit_count(&self) -> usize {
        self.hit_count
    }
}

/// Parsed single geometric curve segment in `f64` page-`pt` space.
#[derive(Debug, Clone, Copy)]
pub(super) enum CurveSeg {
    Line {
        p0: (f64, f64),
        p1: (f64, f64),
        len: f64,
    },
    Quad {
        p0: (f64, f64),
        p1: (f64, f64),
        p2: (f64, f64),
        len: f64,
    },
    Cubic {
        p0: (f64, f64),
        p1: (f64, f64),
        p2: (f64, f64),
        p3: (f64, f64),
        len: f64,
    },
}

impl CurveSeg {
    pub(super) const fn len(&self) -> f64 {
        match *self {
            Self::Line { len, .. } | Self::Quad { len, .. } | Self::Cubic { len, .. } => len,
        }
    }

    pub(super) const fn end_point(&self) -> (f64, f64) {
        match *self {
            Self::Line { p1, .. } => p1,
            Self::Quad { p2, .. } => p2,
            Self::Cubic { p3, .. } => p3,
        }
    }

    pub(super) fn push_full(&self, pb: &mut PathBuilder) {
        match *self {
            Self::Line { p1, .. } => pb.line_to(p1.0 as f32, p1.1 as f32),
            Self::Quad { p1, p2, .. } => {
                pb.quad_to(p1.0 as f32, p1.1 as f32, p2.0 as f32, p2.1 as f32);
            }
            Self::Cubic { p1, p2, p3, .. } => {
                pb.cubic_to(
                    p1.0 as f32,
                    p1.1 as f32,
                    p2.0 as f32,
                    p2.1 as f32,
                    p3.0 as f32,
                    p3.1 as f32,
                );
            }
        }
    }

    pub(super) fn end_tangent(&self) -> Option<(f64, f64)> {
        self.tangent_at(1.0)
    }

    pub(super) fn tangent_at(&self, t: f64) -> Option<(f64, f64)> {
        match *self {
            Self::Line { p0, p1, .. } => normalize_vec(p1.0 - p0.0, p1.1 - p0.1),
            Self::Quad { p0, p1, p2, .. } => {
                let d1 = quad_deriv(p0, p1, p2, t);
                normalize_vec(d1.0, d1.1).or_else(|| normalize_vec(p2.0 - p0.0, p2.1 - p0.1))
            }
            Self::Cubic { p0, p1, p2, p3, .. } => {
                let d1 = cubic_deriv(p0, p1, p2, p3, t);
                if let Some(u) = normalize_vec(d1.0, d1.1) {
                    return Some(u);
                }
                let d2 = cubic_second_deriv(p0, p1, p2, p3, t);
                let signed_d2 = if t >= 0.5 { (-d2.0, -d2.1) } else { d2 };
                normalize_vec(signed_d2.0, signed_d2.1)
                    .or_else(|| normalize_vec(p3.0 - p0.0, p3.1 - p0.1))
            }
        }
    }

    pub(super) fn split_at_dist(&self, dist: f64) -> (Self, (f64, f64), Option<(f64, f64)>) {
        match *self {
            Self::Line { p0, p1, len } => {
                let t = if len > 0.0 {
                    (dist / len).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                let pt = lerp2(p0, p1, t);
                let seg = Self::Line {
                    p0,
                    p1: pt,
                    len: dist.max(0.0),
                };
                let tan = normalize_vec(p1.0 - p0.0, p1.1 - p0.1);
                (seg, pt, tan)
            }
            Self::Quad { p0, p1, p2, len } => {
                let mut lo = 0.0_f64;
                let mut hi = 1.0_f64;
                let target = dist.clamp(0.0, len);
                for _ in 0..BISECTION_MAX_STEPS {
                    let mid = 0.5 * (lo + hi);
                    let (q0, q1, q2) = split_quad_left(p0, p1, p2, mid);
                    let l = quad_arc_length(q0, q1, q2);
                    if (l - target).abs() <= STUB_EPS_PT {
                        lo = mid;
                        hi = mid;
                        break;
                    }
                    if l < target {
                        lo = mid;
                    } else {
                        hi = mid;
                    }
                }
                let t = 0.5 * (lo + hi);
                let (q0, q1, q2) = split_quad_left(p0, p1, p2, t);
                let seg = Self::Quad {
                    p0: q0,
                    p1: q1,
                    p2: q2,
                    len: target,
                };
                let tan = self.tangent_at(t);
                (seg, q2, tan)
            }
            Self::Cubic {
                p0,
                p1,
                p2,
                p3,
                len,
            } => {
                let mut lo = 0.0_f64;
                let mut hi = 1.0_f64;
                let target = dist.clamp(0.0, len);
                for _ in 0..BISECTION_MAX_STEPS {
                    let mid = 0.5 * (lo + hi);
                    let (c0, c1, c2, c3) = split_cubic_left(p0, p1, p2, p3, mid);
                    let l = cubic_arc_length(c0, c1, c2, c3);
                    if (l - target).abs() <= STUB_EPS_PT {
                        lo = mid;
                        hi = mid;
                        break;
                    }
                    if l < target {
                        lo = mid;
                    } else {
                        hi = mid;
                    }
                }
                let t = 0.5 * (lo + hi);
                let (c0, c1, c2, c3) = split_cubic_left(p0, p1, p2, p3, t);
                let seg = Self::Cubic {
                    p0: c0,
                    p1: c1,
                    p2: c2,
                    p3: c3,
                    len: target,
                };
                let tan = self.tangent_at(t);
                (seg, c3, tan)
            }
        }
    }
}

/// Single logical subpath extracted from a `tiny_skia::Path`.
#[derive(Debug, Clone)]
pub(super) struct ParsedSubpath {
    pub start: (f64, f64),
    pub segments: Vec<CurveSeg>,
    pub closed: bool,
    pub total_len: f64,
}

impl ParsedSubpath {
    pub(super) fn to_skia_path(&self) -> Option<Path> {
        if self.segments.is_empty() {
            return None;
        }
        let mut pb = PathBuilder::new();
        pb.move_to(self.start.0 as f32, self.start.1 as f32);
        let draw_count = if self.closed {
            self.segments.len().saturating_sub(1)
        } else {
            self.segments.len()
        };
        for seg in &self.segments[..draw_count] {
            seg.push_full(&mut pb);
        }
        if self.closed {
            if let Some(last) = self.segments.last()
                && !matches!(last, CurveSeg::Line { .. })
            {
                last.push_full(&mut pb);
            }
            pb.close();
        }
        pb.finish()
    }
}

/// Decomposed `tiny_skia::Path` into ordered `ParsedSubpath`s with precomputed arc lengths.
#[derive(Debug, Clone)]
pub(super) struct ParsedPath {
    pub subpaths: Vec<ParsedSubpath>,
    pub total_len: f64,
}

/// Parses a `tiny_skia::Path` into logical subpaths measured in `f64` page `pt`.
pub(super) fn parse_path(path: &Path) -> ParsedPath {
    let mut subpaths: Vec<ParsedSubpath> = Vec::new();
    let mut current: Option<(ParsedSubpath, (f64, f64))> = None;

    let flush = |cur: &mut Option<(ParsedSubpath, (f64, f64))>, out: &mut Vec<ParsedSubpath>| {
        if let Some((sp, _)) = cur.take()
            && !sp.segments.is_empty()
            && sp.total_len > 0.0
        {
            out.push(sp);
        }
    };

    for seg in path.segments() {
        match seg {
            PathSegment::MoveTo(p) => {
                flush(&mut current, &mut subpaths);
                let pt = (f64::from(p.x), f64::from(p.y));
                current = Some((
                    ParsedSubpath {
                        start: pt,
                        segments: Vec::new(),
                        closed: false,
                        total_len: 0.0,
                    },
                    pt,
                ));
            }
            PathSegment::LineTo(p) => {
                if let Some((sp, cur_pt)) = current.as_mut() {
                    let next = (f64::from(p.x), f64::from(p.y));
                    let len = (next.0 - cur_pt.0).hypot(next.1 - cur_pt.1);
                    if len > 0.0 {
                        sp.segments.push(CurveSeg::Line {
                            p0: *cur_pt,
                            p1: next,
                            len,
                        });
                        sp.total_len += len;
                    }
                    *cur_pt = next;
                }
            }
            PathSegment::QuadTo(p1, p2) => {
                if let Some((sp, cur_pt)) = current.as_mut() {
                    let c1 = (f64::from(p1.x), f64::from(p1.y));
                    let c2 = (f64::from(p2.x), f64::from(p2.y));
                    let len = quad_arc_length(*cur_pt, c1, c2);
                    if len > 0.0 {
                        sp.segments.push(CurveSeg::Quad {
                            p0: *cur_pt,
                            p1: c1,
                            p2: c2,
                            len,
                        });
                        sp.total_len += len;
                    }
                    *cur_pt = c2;
                }
            }
            PathSegment::CubicTo(p1, p2, p3) => {
                if let Some((sp, cur_pt)) = current.as_mut() {
                    let c1 = (f64::from(p1.x), f64::from(p1.y));
                    let c2 = (f64::from(p2.x), f64::from(p2.y));
                    let c3 = (f64::from(p3.x), f64::from(p3.y));
                    let len = cubic_arc_length(*cur_pt, c1, c2, c3);
                    if len > 0.0 {
                        sp.segments.push(CurveSeg::Cubic {
                            p0: *cur_pt,
                            p1: c1,
                            p2: c2,
                            p3: c3,
                            len,
                        });
                        sp.total_len += len;
                    }
                    *cur_pt = c3;
                }
            }
            PathSegment::Close => {
                if let Some((sp, cur_pt)) = current.as_mut() {
                    let len = (sp.start.0 - cur_pt.0).hypot(sp.start.1 - cur_pt.1);
                    if len > 0.0 {
                        sp.segments.push(CurveSeg::Line {
                            p0: *cur_pt,
                            p1: sp.start,
                            len,
                        });
                        sp.total_len += len;
                    }
                    sp.closed = true;
                    *cur_pt = sp.start;
                }
                flush(&mut current, &mut subpaths);
            }
        }
    }
    flush(&mut current, &mut subpaths);

    let total_len = subpaths.iter().map(|sp| sp.total_len).sum();
    ParsedPath {
        subpaths,
        total_len,
    }
}

/// Evaluates `(tip_pt, unit_tangent)` at arc-length `dist` along `sp` without modifying `sp`.
pub(super) fn evaluate_subpath_at(
    sp: &ParsedSubpath,
    dist: f64,
) -> Option<((f64, f64), (f64, f64))> {
    if sp.segments.is_empty() || sp.total_len <= 0.0 || dist <= 0.0 {
        return None;
    }
    let target = dist.clamp(0.0, sp.total_len);
    let mut acc = 0.0_f64;
    for seg in &sp.segments {
        let seg_len = seg.len();
        if acc + seg_len >= target - STUB_EPS_PT {
            let local = (target - acc).clamp(0.0, seg_len);
            if local >= seg_len - STUB_EPS_PT {
                let pt = seg.end_point();
                let tan = seg.end_tangent()?;
                return Some((pt, tan));
            }
            let (_, pt, tan) = seg.split_at_dist(local);
            return Some((pt, tan?));
        }
        acc += seg_len;
    }
    let last = sp.segments.last()?;
    Some((last.end_point(), last.end_tangent()?))
}

/// Appends the geometric truncation of `sp` up to arc-length `budget` onto `pb`.
///
/// Suppresses trailing `<= 1e-6 pt` stubs and leaves truncated `Close` contours open.
pub(super) fn append_truncated_subpath(
    sp: &ParsedSubpath,
    budget: f64,
    pb: &mut PathBuilder,
) -> Option<((f64, f64), (f64, f64))> {
    if sp.segments.is_empty() || sp.total_len <= 0.0 || budget <= STUB_EPS_PT {
        return None;
    }

    if budget >= sp.total_len - STUB_EPS_PT {
        pb.move_to(sp.start.0 as f32, sp.start.1 as f32);
        let full_count = if sp.closed {
            sp.segments.len().saturating_sub(1)
        } else {
            sp.segments.len()
        };
        for seg in &sp.segments[..full_count] {
            seg.push_full(pb);
        }
        if sp.closed {
            if let Some(last) = sp.segments.last()
                && !matches!(last, CurveSeg::Line { .. })
            {
                last.push_full(pb);
            }
            pb.close();
        }
        let last = sp.segments.last()?;
        return last.end_tangent().map(|tan| (last.end_point(), tan));
    }

    let mut remaining = budget;
    let mut started = false;
    let mut last_tip: Option<((f64, f64), (f64, f64))> = None;

    for seg in &sp.segments {
        if remaining <= STUB_EPS_PT {
            break;
        }
        if !started {
            pb.move_to(sp.start.0 as f32, sp.start.1 as f32);
            started = true;
        }
        let seg_len = seg.len();
        if remaining >= seg_len - STUB_EPS_PT {
            seg.push_full(pb);
            if let Some(tan) = seg.end_tangent() {
                last_tip = Some((seg.end_point(), tan));
            }
            remaining = (remaining - seg_len).max(0.0);
        } else {
            let (partial, pt, tan) = seg.split_at_dist(remaining);
            partial.push_full(pb);
            if let Some(t) = tan {
                last_tip = Some((pt, t));
            }
            break;
        }
    }

    last_tip
}

/// Truncates a single logical subpath `sp` to distance `budget`, applying cached `Path::dash`
/// pre-dashing when `dash_pattern` is `Some([on, off])` so dashed strokes exhibit `0 px` drift.
///
/// Always evaluates `(tip_pt, unit_tangent)` on the untouched original `sp` at `budget`.
pub(super) fn append_revealed_subpath(
    sp: &ParsedSubpath,
    budget: f64,
    dash_pattern: Option<[f32; 2]>,
    page_transform: &Transform,
    dashed_cache: &mut DashedPathCache,
    pb: &mut PathBuilder,
) -> Option<StrokeTip> {
    if sp.segments.is_empty() || sp.total_len <= 0.0 || budget <= STUB_EPS_PT {
        return None;
    }

    let clamped = budget.clamp(0.0, sp.total_len);

    let Some(pattern) = dash_pattern else {
        return append_truncated_subpath(sp, clamped, pb);
    };

    let active_tip = evaluate_subpath_at(sp, clamped);
    let Some(resting_path) = sp.to_skia_path() else {
        return active_tip;
    };
    let Some(cached_dashed) = dashed_cache.get_or_dash(&resting_path, pattern, page_transform)
    else {
        return active_tip;
    };
    let parsed_dashes = parse_path(cached_dashed);
    if parsed_dashes.subpaths.is_empty() {
        return active_tip;
    }

    if !sp.closed {
        let on = f64::from(pattern[0]);
        let off = f64::from(pattern[1]);
        let period = on + off;
        if period > 0.0 {
            for (k, dash_sp) in parsed_dashes.subpaths.iter().enumerate() {
                let s0 = (k as f64) * period;
                let s1 = s0 + on;
                if clamped <= s0 + STUB_EPS_PT {
                    break;
                }
                if clamped >= s1 - STUB_EPS_PT {
                    let _ = append_truncated_subpath(dash_sp, dash_sp.total_len, pb);
                } else {
                    let local_d = (clamped - s0).min(dash_sp.total_len);
                    let _ = append_truncated_subpath(dash_sp, local_d, pb);
                    break;
                }
            }
        }
    } else if parsed_dashes.total_len > 0.0 {
        let mut rem = (clamped / sp.total_len) * parsed_dashes.total_len;
        for dash_sp in &parsed_dashes.subpaths {
            if rem <= STUB_EPS_PT {
                break;
            }
            let d = rem.min(dash_sp.total_len);
            let _ = append_truncated_subpath(dash_sp, d, pb);
            rem = (rem - dash_sp.total_len).max(0.0);
        }
    }

    active_tip
}

/// Strokes `path` with optional `StrokeReveal`, using exact resting `stroke_path_in_page` at
/// `progress == 1.0` and pre-dashed/solid truncation for `0 < progress < 1`.
pub(super) fn stroke_path_with_reveal(
    target: &mut RenderTarget<'_>,
    dashed_cache: &mut DashedPathCache,
    path: &Path,
    side: BoundStrokeSide,
    reveal: StrokeReveal,
) -> Result<Option<StrokeTip>, F10Error> {
    if reveal.progress <= 0.0 {
        return Ok(None);
    }

    let skia_stroke = make_skia_stroke(side)?;
    let paint = solid_paint(side.color);

    if reveal.progress >= 1.0 {
        target.stroke_path_in_page(path, &paint, &skia_stroke);
        let parsed = parse_path(path);
        let tip = parsed
            .subpaths
            .last()
            .and_then(|sp| evaluate_subpath_at(sp, sp.total_len));
        return Ok(tip);
    }

    let parsed = parse_path(path);
    if parsed.subpaths.is_empty() || parsed.total_len <= 0.0 {
        return Ok(None);
    }

    let pattern = stroke_dash_pattern(side.style, side.weight.get(), EmitTarget::Raster)?;
    let page_ts = target.page_transform();
    let mut pb = PathBuilder::new();
    let mut active_tip = None;

    match reveal.mode {
        StrokeRevealMode::Sequential => {
            let mut rem = f64::from(reveal.progress) * parsed.total_len;
            for sp in &parsed.subpaths {
                if rem <= STUB_EPS_PT {
                    break;
                }
                let d = rem.min(sp.total_len);
                if let Some(tip) =
                    append_revealed_subpath(sp, d, pattern, &page_ts, dashed_cache, &mut pb)
                {
                    active_tip = Some(tip);
                }
                rem = (rem - sp.total_len).max(0.0);
            }
        }
        StrokeRevealMode::PerSubpath => {
            for sp in &parsed.subpaths {
                let d = f64::from(reveal.progress) * sp.total_len;
                if let Some(tip) =
                    append_revealed_subpath(sp, d, pattern, &page_ts, dashed_cache, &mut pb)
                {
                    active_tip = Some(tip);
                }
            }
        }
    }

    if let Some(truncated) = pb.finish() {
        let mut solid_stroke = skia_stroke;
        solid_stroke.dash = None;
        target.stroke_path_in_page(&truncated, &paint, &solid_stroke);
    }

    Ok(active_tip)
}

/// Computes linear `[0.85, 1.0]` late-fade opacity factor for arrowheads and `AtEnd` markers.
pub(super) fn late_fade_opacity(progress: f32) -> f32 {
    if progress >= 1.0 {
        1.0
    } else if progress <= 0.85 {
        0.0
    } else {
        ((progress - 0.85) / 0.15).clamp(0.0, 1.0)
    }
}

/// Scales an `Rgba` color's alpha channel by `factor` in `0.0..=1.0`.
pub(super) fn scale_rgba_alpha(color: Rgba, factor: f32) -> Rgba {
    let a = (f32::from(color.a) * factor.clamp(0.0, 1.0))
        .round()
        .clamp(0.0, 255.0) as u8;
    Rgba {
        r: color.r,
        g: color.g,
        b: color.b,
        a,
    }
}

/// Re-orients a resting 3-vertex arrowhead polygon `[tip, base_a, base_b]` onto `(new_tip, unit_tangent)`.
pub(super) fn reorient_triangle_polygon(
    resting: [(f32, f32); 3],
    new_tip: (f64, f64),
    unit_tangent: (f64, f64),
) -> Result<[(f32, f32); 3], F10Error> {
    let tip = (f64::from(resting[0].0), f64::from(resting[0].1));
    let ba = (f64::from(resting[1].0), f64::from(resting[1].1));
    let bb = (f64::from(resting[2].0), f64::from(resting[2].1));
    let base_mid = (0.5 * (ba.0 + bb.0), 0.5 * (ba.1 + bb.1));
    let length = (tip.0 - base_mid.0).hypot(tip.1 - base_mid.1);
    let width = (ba.0 - bb.0).hypot(ba.1 - bb.1);
    triangle_arrowhead_vertices(
        new_tip,
        unit_tangent,
        ArrowDimensions { length, width },
        EmitTarget::Raster,
    )
}

fn draw_revealed_end_arrowhead(
    target: &mut RenderTarget<'_>,
    resting_head: Option<[(f32, f32); 3]>,
    active_tip: Option<((f64, f64), (f64, f64))>,
    color: Rgba,
    progress: f32,
    arrowhead: ArrowheadReveal,
) -> Result<(), F10Error> {
    let Some(resting) = resting_head else {
        return Ok(());
    };
    if progress <= 0.0 {
        return Ok(());
    }
    match arrowhead {
        ArrowheadReveal::Hidden => Ok(()),
        ArrowheadReveal::LateFade => {
            let alpha = late_fade_opacity(progress);
            if alpha > 0.0 {
                draw_triangle_vertices(target, resting, scale_rgba_alpha(color, alpha));
            }
            Ok(())
        }
        ArrowheadReveal::TrackTip => {
            if progress >= 1.0 {
                draw_triangle_vertices(target, resting, color);
                return Ok(());
            }
            if let Some((tip, tangent)) = active_tip {
                let verts = reorient_triangle_polygon(resting, tip, tangent)?;
                draw_triangle_vertices(target, verts, color);
            }
            Ok(())
        }
    }
}

/// Borrowed draw arguments for `draw_revealed_arrowed_segment`.
pub(super) struct ArrowedSegmentRevealArgs {
    pub start: (f32, f32),
    pub end: (f32, f32),
    pub side: BoundStrokeSide,
    pub start_arrow: ArrowHead,
    pub end_arrow: ArrowHead,
    pub reveal: StrokeReveal,
}

/// Paints an arrowed 2-point segment (`rule` or 2-point `edge`) with `StrokeReveal`.
pub(super) fn draw_revealed_arrowed_segment(
    target: &mut RenderTarget<'_>,
    dashed_cache: &mut DashedPathCache,
    args: ArrowedSegmentRevealArgs,
) -> Result<(), F10Error> {
    let ArrowedSegmentRevealArgs {
        start,
        end,
        side,
        start_arrow,
        end_arrow,
        reveal,
    } = args;
    if reveal.is_resting_identity() {
        return draw_arrowed_segment(target, start, end, side, start_arrow, end_arrow);
    }
    if reveal.progress <= 0.0 || !side.weight.is_positive() {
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

    let mut active_tip = None;
    if let Some((s, e)) = trimmed.shaft {
        let mut pb = PathBuilder::new();
        pb.move_to(s.0, s.1);
        pb.line_to(e.0, e.1);
        if let Some(path) = pb.finish() {
            active_tip = stroke_path_with_reveal(target, dashed_cache, &path, side, reveal)?;
        }
    }

    if !matches!(reveal.arrowhead, ArrowheadReveal::Hidden)
        && let Some(tri) = trimmed.start_head
    {
        draw_triangle_vertices(target, tri, side.color);
    }

    draw_revealed_end_arrowhead(
        target,
        trimmed.end_head,
        active_tip,
        side.color,
        reveal.progress,
        reveal.arrowhead,
    )
}

/// Paints a multi-point `diagram` `edge` polyline with `StrokeReveal`.
pub(super) fn draw_revealed_connector_polyline(
    target: &mut RenderTarget<'_>,
    dashed_cache: &mut DashedPathCache,
    render_points: &[Point],
    side: BoundStrokeSide,
    start_arrow: ArrowHead,
    end_arrow: ArrowHead,
    reveal: StrokeReveal,
) -> Result<(), F10Error> {
    if reveal.is_resting_identity() {
        return paint_connector_polyline(target, render_points, side, start_arrow, end_arrow);
    }
    if reveal.progress <= 0.0 || !side.weight.is_positive() || render_points.len() < 2 {
        return Ok(());
    }
    if let [p0, p1] = render_points {
        return draw_revealed_arrowed_segment(
            target,
            dashed_cache,
            ArrowedSegmentRevealArgs {
                start: (p0.x.get(), p0.y.get()),
                end: (p1.x.get(), p1.y.get()),
                side,
                start_arrow,
                end_arrow,
                reveal,
            },
        );
    }

    let trimmed = trim_connector_polyline(
        render_points,
        side.weight.get(),
        start_arrow,
        end_arrow,
        EmitTarget::Raster,
    )?;

    let mut active_tip = None;
    if let [first, rest @ ..] = trimmed.shaft_points.as_slice()
        && !rest.is_empty()
    {
        let mut pb = PathBuilder::new();
        pb.move_to(first.0, first.1);
        for &(x, y) in rest {
            pb.line_to(x, y);
        }
        if let Some(path) = pb.finish() {
            active_tip = stroke_path_with_reveal(target, dashed_cache, &path, side, reveal)?;
        }
    }

    if !matches!(reveal.arrowhead, ArrowheadReveal::Hidden)
        && let Some(tri) = trimmed.start_head
    {
        draw_triangle_vertices(target, tri, side.color);
    }

    draw_revealed_end_arrowhead(
        target,
        trimmed.end_head,
        active_tip,
        side.color,
        reveal.progress,
        reveal.arrowhead,
    )
}

/// Borrowed layout geometry for a `LaidOutConnector::Bus` passed to `paint_bus_connector_animated`.
pub(super) struct BusConnectorDrawArgs<'a> {
    pub bus: &'a BoundBusConnector,
    pub from_point: Point,
    pub branch_points: &'a [Point],
    pub bar_coord: Pt,
    pub trunk: Option<(Point, Point)>,
    pub crossbar: Option<(Point, Point)>,
    pub drops: &'a [Option<(Point, Point)>],
    pub connector_reveal: Option<StrokeReveal>,
    pub branch_overrides: &'a IndexMap<(usize, usize), ValidatedTargetOverride>,
    pub connector_index: usize,
}

/// Paints a `LaidOutConnector::Bus` with junction-split disjoint crossbar fan-out, pre-dashed
/// crossbar clipping (`0 px` dash drift across `0.0..=1.0`), and per-branch `DiagramBusBranch` overrides.
pub(super) fn paint_bus_connector_animated(
    target: &mut RenderTarget<'_>,
    dashed_cache: &mut DashedPathCache,
    args: BusConnectorDrawArgs<'_>,
) -> Result<(), F10Error> {
    let bus = args.bus;
    let stroke = bus.stroke;
    if !stroke.weight.is_positive() {
        return Ok(());
    }

    let active_reveal = args.connector_reveal.filter(|sr| !sr.is_resting_identity());
    let has_branch_ov = (0..args.drops.len()).any(|b| {
        args.branch_overrides
            .get(&(args.connector_index, b))
            .is_some_and(|ov| !ov.is_resting_identity())
    });

    if active_reveal.is_none() && !has_branch_ov {
        // Exact Increment 2 resting fast path.
        if let Some((a, b)) = args.trunk {
            draw_arrowed_segment(
                target,
                (a.x.get(), a.y.get()),
                (b.x.get(), b.y.get()),
                stroke,
                bus.start_arrow,
                ArrowHead::None,
            )?;
        }
        if let Some((a, b)) = args.crossbar {
            draw_arrowed_segment(
                target,
                (a.x.get(), a.y.get()),
                (b.x.get(), b.y.get()),
                stroke,
                ArrowHead::None,
                ArrowHead::None,
            )?;
        }
        for &(a, b) in args.drops.iter().flatten() {
            draw_arrowed_segment(
                target,
                (a.x.get(), a.y.get()),
                (b.x.get(), b.y.get()),
                stroke,
                ArrowHead::None,
                bus.end_arrow,
            )?;
        }
        return Ok(());
    }

    let horizontal_crossbar = matches!(bus.from.side, PortSide::Top | PortSide::Bottom);
    let j_coord = if horizontal_crossbar {
        f64::from(args.from_point.x.get())
    } else {
        f64::from(args.from_point.y.get())
    };
    let bar_fixed = f64::from(args.bar_coord.get());

    // Trim trunk and drops to exact resting shafts.
    let trimmed_trunk = match args.trunk {
        Some((a, b)) => Some(trim_arrowed_segment(
            (a.x.get(), a.y.get()),
            (b.x.get(), b.y.get()),
            stroke.weight.get(),
            bus.start_arrow,
            ArrowHead::None,
            EmitTarget::Raster,
        )?),
        None => None,
    };
    let l_trunk = trimmed_trunk
        .and_then(|t| t.shaft)
        .map_or(0.0_f64, |(s, e)| {
            (f64::from(e.0) - f64::from(s.0)).hypot(f64::from(e.1) - f64::from(s.1))
        });

    let mut trimmed_drops = Vec::with_capacity(args.drops.len());
    let mut branch_deltas = Vec::with_capacity(args.drops.len());
    let mut branch_drop_lens = Vec::with_capacity(args.drops.len());
    let mut branch_total_lens = Vec::with_capacity(args.drops.len());

    for (b_idx, drop_opt) in args.drops.iter().enumerate() {
        let d_coord = args.branch_points.get(b_idx).map_or(j_coord, |pt| {
            if horizontal_crossbar {
                f64::from(pt.x.get())
            } else {
                f64::from(pt.y.get())
            }
        });
        let delta = d_coord - j_coord;
        let dist = delta.abs();

        let trimmed = match *drop_opt {
            Some((a, b)) => Some(trim_arrowed_segment(
                (a.x.get(), a.y.get()),
                (b.x.get(), b.y.get()),
                stroke.weight.get(),
                ArrowHead::None,
                bus.end_arrow,
                EmitTarget::Raster,
            )?),
            None => None,
        };
        let l_drop = trimmed.and_then(|t| t.shaft).map_or(0.0_f64, |(s, e)| {
            (f64::from(e.0) - f64::from(s.0)).hypot(f64::from(e.1) - f64::from(s.1))
        });

        trimmed_drops.push(trimmed);
        branch_deltas.push(delta);
        branch_drop_lens.push(l_drop);
        branch_total_lens.push(l_trunk + dist + l_drop);
    }

    if let Some(sr) = active_reveal {
        if sr.progress <= 0.0 {
            return Ok(());
        }

        let l_max = branch_total_lens.iter().copied().fold(l_trunk, f64::max);
        let mut branch_budgets = Vec::with_capacity(args.drops.len());
        let mut max_d_b = 0.0_f64;
        for &l_b in &branch_total_lens {
            let d_b = match sr.mode {
                StrokeRevealMode::Sequential => f64::from(sr.progress) * l_max,
                StrokeRevealMode::PerSubpath => f64::from(sr.progress) * l_b,
            };
            max_d_b = max_d_b.max(d_b);
            branch_budgets.push(d_b);
        }
        if branch_budgets.is_empty() {
            max_d_b = f64::from(sr.progress) * l_trunk;
        }

        // 1. Trunk drawn up to `min(max_b(d_b), L_trunk)`.
        if let Some(tr) = trimmed_trunk {
            let trunk_d = max_d_b.min(l_trunk);
            if let Some((s, e)) = tr.shaft
                && l_trunk > 0.0
                && trunk_d > STUB_EPS_PT
            {
                let trunk_p = (trunk_d / l_trunk).clamp(0.0, 1.0) as f32;
                let mut pb = PathBuilder::new();
                pb.move_to(s.0, s.1);
                pb.line_to(e.0, e.1);
                if let Some(path) = pb.finish() {
                    let _ = stroke_path_with_reveal(
                        target,
                        dashed_cache,
                        &path,
                        stroke,
                        StrokeReveal {
                            progress: trunk_p,
                            mode: StrokeRevealMode::Sequential,
                            arrowhead: sr.arrowhead,
                            markers: sr.markers,
                        },
                    )?;
                }
            }
            if !matches!(sr.arrowhead, ArrowheadReveal::Hidden)
                && let Some(head) = tr.start_head
            {
                draw_triangle_vertices(target, head, stroke.color);
            }
        }

        // 2. Crossbar split around junction `J` into min-side and max-side reaches.
        let mut arm_min_reach = 0.0_f64;
        let mut arm_max_reach = 0.0_f64;
        for (b_idx, &delta) in branch_deltas.iter().enumerate() {
            let dist = delta.abs();
            let reach = (branch_budgets[b_idx] - l_trunk).clamp(0.0, dist);
            if delta < 0.0 {
                arm_min_reach = arm_min_reach.max(reach);
            } else if delta > 0.0 {
                arm_max_reach = arm_max_reach.max(reach);
            }
        }

        if let Some((c0, c1)) = args.crossbar
            && (arm_min_reach > STUB_EPS_PT || arm_max_reach > STUB_EPS_PT)
        {
            paint_bus_crossbar_params(
                target,
                dashed_cache,
                BusCrossbarParams {
                    crossbar: (c0, c1),
                    horizontal: horizontal_crossbar,
                    fixed: bar_fixed,
                    win_min: j_coord - arm_min_reach,
                    win_max: j_coord + arm_max_reach,
                    side: stroke,
                    full_resting: sr.progress >= 1.0,
                },
            )?;
        }

        // 3. Drops (each composed inside any `DiagramBusBranch` override).
        for (b_idx, drop_opt) in args.drops.iter().enumerate() {
            let dist = branch_deltas[b_idx].abs();
            let l_drop = branch_drop_lens[b_idx];
            let drop_d = (branch_budgets[b_idx] - l_trunk - dist).clamp(0.0, l_drop);
            let branch_p = if branch_total_lens[b_idx] > 0.0 {
                (branch_budgets[b_idx] / branch_total_lens[b_idx]).clamp(0.0, 1.0) as f32
            } else {
                sr.progress
            };
            let drop_p = if l_drop > 0.0 {
                (drop_d / l_drop).clamp(0.0, 1.0) as f32
            } else if branch_budgets[b_idx] >= l_trunk + dist - STUB_EPS_PT {
                1.0
            } else {
                0.0
            };

            let branch_ov = args.branch_overrides.get(&(args.connector_index, b_idx));
            let effective_sr = match branch_ov.and_then(|ov| ov.stroke_reveal) {
                Some(b_sr) => StrokeReveal {
                    progress: drop_p * b_sr.progress,
                    mode: b_sr.mode,
                    arrowhead: b_sr.arrowhead,
                    markers: b_sr.markers,
                },
                None => StrokeReveal {
                    progress: drop_p,
                    mode: sr.mode,
                    arrowhead: sr.arrowhead,
                    markers: sr.markers,
                },
            };
            let head_progress = match branch_ov.and_then(|ov| ov.stroke_reveal) {
                Some(b_sr) => branch_p * b_sr.progress,
                None => branch_p,
            };

            paint_single_bus_drop(
                target,
                dashed_cache,
                BusDropDrawArgs {
                    drop_seg: *drop_opt,
                    trimmed: trimmed_drops[b_idx],
                    stroke,
                    end_arrow: bus.end_arrow,
                    branch_ov,
                    reveal: Some((effective_sr, head_progress)),
                },
            )?;
        }
    } else {
        // Connector itself has no active stroke_reveal; only per-branch overrides are active.
        if let Some((a, b)) = args.trunk {
            draw_arrowed_segment(
                target,
                (a.x.get(), a.y.get()),
                (b.x.get(), b.y.get()),
                stroke,
                bus.start_arrow,
                ArrowHead::None,
            )?;
        }
        if let Some((a, b)) = args.crossbar {
            draw_arrowed_segment(
                target,
                (a.x.get(), a.y.get()),
                (b.x.get(), b.y.get()),
                stroke,
                ArrowHead::None,
                ArrowHead::None,
            )?;
        }
        for (b_idx, drop_opt) in args.drops.iter().enumerate() {
            let branch_ov = args.branch_overrides.get(&(args.connector_index, b_idx));
            let branch_sr = branch_ov
                .and_then(|ov| ov.stroke_reveal)
                .filter(|sr| !sr.is_resting_identity())
                .map(|sr| (sr, sr.progress));
            paint_single_bus_drop(
                target,
                dashed_cache,
                BusDropDrawArgs {
                    drop_seg: *drop_opt,
                    trimmed: trimmed_drops[b_idx],
                    stroke,
                    end_arrow: bus.end_arrow,
                    branch_ov,
                    reveal: branch_sr,
                },
            )?;
        }
    }

    Ok(())
}

struct BusDropDrawArgs<'a> {
    drop_seg: Option<(Point, Point)>,
    trimmed: Option<crate::compiler::emit::common::TrimmedArrowSegment>,
    stroke: BoundStrokeSide,
    end_arrow: ArrowHead,
    branch_ov: Option<&'a ValidatedTargetOverride>,
    reveal: Option<(StrokeReveal, f32)>,
}

fn paint_single_bus_drop(
    target: &mut RenderTarget<'_>,
    dashed_cache: &mut DashedPathCache,
    args: BusDropDrawArgs<'_>,
) -> Result<(), F10Error> {
    let Some((a, b)) = args.drop_seg else {
        return Ok(());
    };
    let BusDropDrawArgs {
        trimmed,
        stroke,
        end_arrow,
        branch_ov,
        reveal,
        ..
    } = args;
    let mut draw_drop = |t: &mut RenderTarget<'_>| -> Result<(), F10Error> {
        let Some((sr, head_progress)) = reveal else {
            return draw_arrowed_segment(
                t,
                (a.x.get(), a.y.get()),
                (b.x.get(), b.y.get()),
                stroke,
                ArrowHead::None,
                end_arrow,
            );
        };
        if sr.progress <= 0.0 && head_progress <= 0.0 {
            return Ok(());
        }
        let Some(tr) = trimmed else {
            return Ok(());
        };
        let mut active_tip = None;
        if let Some((s, e)) = tr.shaft
            && sr.progress > 0.0
        {
            let mut pb = PathBuilder::new();
            pb.move_to(s.0, s.1);
            pb.line_to(e.0, e.1);
            if let Some(path) = pb.finish() {
                active_tip = stroke_path_with_reveal(t, dashed_cache, &path, stroke, sr)?;
            }
        }
        // Only draw arrowhead once the drop itself has begun revealing (zero floating drops).
        if sr.progress > 0.0 || (tr.shaft.is_none() && head_progress > 0.0) {
            let eff_head_p =
                if sr.progress < 1.0 && matches!(sr.arrowhead, ArrowheadReveal::TrackTip) {
                    sr.progress
                } else {
                    head_progress
                };
            draw_revealed_end_arrowhead(
                t,
                tr.end_head,
                active_tip,
                stroke.color,
                eff_head_p,
                sr.arrowhead,
            )?;
        }
        Ok(())
    };

    if let Some(ov) = branch_ov
        && !ov.is_resting_identity()
    {
        let drop_pad = stroke.weight.get().max(1.0) * 4.0;
        let ext_pad =
            arrow_extent_pad(stroke.weight.get(), ArrowHead::None, end_arrow).max(drop_pad);
        let anchor_and_wipe_bbox = [
            a.x.get().min(b.x.get()) - drop_pad,
            a.y.get().min(b.y.get()) - drop_pad,
            a.x.get().max(b.x.get()) + drop_pad,
            a.y.get().max(b.y.get()) + drop_pad,
        ];
        let layer_bbox = [
            a.x.get().min(b.x.get()) - ext_pad,
            a.y.get().min(b.y.get()) - ext_pad,
            a.x.get().max(b.x.get()) + ext_pad,
            a.y.get().max(b.y.get()) + ext_pad,
        ];
        with_override_scope(
            target,
            OverrideScope {
                opacity: ov.opacity.unwrap_or(1.0),
                transform: ov.transform,
                clip: ov.clip,
                anchor_and_wipe_bbox,
                layer_bbox,
            },
            draw_drop,
        )
    } else {
        draw_drop(target)
    }
}

struct BusCrossbarParams {
    crossbar: (Point, Point),
    horizontal: bool,
    fixed: f64,
    win_min: f64,
    win_max: f64,
    side: BoundStrokeSide,
    full_resting: bool,
}

/// Paints the revealed crossbar sub-interval `[win_min, win_max]` with `0 px` dash drift for
/// dashed/dotted `Bus` strokes by pre-dashing the resting `bar_min -> bar_max` crossbar once
/// and clipping each cached dash segment to `[win_min, win_max]`.
fn paint_bus_crossbar_params(
    target: &mut RenderTarget<'_>,
    dashed_cache: &mut DashedPathCache,
    p: BusCrossbarParams,
) -> Result<(), F10Error> {
    let (c0, c1) = p.crossbar;
    let (raw_a, raw_b) = if p.horizontal {
        (f64::from(c0.x.get()), f64::from(c1.x.get()))
    } else {
        (f64::from(c0.y.get()), f64::from(c1.y.get()))
    };
    let bar_min = raw_a.min(raw_b);
    let bar_max = raw_a.max(raw_b);
    let clip_min = p.win_min.max(bar_min);
    let clip_max = p.win_max.min(bar_max);
    if clip_max <= clip_min + STUB_EPS_PT {
        return Ok(());
    }

    let skia_stroke = make_skia_stroke(p.side)?;
    let paint = solid_paint(p.side.color);

    if p.full_resting && clip_min <= bar_min + STUB_EPS_PT && clip_max >= bar_max - STUB_EPS_PT {
        let mut pb = PathBuilder::new();
        pb.move_to(c0.x.get(), c0.y.get());
        pb.line_to(c1.x.get(), c1.y.get());
        if let Some(path) = pb.finish() {
            target.stroke_path_in_page(&path, &paint, &skia_stroke);
        }
        return Ok(());
    }

    let pattern = stroke_dash_pattern(p.side.style, p.side.weight.get(), EmitTarget::Raster)?;
    let Some(pattern) = pattern else {
        let mut pb = PathBuilder::new();
        if p.horizontal {
            pb.move_to(clip_min as f32, p.fixed as f32);
            pb.line_to(clip_max as f32, p.fixed as f32);
        } else {
            pb.move_to(p.fixed as f32, clip_min as f32);
            pb.line_to(p.fixed as f32, clip_max as f32);
        }
        if let Some(path) = pb.finish() {
            target.stroke_path_in_page(&path, &paint, &skia_stroke);
        }
        return Ok(());
    };

    // Pre-dash resting crossbar (matching resting endpoint order c0 -> c1) and clip each dash.
    let mut resting_pb = PathBuilder::new();
    resting_pb.move_to(c0.x.get(), c0.y.get());
    resting_pb.line_to(c1.x.get(), c1.y.get());
    let Some(resting_path) = resting_pb.finish() else {
        return Ok(());
    };
    let page_ts = target.page_transform();
    let Some(cached_dashed) = dashed_cache.get_or_dash(&resting_path, pattern, &page_ts) else {
        return Ok(());
    };

    let mut out_pb = PathBuilder::new();
    let mut cur_start: Option<(f64, f64)> = None;
    for seg in cached_dashed.segments() {
        match seg {
            PathSegment::MoveTo(pt) => {
                cur_start = Some((f64::from(pt.x), f64::from(pt.y)));
            }
            PathSegment::LineTo(pt) => {
                if let Some(st) = cur_start {
                    let en = (f64::from(pt.x), f64::from(pt.y));
                    let (sa, sb) = if p.horizontal {
                        (st.0.min(en.0), st.0.max(en.0))
                    } else {
                        (st.1.min(en.1), st.1.max(en.1))
                    };
                    let ia = sa.max(clip_min);
                    let ib = sb.min(clip_max);
                    if ib > ia + STUB_EPS_PT {
                        if p.horizontal {
                            out_pb.move_to(ia as f32, p.fixed as f32);
                            out_pb.line_to(ib as f32, p.fixed as f32);
                        } else {
                            out_pb.move_to(p.fixed as f32, ia as f32);
                            out_pb.line_to(p.fixed as f32, ib as f32);
                        }
                    }
                    cur_start = Some(en);
                }
            }
            PathSegment::QuadTo(_, _) | PathSegment::CubicTo(_, _, _) | PathSegment::Close => {}
        }
    }

    if let Some(clipped_path) = out_pb.finish() {
        let mut solid_stroke = skia_stroke;
        solid_stroke.dash = None;
        target.stroke_path_in_page(&clipped_path, &paint, &solid_stroke);
    }

    Ok(())
}

/// Projects `pt` onto an ordered slice of `ParsedSubpath`s, returning `(subpath_index, arc_len_on_subpath)`
/// of the nearest point (used for `MarkerReveal::AlongStroke`).
pub(super) fn project_point_onto_subpaths(
    pt: (f64, f64),
    subpaths: &[ParsedSubpath],
) -> Option<(usize, f64)> {
    let mut best_dist_sq = f64::INFINITY;
    let mut best: Option<(usize, f64)> = None;

    for (sp_idx, sp) in subpaths.iter().enumerate() {
        let mut acc = 0.0_f64;
        for seg in &sp.segments {
            let seg_len = seg.len();
            match *seg {
                CurveSeg::Line { p0, p1, len } => {
                    let dx = p1.0 - p0.0;
                    let dy = p1.1 - p0.1;
                    let denom = dx * dx + dy * dy;
                    let t = if denom > 0.0 {
                        (((pt.0 - p0.0) * dx + (pt.1 - p0.1) * dy) / denom).clamp(0.0, 1.0)
                    } else {
                        0.0
                    };
                    let proj = (p0.0 + t * dx, p0.1 + t * dy);
                    let d2 = (pt.0 - proj.0).powi(2) + (pt.1 - proj.1).powi(2);
                    if d2 < best_dist_sq {
                        best_dist_sq = d2;
                        best = Some((sp_idx, acc + t * len));
                    }
                }
                CurveSeg::Quad { p0, p1, p2, len } => {
                    const SAMPLES: usize = 16;
                    for i in 0..=SAMPLES {
                        let t = (i as f64) / (SAMPLES as f64);
                        let p = eval_quad(p0, p1, p2, t);
                        let d2 = (pt.0 - p.0).powi(2) + (pt.1 - p.1).powi(2);
                        if d2 < best_dist_sq {
                            best_dist_sq = d2;
                            best = Some((sp_idx, acc + t * len));
                        }
                    }
                }
                CurveSeg::Cubic {
                    p0,
                    p1,
                    p2,
                    p3,
                    len,
                } => {
                    const SAMPLES: usize = 16;
                    for i in 0..=SAMPLES {
                        let t = (i as f64) / (SAMPLES as f64);
                        let p = eval_cubic(p0, p1, p2, p3, t);
                        let d2 = (pt.0 - p.0).powi(2) + (pt.1 - p.1).powi(2);
                        if d2 < best_dist_sq {
                            best_dist_sq = d2;
                            best = Some((sp_idx, acc + t * len));
                        }
                    }
                }
            }
            acc += seg_len;
        }
    }

    best
}

// ============================================================================
// Pure f64 Bézier geometry & adaptive 5-point Gauss-Legendre arc-length helpers
// ============================================================================

#[inline]
fn lerp2(a: (f64, f64), b: (f64, f64), t: f64) -> (f64, f64) {
    (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t)
}

#[inline]
fn normalize_vec(x: f64, y: f64) -> Option<(f64, f64)> {
    let len = x.hypot(y);
    if len > 1e-9 && len.is_finite() {
        Some((x / len, y / len))
    } else {
        None
    }
}

#[inline]
fn eval_quad(p0: (f64, f64), p1: (f64, f64), p2: (f64, f64), t: f64) -> (f64, f64) {
    let mt = 1.0 - t;
    (
        mt * mt * p0.0 + 2.0 * mt * t * p1.0 + t * t * p2.0,
        mt * mt * p0.1 + 2.0 * mt * t * p1.1 + t * t * p2.1,
    )
}

#[inline]
fn quad_deriv(p0: (f64, f64), p1: (f64, f64), p2: (f64, f64), t: f64) -> (f64, f64) {
    let mt = 1.0 - t;
    (
        2.0 * mt * (p1.0 - p0.0) + 2.0 * t * (p2.0 - p1.0),
        2.0 * mt * (p1.1 - p0.1) + 2.0 * t * (p2.1 - p1.1),
    )
}

fn split_quad_left(
    p0: (f64, f64),
    p1: (f64, f64),
    p2: (f64, f64),
    t: f64,
) -> ((f64, f64), (f64, f64), (f64, f64)) {
    let q0 = lerp2(p0, p1, t);
    let q1 = lerp2(p1, p2, t);
    let r = lerp2(q0, q1, t);
    (p0, q0, r)
}

fn split_quad_half(p0: Point2, p1: Point2, p2: Point2) -> (QuadCtrl, QuadCtrl) {
    let q0 = lerp2(p0, p1, 0.5);
    let q1 = lerp2(p1, p2, 0.5);
    let m = lerp2(q0, q1, 0.5);
    ((p0, q0, m), (m, q1, p2))
}

fn gl5_quad_len(p0: (f64, f64), p1: (f64, f64), p2: (f64, f64)) -> f64 {
    let mut sum = 0.0_f64;
    for i in 0..5 {
        let d = quad_deriv(p0, p1, p2, GL5_T[i]);
        sum += GL5_W[i] * d.0.hypot(d.1);
    }
    sum
}

fn quad_arc_length(p0: (f64, f64), p1: (f64, f64), p2: (f64, f64)) -> f64 {
    quad_arc_length_rec(p0, p1, p2, gl5_quad_len(p0, p1, p2), ARC_LEN_TOL_PT, 0)
}

fn quad_arc_length_rec(
    p0: (f64, f64),
    p1: (f64, f64),
    p2: (f64, f64),
    whole: f64,
    tol: f64,
    depth: u8,
) -> f64 {
    let ((l0, l1, l2), (r0, r1, r2)) = split_quad_half(p0, p1, p2);
    let left = gl5_quad_len(l0, l1, l2);
    let right = gl5_quad_len(r0, r1, r2);
    if depth >= ARC_LEN_MAX_DEPTH || ((left + right) - whole).abs() <= tol {
        left + right
    } else {
        quad_arc_length_rec(l0, l1, l2, left, tol * 0.5, depth + 1)
            + quad_arc_length_rec(r0, r1, r2, right, tol * 0.5, depth + 1)
    }
}

#[inline]
fn eval_cubic(
    p0: (f64, f64),
    p1: (f64, f64),
    p2: (f64, f64),
    p3: (f64, f64),
    t: f64,
) -> (f64, f64) {
    let mt = 1.0 - t;
    let mt2 = mt * mt;
    let t2 = t * t;
    (
        mt2 * mt * p0.0 + 3.0 * mt2 * t * p1.0 + 3.0 * mt * t2 * p2.0 + t2 * t * p3.0,
        mt2 * mt * p0.1 + 3.0 * mt2 * t * p1.1 + 3.0 * mt * t2 * p2.1 + t2 * t * p3.1,
    )
}

#[inline]
fn cubic_deriv(
    p0: (f64, f64),
    p1: (f64, f64),
    p2: (f64, f64),
    p3: (f64, f64),
    t: f64,
) -> (f64, f64) {
    let mt = 1.0 - t;
    let a = 3.0 * mt * mt;
    let b = 6.0 * mt * t;
    let c = 3.0 * t * t;
    (
        a * (p1.0 - p0.0) + b * (p2.0 - p1.0) + c * (p3.0 - p2.0),
        a * (p1.1 - p0.1) + b * (p2.1 - p1.1) + c * (p3.1 - p2.1),
    )
}

#[inline]
fn cubic_second_deriv(
    p0: (f64, f64),
    p1: (f64, f64),
    p2: (f64, f64),
    p3: (f64, f64),
    t: f64,
) -> (f64, f64) {
    let mt = 1.0 - t;
    (
        6.0 * mt * (p2.0 - 2.0 * p1.0 + p0.0) + 6.0 * t * (p3.0 - 2.0 * p2.0 + p1.0),
        6.0 * mt * (p2.1 - 2.0 * p1.1 + p0.1) + 6.0 * t * (p3.1 - 2.0 * p2.1 + p1.1),
    )
}

fn split_cubic_left(p0: Point2, p1: Point2, p2: Point2, p3: Point2, t: f64) -> CubicCtrl {
    let q0 = lerp2(p0, p1, t);
    let q1 = lerp2(p1, p2, t);
    let q2 = lerp2(p2, p3, t);
    let r0 = lerp2(q0, q1, t);
    let r1 = lerp2(q1, q2, t);
    let s = lerp2(r0, r1, t);
    (p0, q0, r0, s)
}

fn split_cubic_half(p0: Point2, p1: Point2, p2: Point2, p3: Point2) -> (CubicCtrl, CubicCtrl) {
    let q0 = lerp2(p0, p1, 0.5);
    let q1 = lerp2(p1, p2, 0.5);
    let q2 = lerp2(p2, p3, 0.5);
    let r0 = lerp2(q0, q1, 0.5);
    let r1 = lerp2(q1, q2, 0.5);
    let m = lerp2(r0, r1, 0.5);
    ((p0, q0, r0, m), (m, r1, q2, p3))
}

fn gl5_cubic_len(p0: (f64, f64), p1: (f64, f64), p2: (f64, f64), p3: (f64, f64)) -> f64 {
    let mut sum = 0.0_f64;
    for i in 0..5 {
        let d = cubic_deriv(p0, p1, p2, p3, GL5_T[i]);
        sum += GL5_W[i] * d.0.hypot(d.1);
    }
    sum
}

fn cubic_arc_length(p0: (f64, f64), p1: (f64, f64), p2: (f64, f64), p3: (f64, f64)) -> f64 {
    cubic_arc_length_rec(
        p0,
        p1,
        p2,
        p3,
        gl5_cubic_len(p0, p1, p2, p3),
        ARC_LEN_TOL_PT,
        0,
    )
}

fn cubic_arc_length_rec(
    p0: (f64, f64),
    p1: (f64, f64),
    p2: (f64, f64),
    p3: (f64, f64),
    whole: f64,
    tol: f64,
    depth: u8,
) -> f64 {
    let ((l0, l1, l2, l3), (r0, r1, r2, r3)) = split_cubic_half(p0, p1, p2, p3);
    let left = gl5_cubic_len(l0, l1, l2, l3);
    let right = gl5_cubic_len(r0, r1, r2, r3);
    if depth >= ARC_LEN_MAX_DEPTH || ((left + right) - whole).abs() <= tol {
        left + right
    } else {
        cubic_arc_length_rec(l0, l1, l2, l3, left, tol * 0.5, depth + 1)
            + cubic_arc_length_rec(r0, r1, r2, r3, right, tol * 0.5, depth + 1)
    }
}
