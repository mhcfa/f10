//! Overflow-safe Fritsch–Carlson / Brodlie monotone cubic Hermite interpolation,
//! exact 2D `f64` slab clipping, inward `plot_box` `Pt` clamping, and adaptive obstacle
//! chord flattening shared across `multiScenarioLines`, `xyLines`, and `lineOverlay`.

use crate::charts::marks::{Aabb, Segment2D, SeriesObstacles};
use crate::charts::multi_scenario_lines::series::clip_segment_to_value_slab;
use crate::charts::scales::{LinearScale, normalize_f64_zero};
use crate::charts::scene::{ChartError, ChartPrimitive, ChartStroke, PathCommand, pt_from_f64};
use crate::charts::xy::lines::clip_segment_2d;
use crate::geometry::{Point, Pt};

const OBSTACLE_FLATNESS_PT: f64 = 0.75;
const OBSTACLE_MAX_DEPTH: u8 = 4;
const CUBIC_INVERT_ITERATIONS: usize = 54;

/// Horizontal coordinate mapping mode for `emit_monotone_cubic_run`.
pub(crate) enum CurveXAxis<'a> {
    /// Categorical charts (`multiScenarioLines`, `lineOverlay`): points carry `(cat_idx as f64, y)`
    /// for non-uniform Brodlie spacing across skipped categories, paired with exact screen-space
    /// category center X coordinates in `pt`.
    Categorical { screen_xs: &'a [f64] },
    /// Dual-linear XY charts (`xyLines`): points carry strictly increasing numeric `(x, y)`
    /// clipped and mapped through `x_scale`.
    Linear { x_scale: &'a LinearScale },
}

/// Dimensionless per-span slope ratios `(alpha_k, beta_k)` in `[0.0, 3.0]` satisfying
/// `hypot(alpha_k, beta_k) <= 3.0`, guaranteeing monotone unit cubics with zero overshoot.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct SpanSlopeRatios {
    pub(crate) alpha: f64,
    pub(crate) beta: f64,
}

/// Computes normalized adjacent differences `(d0 / s, d1 / s)` for `(a0, a1, a2)`, falling back
/// to half-scaled differences when either raw difference overflows finite `f64`.
fn normalized_pair_diffs(a0: f64, a1: f64, a2: f64) -> (f64, f64) {
    let raw0 = a1 - a0;
    let raw1 = a2 - a1;
    let (d0, d1) = if raw0.is_finite() && raw1.is_finite() {
        (raw0, raw1)
    } else {
        (0.5 * a1 - 0.5 * a0, 0.5 * a2 - 0.5 * a1)
    };
    let scale = d0.abs().max(d1.abs());
    if scale == 0.0 || !scale.is_finite() {
        (0.0, 0.0)
    } else {
        (d0 / scale, d1 / scale)
    }
}

/// Computes the clamped 3-point one-sided PCHIP endpoint slope ratio in `[0.0, 3.0]` for an
/// endpoint span `(rh_end, sy_end)` adjacent to interior span `(rh_adj, sy_adj)` without
/// overflow or `0/0` even when subnormal `ry_end * rh_adj == 0.0`.
fn compute_one_sided_endpoint_ratio(rh_end: f64, rh_adj: f64, sy_end: f64, sy_adj: f64) -> f64 {
    if sy_end == 0.0 || rh_end <= 0.0 || rh_adj <= 0.0 {
        return 0.0;
    }
    let h_sum = rh_end + rh_adj;
    if sy_adj == 0.0 {
        return ((2.0 * rh_end + rh_adj) / h_sum).clamp(0.0, 3.0);
    }

    let ry_end = sy_end.abs();
    let ry_adj = sy_adj.abs();
    let prod = ry_end * rh_adj;
    let p = (2.0 * rh_end + rh_adj) * prod;
    let q = rh_end * (ry_adj * rh_end);
    let d = h_sum * prod;

    let same_sign = (sy_end > 0.0 && sy_adj > 0.0) || (sy_end < 0.0 && sy_adj < 0.0);
    if same_sign {
        if p <= q || d <= 0.0 {
            0.0
        } else {
            ((p - q) / d).clamp(0.0, 3.0)
        }
    } else if d <= 0.0 || (p + q) >= 3.0 * d {
        3.0
    } else {
        ((p + q) / d).clamp(0.0, 3.0)
    }
}

/// Computes overflow-safe Fritsch–Carlson / Brodlie dimensionless slope ratios `(alpha_k, beta_k)`
/// for every span `k in 0..(points.len() - 1)` of a strictly X-monotonic run (`points.len() >= 3`).
pub(crate) fn compute_monotone_cubic_ratios(points: &[(f64, f64)]) -> Vec<SpanSlopeRatios> {
    if points.len() < 3 {
        return Vec::new();
    }
    let span_count = points.len() - 1;
    let mut ratios = vec![
        SpanSlopeRatios {
            alpha: 0.0,
            beta: 0.0,
        };
        span_count
    ];

    // Interior knots `k in 1..span_count` via Brodlie weighted harmonic mean.
    for k in 1..span_count {
        let (Some(&(x0, y0)), Some(&(x1, y1)), Some(&(x2, y2))) =
            (points.get(k - 1), points.get(k), points.get(k + 1))
        else {
            continue;
        };
        let (rh0, rh1) = normalized_pair_diffs(x0, x1, x2);
        let (sy0, sy1) = normalized_pair_diffs(y0, y1, y2);
        let same_sign = (sy0 > 0.0 && sy1 > 0.0) || (sy0 < 0.0 && sy1 < 0.0);
        if !same_sign || rh0 <= 0.0 || rh1 <= 0.0 {
            continue;
        }
        let ry0 = sy0.abs();
        let ry1 = sy1.abs();
        let w1 = 2.0 * rh1 + rh0;
        let w2 = rh1 + 2.0 * rh0;
        let a = ry1 * rh0;
        let b = ry0 * rh1;
        let denom = w1 * a + w2 * b;
        if denom > 0.0 && denom.is_finite() {
            let w_sum = w1 + w2;
            let beta_prev = ((w_sum * a) / denom).clamp(0.0, 3.0);
            let alpha_curr = ((w_sum * b) / denom).clamp(0.0, 3.0);
            if let Some(prev) = ratios.get_mut(k - 1) {
                prev.beta = beta_prev;
            }
            if let Some(curr) = ratios.get_mut(k) {
                curr.alpha = alpha_curr;
            }
        }
    }

    // Left endpoint (`k = 0`) 3-point one-sided tangent.
    if let (Some(&(x0, y0)), Some(&(x1, y1)), Some(&(x2, y2))) =
        (points.first(), points.get(1), points.get(2))
    {
        let (rh0, rh1) = normalized_pair_diffs(x0, x1, x2);
        let (sy0, sy1) = normalized_pair_diffs(y0, y1, y2);
        if let Some(first) = ratios.first_mut() {
            first.alpha = compute_one_sided_endpoint_ratio(rh0, rh1, sy0, sy1);
        }
    }

    // Right endpoint (`k = span_count - 1`) symmetric 3-point one-sided tangent.
    if let (Some(&(x0, y0)), Some(&(x1, y1)), Some(&(x2, y2))) = (
        points.get(points.len() - 3),
        points.get(points.len() - 2),
        points.last(),
    ) {
        let (rh_adj, rh_end) = normalized_pair_diffs(x0, x1, x2);
        let (sy_adj, sy_end) = normalized_pair_diffs(y0, y1, y2);
        if let Some(last) = ratios.last_mut() {
            last.beta = compute_one_sided_endpoint_ratio(rh_end, rh_adj, sy_end, sy_adj);
        }
    }

    // Fritsch–Carlson circle guard: enforce `hypot(alpha_k, beta_k) <= 3.0` per span.
    for span in &mut ratios {
        let r = span.alpha.hypot(span.beta);
        if r > 3.0 {
            let tau = 3.0 / r;
            span.alpha *= tau;
            span.beta *= tau;
        }
    }

    ratios
}

/// Evaluates the unit monotone cubic Bézier with ordinates `(0.0, b1, b2, 1.0)` at `t in [0, 1]`.
pub(crate) fn eval_unit_cubic(b1: f64, b2: f64, t: f64) -> f64 {
    let s = 1.0 - t;
    let c0 = t * b1;
    let c1 = s * b1 + t * b2;
    let c2 = s * b2 + t;
    let d0 = s * c0 + t * c1;
    let d1 = s * c1 + t * c2;
    (s * d0 + t * d1).clamp(0.0, 1.0)
}

/// Inverts the strictly non-decreasing unit monotone cubic `u_y(t) = u_target` via 54-iteration
/// bisection (`< 1e-16` error).
fn invert_unit_cubic(b1: f64, b2: f64, u_target: f64) -> f64 {
    if u_target <= 0.0 {
        return 0.0;
    }
    if u_target >= 1.0 {
        return 1.0;
    }
    let mut lo = 0.0_f64;
    let mut hi = 1.0_f64;
    for _ in 0..CUBIC_INVERT_ITERATIONS {
        let mid = 0.5 * (lo + hi);
        if eval_unit_cubic(b1, b2, mid) < u_target {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    0.5 * (lo + hi)
}

fn safe_linear_ratio(target: f64, a0: f64, a1: f64) -> f64 {
    let raw_num = target - a0;
    let raw_den = a1 - a0;
    let (num, den) = if raw_num.is_finite() && raw_den.is_finite() {
        (raw_num, raw_den)
    } else {
        (0.5 * target - 0.5 * a0, 0.5 * a1 - 0.5 * a0)
    };
    if den == 0.0 || !den.is_finite() {
        0.0
    } else {
        (num / den).clamp(0.0, 1.0)
    }
}

fn convex_lerp(a0: f64, a1: f64, u: f64) -> f64 {
    let u = u.clamp(0.0, 1.0);
    if u == 0.0 {
        return normalize_f64_zero(a0);
    }
    if u == 1.0 {
        return normalize_f64_zero(a1);
    }
    let lo = a0.min(a1);
    let hi = a0.max(a1);
    let val = (1.0 - u) * a0 + u * a1;
    let finite = if val.is_finite() {
        val.clamp(lo, hi)
    } else {
        0.5 * lo + 0.5 * hi
    };
    normalize_f64_zero(finite)
}

fn split_cubic_left(c0: f64, c1: f64, c2: f64, c3: f64, t: f64) -> (f64, f64, f64, f64) {
    let s = 1.0 - t;
    let m0 = s * c0 + t * c1;
    let m1 = s * c1 + t * c2;
    let m2 = s * c2 + t * c3;
    let n0 = s * m0 + t * m1;
    let n1 = s * m1 + t * m2;
    let p = s * n0 + t * n1;
    (c0, m0, n0, p)
}

fn split_cubic_right(c0: f64, c1: f64, c2: f64, c3: f64, t: f64) -> (f64, f64, f64, f64) {
    let s = 1.0 - t;
    let m0 = s * c0 + t * c1;
    let m1 = s * c1 + t * c2;
    let m2 = s * c2 + t * c3;
    let n0 = s * m0 + t * m1;
    let n1 = s * m1 + t * m2;
    let p = s * n0 + t * n1;
    (p, n1, m2, c3)
}

/// Extracts the exact De Casteljau Bézier ordinates `(q0, q1, q2, q3)` of `(0, b1, b2, 1)` on
/// `[t0, t1]`, clamping `q1, q2` into `[q0, q3]` to eliminate boundary rounding overshoot.
fn subdivide_unit_cubic(b1: f64, b2: f64, t0: f64, t1: f64) -> (f64, f64, f64, f64) {
    if t0 <= 0.0 && t1 >= 1.0 {
        return (0.0, b1.clamp(0.0, 1.0), b2.clamp(0.0, 1.0), 1.0);
    }
    let (l0, l1, l2, l3) = split_cubic_left(0.0, b1, b2, 1.0, t1);
    let u = if t1 > 0.0 {
        (t0 / t1).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let (r0, r1, r2, r3) = split_cubic_right(l0, l1, l2, l3, u);
    let q0 = r0.clamp(0.0, 1.0);
    let q3 = r3.clamp(q0, 1.0);
    let q1 = r1.clamp(q0, q3);
    let q2 = r2.clamp(q0, q3);
    (q0, q1, q2, q3)
}

/// Clips one monotone cubic span against optional X slab and required Y slab `[y_min, y_max]`,
/// returning `Some((t0, t1))` strictly when `t1 > t0`.
fn clip_monotone_span_t(
    (x0, y0): (f64, f64),
    (x1, y1): (f64, f64),
    b1: f64,
    b2: f64,
    x_slab: Option<(f64, f64)>,
    (y_min, y_max): (f64, f64),
) -> Option<(f64, f64)> {
    let (tx0, tx1) = match x_slab {
        Some((x_min, x_max)) => {
            if x1 < x_min || x0 > x_max {
                return None;
            }
            let lo = if x0 >= x_min {
                0.0
            } else {
                safe_linear_ratio(x_min, x0, x1)
            };
            let hi = if x1 <= x_max {
                1.0
            } else {
                safe_linear_ratio(x_max, x0, x1)
            };
            (lo, hi)
        }
        None => (0.0, 1.0),
    };

    let (ty0, ty1) = if y0 == y1 {
        if y0 < y_min || y0 > y_max {
            return None;
        }
        (0.0, 1.0)
    } else if y1 > y0 {
        // Ascending span: enters at `y_min`, exits at `y_max`.
        if y1 < y_min || y0 > y_max {
            return None;
        }
        let lo = if y0 >= y_min {
            0.0
        } else {
            invert_unit_cubic(b1, b2, safe_linear_ratio(y_min, y0, y1))
        };
        let hi = if y1 <= y_max {
            1.0
        } else {
            invert_unit_cubic(b1, b2, safe_linear_ratio(y_max, y0, y1))
        };
        (lo, hi)
    } else {
        // Descending span (`y1 < y0`): enters at `y_max`, exits at `y_min`.
        if y0 < y_min || y1 > y_max {
            return None;
        }
        let lo = if y0 <= y_max {
            0.0
        } else {
            invert_unit_cubic(b1, b2, safe_linear_ratio(y_max, y0, y1))
        };
        let hi = if y1 >= y_min {
            1.0
        } else {
            invert_unit_cubic(b1, b2, safe_linear_ratio(y_min, y0, y1))
        };
        (lo, hi)
    };

    let t0 = tx0.max(ty0);
    let t1 = tx1.min(ty1);
    (t1 > t0).then_some((t0, t1))
}

/// Clamps a `Pt` coordinate strictly inside `[min_f64, max_f64]` in `f64` using `next_up`/`next_down`
/// on `f32` boundary rounding so `subpaths_control_bbox` stays bit-for-bit inside `plot_box`.
pub(crate) fn clamp_pt_inward(
    v: Pt,
    min_f64: f64,
    max_f64: f64,
    field: &'static str,
) -> Result<Pt, ChartError> {
    let mut f = v.get();
    if f64::from(f) < min_f64 {
        f = min_f64 as f32;
        if f64::from(f) < min_f64 {
            f = f.next_up();
        }
    }
    if f64::from(f) > max_f64 {
        f = max_f64 as f32;
        if f64::from(f) > max_f64 {
            f = f.next_down();
        }
    }
    if f64::from(f) < min_f64 {
        f = min_f64 as f32;
    }
    Ok(Pt::new(field, f)?)
}

fn clamp_point_inward(pt: Point, plot_aabb: Aabb) -> Result<Point, ChartError> {
    Ok(Point {
        x: clamp_pt_inward(pt.x, plot_aabb.left, plot_aabb.right, "curve.x")?,
        y: clamp_pt_inward(pt.y, plot_aabb.top, plot_aabb.bottom, "curve.y")?,
    })
}

fn point_to_segment_dist_sq(px: f64, py: f64, ax: f64, ay: f64, bx: f64, by: f64) -> f64 {
    let abx = bx - ax;
    let aby = by - ay;
    let len_sq = abx * abx + aby * aby;
    if len_sq <= 1e-18 {
        let dx = px - ax;
        let dy = py - ay;
        return dx * dx + dy * dy;
    }
    let t = (((px - ax) * abx + (py - ay) * aby) / len_sq).clamp(0.0, 1.0);
    let cx = ax + t * abx;
    let cy = ay + t * aby;
    let dx = px - cx;
    let dy = py - cy;
    dx * dx + dy * dy
}

fn flatten_cubic_obstacles_rec(
    p0: (f64, f64),
    p1: (f64, f64),
    p2: (f64, f64),
    p3: (f64, f64),
    depth: u8,
    tol_sq: f64,
    out: &mut Vec<Segment2D>,
) {
    let d1_sq = point_to_segment_dist_sq(p1.0, p1.1, p0.0, p0.1, p3.0, p3.1);
    let d2_sq = point_to_segment_dist_sq(p2.0, p2.1, p0.0, p0.1, p3.0, p3.1);
    if depth >= OBSTACLE_MAX_DEPTH || d1_sq.max(d2_sq) <= tol_sq {
        if (p3.0 - p0.0).hypot(p3.1 - p0.1) > 0.0 {
            out.push(Segment2D {
                x1: p0.0,
                y1: p0.1,
                x2: p3.0,
                y2: p3.1,
            });
        }
        return;
    }

    let m01 = (0.5 * (p0.0 + p1.0), 0.5 * (p0.1 + p1.1));
    let m12 = (0.5 * (p1.0 + p2.0), 0.5 * (p1.1 + p2.1));
    let m23 = (0.5 * (p2.0 + p3.0), 0.5 * (p2.1 + p3.1));
    let n0 = (0.5 * (m01.0 + m12.0), 0.5 * (m01.1 + m12.1));
    let n1 = (0.5 * (m12.0 + m23.0), 0.5 * (m12.1 + m23.1));
    let mid = (0.5 * (n0.0 + n1.0), 0.5 * (n0.1 + n1.1));

    flatten_cubic_obstacles_rec(p0, m01, n0, mid, depth + 1, tol_sq, out);
    flatten_cubic_obstacles_rec(mid, n1, m23, p3, depth + 1, tol_sq, out);
}

fn push_cubic_obstacle_chords(
    p0: Point,
    ctrl1: Point,
    ctrl2: Point,
    p3: Point,
    obstacles: &mut SeriesObstacles,
) {
    flatten_cubic_obstacles_rec(
        (f64::from(p0.x.get()), f64::from(p0.y.get())),
        (f64::from(ctrl1.x.get()), f64::from(ctrl1.y.get())),
        (f64::from(ctrl2.x.get()), f64::from(ctrl2.y.get())),
        (f64::from(p3.x.get()), f64::from(p3.y.get())),
        0,
        OBSTACLE_FLATNESS_PT * OBSTACLE_FLATNESS_PT,
        &mut obstacles.segments,
    );
}

/// Emits one strictly X-monotonic contiguous run as clipped straight `LineTo` (2 points) or
/// monotone `CubicTo` (`>= 3` points) `ChartPrimitive::Path` primitives, clamping all control
/// points inward to `plot_aabb` and appending flattened obstacle chords into `obstacles.segments`.
pub(crate) fn emit_monotone_cubic_run(
    points: &[(f64, f64)],
    x_axis: CurveXAxis<'_>,
    y_scale: &LinearScale,
    plot_aabb: Aabb,
    stroke: ChartStroke,
    stroke_primitives: &mut Vec<ChartPrimitive>,
    obstacles: &mut SeriesObstacles,
) -> Result<(), ChartError> {
    if points.len() <= 1 {
        return Ok(());
    }

    let (y_min, y_max) = y_scale.domain();

    if let [a, b] = points {
        let clipped = match x_axis {
            CurveXAxis::Categorical { screen_xs } => {
                let (Some(&sx0), Some(&sx1)) = (screen_xs.first(), screen_xs.get(1)) else {
                    return Ok(());
                };
                clip_segment_to_value_slab(sx0, a.1, sx1, b.1, y_min, y_max).map(
                    |((cx0, cy0), (cx1, cy1))| -> Result<(Point, Point), ChartError> {
                        Ok((
                            clamp_point_inward(
                                Point {
                                    x: pt_from_f64("curve.x", cx0)?,
                                    y: y_scale.map(cy0)?,
                                },
                                plot_aabb,
                            )?,
                            clamp_point_inward(
                                Point {
                                    x: pt_from_f64("curve.x", cx1)?,
                                    y: y_scale.map(cy1)?,
                                },
                                plot_aabb,
                            )?,
                        ))
                    },
                )
            }
            CurveXAxis::Linear { x_scale } => {
                let (x_min, x_max) = x_scale.domain();
                clip_segment_2d(*a, *b, (x_min, x_max), (y_min, y_max)).map(
                    |((cx0, cy0), (cx1, cy1))| -> Result<(Point, Point), ChartError> {
                        Ok((
                            clamp_point_inward(
                                Point {
                                    x: x_scale.map(cx0)?,
                                    y: y_scale.map(cy0)?,
                                },
                                plot_aabb,
                            )?,
                            clamp_point_inward(
                                Point {
                                    x: x_scale.map(cx1)?,
                                    y: y_scale.map(cy1)?,
                                },
                                plot_aabb,
                            )?,
                        ))
                    },
                )
            }
        };
        if let Some(res) = clipped {
            let (p0, p1) = res?;
            if p1 != p0 {
                obstacles.segments.push(Segment2D {
                    x1: f64::from(p0.x.get()),
                    y1: f64::from(p0.y.get()),
                    x2: f64::from(p1.x.get()),
                    y2: f64::from(p1.y.get()),
                });
                stroke_primitives.push(ChartPrimitive::Path {
                    commands: vec![PathCommand::MoveTo(p0), PathCommand::LineTo(p1)],
                    fill: None,
                    stroke: Some(stroke),
                });
            }
        }
        return Ok(());
    }

    let ratios = compute_monotone_cubic_ratios(points);
    let x_slab = match x_axis {
        CurveXAxis::Categorical { .. } => None,
        CurveXAxis::Linear { x_scale } => Some(x_scale.domain()),
    };

    let mut commands: Vec<PathCommand> = Vec::new();
    let mut prev_t1: Option<f64> = None;
    let mut last_pt: Option<Point> = None;

    for (k, span) in ratios.iter().enumerate() {
        let (Some(&(x0, y0)), Some(&(x1, y1))) = (points.get(k), points.get(k + 1)) else {
            continue;
        };
        let b1 = span.alpha / 3.0;
        let b2 = 1.0 - span.beta / 3.0;

        let Some((t0, t1)) =
            clip_monotone_span_t((x0, y0), (x1, y1), b1, b2, x_slab, (y_min, y_max))
        else {
            prev_t1 = None;
            continue;
        };

        let (q0, q1, q2, q3) = subdivide_unit_cubic(b1, b2, t0, t1);
        let xt = [t0, (2.0 * t0 + t1) / 3.0, (t0 + 2.0 * t1) / 3.0, t1];
        let q = [q0, q1, q2, q3];

        let map_x = |s: f64| -> Result<Pt, ChartError> {
            match x_axis {
                CurveXAxis::Categorical { screen_xs } => {
                    let (Some(&sx0), Some(&sx1)) = (screen_xs.get(k), screen_xs.get(k + 1)) else {
                        return Err(ChartError::InvalidInput {
                            field: "categories",
                            message: format!("categorical screen_xs missing index {k}"),
                        });
                    };
                    pt_from_f64("curve.x", convex_lerp(sx0, sx1, s))
                }
                CurveXAxis::Linear { x_scale } => {
                    let (x_min, x_max) = x_scale.domain();
                    let dx = convex_lerp(x0, x1, s).clamp(x_min, x_max);
                    x_scale.map(dx)
                }
            }
        };

        let map_y = |u: f64| -> Result<Pt, ChartError> {
            let dy = convex_lerp(y0, y1, u).clamp(y_min, y_max);
            y_scale.map(dy)
        };

        let p0 = clamp_point_inward(
            Point {
                x: map_x(xt[0])?,
                y: map_y(q[0])?,
            },
            plot_aabb,
        )?;
        let ctrl1 = clamp_point_inward(
            Point {
                x: map_x(xt[1])?,
                y: map_y(q[1])?,
            },
            plot_aabb,
        )?;
        let ctrl2 = clamp_point_inward(
            Point {
                x: map_x(xt[2])?,
                y: map_y(q[2])?,
            },
            plot_aabb,
        )?;
        let p3 = clamp_point_inward(
            Point {
                x: map_x(xt[3])?,
                y: map_y(q[3])?,
            },
            plot_aabb,
        )?;

        if p0 == p3 && ctrl1 == p0 && ctrl2 == p0 {
            if t0 > 0.0 || t1 < 1.0 {
                prev_t1 = None;
            }
            continue;
        }

        let start_new_subpath =
            prev_t1.is_none_or(|pt1| pt1 < 1.0) || t0 > 0.0 || last_pt != Some(p0);
        if start_new_subpath {
            commands.push(PathCommand::MoveTo(p0));
        }
        commands.push(PathCommand::CubicTo {
            ctrl1,
            ctrl2,
            to: p3,
        });
        push_cubic_obstacle_chords(p0, ctrl1, ctrl2, p3, obstacles);
        prev_t1 = Some(t1);
        last_pt = Some(p3);
    }

    if !commands.is_empty() {
        stroke_primitives.push(ChartPrimitive::Path {
            commands,
            fill: None,
            stroke: Some(stroke),
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::Rect;
    use crate::spec::{Rgba, StrokeStyle};

    fn pt(v: f32) -> Pt {
        Pt::new("test", v).unwrap()
    }

    fn stroke() -> ChartStroke {
        ChartStroke {
            color: Rgba {
                r: 30,
                g: 64,
                b: 175,
                a: 255,
            },
            width: pt(1.75),
            style: StrokeStyle::Solid,
        }
    }

    #[test]
    fn monotone_ratios_guarantee_monotonicity_zero_overshoot_c1_and_linear_exactness() {
        // Straight line -> exact alpha = beta = 1.0 everywhere.
        let linear_pts = [(0.0, 10.0), (2.0, 20.0), (5.0, 35.0), (10.0, 60.0)];
        let lin_ratios = compute_monotone_cubic_ratios(&linear_pts);
        assert_eq!(lin_ratios.len(), 3);
        for r in &lin_ratios {
            assert!((r.alpha - 1.0).abs() < 1e-12, "alpha={}", r.alpha);
            assert!((r.beta - 1.0).abs() < 1e-12, "beta={}", r.beta);
        }

        // Sharp step, non-uniform X, alternating peaks/valleys -> zero overshoot & circle guard.
        for dataset in [
            vec![(0.0, 0.0), (1.0, 0.0), (2.0, 100.0), (3.0, 100.0)],
            vec![(0.0, 0.0), (1.0, 1.0), (100.0, 10.0), (101.0, 100.0)],
            vec![
                (0.0, 0.0),
                (1.0, 100.0),
                (2.5, 10.0),
                (4.0, 90.0),
                (10.0, 5.0),
            ],
            vec![(0.0, 50.0), (1.0, 50.0), (2.0, 50.0), (3.0, 50.0)],
        ] {
            let ratios = compute_monotone_cubic_ratios(&dataset);
            assert_eq!(ratios.len(), dataset.len() - 1);
            for (k, span) in ratios.iter().enumerate() {
                assert!(span.alpha.is_finite() && (0.0..=3.0).contains(&span.alpha));
                assert!(span.beta.is_finite() && (0.0..=3.0).contains(&span.beta));
                assert!(
                    span.alpha.hypot(span.beta) <= 3.0 + 1e-12,
                    "circle guard violated on span {k}: ({}, {})",
                    span.alpha,
                    span.beta
                );
                let b1 = span.alpha / 3.0;
                let b2 = 1.0 - span.beta / 3.0;
                let mut prev_u = 0.0_f64;
                for step in 0..=100 {
                    let t = (step as f64) / 100.0;
                    let u = eval_unit_cubic(b1, b2, t);
                    assert!(
                        u >= prev_u - 1e-12 && (0.0..=1.0).contains(&u),
                        "overshoot/non-monotonic u({t})={u}, prev={prev_u}"
                    );
                    prev_u = u;
                }
            }
        }

        // Interior C^1 continuity on strictly monotonic non-uniform ramp.
        let ramp = [(0.0, 0.0), (1.0, 2.0), (4.0, 11.0), (5.0, 25.0)];
        let ratios = compute_monotone_cubic_ratios(&ramp);
        for k in 1..ratios.len() {
            let d_prev = (ramp[k].1 - ramp[k - 1].1) / (ramp[k].0 - ramp[k - 1].0);
            let d_curr = (ramp[k + 1].1 - ramp[k].1) / (ramp[k + 1].0 - ramp[k].0);
            let left_deriv = ratios[k - 1].beta * d_prev;
            let right_deriv = ratios[k].alpha * d_curr;
            assert!(
                (left_deriv - right_deriv).abs() < 1e-12,
                "C1 mismatch at knot {k}: {left_deriv} vs {right_deriv}"
            );
        }
    }

    #[test]
    fn extreme_f64_scales_and_subnormal_endpoint_products_stay_finite() {
        let extreme_sets = [
            vec![
                (1e-300, 1e-300),
                (2e-300, 4e-300),
                (5e-300, 9e-300),
                (9e-300, 2e-300),
            ],
            vec![
                (-1e308, -1e308),
                (0.0, 1e308),
                (5e307, -1e308),
                (1e308, 1e308),
            ],
            // Subnormal `ry0 * rh1 == 0.0` at left endpoint (same sign and opposite sign).
            vec![(0.0, 0.0), (1.0, 1e-170), (1.0 + 1e-170, 1.0)],
            vec![(0.0, 0.0), (1.0, 1e-170), (1.0 + 1e-170, -1.0)],
            // Subnormal `ry_end * rh_adj == 0.0` at right endpoint.
            vec![(0.0, 0.0), (1e-170, 1.0), (1.0 + 1e-170, 1.0 - 1e-170)],
        ];
        for pts in extreme_sets {
            let ratios = compute_monotone_cubic_ratios(&pts);
            assert_eq!(ratios.len(), pts.len() - 1);
            for r in ratios {
                assert!(r.alpha.is_finite() && (0.0..=3.0).contains(&r.alpha));
                assert!(r.beta.is_finite() && (0.0..=3.0).contains(&r.beta));
                assert!(r.alpha.hypot(r.beta) <= 3.0 + 1e-12);
            }
        }

        // Direct test of subnormal `ry_end * rh_adj == 0.0` inside endpoint helper.
        assert_eq!(
            compute_one_sided_endpoint_ratio(1.0, 1e-200, 1e-200, 1.0),
            0.0
        );
        assert_eq!(
            compute_one_sided_endpoint_ratio(1.0, 1e-200, 1e-200, -1.0),
            3.0
        );
    }

    #[test]
    fn slab_clipping_2d_inward_pt_clamping_subpath_chaining_and_obstacle_flattening() {
        // Adversarial f32 plot_box where `f64::from(x) + f64::from(w)` is strictly less than
        // `(f64::from(x) + f64::from(w)) as f32` if rounded up naively.
        let plot_box = Rect::new(pt(40.3), pt(20.3), pt(319.4), pt(179.4)).unwrap();
        let plot_aabb = Aabb::from_rect(plot_box);
        let x_scale =
            LinearScale::new((0.0, 100.0), (plot_box.x(), plot_box.right().unwrap())).unwrap();
        let y_scale =
            LinearScale::new((0.0, 100.0), (plot_box.bottom().unwrap(), plot_box.y())).unwrap();

        // Exits above y=100, flat outside, re-enters descending, then continuous visible span.
        let pts = [
            (-10.0, 20.0),
            (20.0, 140.0),
            (40.0, 140.0),
            (60.0, 10.0),
            (80.0, 60.0),
            (110.0, 50.0),
        ];
        let mut prims = Vec::new();
        let mut obs = SeriesObstacles::default();
        emit_monotone_cubic_run(
            &pts,
            CurveXAxis::Linear { x_scale: &x_scale },
            &y_scale,
            plot_aabb,
            stroke(),
            &mut prims,
            &mut obs,
        )
        .unwrap();

        assert_eq!(prims.len(), 1);
        let ChartPrimitive::Path { commands, .. } = &prims[0] else {
            panic!("expected Path primitive");
        };
        let move_count = commands
            .iter()
            .filter(|c| matches!(c, PathCommand::MoveTo(_)))
            .count();
        let cubic_count = commands
            .iter()
            .filter(|c| matches!(c, PathCommand::CubicTo { .. }))
            .count();
        // Two disconnected visible subpaths (span 0 entering X & exiting Y, then spans 2->3->4 chained).
        assert_eq!(move_count, 2, "commands={commands:?}");
        assert_eq!(cubic_count, 4, "commands={commands:?}");

        // Every mapped Pt (`MoveTo`, `ctrl1`, `ctrl2`, `to`) must stay bit-for-bit inside `plot_aabb`.
        for cmd in commands {
            let check = |p: Point| {
                let x = f64::from(p.x.get());
                let y = f64::from(p.y.get());
                assert!(
                    x >= plot_aabb.left && x <= plot_aabb.right,
                    "x={x} outside [{}, {}]",
                    plot_aabb.left,
                    plot_aabb.right
                );
                assert!(
                    y >= plot_aabb.top && y <= plot_aabb.bottom,
                    "y={y} outside [{}, {}]",
                    plot_aabb.top,
                    plot_aabb.bottom
                );
            };
            match *cmd {
                PathCommand::MoveTo(p) | PathCommand::LineTo(p) => check(p),
                PathCommand::CubicTo { ctrl1, ctrl2, to } => {
                    check(ctrl1);
                    check(ctrl2);
                    check(to);
                }
                PathCommand::Close => {}
            }
        }
        // Adaptive flattening emits > 4 chords across the 4 curved spans and <= 4 * 16 = 64 chords.
        assert!(obs.segments.len() > 4 && obs.segments.len() <= 64);

        // 1-point run emits nothing; 2-point run emits straight `LineTo`.
        let mut p1 = Vec::new();
        let mut o1 = SeriesObstacles::default();
        emit_monotone_cubic_run(
            &[(10.0, 20.0)],
            CurveXAxis::Linear { x_scale: &x_scale },
            &y_scale,
            plot_aabb,
            stroke(),
            &mut p1,
            &mut o1,
        )
        .unwrap();
        assert!(p1.is_empty() && o1.segments.is_empty());

        let mut p2 = Vec::new();
        let mut o2 = SeriesObstacles::default();
        emit_monotone_cubic_run(
            &[(10.0, 20.0), (80.0, 70.0)],
            CurveXAxis::Linear { x_scale: &x_scale },
            &y_scale,
            plot_aabb,
            stroke(),
            &mut p2,
            &mut o2,
        )
        .unwrap();
        assert!(matches!(
            p2.as_slice(),
            [ChartPrimitive::Path { commands, .. }]
                if matches!(commands.as_slice(), [PathCommand::MoveTo(_), PathCommand::LineTo(_)])
        ));
        assert_eq!(o2.segments.len(), 1);
    }
}
