//! Quadrant-split cubic Bezier circular arcs, polar wedge primitives, and 2D circle geometry helpers.

use std::f64::consts::{FRAC_PI_2, TAU};

use crate::charts::marks::{Aabb, Segment2D};
use crate::charts::scene::{
    ChartError, ChartPrimitive, ChartStroke, PathCommand, point_from_f64, pt_non_neg_from_f64,
};
use crate::spec::Rgba;

const CARDINAL_EPS: f64 = 1e-12;
pub(super) const ARC_ANGLE_EPS: f64 = 1e-12;
const CIRCLE_CLEAR_EPS: f64 = 1e-6;
const CIRCLE_CONTAIN_EPS: f64 = 1e-9;

const CARDINAL_COS_SIN: [(f64, f64); 4] = [(1.0, 0.0), (0.0, 1.0), (-1.0, 0.0), (0.0, -1.0)];

/// Returns `(cos(theta), sin(theta))`, snapping exact multiples of `PI / 2` to eliminate
/// `1e-16` floating-point drift at cardinal arc boundaries.
pub(super) fn unit_circle_cos_sin(theta: f64) -> (f64, f64) {
    let q = theta / FRAC_PI_2;
    let nearest = q.round();
    if (q - nearest).abs() <= CARDINAL_EPS && nearest.abs() <= (i64::MAX as f64) {
        let idx = (nearest as i64).rem_euclid(4) as usize;
        if let Some(&pair) = CARDINAL_COS_SIN.get(idx) {
            return pair;
        }
    }
    (theta.cos(), theta.sin())
}

/// Evaluates `(cx + r * cos(theta), cy + r * sin(theta))` with snapped cardinal accuracy.
pub(crate) fn circle_point(cx: f64, cy: f64, r: f64, theta: f64) -> (f64, f64) {
    let (c, s) = unit_circle_cos_sin(theta);
    (cx + r * c, cy + r * s)
}

/// Maps vector `(dx, dy)` in top-left screen coordinates (`+x` right, `+y` down) to a clockwise
/// angle from 12 o'clock in `[0.0, 2 * PI)`.
pub(crate) fn cw_angle_from_vec(dx: f64, dy: f64) -> f64 {
    let raw = (dy.atan2(dx) + FRAC_PI_2).rem_euclid(TAU);
    if raw >= TAU || raw == 0.0 { 0.0 } else { raw }
}

/// Emits quadrant-split cubic Bézier segments `(ctrl1, ctrl2, to)` approximating the circular arc
/// from `a0` to `a1` (CW when `a1 > a0`, CCW when `a1 < a0`) of radius `r` centered at `(cx, cy)`.
///
/// Every split at strict interior multiples of `PI / 2` guarantees radial error `< 0.03%` and keeps
/// every cubic control point strictly inside `[cx - r, cx + r] x [cy - r, cy + r]`.
pub(crate) fn for_each_quadrant_split_arc_cubic<E>(
    cx: f64,
    cy: f64,
    r: f64,
    a0: f64,
    a1: f64,
    mut emit: impl FnMut((f64, f64), (f64, f64), (f64, f64)) -> Result<(), E>,
) -> Result<(), E> {
    if !cx.is_finite()
        || !cy.is_finite()
        || !r.is_finite()
        || !a0.is_finite()
        || !a1.is_finite()
        || r <= 0.0
        || (a1 - a0).abs() <= ARC_ANGLE_EPS
    {
        return Ok(());
    }

    let mut stops = Vec::with_capacity(6);
    stops.push(a0);

    if a1 > a0 {
        let mut k = (a0 / FRAC_PI_2).floor() as i64 + 1;
        while ((k as f64) * FRAC_PI_2) <= a0 + ARC_ANGLE_EPS {
            k += 1;
        }
        while ((k as f64) * FRAC_PI_2) < a1 - ARC_ANGLE_EPS {
            stops.push((k as f64) * FRAC_PI_2);
            k += 1;
        }
    } else {
        let mut k = (a0 / FRAC_PI_2).ceil() as i64 - 1;
        while ((k as f64) * FRAC_PI_2) >= a0 - ARC_ANGLE_EPS {
            k -= 1;
        }
        while ((k as f64) * FRAC_PI_2) > a1 + ARC_ANGLE_EPS {
            stops.push((k as f64) * FRAC_PI_2);
            k -= 1;
        }
    }
    stops.push(a1);

    let min_x = cx - r;
    let max_x = cx + r;
    let min_y = cy - r;
    let max_y = cy + r;

    for pair in stops.windows(2) {
        let [t0, t1] = *pair else {
            continue;
        };
        let delta = t1 - t0;
        if delta.abs() <= ARC_ANGLE_EPS {
            continue;
        }
        let alpha = (4.0 / 3.0) * (0.25 * delta).tan();
        let (c0, s0) = unit_circle_cos_sin(t0);
        let (c1, s1) = unit_circle_cos_sin(t1);
        let p0x = cx + r * c0;
        let p0y = cy + r * s0;
        let p3x = cx + r * c1;
        let p3y = cy + r * s1;
        let c1x = (p0x - r * alpha * s0).clamp(min_x, max_x);
        let c1y = (p0y + r * alpha * c0).clamp(min_y, max_y);
        let c2x = (p3x + r * alpha * s1).clamp(min_x, max_x);
        let c2y = (p3y - r * alpha * c1).clamp(min_y, max_y);
        emit((c1x, c1y), (c2x, c2y), (p3x, p3y))?;
    }

    Ok(())
}

/// Appends quadrant-split `PathCommand::CubicTo` segments approximating the circular arc from
/// `a0` to `a1` (CW when `a1 > a0`, CCW when `a1 < a0`) of radius `r` centered at `(cx, cy)`.
pub(super) fn push_quadrant_split_arc(
    commands: &mut Vec<PathCommand>,
    cx: f64,
    cy: f64,
    r: f64,
    a0: f64,
    a1: f64,
) -> Result<(), ChartError> {
    for_each_quadrant_split_arc_cubic(cx, cy, r, a0, a1, |c1, c2, p3| {
        commands.push(PathCommand::CubicTo {
            ctrl1: point_from_f64("polar_arc.ctrl1", c1.0, c1.1)?,
            ctrl2: point_from_f64("polar_arc.ctrl2", c2.0, c2.1)?,
            to: point_from_f64("polar_arc.to", p3.0, p3.1)?,
        });
        Ok(())
    })
}

/// Whether a polar chart renders a single 100% slice (no radial seam) or multiple wedges.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum SliceCardinality {
    Single,
    Multi,
}

impl SliceCardinality {
    pub(super) const fn from_count(count: usize) -> Self {
        if count == 1 {
            Self::Single
        } else {
            Self::Multi
        }
    }
}

/// Shared polar wedge geometry and paint parameters.
#[derive(Debug, Clone, Copy)]
pub(super) struct WedgeSpec {
    pub(super) cx: f64,
    pub(super) cy: f64,
    pub(super) r_outer: f64,
    pub(super) start_theta: f64,
    pub(super) end_theta: f64,
    pub(super) fill: Rgba,
    pub(super) sep_stroke: ChartStroke,
    pub(super) cardinality: SliceCardinality,
}

/// Builds the `ChartPrimitive` for one solid pie slice (`Circle` when `SliceCardinality::Single`,
/// else closed wedge `Path` stroked with `sep_stroke`).
pub(super) fn build_pie_wedge_primitive(wedge: WedgeSpec) -> Result<ChartPrimitive, ChartError> {
    match wedge.cardinality {
        SliceCardinality::Single => {
            return Ok(ChartPrimitive::Circle {
                center: point_from_f64("pie.center", wedge.cx, wedge.cy)?,
                radius: pt_non_neg_from_f64("pie.radius", wedge.r_outer)?,
                fill: Some(wedge.fill),
                stroke: None,
            });
        }
        SliceCardinality::Multi => {}
    }

    let (sx, sy) = circle_point(wedge.cx, wedge.cy, wedge.r_outer, wedge.start_theta);
    let mut commands = Vec::with_capacity(8);
    commands.push(PathCommand::MoveTo(point_from_f64(
        "pie.center",
        wedge.cx,
        wedge.cy,
    )?));
    commands.push(PathCommand::LineTo(point_from_f64("pie.start", sx, sy)?));
    push_quadrant_split_arc(
        &mut commands,
        wedge.cx,
        wedge.cy,
        wedge.r_outer,
        wedge.start_theta,
        wedge.end_theta,
    )?;
    commands.push(PathCommand::Close);

    Ok(ChartPrimitive::Path {
        commands,
        fill: Some(wedge.fill),
        stroke: Some(wedge.sep_stroke),
    })
}

/// Builds the `ChartPrimitive` for one donut slice (2-subpath CW+CCW hollow ring `Path` with
/// `stroke: None` when `SliceCardinality::Single`, else simple closed annular wedge `Path` with
/// `sep_stroke`).
pub(super) fn build_donut_wedge_primitive(
    wedge: WedgeSpec,
    r_inner: f64,
) -> Result<ChartPrimitive, ChartError> {
    match wedge.cardinality {
        SliceCardinality::Single => {
            let (ox, oy) = circle_point(wedge.cx, wedge.cy, wedge.r_outer, -FRAC_PI_2);
            let (ix, iy) = circle_point(wedge.cx, wedge.cy, r_inner, -FRAC_PI_2);
            let mut commands = Vec::with_capacity(12);
            // Subpath 1: outer circle clockwise (-PI/2 -> +3*PI/2).
            commands.push(PathCommand::MoveTo(point_from_f64(
                "donut.outer_start",
                ox,
                oy,
            )?));
            push_quadrant_split_arc(
                &mut commands,
                wedge.cx,
                wedge.cy,
                wedge.r_outer,
                -FRAC_PI_2,
                3.0 * FRAC_PI_2,
            )?;
            commands.push(PathCommand::Close);
            // Subpath 2: inner circle counter-clockwise (-PI/2 -> -5*PI/2).
            commands.push(PathCommand::MoveTo(point_from_f64(
                "donut.inner_start",
                ix,
                iy,
            )?));
            push_quadrant_split_arc(
                &mut commands,
                wedge.cx,
                wedge.cy,
                r_inner,
                -FRAC_PI_2,
                -5.0 * FRAC_PI_2,
            )?;
            commands.push(PathCommand::Close);

            return Ok(ChartPrimitive::Path {
                commands,
                fill: Some(wedge.fill),
                stroke: None,
            });
        }
        SliceCardinality::Multi => {}
    }

    let (osx, osy) = circle_point(wedge.cx, wedge.cy, wedge.r_outer, wedge.start_theta);
    let (iex, iey) = circle_point(wedge.cx, wedge.cy, r_inner, wedge.end_theta);
    let mut commands = Vec::with_capacity(14);
    commands.push(PathCommand::MoveTo(point_from_f64(
        "donut.outer_start",
        osx,
        osy,
    )?));
    push_quadrant_split_arc(
        &mut commands,
        wedge.cx,
        wedge.cy,
        wedge.r_outer,
        wedge.start_theta,
        wedge.end_theta,
    )?;
    commands.push(PathCommand::LineTo(point_from_f64(
        "donut.inner_end",
        iex,
        iey,
    )?));
    push_quadrant_split_arc(
        &mut commands,
        wedge.cx,
        wedge.cy,
        r_inner,
        wedge.end_theta,
        wedge.start_theta,
    )?;
    commands.push(PathCommand::Close);

    Ok(ChartPrimitive::Path {
        commands,
        fill: Some(wedge.fill),
        stroke: Some(wedge.sep_stroke),
    })
}

/// Returns `true` when every point of `seg` stays at distance `>= r` from `(cx, cy)` (within
/// `CIRCLE_CLEAR_EPS`).
pub(super) fn segment_clears_circle(seg: Segment2D, cx: f64, cy: f64, r: f64) -> bool {
    if r <= 0.0 {
        return true;
    }
    let dx = seg.x2 - seg.x1;
    let dy = seg.y2 - seg.y1;
    let len_sq = dx * dx + dy * dy;
    let t = if len_sq > 0.0 {
        (((cx - seg.x1) * dx + (cy - seg.y1) * dy) / len_sq).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let px = seg.x1 + t * dx;
    let py = seg.y1 + t * dy;
    let dist_sq = (px - cx) * (px - cx) + (py - cy) * (py - cy);
    let thresh = (r - CIRCLE_CLEAR_EPS).max(0.0);
    dist_sq >= thresh * thresh
}

/// Returns `true` when all 4 corners of `aabb` lie within `r` of `(cx, cy)`.
pub(super) fn aabb_corners_within_circle(aabb: Aabb, cx: f64, cy: f64, r: f64) -> bool {
    if !r.is_finite() || r <= 0.0 {
        return false;
    }
    let r_sq = r * r + CIRCLE_CONTAIN_EPS;
    let corners = [
        (aabb.left, aabb.top),
        (aabb.right, aabb.top),
        (aabb.left, aabb.bottom),
        (aabb.right, aabb.bottom),
    ];
    corners
        .into_iter()
        .all(|(x, y)| (x - cx) * (x - cx) + (y - cy) * (y - cy) <= r_sq)
}

/// Returns `true` when the closest point on `aabb` to `(cx, cy)` has distance `>= r`.
pub(super) fn aabb_outside_circle(aabb: Aabb, cx: f64, cy: f64, r: f64) -> bool {
    if !r.is_finite() || r <= 0.0 {
        return true;
    }
    let (qx, qy) = aabb.closest_point(cx, cy);
    let dist_sq = (qx - cx) * (qx - cx) + (qy - cy) * (qy - cy);
    dist_sq + CIRCLE_CONTAIN_EPS >= r * r
}
