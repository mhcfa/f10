//! Progressive geometric arc-length stroke reveal engine (`LineTo`, adaptive 5-point
//! Gauss-Legendre + De Casteljau `QuadTo`/`CubicTo`, `Close`), cached `Path::dash` pre-dashing
//! (`0 px` dash drift), `LaidOutConnector::Bus` junction-split fan-out, and arrowhead/marker helpers.

use indexmap::IndexMap;
use tiny_skia::{Path, PathBuilder, PathSegment, PathStroker, StrokeDash, Transform};

use crate::compiler::bind::{BoundBusConnector, BoundStrokeSide};
use crate::compiler::emit::common::{
    stroke_dash_pattern, trim_arrowed_segment, trim_connector_polyline,
};
use crate::compiler::emit::frame::{StrokeReveal, ValidatedTargetOverride};
use crate::compiler::emit::raster::paint::{
    OverrideScope, RenderTarget, arrow_extent_pad, draw_arrowed_segment, draw_triangle_vertices,
    make_skia_stroke, paint_connector_polyline, solid_paint, with_override_scope,
};
use crate::error::{EmitTarget, F10Error};
use crate::geometry::{Point, Pt};
use crate::spec::{ArrowHead, PortSide, Rgba};

/// 2D point in page-space `pt`.
type Point2 = (f64, f64);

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
pub(super) const STUB_EPS_PT: f64 = 1e-6;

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
    dash_array_bits: Vec<u32>,
    dash_offset_bits: u32,
    res_scale_bits: u32,
}

impl DashedPathKey {
    fn from_path(path: &Path, dash_array: &[f32], dash_offset: f32, res_scale: f32) -> Self {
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
            dash_array_bits: dash_array.iter().copied().map(norm).collect(),
            dash_offset_bits: norm(dash_offset),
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
        dash_array: &[f32],
        dash_offset: f32,
        page_transform: &Transform,
    ) -> Option<&Path> {
        let res_scale = PathStroker::compute_resolution_scale(page_transform);
        let key = DashedPathKey::from_path(resting, dash_array, dash_offset, res_scale);
        if self.entries.contains_key(&key) {
            #[cfg(test)]
            {
                self.hit_count += 1;
            }
            return self.entries.get(&key).and_then(Option::as_ref);
        }

        let dashed = StrokeDash::new(dash_array.to_vec(), dash_offset)
            .and_then(|dash| resting.dash(&dash, res_scale));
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
        p0: Point2,
        p1: Point2,
        len: f64,
    },
    Quad {
        p0: Point2,
        p1: Point2,
        p2: Point2,
        len: f64,
    },
    Cubic {
        p0: Point2,
        p1: Point2,
        p2: Point2,
        p3: Point2,
        len: f64,
    },
}

impl CurveSeg {
    pub(super) const fn len(&self) -> f64 {
        match *self {
            Self::Line { len, .. } | Self::Quad { len, .. } | Self::Cubic { len, .. } => len,
        }
    }

    pub(super) const fn end_point(&self) -> Point2 {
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

    pub(super) fn point_at_dist(&self, dist: f64) -> Point2 {
        match *self {
            Self::Line { p0, p1, len } => {
                let t = if len > 0.0 {
                    (dist / len).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                lerp2(p0, p1, t)
            }
            Self::Quad { p0, p1, p2, len } => {
                let target = dist.clamp(0.0, len);
                if target <= 0.0 || len <= 0.0 {
                    return p0;
                }
                if target >= len {
                    return p2;
                }
                let mut lo = 0.0_f64;
                let mut hi = 1.0_f64;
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
                eval_quad(p0, p1, p2, 0.5 * (lo + hi))
            }
            Self::Cubic {
                p0,
                p1,
                p2,
                p3,
                len,
            } => {
                let target = dist.clamp(0.0, len);
                if target <= 0.0 || len <= 0.0 {
                    return p0;
                }
                if target >= len {
                    return p3;
                }
                let mut lo = 0.0_f64;
                let mut hi = 1.0_f64;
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
                eval_cubic(p0, p1, p2, p3, 0.5 * (lo + hi))
            }
        }
    }

    pub(super) fn split_at_dist(&self, dist: f64) -> Self {
        match *self {
            Self::Line { p0, p1, len } => {
                let t = if len > 0.0 {
                    (dist / len).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                let pt = lerp2(p0, p1, t);
                Self::Line {
                    p0,
                    p1: pt,
                    len: dist.max(0.0),
                }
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
                Self::Quad {
                    p0: q0,
                    p1: q1,
                    p2: q2,
                    len: target,
                }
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
                Self::Cubic {
                    p0: c0,
                    p1: c1,
                    p2: c2,
                    p3: c3,
                    len: target,
                }
            }
        }
    }
}

/// Single logical subpath extracted from a `tiny_skia::Path`.
#[derive(Debug, Clone)]
pub(super) struct ParsedSubpath {
    pub start: Point2,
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

/// Parses a `tiny_skia::Path` (`LineTo`, `QuadTo`, `CubicTo`, `Close`) into logical subpaths
/// measured in `f64` page `pt` via adaptive 5-point Gauss-Legendre + De Casteljau quadrature.
pub(super) fn parse_path(path: &Path) -> ParsedPath {
    let mut subpaths: Vec<ParsedSubpath> = Vec::new();
    let mut current: Option<(ParsedSubpath, Point2)> = None;

    let flush = |cur: &mut Option<(ParsedSubpath, Point2)>, out: &mut Vec<ParsedSubpath>| {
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

/// Evaluates the exact point at normalized arc-length fraction `u in [0, 1]` along `sp`
/// using pure IEEE-754 curve inversion (zero trig).
///
/// Returns `None` on non-finite `u`, empty/non-positive `sp`, or non-finite geometry.
/// Pins `u <= 0.0` to `sp.start`, and `u >= 1.0` to `sp.start` when `sp.closed` (guaranteeing
/// bit-identical 12-o'clock wrap-around seams) or to the final segment's `end_point()` when open.
pub(super) fn subpath_point_at_frac(sp: &ParsedSubpath, u: f64) -> Option<(f64, f64)> {
    if !u.is_finite()
        || sp.segments.is_empty()
        || !sp.total_len.is_finite()
        || sp.total_len <= 0.0
        || !sp.start.0.is_finite()
        || !sp.start.1.is_finite()
    {
        return None;
    }
    if u <= 0.0 {
        return Some(sp.start);
    }
    if u >= 1.0 {
        let pt = if sp.closed {
            sp.start
        } else {
            sp.segments.last()?.end_point()
        };
        return (pt.0.is_finite() && pt.1.is_finite()).then_some(pt);
    }

    let target_s = (u * sp.total_len).clamp(0.0, sp.total_len);
    let mut seg_idx = 0_usize;
    let mut seg_start_s = 0.0_f64;
    while seg_idx + 1 < sp.segments.len() {
        let Some(cur_seg) = sp.segments.get(seg_idx) else {
            break;
        };
        let seg_end_s = seg_start_s + cur_seg.len();
        if target_s <= seg_end_s {
            break;
        }
        seg_start_s = seg_end_s;
        seg_idx += 1;
    }

    let cur_seg = sp.segments.get(seg_idx)?;
    let local_d = (target_s - seg_start_s).clamp(0.0, cur_seg.len());
    let pt = cur_seg.point_at_dist(local_d);
    (pt.0.is_finite() && pt.1.is_finite()).then_some(pt)
}

/// Uniformly samples `sp` over normalized arc-length range `[u0, u1]` into `sample_count + 1`
/// points in one monotonic `O(M + sample_count)` forward pass.
///
/// Requires `sample_count >= 1`, finite `0.0 <= u0 < u1 <= 1.0`, and a valid positive-length
/// subpath; pins index `0` to `subpath_point_at_frac(sp, u0)` and index `sample_count` to
/// `subpath_point_at_frac(sp, u1)` (returning `Vec::new()` on invalid inputs).
pub(super) fn sample_subpath_range_uniform(
    sp: &ParsedSubpath,
    u0: f64,
    u1: f64,
    sample_count: usize,
) -> Vec<(f64, f64)> {
    if sample_count == 0
        || !u0.is_finite()
        || !u1.is_finite()
        || u0 < 0.0
        || u1 > 1.0
        || u0 >= u1
        || sp.segments.is_empty()
        || !sp.total_len.is_finite()
        || sp.total_len <= 0.0
    {
        return Vec::new();
    }

    let (Some(p_start), Some(p_end)) =
        (subpath_point_at_frac(sp, u0), subpath_point_at_frac(sp, u1))
    else {
        return Vec::new();
    };

    let Some(out_len) = sample_count.checked_add(1) else {
        return Vec::new();
    };
    let mut out = Vec::with_capacity(out_len);
    let s0 = (u0 * sp.total_len).clamp(0.0, sp.total_len);
    let s1 = (u1 * sp.total_len).clamp(s0, sp.total_len);
    let span_s = s1 - s0;
    let denom = sample_count as f64;

    let mut seg_idx = 0_usize;
    let mut seg_start_s = 0.0_f64;

    for i in 0..out_len {
        if i == 0 {
            out.push(p_start);
            continue;
        }
        if i == sample_count {
            out.push(p_end);
            continue;
        }

        let target_s = (s0 + ((i as f64) / denom) * span_s).clamp(0.0, sp.total_len);
        while seg_idx + 1 < sp.segments.len() {
            let Some(cur_seg) = sp.segments.get(seg_idx) else {
                break;
            };
            let seg_end_s = seg_start_s + cur_seg.len();
            if target_s <= seg_end_s {
                break;
            }
            seg_start_s = seg_end_s;
            seg_idx += 1;
        }

        let Some(cur_seg) = sp.segments.get(seg_idx) else {
            return Vec::new();
        };
        let local_d = (target_s - seg_start_s).clamp(0.0, cur_seg.len());
        let pt = cur_seg.point_at_dist(local_d);
        if !pt.0.is_finite() || !pt.1.is_finite() {
            return Vec::new();
        }
        out.push(pt);
    }

    out
}

/// Resamples `sp` at `sample_count` uniform arc-length intervals in a single monotonic
/// `O(M + N)` forward pass over `sp.segments`.
///
/// Returns `sample_count + 1` points for open subpaths (pinned at exact `sp.start` and final
/// `end_point()`), `sample_count` points for closed subpaths (pinned at exact `sp.start`), and
/// `Vec::new()` for `sample_count == 0` or degenerate zero-length subpaths.
pub(super) fn resample_subpath_uniform(sp: &ParsedSubpath, sample_count: usize) -> Vec<(f64, f64)> {
    if sample_count == 0
        || sp.segments.is_empty()
        || !sp.total_len.is_finite()
        || sp.total_len <= 0.0
    {
        return Vec::new();
    }

    let out_len = if sp.closed {
        sample_count
    } else {
        sample_count.saturating_add(1)
    };
    let mut out = Vec::with_capacity(out_len);
    let step = sp.total_len / (sample_count as f64);
    let last_pt = sp.segments.last().map_or(sp.start, CurveSeg::end_point);

    let mut seg_idx = 0_usize;
    let mut seg_start_s = 0.0_f64;

    for i in 0..out_len {
        if i == 0 {
            out.push(sp.start);
            continue;
        }
        if !sp.closed && i == sample_count {
            out.push(last_pt);
            continue;
        }

        let target_s = (i as f64 * step).clamp(0.0, sp.total_len);
        while seg_idx + 1 < sp.segments.len() {
            let Some(cur_seg) = sp.segments.get(seg_idx) else {
                break;
            };
            let seg_end_s = seg_start_s + cur_seg.len();
            if target_s <= seg_end_s {
                break;
            }
            seg_start_s = seg_end_s;
            seg_idx += 1;
        }

        if let Some(cur_seg) = sp.segments.get(seg_idx) {
            let local_d = (target_s - seg_start_s).clamp(0.0, cur_seg.len());
            out.push(cur_seg.point_at_dist(local_d));
        } else {
            out.push(last_pt);
        }
    }

    out
}

/// Appends the geometric truncation of `sp` up to arc-length `budget` onto `pb`.
///
/// Suppresses trailing `<= 1e-6 pt` stubs and leaves truncated `Close` contours open.
pub(super) fn append_truncated_subpath(sp: &ParsedSubpath, budget: f64, pb: &mut PathBuilder) {
    if sp.segments.is_empty() || sp.total_len <= 0.0 || budget <= STUB_EPS_PT {
        return;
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
        return;
    }

    let mut remaining = budget;
    let mut started = false;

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
            remaining = (remaining - seg_len).max(0.0);
        } else {
            seg.split_at_dist(remaining).push_full(pb);
            break;
        }
    }
}

/// Mirrors `tiny-skia-path`'s `adjust_dash_offset` so phase alignment is bit-identical to `Path::dash`.
fn adjust_dash_offset(mut offset: f32, len: f32) -> f32 {
    if offset < 0.0 {
        offset = -offset;
        if offset > len {
            offset %= len;
        }
        offset = len - offset;
        if offset == len {
            offset = 0.0;
        }
        offset
    } else if offset >= len {
        offset % len
    } else {
        offset
    }
}

/// Mirrors `tiny-skia-path`'s `find_first_interval` to locate `(first_len, first_index)`.
fn find_first_interval(dash_array: &[f32], mut dash_offset: f32) -> (f32, usize) {
    for (i, gap) in dash_array.iter().copied().enumerate() {
        if dash_offset > gap || (dash_offset == gap && gap != 0.0) {
            dash_offset -= gap;
        } else {
            return (gap - dash_offset, i);
        }
    }
    (dash_array.first().copied().unwrap_or(0.0), 0)
}

/// Lazy iterator yielding consecutive ON dash intervals `(s0, s1)` matching `tiny-skia-path`'s `dash_impl`.
struct DashOnIntervalIter<'a> {
    dash_array: &'a [f32],
    index: usize,
    d_len: f32,
    distance: f64,
}

impl<'a> DashOnIntervalIter<'a> {
    fn new(dash_array: &'a [f32], first_len: f32, first_index: usize) -> Self {
        Self {
            dash_array,
            index: first_index,
            d_len: first_len,
            distance: 0.0,
        }
    }

    fn advance(&mut self) {
        self.distance += f64::from(self.d_len);
        self.index += 1;
        if self.index >= self.dash_array.len() {
            self.index = 0;
        }
        self.d_len = self.dash_array.get(self.index).copied().unwrap_or(0.0);
    }

    fn next_on(&mut self) -> (f64, f64) {
        for _ in 0..self.dash_array.len().saturating_add(1) {
            if self.index.is_multiple_of(2) {
                let s0 = self.distance;
                let s1 = s0 + f64::from(self.d_len);
                self.advance();
                return (s0, s1);
            }
            self.advance();
        }
        (self.distance, self.distance)
    }
}

/// Parses pre-dashed subpaths emitted by `tiny_skia::Path::dash`, preserving zero-length dot
/// subpaths (`MoveTo(p); LineTo(p)`) emitted for dotted strokes (`dasharray="0 6"` + round caps).
fn parse_dashed_subpaths(path: &Path) -> Vec<ParsedSubpath> {
    let mut subpaths: Vec<ParsedSubpath> = Vec::new();
    let mut current: Option<(ParsedSubpath, Point2, bool)> = None;

    let flush = |cur: &mut Option<(ParsedSubpath, Point2, bool)>, out: &mut Vec<ParsedSubpath>| {
        if let Some((mut sp, _, saw_zero_verb)) = cur.take() {
            if !sp.segments.is_empty() && sp.total_len > 0.0 {
                out.push(sp);
            } else if saw_zero_verb {
                sp.segments.push(CurveSeg::Line {
                    p0: sp.start,
                    p1: sp.start,
                    len: 0.0,
                });
                sp.closed = false;
                sp.total_len = 0.0;
                out.push(sp);
            }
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
                    false,
                ));
            }
            PathSegment::LineTo(p) => {
                if let Some((sp, cur_pt, saw_zero_verb)) = current.as_mut() {
                    let next = (f64::from(p.x), f64::from(p.y));
                    let len = (next.0 - cur_pt.0).hypot(next.1 - cur_pt.1);
                    if len > 0.0 {
                        sp.segments.push(CurveSeg::Line {
                            p0: *cur_pt,
                            p1: next,
                            len,
                        });
                        sp.total_len += len;
                    } else {
                        *saw_zero_verb = true;
                    }
                    *cur_pt = next;
                }
            }
            PathSegment::QuadTo(p1, p2) => {
                if let Some((sp, cur_pt, saw_zero_verb)) = current.as_mut() {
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
                    } else {
                        *saw_zero_verb = true;
                    }
                    *cur_pt = c2;
                }
            }
            PathSegment::CubicTo(p1, p2, p3) => {
                if let Some((sp, cur_pt, saw_zero_verb)) = current.as_mut() {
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
                    } else {
                        *saw_zero_verb = true;
                    }
                    *cur_pt = c3;
                }
            }
            PathSegment::Close => {
                if let Some((sp, cur_pt, _)) = current.as_mut() {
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
    subpaths
}

fn emit_full_dash(dash_sp: &ParsedSubpath, pb: &mut PathBuilder) {
    if dash_sp.total_len <= 0.0 {
        if !dash_sp.segments.is_empty() {
            pb.move_to(dash_sp.start.0 as f32, dash_sp.start.1 as f32);
            pb.line_to(dash_sp.start.0 as f32, dash_sp.start.1 as f32);
        }
        return;
    }
    append_truncated_subpath(dash_sp, dash_sp.total_len, pb);
}

/// Truncates a single logical subpath `sp` to distance `budget`, applying cached `Path::dash`
/// pre-dashing when `dash` is `Some((dash_array, dash_offset))` so arbitrary even-length dashes
/// and finite offsets exhibit `0 px` drift on straight and curved, open and closed contours.
pub(super) fn append_revealed_subpath(
    sp: &ParsedSubpath,
    budget: f64,
    dash: Option<(&[f32], f32)>,
    page_transform: &Transform,
    dashed_cache: &mut DashedPathCache,
    pb: &mut PathBuilder,
) {
    if sp.segments.is_empty() || sp.total_len <= 0.0 || budget <= STUB_EPS_PT {
        return;
    }

    let clamped = budget.clamp(0.0, sp.total_len);

    let Some((dash_array, dash_offset)) = dash else {
        append_truncated_subpath(sp, clamped, pb);
        return;
    };

    if dash_array.len() < 2
        || !dash_array.len().is_multiple_of(2)
        || !dash_offset.is_finite()
        || dash_array.iter().any(|&v| !v.is_finite() || v < 0.0)
    {
        append_truncated_subpath(sp, clamped, pb);
        return;
    }
    let interval_len: f32 = dash_array.iter().sum();
    if !interval_len.is_finite() || interval_len <= 0.0 {
        append_truncated_subpath(sp, clamped, pb);
        return;
    }

    let Some(resting_path) = sp.to_skia_path() else {
        return;
    };
    let Some(cached_dashed) =
        dashed_cache.get_or_dash(&resting_path, dash_array, dash_offset, page_transform)
    else {
        return;
    };
    let parsed_dashes = parse_dashed_subpaths(cached_dashed);
    if parsed_dashes.is_empty() {
        return;
    }

    if clamped >= sp.total_len - STUB_EPS_PT {
        for dash_sp in &parsed_dashes {
            emit_full_dash(dash_sp, pb);
        }
        return;
    }

    let adj_offset = adjust_dash_offset(dash_offset, interval_len);
    let (first_len, first_index) = find_first_interval(dash_array, adj_offset);
    let mut on_iter = DashOnIntervalIter::new(dash_array, first_len, first_index);

    let emit_dash = |s0: f64, s1: f64, dash_sp: &ParsedSubpath, pb: &mut PathBuilder| -> bool {
        if dash_sp.total_len <= 0.0 {
            if clamped + STUB_EPS_PT < s0 {
                return false;
            }
            emit_full_dash(dash_sp, pb);
            return true;
        }
        if clamped <= s0 + STUB_EPS_PT {
            return false;
        }
        if clamped >= s1 - STUB_EPS_PT {
            emit_full_dash(dash_sp, pb);
            true
        } else {
            let local_d = (clamped - s0).min(dash_sp.total_len);
            append_truncated_subpath(dash_sp, local_d, pb);
            false
        }
    };

    if sp.closed && first_index.is_multiple_of(2) {
        // `tiny_skia::Path::dash` skips the initial ON dash on closed contours strictly when
        // `first_index % 2 == 0` and emits `[0, first_len]` at the very end (standalone if the
        // contour ended in a gap, or appended onto the final dash if it ended inside an ON
        // interval). Unwrap it so dashes reveal in chronological `[0 .. sp.total_len]` order with
        // zero drift against `resting_path.dash(...)`.
        let n = parsed_dashes.len();
        let last = &parsed_dashes[n - 1];
        let (first_dash_0, tail_dash_m) =
            unwrap_closed_wrap_dash(last, sp.start, f64::from(first_len).min(sp.total_len));

        let (s0_first, s1_first) = on_iter.next_on();
        if let Some(ref d0) = first_dash_0
            && !emit_dash(s0_first, s1_first, d0, pb)
        {
            return;
        }
        for dash_sp in &parsed_dashes[..n - 1] {
            let (s0, s1) = on_iter.next_on();
            if !emit_dash(s0, s1, dash_sp, pb) {
                return;
            }
        }
        if let Some(ref dm) = tail_dash_m {
            let (s0, s1) = on_iter.next_on();
            let _ = emit_dash(s0, s1, dm, pb);
        }
    } else {
        for dash_sp in &parsed_dashes {
            let (s0, s1) = on_iter.next_on();
            if !emit_dash(s0, s1, dash_sp, pb) {
                break;
            }
        }
    }
}

/// Splits `tiny_skia::Path::dash`'s final closed-contour subpath into `(dash_0, tail_dash_m)`.
fn unwrap_closed_wrap_dash(
    last: &ParsedSubpath,
    sp_start: Point2,
    expected_head_len: f64,
) -> (Option<ParsedSubpath>, Option<ParsedSubpath>) {
    const JOIN_EPS_PT: f64 = 1e-3;
    let close_to_start =
        |pt: Point2| -> bool { (pt.0 - sp_start.0).hypot(pt.1 - sp_start.1) <= JOIN_EPS_PT };

    if close_to_start(last.start) {
        return (Some(last.clone()), None);
    }

    let mut best_split: Option<(usize, f64)> = None;
    let mut prefix_len = 0.0_f64;
    for (idx, seg) in last.segments.iter().enumerate() {
        prefix_len += seg.len();
        if close_to_start(seg.end_point()) {
            let suffix_len = (last.total_len - prefix_len).max(0.0);
            let err = (suffix_len - expected_head_len).abs();
            if best_split.is_none_or(|(_, best_err)| err < best_err) {
                best_split = Some((idx, err));
            }
        }
    }

    if let Some((split_idx, _)) = best_split {
        let tail_segs = last.segments[..=split_idx].to_vec();
        let tail_len: f64 = tail_segs.iter().map(CurveSeg::len).sum();
        let head_segs = last.segments[split_idx + 1..].to_vec();
        let head_len: f64 = head_segs.iter().map(CurveSeg::len).sum();
        let head = (!head_segs.is_empty() && head_len > 0.0).then_some(ParsedSubpath {
            start: sp_start,
            segments: head_segs,
            closed: false,
            total_len: head_len,
        });
        let tail = (!tail_segs.is_empty() && tail_len > 0.0).then_some(ParsedSubpath {
            start: last.start,
            segments: tail_segs,
            closed: false,
            total_len: tail_len,
        });
        (head, tail)
    } else {
        (None, Some(last.clone()))
    }
}

/// Strokes `path` with sequential `StrokeReveal`, using exact resting `stroke_path_in_page` at
/// `progress == 1.0` and pre-dashed/solid truncation for `0 < progress < 1`.
pub(super) fn stroke_path_with_reveal(
    target: &mut RenderTarget<'_>,
    dashed_cache: &mut DashedPathCache,
    path: &Path,
    side: BoundStrokeSide,
    reveal: StrokeReveal,
) -> Result<(), F10Error> {
    if reveal.progress <= 0.0 {
        return Ok(());
    }

    let skia_stroke = make_skia_stroke(side)?;
    let paint = solid_paint(side.color);

    if reveal.progress >= 1.0 {
        target.stroke_path_in_page(path, &paint, &skia_stroke);
        return Ok(());
    }

    let parsed = parse_path(path);
    if parsed.subpaths.is_empty() || parsed.total_len <= 0.0 {
        return Ok(());
    }

    let pattern = stroke_dash_pattern(side.style, side.weight.get(), EmitTarget::Raster)?;
    let dash = pattern.as_ref().map(|pat| (pat.as_slice(), 0.0_f32));
    let page_ts = target.page_transform();
    let mut pb = PathBuilder::new();

    let mut rem = f64::from(reveal.progress) * parsed.total_len;
    for sp in &parsed.subpaths {
        if rem <= STUB_EPS_PT {
            break;
        }
        let d = rem.min(sp.total_len);
        append_revealed_subpath(sp, d, dash, &page_ts, dashed_cache, &mut pb);
        rem = (rem - sp.total_len).max(0.0);
    }

    if let Some(truncated) = pb.finish() {
        let mut solid_stroke = skia_stroke;
        solid_stroke.dash = None;
        target.stroke_path_in_page(&truncated, &paint, &solid_stroke);
    }

    Ok(())
}

/// Computes linear `[0.85, 1.0]` late-fade opacity factor for arrowheads.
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

fn draw_revealed_end_arrowhead(
    target: &mut RenderTarget<'_>,
    resting_head: Option<[(f32, f32); 3]>,
    color: Rgba,
    progress: f32,
) {
    let Some(resting) = resting_head else {
        return;
    };
    if progress <= 0.0 {
        return;
    }
    let alpha = late_fade_opacity(progress);
    if alpha > 0.0 {
        draw_triangle_vertices(target, resting, scale_rgba_alpha(color, alpha));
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

    if let Some((s, e)) = trimmed.shaft {
        let mut pb = PathBuilder::new();
        pb.move_to(s.0, s.1);
        pb.line_to(e.0, e.1);
        if let Some(path) = pb.finish() {
            stroke_path_with_reveal(target, dashed_cache, &path, side, reveal)?;
        }
    }

    if let Some(tri) = trimmed.start_head {
        draw_triangle_vertices(target, tri, side.color);
    }

    draw_revealed_end_arrowhead(target, trimmed.end_head, side.color, reveal.progress);
    Ok(())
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

    if let [first, rest @ ..] = trimmed.shaft_points.as_slice()
        && !rest.is_empty()
    {
        let mut pb = PathBuilder::new();
        pb.move_to(first.0, first.1);
        for &(x, y) in rest {
            pb.line_to(x, y);
        }
        if let Some(path) = pb.finish() {
            stroke_path_with_reveal(target, dashed_cache, &path, side, reveal)?;
        }
    }

    if let Some(tri) = trimmed.start_head {
        draw_triangle_vertices(target, tri, side.color);
    }

    draw_revealed_end_arrowhead(target, trimmed.end_head, side.color, reveal.progress);
    Ok(())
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

/// Effective relative opacity (`0.0..=1.0`) for one bus branch (`0.0` when transform is singular
/// or `stroke_reveal.progress <= 0.0`).
pub(super) fn bus_branch_effective_opacity(ov: Option<&ValidatedTargetOverride>) -> f32 {
    let Some(ov) = ov else {
        return 1.0;
    };
    if ov.transform.is_some_and(|t| t.is_singular())
        || ov.stroke_reveal.is_some_and(|sr| sr.progress <= 0.0)
    {
        return 0.0;
    }
    ov.opacity.unwrap_or(1.0).clamp(0.0, 1.0)
}

/// Effective relative opacity of a bus trunk: max opacity across all leaf branches (`1.0` if branchless).
pub(super) fn bus_trunk_opacity(
    branch_count: usize,
    connector_index: usize,
    branch_overrides: &IndexMap<(usize, usize), ValidatedTargetOverride>,
) -> f32 {
    if branch_count == 0 {
        return 1.0;
    }
    (0..branch_count)
        .map(|b_idx| bus_branch_effective_opacity(branch_overrides.get(&(connector_index, b_idx))))
        .fold(0.0_f32, f32::max)
}

#[derive(Debug, Clone, Copy)]
pub(super) struct CrossbarSpan {
    pub(super) min: f64,
    pub(super) max: f64,
    pub(super) opacity: f32,
}

/// Partitions a bus crossbar `[bar_min, bar_max]` around junction `j_coord` into disjoint
/// sub-spans, assigning each sub-span the maximum effective opacity of all leaf branches it feeds
/// and coalescing adjacent equal-opacity spans (including across `j_coord`).
pub(super) fn build_bus_crossbar_spans(
    j_coord: f64,
    bar_min: f64,
    bar_max: f64,
    branch_coords: &[f64],
    branch_ops: &[f32],
) -> Vec<CrossbarSpan> {
    let mut raw: Vec<CrossbarSpan> = Vec::new();

    if bar_min < j_coord - STUB_EPS_PT {
        let mut min_side: Vec<(f64, f32)> = branch_coords
            .iter()
            .zip(branch_ops)
            .filter_map(|(&d, &op)| {
                (d < j_coord - STUB_EPS_PT).then_some((d.clamp(bar_min, j_coord), op))
            })
            .collect();
        min_side.sort_by(|a, b| a.0.total_cmp(&b.0));

        let mut running_max = 0.0_f32;
        let mut idx = 0_usize;
        while idx < min_side.len() {
            let cur_x = min_side[idx].0;
            while idx < min_side.len() && min_side[idx].0 <= cur_x + STUB_EPS_PT {
                running_max = running_max.max(min_side[idx].1);
                idx += 1;
            }
            let next_x = if idx < min_side.len() {
                min_side[idx].0
            } else {
                j_coord
            };
            if next_x > cur_x + STUB_EPS_PT {
                raw.push(CrossbarSpan {
                    min: cur_x,
                    max: next_x,
                    opacity: running_max,
                });
            }
        }
    }

    if bar_max > j_coord + STUB_EPS_PT {
        let mut max_side: Vec<(f64, f32)> = branch_coords
            .iter()
            .zip(branch_ops)
            .filter_map(|(&d, &op)| {
                (d > j_coord + STUB_EPS_PT).then_some((d.clamp(j_coord, bar_max), op))
            })
            .collect();
        max_side.sort_by(|a, b| b.0.total_cmp(&a.0));

        let mut max_spans: Vec<CrossbarSpan> = Vec::new();
        let mut running_max = 0.0_f32;
        let mut idx = 0_usize;
        while idx < max_side.len() {
            let cur_x = max_side[idx].0;
            while idx < max_side.len() && max_side[idx].0 >= cur_x - STUB_EPS_PT {
                running_max = running_max.max(max_side[idx].1);
                idx += 1;
            }
            let next_x = if idx < max_side.len() {
                max_side[idx].0
            } else {
                j_coord
            };
            if cur_x > next_x + STUB_EPS_PT {
                max_spans.push(CrossbarSpan {
                    min: next_x,
                    max: cur_x,
                    opacity: running_max,
                });
            }
        }
        max_spans.reverse();
        raw.extend(max_spans);
    }

    let mut coalesced: Vec<CrossbarSpan> = Vec::with_capacity(raw.len());
    for span in raw {
        if span.opacity <= 0.0 || span.max <= span.min + STUB_EPS_PT {
            continue;
        }
        if let Some(prev) = coalesced.last_mut()
            && prev.opacity.to_bits() == span.opacity.to_bits()
            && (span.min - prev.max).abs() <= STUB_EPS_PT
        {
            prev.max = span.max;
        } else {
            coalesced.push(span);
        }
    }
    coalesced
}

pub(super) fn include_segment_bbox(
    bbox: &mut Option<[f32; 4]>,
    a: (f32, f32),
    b: (f32, f32),
    pad: f32,
) {
    let min_x = a.0.min(b.0) - pad;
    let min_y = a.1.min(b.1) - pad;
    let max_x = a.0.max(b.0) + pad;
    let max_y = a.1.max(b.1) + pad;
    match bbox {
        Some(existing) => {
            existing[0] = existing[0].min(min_x);
            existing[1] = existing[1].min(min_y);
            existing[2] = existing[2].max(max_x);
            existing[3] = existing[3].max(max_y);
        }
        None => {
            *bbox = Some([min_x, min_y, max_x, max_y]);
        }
    }
}

struct BusTrunkDrawArgs {
    trunk: Option<(Point, Point)>,
    trimmed_trunk: Option<crate::compiler::emit::common::TrimmedArrowSegment>,
    l_trunk: f64,
    stroke: BoundStrokeSide,
    start_arrow: ArrowHead,
    trunk_reveal_d: Option<f64>,
}

struct BusRevealPlan {
    trunk_reveal_d: Option<f64>,
    reached_coords: Vec<f64>,
    full_resting_bar: bool,
    drop_reveals: Vec<Option<(StrokeReveal, f32)>>,
}

fn draw_bus_trunk(
    target: &mut RenderTarget<'_>,
    dashed_cache: &mut DashedPathCache,
    args: BusTrunkDrawArgs,
) -> Result<(), F10Error> {
    let BusTrunkDrawArgs {
        trunk,
        trimmed_trunk,
        l_trunk,
        stroke,
        start_arrow,
        trunk_reveal_d,
    } = args;
    let Some((a, b)) = trunk else {
        return Ok(());
    };
    let Some(trunk_d) = trunk_reveal_d else {
        return draw_arrowed_segment(
            target,
            (a.x.get(), a.y.get()),
            (b.x.get(), b.y.get()),
            stroke,
            start_arrow,
            ArrowHead::None,
        );
    };
    let Some(tr) = trimmed_trunk else {
        return Ok(());
    };
    let drew_shaft = if let Some((s, e)) = tr.shaft
        && l_trunk > 0.0
        && trunk_d > STUB_EPS_PT
    {
        let trunk_p = (trunk_d / l_trunk).clamp(0.0, 1.0) as f32;
        let mut pb = PathBuilder::new();
        pb.move_to(s.0, s.1);
        pb.line_to(e.0, e.1);
        if let Some(path) = pb.finish() {
            stroke_path_with_reveal(
                target,
                dashed_cache,
                &path,
                stroke,
                StrokeReveal {
                    progress: trunk_p,
                    fill_mode: None,
                    order: None,
                },
            )?;
        }
        true
    } else {
        false
    };
    if (drew_shaft || tr.shaft.is_none())
        && let Some(head) = tr.start_head
    {
        draw_triangle_vertices(target, head, stroke.color);
    }
    Ok(())
}

/// Paints a `LaidOutConnector::Bus` with junction-split disjoint crossbar fan-out, pre-dashed
/// crossbar clipping (`0 px` dash drift across `0.0..=1.0`), tree max-opacity propagation across
/// crossbar sub-spans and trunk, and per-branch `DiagramBusBranch` overrides.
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

    if active_reveal.is_some_and(|sr| sr.progress <= 0.0) {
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

    let branch_count = args.drops.len();
    let mut trimmed_drops = Vec::with_capacity(branch_count);
    let mut branch_coords = Vec::with_capacity(branch_count);
    let mut branch_deltas = Vec::with_capacity(branch_count);
    let mut branch_drop_lens = Vec::with_capacity(branch_count);
    let mut branch_total_lens = Vec::with_capacity(branch_count);
    let mut branch_ops = Vec::with_capacity(branch_count);
    let mut branch_has_transform = Vec::with_capacity(branch_count);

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

        let branch_ov = args.branch_overrides.get(&(args.connector_index, b_idx));
        let op = bus_branch_effective_opacity(branch_ov);
        let has_tr = branch_ov
            .and_then(|ov| ov.transform)
            .is_some_and(|t| !t.is_identity() && !t.is_singular());

        trimmed_drops.push(trimmed);
        branch_coords.push(d_coord);
        branch_deltas.push(delta);
        branch_drop_lens.push(l_drop);
        branch_total_lens.push(l_trunk + dist + l_drop);
        branch_ops.push(op);
        branch_has_transform.push(has_tr);
    }

    let trunk_op = bus_trunk_opacity(branch_count, args.connector_index, args.branch_overrides);

    let branch_reveals: Vec<Option<StrokeReveal>> = (0..branch_count)
        .map(|b_idx| {
            args.branch_overrides
                .get(&(args.connector_index, b_idx))
                .and_then(|ov| ov.stroke_reveal)
                .filter(|sr| !sr.is_resting_identity())
        })
        .collect();
    let has_branch_reveal =
        (0..branch_count).any(|b_idx| branch_ops[b_idx] > 0.0 && branch_reveals[b_idx].is_some());
    let has_any_reveal = active_reveal.is_some() || has_branch_reveal;

    // Resolve per-part reveal budgets uniformly across whole-bus `connector_reveal` and per-branch
    // `DiagramBusBranch` `stroke_reveal` (`eff_p = conn_p * branch_p`), progressively sweeping the
    // unrevealed trunk and each active branch's crossbar arm into its drop.
    let reveal_plan = if has_any_reveal {
        let conn_p = active_reveal.map_or(1.0_f64, |sr| f64::from(sr.progress));
        let mut max_d_b = 0.0_f64;
        let mut reached_coords = Vec::with_capacity(branch_count);
        let mut drop_reveals = Vec::with_capacity(branch_count);

        for b_idx in 0..branch_count {
            let branch_p = branch_reveals[b_idx].map_or(1.0_f64, |sr| f64::from(sr.progress));
            let eff_p = conn_p * branch_p;
            let d_b = eff_p * branch_total_lens[b_idx];
            let delta = branch_deltas[b_idx];
            let dist = delta.abs();

            if branch_ops[b_idx] > 0.0 {
                max_d_b = max_d_b.max(d_b);
                let reach = (d_b - l_trunk).clamp(0.0, dist);
                let reached = if delta < 0.0 {
                    j_coord - reach
                } else if delta > 0.0 {
                    j_coord + reach
                } else {
                    j_coord
                };
                reached_coords.push(reached);
            } else {
                reached_coords.push(j_coord);
            }

            if eff_p >= 1.0 {
                drop_reveals.push(None);
            } else {
                let l_drop = branch_drop_lens[b_idx];
                let drop_d = (d_b - l_trunk - dist).clamp(0.0, l_drop);
                let drop_p = if l_drop > 0.0 {
                    (drop_d / l_drop).clamp(0.0, 1.0) as f32
                } else if d_b >= l_trunk + dist - STUB_EPS_PT {
                    1.0
                } else {
                    0.0
                };
                let head_progress = eff_p.clamp(0.0, 1.0) as f32;
                drop_reveals.push(Some((
                    StrokeReveal {
                        progress: drop_p,
                        fill_mode: None,
                        order: None,
                    },
                    head_progress,
                )));
            }
        }
        if branch_count == 0 {
            max_d_b = conn_p * l_trunk;
        }

        let trunk_reveal_d = if l_trunk > 0.0 && max_d_b >= l_trunk - STUB_EPS_PT {
            None
        } else {
            Some(max_d_b.min(l_trunk))
        };
        BusRevealPlan {
            trunk_reveal_d,
            reached_coords,
            full_resting_bar: false,
            drop_reveals,
        }
    } else {
        BusRevealPlan {
            trunk_reveal_d: None,
            reached_coords: branch_coords,
            full_resting_bar: true,
            drop_reveals: vec![None; branch_count],
        }
    };
    let BusRevealPlan {
        trunk_reveal_d,
        reached_coords,
        full_resting_bar,
        drop_reveals,
    } = reveal_plan;

    // Build crossbar sub-spans dimmed by max opacity of the branches whose reached arms cover them.
    let crossbar_spans: Vec<CrossbarSpan> = if let Some((c0, c1)) = args.crossbar {
        let (raw_a, raw_b) = if horizontal_crossbar {
            (f64::from(c0.x.get()), f64::from(c1.x.get()))
        } else {
            (f64::from(c0.y.get()), f64::from(c1.y.get()))
        };
        let bar_min = raw_a.min(raw_b);
        let bar_max = raw_a.max(raw_b);
        build_bus_crossbar_spans(j_coord, bar_min, bar_max, &reached_coords, &branch_ops)
    } else {
        Vec::new()
    };

    // Collect distinct active opacity levels in ascending order so lower-opacity segments paint
    // first (one shared opacity layer per dimmed level => zero T-junction double-paint dots) and
    // full-opacity (1.0) segments paint last directly onto `target`.
    let mut opacity_levels: Vec<f32> = Vec::new();
    let mut record_level = |op: f32| {
        if op > 0.0 && !opacity_levels.iter().any(|&v| v.to_bits() == op.to_bits()) {
            opacity_levels.push(op);
        }
    };
    if args.trunk.is_some() {
        record_level(trunk_op);
    }
    for span in &crossbar_spans {
        record_level(span.opacity);
    }
    for (b_idx, drop_opt) in args.drops.iter().enumerate() {
        if drop_opt.is_some() {
            record_level(branch_ops[b_idx]);
        }
    }
    opacity_levels.sort_by(f32::total_cmp);

    let trunk_pad = arrow_extent_pad(stroke.weight.get(), bus.start_arrow, ArrowHead::None);
    let bar_pad = stroke.weight.get().max(1.0) * 0.5;
    let drop_pad = arrow_extent_pad(stroke.weight.get(), ArrowHead::None, bus.end_arrow);

    for level in opacity_levels {
        let level_bits = level.to_bits();
        let trunk_in_level = args.trunk.is_some() && trunk_op.to_bits() == level_bits;

        let mut paint_untransformed = |t: &mut RenderTarget<'_>| -> Result<(), F10Error> {
            if trunk_in_level {
                draw_bus_trunk(
                    t,
                    dashed_cache,
                    BusTrunkDrawArgs {
                        trunk: args.trunk,
                        trimmed_trunk,
                        l_trunk,
                        stroke,
                        start_arrow: bus.start_arrow,
                        trunk_reveal_d,
                    },
                )?;
            }
            if let Some(crossbar) = args.crossbar {
                for span in &crossbar_spans {
                    if span.opacity.to_bits() == level_bits {
                        paint_bus_crossbar_params(
                            t,
                            dashed_cache,
                            BusCrossbarParams {
                                crossbar,
                                horizontal: horizontal_crossbar,
                                fixed: bar_fixed,
                                win_min: span.min,
                                win_max: span.max,
                                side: stroke,
                                full_resting: full_resting_bar,
                            },
                        )?;
                    }
                }
            }
            for (b_idx, drop_opt) in args.drops.iter().enumerate() {
                if drop_opt.is_some()
                    && !branch_has_transform[b_idx]
                    && branch_ops[b_idx].to_bits() == level_bits
                {
                    paint_single_bus_drop(
                        t,
                        dashed_cache,
                        BusDropDrawArgs {
                            drop_seg: *drop_opt,
                            trimmed: trimmed_drops[b_idx],
                            stroke,
                            end_arrow: bus.end_arrow,
                            branch_ov: None,
                            reveal: drop_reveals[b_idx],
                        },
                    )?;
                }
            }
            Ok(())
        };

        if level < 1.0 {
            let mut group_bbox: Option<[f32; 4]> = None;
            if trunk_in_level && let Some((a, b)) = args.trunk {
                include_segment_bbox(
                    &mut group_bbox,
                    (a.x.get(), a.y.get()),
                    (b.x.get(), b.y.get()),
                    trunk_pad,
                );
            }
            for span in &crossbar_spans {
                if span.opacity.to_bits() == level_bits {
                    let (sa, sb) = if horizontal_crossbar {
                        (
                            (span.min as f32, bar_fixed as f32),
                            (span.max as f32, bar_fixed as f32),
                        )
                    } else {
                        (
                            (bar_fixed as f32, span.min as f32),
                            (bar_fixed as f32, span.max as f32),
                        )
                    };
                    include_segment_bbox(&mut group_bbox, sa, sb, bar_pad);
                }
            }
            for (b_idx, drop_opt) in args.drops.iter().enumerate() {
                if let Some((a, b)) = *drop_opt
                    && !branch_has_transform[b_idx]
                    && branch_ops[b_idx].to_bits() == level_bits
                {
                    include_segment_bbox(
                        &mut group_bbox,
                        (a.x.get(), a.y.get()),
                        (b.x.get(), b.y.get()),
                        drop_pad,
                    );
                }
            }
            if let Some(bbox) = group_bbox {
                target.with_opacity_layer(level, bbox, paint_untransformed)?;
            }
        } else {
            paint_untransformed(target)?;
        }

        // Transformed drops at this opacity level keep their dedicated `with_override_scope`
        // (`Transform2D -> opacity` pivot and unclipped layer bounds).
        for (b_idx, drop_opt) in args.drops.iter().enumerate() {
            if drop_opt.is_some()
                && branch_has_transform[b_idx]
                && branch_ops[b_idx].to_bits() == level_bits
            {
                let branch_ov = args.branch_overrides.get(&(args.connector_index, b_idx));
                paint_single_bus_drop(
                    target,
                    dashed_cache,
                    BusDropDrawArgs {
                        drop_seg: *drop_opt,
                        trimmed: trimmed_drops[b_idx],
                        stroke,
                        end_arrow: bus.end_arrow,
                        branch_ov,
                        reveal: drop_reveals[b_idx],
                    },
                )?;
            }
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
        if let Some((s, e)) = tr.shaft
            && sr.progress > 0.0
        {
            let mut pb = PathBuilder::new();
            pb.move_to(s.0, s.1);
            pb.line_to(e.0, e.1);
            if let Some(path) = pb.finish() {
                stroke_path_with_reveal(t, dashed_cache, &path, stroke, sr)?;
            }
        }
        // Only draw arrowhead once the drop itself has begun revealing (zero floating drops).
        if sr.progress > 0.0 {
            draw_revealed_end_arrowhead(t, tr.end_head, stroke.color, head_progress);
        }
        Ok(())
    };

    if let Some(ov) = branch_ov
        && !ov.is_resting_identity()
    {
        let drop_pad = stroke.weight.get().max(1.0) * 4.0;
        let ext_pad =
            arrow_extent_pad(stroke.weight.get(), ArrowHead::None, end_arrow).max(drop_pad);
        let anchor_bbox = [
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
                anchor_bbox,
                layer_bbox,
            },
            draw_drop,
        )
    } else {
        draw_drop(target)
    }
}

pub(super) struct BusCrossbarParams {
    pub(super) crossbar: (Point, Point),
    pub(super) horizontal: bool,
    pub(super) fixed: f64,
    pub(super) win_min: f64,
    pub(super) win_max: f64,
    pub(super) side: BoundStrokeSide,
    pub(super) full_resting: bool,
}

/// Paints the revealed crossbar sub-interval `[win_min, win_max]` with `0 px` dash drift for
/// dashed/dotted `Bus` strokes by pre-dashing the resting `bar_min -> bar_max` crossbar once
/// and clipping each cached dash segment to `[win_min, win_max]`.
pub(super) fn paint_bus_crossbar_params(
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
    let Some(cached_dashed) = dashed_cache.get_or_dash(&resting_path, &pattern, 0.0, &page_ts)
    else {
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

/// Projects `pt` onto an ordered slice of `ParsedSubpath`s, returning
/// `(subpath_index, arc_len_on_subpath)` of the nearest point (for along-stroke marker reveal).
pub(super) fn project_point_onto_subpaths(
    pt: Point2,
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
fn lerp2(a: Point2, b: Point2, t: f64) -> Point2 {
    (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t)
}

#[inline]
fn eval_quad(p0: Point2, p1: Point2, p2: Point2, t: f64) -> Point2 {
    let mt = 1.0 - t;
    (
        mt * mt * p0.0 + 2.0 * mt * t * p1.0 + t * t * p2.0,
        mt * mt * p0.1 + 2.0 * mt * t * p1.1 + t * t * p2.1,
    )
}

#[inline]
fn quad_deriv(p0: Point2, p1: Point2, p2: Point2, t: f64) -> Point2 {
    let mt = 1.0 - t;
    (
        2.0 * mt * (p1.0 - p0.0) + 2.0 * t * (p2.0 - p1.0),
        2.0 * mt * (p1.1 - p0.1) + 2.0 * t * (p2.1 - p1.1),
    )
}

fn split_quad_left(p0: Point2, p1: Point2, p2: Point2, t: f64) -> QuadCtrl {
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

fn gl5_quad_len(p0: Point2, p1: Point2, p2: Point2) -> f64 {
    let mut sum = 0.0_f64;
    for i in 0..5 {
        let d = quad_deriv(p0, p1, p2, GL5_T[i]);
        sum += GL5_W[i] * d.0.hypot(d.1);
    }
    sum
}

fn quad_arc_length(p0: Point2, p1: Point2, p2: Point2) -> f64 {
    quad_arc_length_rec(p0, p1, p2, gl5_quad_len(p0, p1, p2), ARC_LEN_TOL_PT, 0)
}

fn quad_arc_length_rec(p0: Point2, p1: Point2, p2: Point2, whole: f64, tol: f64, depth: u8) -> f64 {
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
fn eval_cubic(p0: Point2, p1: Point2, p2: Point2, p3: Point2, t: f64) -> Point2 {
    let mt = 1.0 - t;
    let mt2 = mt * mt;
    let t2 = t * t;
    (
        mt2 * mt * p0.0 + 3.0 * mt2 * t * p1.0 + 3.0 * mt * t2 * p2.0 + t2 * t * p3.0,
        mt2 * mt * p0.1 + 3.0 * mt2 * t * p1.1 + 3.0 * mt * t2 * p2.1 + t2 * t * p3.1,
    )
}

#[inline]
fn cubic_deriv(p0: Point2, p1: Point2, p2: Point2, p3: Point2, t: f64) -> Point2 {
    let mt = 1.0 - t;
    let a = 3.0 * mt * mt;
    let b = 6.0 * mt * t;
    let c = 3.0 * t * t;
    (
        a * (p1.0 - p0.0) + b * (p2.0 - p1.0) + c * (p3.0 - p2.0),
        a * (p1.1 - p0.1) + b * (p2.1 - p1.1) + c * (p3.1 - p2.1),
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

fn gl5_cubic_len(p0: Point2, p1: Point2, p2: Point2, p3: Point2) -> f64 {
    let mut sum = 0.0_f64;
    for i in 0..5 {
        let d = cubic_deriv(p0, p1, p2, p3, GL5_T[i]);
        sum += GL5_W[i] * d.0.hypot(d.1);
    }
    sum
}

pub(super) fn cubic_arc_length(p0: Point2, p1: Point2, p2: Point2, p3: Point2) -> f64 {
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
    p0: Point2,
    p1: Point2,
    p2: Point2,
    p3: Point2,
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

#[cfg(test)]
mod tests {
    use tiny_skia::PathBuilder;

    use super::{
        CurveSeg, ParsedSubpath, cubic_arc_length, parse_path, resample_subpath_uniform,
        sample_subpath_range_uniform, subpath_point_at_frac,
    };
    use crate::compiler::emit::raster::paint::circle_path;

    #[test]
    fn resample_subpath_uniform_handles_zero_count_and_degenerate_subpaths() {
        let empty = ParsedSubpath {
            start: (10.0, 20.0),
            segments: Vec::new(),
            closed: false,
            total_len: 0.0,
        };
        assert!(resample_subpath_uniform(&empty, 16).is_empty());

        let zero_len = ParsedSubpath {
            start: (10.0, 20.0),
            segments: vec![CurveSeg::Line {
                p0: (10.0, 20.0),
                p1: (10.0, 20.0),
                len: 0.0,
            }],
            closed: false,
            total_len: 0.0,
        };
        assert!(resample_subpath_uniform(&zero_len, 8).is_empty());

        let mut pb = PathBuilder::new();
        pb.move_to(0.0, 0.0);
        pb.line_to(50.0, 0.0);
        let parsed = parse_path(&pb.finish().unwrap());
        assert!(resample_subpath_uniform(&parsed.subpaths[0], 0).is_empty());
    }

    #[test]
    fn resample_subpath_uniform_pins_open_polyline_and_bezier_arc_lengths() {
        // Multi-segment L-shaped polyline of exact length 100pt sampled at 10 intervals -> 11 pts.
        let mut pb = PathBuilder::new();
        pb.move_to(0.0, 0.0);
        pb.line_to(60.0, 0.0);
        pb.line_to(60.0, 40.0);
        let parsed = parse_path(&pb.finish().unwrap());
        let sp = &parsed.subpaths[0];
        let pts = resample_subpath_uniform(sp, 10);
        assert_eq!(pts.len(), 11);
        assert_eq!(pts[0], (0.0, 0.0));
        assert_eq!(pts[10], (60.0, 40.0));
        assert!((pts[6].0 - 60.0).abs() < 1e-6 && pts[6].1.abs() < 1e-6);
        assert!((pts[8].0 - 60.0).abs() < 1e-6 && (pts[8].1 - 20.0).abs() < 1e-6);

        // Asymmetric quadratic Bézier where uniform parameter t has wildly uneven chord spacing,
        // falsifying parametric sampling vs. true arc-length inversion.
        let mut qpb = PathBuilder::new();
        qpb.move_to(0.0, 0.0);
        qpb.quad_to(2.0, 0.0, 100.0, 0.0);
        let q_parsed = parse_path(&qpb.finish().unwrap());
        let q_pts = resample_subpath_uniform(&q_parsed.subpaths[0], 10);
        assert_eq!(q_pts.len(), 11);
        assert_eq!(q_pts[0], (0.0, 0.0));
        assert_eq!(q_pts[10], (100.0, 0.0));
        for (i, &(x, y)) in q_pts.iter().enumerate() {
            let expected_x = (i as f64) * 10.0;
            assert!(
                (x - expected_x).abs() < 1e-2 && y.abs() < 1e-6,
                "quad sample {i} expected ({expected_x}, 0), got ({x}, {y})"
            );
        }

        // Strongly asymmetric curved cubic Bézier: verify exact endpoint pinning and uniform chords.
        let mut cpb = PathBuilder::new();
        cpb.move_to(0.0, 10.0);
        cpb.cubic_to(5.0, 10.0, 15.0, 90.0, 120.0, 90.0);
        let c_parsed = parse_path(&cpb.finish().unwrap());
        let c_sp = &c_parsed.subpaths[0];
        let c_pts = resample_subpath_uniform(c_sp, 32);
        assert_eq!(c_pts.len(), 33);
        assert_eq!(c_pts[0], (0.0, 10.0));
        assert_eq!(c_pts[32], (120.0, 90.0));
        let chords: Vec<f64> = c_pts
            .windows(2)
            .map(|w| (w[1].0 - w[0].0).hypot(w[1].1 - w[0].1))
            .collect();
        let min_c = chords.iter().copied().fold(f64::INFINITY, f64::min);
        let max_c = chords.iter().copied().fold(0.0_f64, f64::max);
        assert!(
            max_c / min_c < 1.08,
            "cubic arc-length samples must be nearly uniform (min={min_c}, max={max_c})"
        );
    }

    #[test]
    fn resample_subpath_uniform_spaces_closed_contour_without_duplicate_endpoint() {
        // 100x50 closed rect has perimeter 300pt; 12 uniform samples -> 25pt each around loop.
        let mut pb = PathBuilder::new();
        pb.move_to(10.0, 20.0);
        pb.line_to(110.0, 20.0);
        pb.line_to(110.0, 70.0);
        pb.line_to(10.0, 70.0);
        pb.close();
        let parsed = parse_path(&pb.finish().unwrap());
        let sp = &parsed.subpaths[0];
        assert!(sp.closed);
        let pts = resample_subpath_uniform(sp, 12);
        assert_eq!(pts.len(), 12);
        assert_eq!(pts[0], (10.0, 20.0));
        // Point 4 is at 100pt (top-right corner), point 6 is at 150pt (bottom-right),
        // point 10 is at 250pt (bottom-left), wraparound step pts[11] -> pts[0] is 25pt.
        assert!((pts[4].0 - 110.0).abs() < 1e-6 && (pts[4].1 - 20.0).abs() < 1e-6);
        assert!((pts[6].0 - 110.0).abs() < 1e-6 && (pts[6].1 - 70.0).abs() < 1e-6);
        assert!((pts[10].0 - 10.0).abs() < 1e-6 && (pts[10].1 - 70.0).abs() < 1e-6);
        let wrap_dist = (pts[0].0 - pts[11].0).hypot(pts[0].1 - pts[11].1);
        assert!((wrap_dist - 25.0).abs() < 1e-6);
    }

    #[test]
    fn subpath_point_at_frac_and_range_uniform_pin_endpoints_and_reject_invalid() {
        // 1. Open L-polyline (60 + 40 = 100pt): exact pinning & sub-range uniform sampling.
        let mut pb = PathBuilder::new();
        pb.move_to(0.0, 0.0);
        pb.line_to(60.0, 0.0);
        pb.line_to(60.0, 40.0);
        let parsed = parse_path(&pb.finish().unwrap());
        let sp = &parsed.subpaths[0];

        assert_eq!(subpath_point_at_frac(sp, 0.0), Some((0.0, 0.0)));
        assert_eq!(subpath_point_at_frac(sp, -0.5), Some((0.0, 0.0)));
        assert_eq!(subpath_point_at_frac(sp, 1.0), Some((60.0, 40.0)));
        assert_eq!(subpath_point_at_frac(sp, 1.5), Some((60.0, 40.0)));
        let mid = subpath_point_at_frac(sp, 0.6).unwrap();
        assert!((mid.0 - 60.0).abs() < 1e-6 && mid.1.abs() < 1e-6);
        assert!(subpath_point_at_frac(sp, f64::NAN).is_none());
        assert!(subpath_point_at_frac(sp, f64::INFINITY).is_none());

        let range = sample_subpath_range_uniform(sp, 0.3, 0.8, 5);
        assert_eq!(range.len(), 6);
        assert_eq!(range[0], subpath_point_at_frac(sp, 0.3).unwrap());
        assert_eq!(range[5], subpath_point_at_frac(sp, 0.8).unwrap());
        assert!((range[0].0 - 30.0).abs() < 1e-6 && range[0].1.abs() < 1e-6);
        assert!((range[3].0 - 60.0).abs() < 1e-6 && range[3].1.abs() < 1e-6);
        assert!((range[5].0 - 60.0).abs() < 1e-6 && (range[5].1 - 20.0).abs() < 1e-6);

        // 2. Closed 4-cubic 12-o'clock circle: u == 0.0 and u == 1.0 pin bit-identically to sp.start!
        let c_path = circle_path(100.0, 80.0, 40.0).unwrap();
        let c_parsed = parse_path(&c_path);
        let c_sp = &c_parsed.subpaths[0];
        assert!(c_sp.closed);
        assert_eq!(subpath_point_at_frac(c_sp, 0.0), Some(c_sp.start));
        assert_eq!(subpath_point_at_frac(c_sp, 1.0), Some(c_sp.start));
        let p_east = subpath_point_at_frac(c_sp, 0.25).unwrap();
        assert!((p_east.0 - 140.0).abs() < 0.05 && (p_east.1 - 80.0).abs() < 0.05);
        let p_south = subpath_point_at_frac(c_sp, 0.5).unwrap();
        assert!((p_south.0 - 100.0).abs() < 0.05 && (p_south.1 - 120.0).abs() < 0.05);

        let arc_wrap = sample_subpath_range_uniform(c_sp, 0.75, 1.0, 8);
        assert_eq!(arc_wrap.len(), 9);
        assert_eq!(arc_wrap[0], subpath_point_at_frac(c_sp, 0.75).unwrap());
        assert_eq!(
            arc_wrap[8], c_sp.start,
            "u1 == 1.0 on closed subpath must pin bit-identically to sp.start"
        );
        for &(x, y) in &arc_wrap {
            let r = (x - 100.0).hypot(y - 80.0);
            assert!((r - 40.0).abs() < 0.05);
        }

        // 3. Invalid range arguments return empty Vec.
        assert!(sample_subpath_range_uniform(sp, 0.0, 1.0, 0).is_empty());
        assert!(sample_subpath_range_uniform(sp, 0.5, 0.5, 4).is_empty());
        assert!(sample_subpath_range_uniform(sp, 0.6, 0.4, 4).is_empty());
        assert!(sample_subpath_range_uniform(sp, -0.1, 0.5, 4).is_empty());
        assert!(sample_subpath_range_uniform(sp, 0.5, 1.1, 4).is_empty());
        assert!(sample_subpath_range_uniform(sp, f64::NAN, 0.5, 4).is_empty());
        assert!(sample_subpath_range_uniform(sp, 0.1, f64::INFINITY, 4).is_empty());

        // 4. cubic_arc_length matches quarter-circle length (pi * r / 2).
        let r = 50.0_f64;
        let k = r * f64::from(crate::compiler::emit::common::KAPPA);
        let q_len = cubic_arc_length((0.0, -r), (k, -r), (r, -k), (r, 0.0));
        let expected = std::f64::consts::FRAC_PI_2 * r;
        assert!((q_len - expected).abs() < 0.05, "got {q_len} vs {expected}");
    }
}
