//! 2D AABB and segment intersection primitives used by chart mark placement and collisions.

use crate::charts::scene::{ChartError, ChartViewport, pt_from_f64, pt_non_neg_from_f64};
use crate::geometry::{Pt, Rect};

const COLLINEAR_EPS: f64 = 1e-9;

pub(super) const SEGMENT_BREAK_PAD_ALONG_PT: f64 = 1.5;
pub(super) const SEGMENT_BREAK_PAD_PERP_PT: f64 = 0.5;

/// Axis along which a 1D axis-aligned segment spans when computing label gap breaks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum AxisSpanOrientation {
    Horizontal,
    Vertical,
}

/// Axis-aligned bounding box in `f64` viewport-local top-left `pt` coordinates.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Aabb {
    pub left: f64,
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
}

impl Aabb {
    pub(crate) fn from_rect(rect: Rect) -> Self {
        let left = f64::from(rect.x().get());
        let top = f64::from(rect.y().get());
        Self {
            left,
            top,
            right: left + f64::from(rect.width().get()),
            bottom: top + f64::from(rect.height().get()),
        }
    }

    pub(crate) fn from_viewport(viewport: ChartViewport) -> Self {
        Self {
            left: 0.0,
            top: 0.0,
            right: f64::from(viewport.width().get()),
            bottom: f64::from(viewport.height().get()),
        }
    }

    pub(crate) fn from_ltrb(left: f64, top: f64, right: f64, bottom: f64) -> Self {
        Self {
            left,
            top,
            right,
            bottom,
        }
    }

    pub(crate) fn area(self) -> f64 {
        let w = (self.right - self.left).max(0.0);
        let h = (self.bottom - self.top).max(0.0);
        w * h
    }

    pub(crate) fn overlaps(self, other: Self) -> bool {
        let ow = self.right.min(other.right) - self.left.max(other.left);
        let oh = self.bottom.min(other.bottom) - self.top.max(other.top);
        ow > 0.0 && oh > 0.0
    }

    pub(crate) fn overlap_area(self, other: Self) -> f64 {
        let ow = self.right.min(other.right) - self.left.max(other.left);
        let oh = self.bottom.min(other.bottom) - self.top.max(other.top);
        if ow > 0.0 && oh > 0.0 { ow * oh } else { 0.0 }
    }

    pub(crate) fn outside_area(self, container: Self) -> f64 {
        (self.area() - self.overlap_area(container)).max(0.0)
    }

    pub(crate) fn exceeds(self, container: Self) -> bool {
        self.left < container.left
            || self.top < container.top
            || self.right > container.right
            || self.bottom > container.bottom
    }

    pub(crate) fn expand(self, pad_x: f64, pad_y: f64) -> Self {
        Self {
            left: self.left - pad_x,
            top: self.top - pad_y,
            right: self.right + pad_x,
            bottom: self.bottom + pad_y,
        }
    }

    pub(crate) fn closest_point(self, px: f64, py: f64) -> (f64, f64) {
        (
            px.clamp(self.left, self.right),
            py.clamp(self.top, self.bottom),
        )
    }

    pub(crate) fn contains_point(self, px: f64, py: f64) -> bool {
        px >= self.left && px <= self.right && py >= self.top && py <= self.bottom
    }

    /// Strict interior overlap between this AABB and a circle centered at `(cx, cy)` with radius `r`.
    /// Returns `false` for boundary-only tangency or non-positive/non-finite inputs.
    pub(crate) fn intersects_circle(self, cx: f64, cy: f64, r: f64) -> bool {
        if !cx.is_finite() || !cy.is_finite() || !r.is_finite() || r <= 0.0 {
            return false;
        }
        let (qx, qy) = self.closest_point(cx, cy);
        let dx = cx - qx;
        let dy = cy - qy;
        dx * dx + dy * dy < r * r
    }

    pub(crate) fn to_rect(self, field: &'static str) -> Result<Rect, ChartError> {
        Ok(Rect::new(
            pt_from_f64(field, self.left)?,
            pt_from_f64(field, self.top)?,
            pt_non_neg_from_f64(field, (self.right - self.left).max(0.0))?,
            pt_non_neg_from_f64(field, (self.bottom - self.top).max(0.0))?,
        )?)
    }
}

/// 2D line segment in `f64` viewport-local top-left `pt` coordinates.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Segment2D {
    pub x1: f64,
    pub y1: f64,
    pub x2: f64,
    pub y2: f64,
}

/// Vertical trapezoid in `f64` viewport-local top-left `pt` coordinates (`x0 < x1`,
/// `top_y <= bot_y`), representing a filled area envelope between `[top_y(x), bot_y(x)]`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct AreaTrapezoid {
    pub x0: f64,
    pub x1: f64,
    pub top_y0: f64,
    pub top_y1: f64,
    pub bot_y0: f64,
    pub bot_y1: f64,
}

impl AreaTrapezoid {
    /// Exact closed-form intersection area between this vertical trapezoid and `rect` (`0.0` on
    /// boundary-only touch, degenerate spans, or non-finite inputs).
    pub(crate) fn overlap_area(self, rect: Aabb) -> f64 {
        if !self.x0.is_finite()
            || !self.x1.is_finite()
            || !self.top_y0.is_finite()
            || !self.top_y1.is_finite()
            || !self.bot_y0.is_finite()
            || !self.bot_y1.is_finite()
            || !rect.left.is_finite()
            || !rect.top.is_finite()
            || !rect.right.is_finite()
            || !rect.bottom.is_finite()
        {
            return 0.0;
        }
        let dx = self.x1 - self.x0;
        if dx <= 0.0 || rect.right <= rect.left || rect.bottom <= rect.top {
            return 0.0;
        }
        let x_lo = self.x0.max(rect.left);
        let x_hi = self.x1.min(rect.right);
        if x_hi <= x_lo {
            return 0.0;
        }

        let top_dy = self.top_y1 - self.top_y0;
        let bot_dy = self.bot_y1 - self.bot_y0;

        // Collect all x-breakpoints inside `(x_lo, x_hi)` where any pair among
        // `{top(x), bot(x), rect.top, rect.bottom}` crosses; between consecutive knots the
        // vertical overlap height `h(x) = max(0, min(bot(x), rect.bottom) - max(top(x), rect.top))`
        // is strictly linear, making the trapezoidal rule exact.
        let mut knots = [0.0_f64; 7];
        knots[0] = x_lo;
        knots[1] = x_hi;
        let mut len = 2_usize;

        let mut push_crossing = |t: f64| {
            if t > 0.0 && t < 1.0 {
                let x = self.x0 + t * dx;
                if x > x_lo && x < x_hi && len < knots.len() {
                    knots[len] = x;
                    len += 1;
                }
            }
        };

        if top_dy != 0.0 {
            push_crossing((rect.top - self.top_y0) / top_dy);
            push_crossing((rect.bottom - self.top_y0) / top_dy);
        }
        if bot_dy != 0.0 {
            push_crossing((rect.top - self.bot_y0) / bot_dy);
            push_crossing((rect.bottom - self.bot_y0) / bot_dy);
        }
        let diff_0 = self.top_y0 - self.bot_y0;
        let diff_dy = top_dy - bot_dy;
        if diff_dy != 0.0 {
            push_crossing(-diff_0 / diff_dy);
        }

        let active = &mut knots[..len];
        active.sort_by(f64::total_cmp);

        let height_at = |x: f64| -> f64 {
            let u = (x - self.x0) / dx;
            let top_y = self.top_y0 + u * top_dy;
            let bot_y = self.bot_y0 + u * bot_dy;
            (bot_y.min(rect.bottom) - top_y.max(rect.top)).max(0.0)
        };

        let mut area = 0.0_f64;
        for pair in active.windows(2) {
            if let [a, b] = *pair
                && b > a
            {
                area += 0.5 * (height_at(a) + height_at(b)) * (b - a);
            }
        }
        area
    }
}

/// Series geometry obstacles supplied by Cartesian presets to label and callout placement.
#[derive(Debug, Clone, Default)]
pub(crate) struct SeriesObstacles {
    pub rects: Vec<Aabb>,
    pub segments: Vec<Segment2D>,
    pub areas: Vec<AreaTrapezoid>,
}

/// Liang–Barsky parametric segment-AABB intersection returning `Some((t0, t1))` in `[0, 1]`.
pub(crate) fn liang_barsky_clip(seg: Segment2D, rect: Aabb) -> Option<(f64, f64)> {
    let dx = seg.x2 - seg.x1;
    let dy = seg.y2 - seg.y1;
    let mut t0 = 0.0_f64;
    let mut t1 = 1.0_f64;

    let edges = [
        (-dx, seg.x1 - rect.left),
        (dx, rect.right - seg.x1),
        (-dy, seg.y1 - rect.top),
        (dy, rect.bottom - seg.y1),
    ];

    for (p, q) in edges {
        if p == 0.0 {
            if q < 0.0 {
                return None;
            }
        } else {
            let r = q / p;
            if p < 0.0 {
                if r > t1 {
                    return None;
                }
                if r > t0 {
                    t0 = r;
                }
            } else {
                if r < t0 {
                    return None;
                }
                if r < t1 {
                    t1 = r;
                }
            }
        }
    }
    if t0 <= t1 { Some((t0, t1)) } else { None }
}

/// Tests whether a closed segment `[seg.start, seg.end]` intersects a closed AABB `rect`.
pub(crate) fn segment_intersects_aabb(seg: Segment2D, rect: Aabb) -> bool {
    liang_barsky_clip(seg, rect).is_some()
}

/// Computes the length of `seg` lying strictly inside `rect`'s interior (`0.0` on boundary-only touch).
pub(crate) fn segment_interior_overlap_length(seg: Segment2D, rect: Aabb) -> f64 {
    let Some((t0, t1)) = liang_barsky_clip(seg, rect) else {
        return 0.0;
    };
    if t1 <= t0 {
        return 0.0;
    }
    let dx = seg.x2 - seg.x1;
    let dy = seg.y2 - seg.y1;
    let mid_t = 0.5 * (t0 + t1);
    let mid_x = seg.x1 + mid_t * dx;
    let mid_y = seg.y1 + mid_t * dy;
    if mid_x > rect.left && mid_x < rect.right && mid_y > rect.top && mid_y < rect.bottom {
        (t1 - t0) * dx.hypot(dy)
    } else {
        0.0
    }
}

fn cross2d(ax: f64, ay: f64, bx: f64, by: f64) -> f64 {
    ax * by - ay * bx
}

/// Tests whether two closed 2D segments `a` and `b` intersect (including collinear overlap).
pub(crate) fn segments_intersect(a: Segment2D, b: Segment2D) -> bool {
    if a.x1.max(a.x2) < b.x1.min(b.x2)
        || b.x1.max(b.x2) < a.x1.min(a.x2)
        || a.y1.max(a.y2) < b.y1.min(b.y2)
        || b.y1.max(b.y2) < a.y1.min(a.y2)
    {
        return false;
    }

    let dax = a.x2 - a.x1;
    let day = a.y2 - a.y1;
    let dbx = b.x2 - b.x1;
    let dby = b.y2 - b.y1;

    let o1 = cross2d(dax, day, b.x1 - a.x1, b.y1 - a.y1);
    let o2 = cross2d(dax, day, b.x2 - a.x1, b.y2 - a.y1);
    let o3 = cross2d(dbx, dby, a.x1 - b.x1, a.y1 - b.y1);
    let o4 = cross2d(dbx, dby, a.x2 - b.x1, a.y2 - b.y1);

    if ((o1 > 0.0 && o2 < 0.0) || (o1 < 0.0 && o2 > 0.0))
        && ((o3 > 0.0 && o4 < 0.0) || (o3 < 0.0 && o4 > 0.0))
    {
        return true;
    }

    let on_seg = |px: f64, py: f64, s: Segment2D| -> bool {
        px >= s.x1.min(s.x2) - COLLINEAR_EPS
            && px <= s.x1.max(s.x2) + COLLINEAR_EPS
            && py >= s.y1.min(s.y2) - COLLINEAR_EPS
            && py <= s.y1.max(s.y2) + COLLINEAR_EPS
    };

    (o1.abs() <= COLLINEAR_EPS && on_seg(b.x1, b.y1, a))
        || (o2.abs() <= COLLINEAR_EPS && on_seg(b.x2, b.y2, a))
        || (o3.abs() <= COLLINEAR_EPS && on_seg(a.x1, a.y1, b))
        || (o4.abs() <= COLLINEAR_EPS && on_seg(a.x2, a.y2, b))
}

/// Single-pass closed-form outer frame padding deficit given normalized anchor fraction `f` in
/// `[0.0, 1.0]`, required clearance `demand`, fallback `full_pad`, and effective unpadded span
/// `h_eff`.
fn closed_form_side_deficit(f: f64, demand: f64, full_pad: f64, h_eff: f64) -> f64 {
    if full_pad <= 0.0 {
        return 0.0;
    }
    let avail = (1.0 - f) * h_eff;
    if avail >= demand {
        0.0
    } else if f > 0.0 {
        ((demand - avail) / f).clamp(0.0, full_pad)
    } else {
        full_pad
    }
}

/// One clearance demand along the Cartesian value axis requiring
/// `pad + (1.0 - f) * h >= demand`, capped at `cap`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct AxisPadDemand {
    pub(super) f: f64,
    pub(super) demand: f64,
    pub(super) cap: f64,
}

/// Inputs for solving coupled `(high_pad, low_pad)` margins in one closed-form pass.
#[derive(Debug, Clone, Copy)]
pub(super) struct CoupledAxisPadInput<'a> {
    pub(super) raw_span: f64,
    pub(super) high_floor: f64,
    pub(super) low_floor: f64,
    pub(super) low_nonzero_jump: f64,
    pub(super) high_demands: &'a [AxisPadDemand],
    pub(super) low_demands: &'a [AxisPadDemand],
}

/// Solves coupled `(high_pad, low_pad)` simultaneously in one closed-form pass (zero fixpoint
/// loops), upper-bounding each side's shrinkage by the opposite side's worst-case cap (including
/// `low_nonzero_jump` when `low_cap > 0.0`).
pub(super) fn solve_coupled_axis_pads(input: CoupledAxisPadInput<'_>) -> (f64, f64) {
    let high_cap = input
        .high_demands
        .iter()
        .fold(input.high_floor.max(0.0), |acc, d| acc.max(d.cap.max(0.0)));
    let low_cap = input
        .low_demands
        .iter()
        .fold(input.low_floor.max(0.0), |acc, d| acc.max(d.cap.max(0.0)));
    let low_jump_cap = if low_cap > 0.0 {
        input.low_nonzero_jump.max(0.0)
    } else {
        0.0
    };

    let h_eff_high = (input.raw_span - low_cap - low_jump_cap).max(0.0);
    let h_eff_low = (input.raw_span - high_cap).max(0.0);

    let eval = |demands: &[AxisPadDemand], floor: f64, h_eff: f64| -> f64 {
        let mut pad = floor.max(0.0);
        for d in demands {
            pad = pad.max(closed_form_side_deficit(d.f, d.demand, d.cap, h_eff));
        }
        pad
    };

    let high_pad = eval(input.high_demands, input.high_floor, h_eff_high);
    let mut low_pad = eval(input.low_demands, input.low_floor, h_eff_low);
    if low_pad > 0.0 && low_jump_cap > 0.0 {
        // Transitioning `bottom_pad` from `0` to `> 0` adds `max_cat_above_cap` to `margin_bottom`.
        low_pad = eval(
            input.low_demands,
            input.low_floor,
            (h_eff_low - low_jump_cap).max(0.0),
        );
    }
    (high_pad, low_pad)
}

/// Breaks an axis-aligned 1D span between `span_start` and `span_end` (normalized to ascending
/// `(lo, hi)` so reversed spans never panic) around any box whose perpendicular extent intersects
/// the stroke band (`0.5 * stroke_w + SEGMENT_BREAK_PAD_PERP_PT`), padded by
/// `SEGMENT_BREAK_PAD_ALONG_PT` along the span axis.
///
/// Always returns ascending `(Pt, Pt)` intervals; callers traversing descending spans reverse the
/// returned slice and swap `(a, b) -> (b, a)`. Zero intersecting boxes yields a single unbroken
/// `(lo, hi)` interval.
pub(super) fn break_axis_aligned_intervals(
    span_orientation: AxisSpanOrientation,
    span_start: f64,
    span_end: f64,
    fixed_coord: f64,
    stroke_w: f64,
    label_boxes: impl Iterator<Item = Aabb>,
) -> Result<Vec<(Pt, Pt)>, ChartError> {
    let (lo, hi) = if span_start <= span_end {
        (span_start, span_end)
    } else {
        (span_end, span_start)
    };
    let lo_pt = pt_from_f64("segment.start", lo)?;
    let hi_pt = pt_from_f64("segment.end", hi)?;
    let band_half = 0.5 * stroke_w + SEGMENT_BREAK_PAD_PERP_PT;
    let band_lo = fixed_coord - band_half;
    let band_hi = fixed_coord + band_half;

    let mut gaps: Vec<(f64, f64)> = Vec::new();
    for lb in label_boxes {
        let (perp_lo, perp_hi, along_lo, along_hi) = match span_orientation {
            AxisSpanOrientation::Horizontal => (lb.top, lb.bottom, lb.left, lb.right),
            AxisSpanOrientation::Vertical => (lb.left, lb.right, lb.top, lb.bottom),
        };
        if perp_hi > band_lo && perp_lo < band_hi {
            let start = (along_lo - SEGMENT_BREAK_PAD_ALONG_PT).clamp(lo, hi);
            let end = (along_hi + SEGMENT_BREAK_PAD_ALONG_PT).clamp(lo, hi);
            if end > start {
                gaps.push((start, end));
            }
        }
    }

    if gaps.is_empty() {
        return Ok(vec![(lo_pt, hi_pt)]);
    }

    gaps.sort_by(|a, b| a.0.total_cmp(&b.0).then_with(|| a.1.total_cmp(&b.1)));
    let mut segments = Vec::with_capacity(gaps.len() + 1);
    let mut cursor = lo;
    for (gap_start, gap_end) in gaps {
        if gap_start > cursor {
            let seg_start = pt_from_f64("segment.start", cursor)?;
            let seg_end = pt_from_f64("segment.end", gap_start)?;
            if seg_end.get() > seg_start.get() {
                segments.push((seg_start, seg_end));
            }
        }
        cursor = cursor.max(gap_end);
    }
    if hi > cursor {
        let seg_start = pt_from_f64("segment.start", cursor)?;
        let seg_end = pt_from_f64("segment.end", hi)?;
        if seg_end.get() > seg_start.get() {
            segments.push((seg_start, seg_end));
        }
    }
    Ok(segments)
}

#[cfg(test)]
mod tests {
    use super::{Aabb, AreaTrapezoid, AxisSpanOrientation, break_axis_aligned_intervals};
    use crate::geometry::Pt;

    fn pt(v: f32) -> Pt {
        Pt::new("test", v).unwrap()
    }

    #[test]
    fn aabb_intersects_circle_handles_interior_tangency_corners_and_non_finite() {
        let rect = Aabb::from_ltrb(10.0, 20.0, 30.0, 40.0);

        // Center strictly inside AABB.
        assert!(rect.intersects_circle(20.0, 30.0, 0.5));
        // Center on boundary edge -> distance 0 < r.
        assert!(rect.intersects_circle(10.0, 30.0, 0.01));
        // Strictly tangent to left edge (distance == r) -> false (strict interior overlap).
        assert!(!rect.intersects_circle(7.0, 30.0, 3.0));
        // Slightly overlapping left edge -> true.
        assert!(rect.intersects_circle(7.01, 30.0, 3.0));
        // Horizontal gap clearance (`bar_label_gap_pt = 3.5` vs `callout_dot_outer_radius_pt = 2.875`).
        assert!(!rect.intersects_circle(6.5, 30.0, 2.875));
        // Corner distance: (10 - 8)^2 + (20 - 18)^2 = 8; r = 2.8 -> r^2 = 7.84 (misses), r = 2.85 -> r^2 = 8.1225 (hits).
        assert!(!rect.intersects_circle(8.0, 18.0, 2.8));
        assert!(rect.intersects_circle(8.0, 18.0, 2.85));

        // Non-positive and non-finite inputs always return false.
        assert!(!rect.intersects_circle(20.0, 30.0, 0.0));
        assert!(!rect.intersects_circle(20.0, 30.0, -5.0));
        assert!(!rect.intersects_circle(20.0, 30.0, f64::NAN));
        assert!(!rect.intersects_circle(20.0, 30.0, f64::INFINITY));
        assert!(!rect.intersects_circle(20.0, 30.0, f64::NEG_INFINITY));
        assert!(!rect.intersects_circle(f64::NAN, 30.0, 5.0));
        assert!(!rect.intersects_circle(20.0, f64::INFINITY, 5.0));

        // Closed containment check for quantized lifted origins.
        assert!(rect.contains_point(10.0, 20.0));
        assert!(rect.contains_point(30.0, 40.0));
        assert!(!rect.contains_point(9.99, 20.0));
        assert!(!rect.contains_point(30.0, 40.01));
    }

    #[test]
    fn break_intervals_unoccluded_preserves_single_span() {
        // Horizontal line at y = 50, box strictly above band (band_lo = 50 - 0.5 - 0.5 = 49).
        let boxes = [Aabb::from_ltrb(20.0, 30.0, 40.0, 49.0)];
        let res = break_axis_aligned_intervals(
            AxisSpanOrientation::Horizontal,
            10.0,
            100.0,
            50.0,
            1.0,
            boxes.into_iter(),
        )
        .unwrap();
        assert_eq!(res, vec![(pt(10.0), pt(100.0))]);

        // Vertical line at x = 50, empty obstacles.
        let v_res = break_axis_aligned_intervals(
            AxisSpanOrientation::Vertical,
            15.0,
            85.0,
            50.0,
            0.75,
            std::iter::empty(),
        )
        .unwrap();
        assert_eq!(v_res, vec![(pt(15.0), pt(85.0))]);
    }

    #[test]
    fn break_intervals_merges_overlapping_and_adjacent_horizontal_gaps_and_clamps() {
        // Overlapping padded gaps: [30-1.5, 40+1.5] = [28.5, 41.5] and [42-1.5, 50+1.5] = [40.5, 51.5]
        // plus a box extending past span_start (clamped to 10) and past span_end (clamped to 100).
        let boxes = [
            Aabb::from_ltrb(42.0, 48.0, 50.0, 52.0),
            Aabb::from_ltrb(30.0, 49.5, 40.0, 50.5),
            Aabb::from_ltrb(5.0, 49.5, 14.0, 50.5),
            Aabb::from_ltrb(96.0, 49.5, 110.0, 50.5),
        ];
        let res = break_axis_aligned_intervals(
            AxisSpanOrientation::Horizontal,
            10.0,
            100.0,
            50.0,
            1.0,
            boxes.into_iter(),
        )
        .unwrap();
        assert_eq!(res, vec![(pt(15.5), pt(28.5)), (pt(51.5), pt(94.5))]);

        // Strictly adjacent padded gaps: [30-1.5, 40+1.5] = [28.5, 41.5] and [43-1.5, 50+1.5] = [41.5, 51.5].
        let adjacent = [
            Aabb::from_ltrb(30.0, 49.5, 40.0, 50.5),
            Aabb::from_ltrb(43.0, 49.5, 50.0, 50.5),
        ];
        let adj_res = break_axis_aligned_intervals(
            AxisSpanOrientation::Horizontal,
            10.0,
            100.0,
            50.0,
            1.0,
            adjacent.into_iter(),
        )
        .unwrap();
        assert_eq!(adj_res, vec![(pt(10.0), pt(28.5)), (pt(51.5), pt(100.0))]);

        // Non-finite and > f32::MAX endpoints fail even when completely consumed by an obstacle.
        let cover_all = [Aabb::from_ltrb(-1e50, 40.0, 1e50, 60.0)];
        for (s, e) in [
            (f64::NAN, 10.0),
            (10.0, f64::INFINITY),
            (f64::NEG_INFINITY, 10.0),
            (0.0, 1e40),
        ] {
            assert!(
                break_axis_aligned_intervals(
                    AxisSpanOrientation::Horizontal,
                    s,
                    e,
                    50.0,
                    1.0,
                    cover_all.iter().copied(),
                )
                .is_err(),
                "expected invalid span ({s}, {e}) to fail"
            );
        }
    }

    #[test]
    fn break_intervals_handles_vertical_and_reversed_spans_without_panic() {
        let boxes = [
            Aabb::from_ltrb(45.0, 30.0, 55.0, 40.0),
            Aabb::from_ltrb(45.0, 60.0, 55.0, 70.0),
        ];
        let asc = break_axis_aligned_intervals(
            AxisSpanOrientation::Vertical,
            10.0,
            90.0,
            50.0,
            1.0,
            boxes.into_iter(),
        )
        .unwrap();
        let rev = break_axis_aligned_intervals(
            AxisSpanOrientation::Vertical,
            90.0,
            10.0,
            50.0,
            1.0,
            boxes.into_iter(),
        )
        .unwrap();
        assert_eq!(
            asc,
            vec![
                (pt(10.0), pt(28.5)),
                (pt(41.5), pt(58.5)),
                (pt(71.5), pt(90.0)),
            ]
        );
        assert_eq!(rev, asc);

        // Fully consumed reversed span yields empty vec.
        let full = break_axis_aligned_intervals(
            AxisSpanOrientation::Vertical,
            60.0,
            20.0,
            50.0,
            1.0,
            std::iter::once(Aabb::from_ltrb(40.0, 21.0, 60.0, 59.0)),
        )
        .unwrap();
        assert!(full.is_empty());
    }

    #[test]
    fn solve_coupled_axis_pads_satisfies_every_demand_across_sweep() {
        use super::{AxisPadDemand, CoupledAxisPadInput, solve_coupled_axis_pads};

        let eps = 1e-9_f64;
        for &raw_span in &[-10.0_f64, 0.0, 40.0, 90.0, 125.0, 180.0, 260.0] {
            for &jump in &[0.0_f64, 2.5, 6.0] {
                for &(hf, lf) in &[(0.0_f64, 0.0_f64), (20.0, 0.0), (0.0, 20.0), (15.0, 15.0)] {
                    for &fh in &[0.0_f64, 0.5, 0.82, 0.91, 0.975, 1.0] {
                        for &fl in &[0.0_f64, 0.5, 0.82, 0.91, 0.975, 1.0] {
                            for &(dh, dl) in &[
                                (0.0_f64, 0.0_f64),
                                (58.5, 8.5),
                                (8.5, 58.5),
                                (32.0, 32.0),
                                (12.0, 0.0),
                                (0.0, 12.0),
                            ] {
                                let high = if dh > 0.0 {
                                    vec![AxisPadDemand {
                                        f: fh,
                                        demand: dh,
                                        cap: dh,
                                    }]
                                } else {
                                    Vec::new()
                                };
                                let low = if dl > 0.0 {
                                    vec![AxisPadDemand {
                                        f: fl,
                                        demand: dl,
                                        cap: dl,
                                    }]
                                } else {
                                    Vec::new()
                                };
                                let (t, b) = solve_coupled_axis_pads(CoupledAxisPadInput {
                                    raw_span,
                                    high_floor: hf,
                                    low_floor: lf,
                                    low_nonzero_jump: jump,
                                    high_demands: &high,
                                    low_demands: &low,
                                });
                                assert!(t >= hf - eps && t <= dh.max(hf) + eps);
                                assert!(b >= lf - eps && b <= dl.max(lf) + eps);
                                if high.is_empty() && hf == 0.0 {
                                    assert_eq!(t, 0.0);
                                }
                                if low.is_empty() && lf == 0.0 {
                                    assert_eq!(b, 0.0);
                                }
                                let actual_jump = if b > 0.0 { jump } else { 0.0 };
                                let h_final = (raw_span - t - b - actual_jump).max(0.0);
                                for d in &high {
                                    assert!(
                                        t + (1.0 - d.f) * h_final + eps >= d.demand,
                                        "high violated: span={raw_span} jump={jump} hf={hf} lf={lf} d={d:?} t={t} b={b} h={h_final}"
                                    );
                                }
                                for d in &low {
                                    assert!(
                                        b + (1.0 - d.f) * h_final + eps >= d.demand,
                                        "low violated: span={raw_span} jump={jump} hf={hf} lf={lf} d={d:?} t={t} b={b} h={h_final}"
                                    );
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn area_trapezoid_overlap_area_exact_across_sloped_clipped_boundary_and_degenerate_cases() {
        // Horizontal rectangle-equivalent trapezoid: x in [10, 50], y in [20, 60] (area = 40 * 40 = 1600).
        let rect_trap = AreaTrapezoid {
            x0: 10.0,
            x1: 50.0,
            top_y0: 20.0,
            top_y1: 20.0,
            bot_y0: 60.0,
            bot_y1: 60.0,
        };
        // Fully enclosing AABB -> full area.
        assert!(
            (rect_trap.overlap_area(Aabb::from_ltrb(0.0, 0.0, 100.0, 100.0)) - 1600.0).abs() < 1e-9
        );
        // AABB fully inside trapezoid -> AABB area.
        assert!(
            (rect_trap.overlap_area(Aabb::from_ltrb(20.0, 30.0, 35.0, 45.0)) - 225.0).abs() < 1e-9
        );
        // Disjoint & boundary-only touches on all 4 sides -> exactly 0.0.
        for touch in [
            Aabb::from_ltrb(0.0, 20.0, 10.0, 60.0),
            Aabb::from_ltrb(50.0, 20.0, 70.0, 60.0),
            Aabb::from_ltrb(10.0, 0.0, 50.0, 20.0),
            Aabb::from_ltrb(10.0, 60.0, 50.0, 80.0),
            Aabb::from_ltrb(60.0, 70.0, 90.0, 90.0),
        ] {
            assert_eq!(rect_trap.overlap_area(touch), 0.0);
        }

        // Sloped top edge rising from y=60 at x=0 to y=20 at x=40 (slope = -1), flat bottom y=80.
        // Total area = 40 * (20 + 60) / 2 = 1600.
        let sloped = AreaTrapezoid {
            x0: 0.0,
            x1: 40.0,
            top_y0: 60.0,
            top_y1: 20.0,
            bot_y0: 80.0,
            bot_y1: 80.0,
        };
        assert!(
            (sloped.overlap_area(Aabb::from_ltrb(-10.0, 0.0, 50.0, 100.0)) - 1600.0).abs() < 1e-9
        );

        // Diagonal slice through AABB [0, 40] x [30, 50]:
        // top(x) = 60 - x hits y=50 at x=10, hits y=30 at x=30.
        // - x in [0, 10]: h = 0 (area = 0)
        // - x in [10, 30]: triangle from h=0 to h=20 (area = 0.5 * 20 * 20 = 200)
        // - x in [30, 40]: full rect height 20 (area = 10 * 20 = 200)
        // Total = 400.0.
        let diag_box = Aabb::from_ltrb(0.0, 30.0, 40.0, 50.0);
        assert!((sloped.overlap_area(diag_box) - 400.0).abs() < 1e-9);

        // Right-triangle pinch: x in [0, 20], top=bot=50 at x=0, top=10, bot=50 at x=20 (area = 400).
        // Intersected with [10, 20] x [30, 50]: at x=10 top=30 -> full 10x20 rect = 200.
        let tri = AreaTrapezoid {
            x0: 0.0,
            x1: 20.0,
            top_y0: 50.0,
            top_y1: 10.0,
            bot_y0: 50.0,
            bot_y1: 50.0,
        };
        assert!((tri.overlap_area(Aabb::from_ltrb(0.0, 0.0, 20.0, 100.0)) - 400.0).abs() < 1e-9);
        assert!((tri.overlap_area(Aabb::from_ltrb(10.0, 30.0, 20.0, 50.0)) - 200.0).abs() < 1e-9);

        // Both top and bottom sloped (crossing interior of AABB [5, 35] x [25, 55]):
        // Verify exact closed-form integral against fine midpoint quadrature.
        let general = AreaTrapezoid {
            x0: 0.0,
            x1: 40.0,
            top_y0: 50.0,
            top_y1: 10.0,
            bot_y0: 70.0,
            bot_y1: 40.0,
        };
        let probe = Aabb::from_ltrb(5.0, 25.0, 35.0, 55.0);
        let exact = general.overlap_area(probe);
        let steps = 20_000_usize;
        let dx = (probe.right - probe.left) / (steps as f64);
        let mut numeric = 0.0_f64;
        for i in 0..steps {
            let x = probe.left + ((i as f64) + 0.5) * dx;
            let u = (x - general.x0) / (general.x1 - general.x0);
            let ty = general.top_y0 + u * (general.top_y1 - general.top_y0);
            let by = general.bot_y0 + u * (general.bot_y1 - general.bot_y0);
            numeric += (by.min(probe.bottom) - ty.max(probe.top)).max(0.0) * dx;
        }
        assert!(
            (exact - numeric).abs() < 1e-4,
            "exact={exact} vs numeric={numeric}"
        );

        // Degenerate / inverted / non-finite trapezoids and AABBs return 0.0.
        let inverted_x = AreaTrapezoid {
            x0: 50.0,
            x1: 10.0,
            top_y0: 10.0,
            top_y1: 10.0,
            bot_y0: 50.0,
            bot_y1: 50.0,
        };
        assert_eq!(
            inverted_x.overlap_area(Aabb::from_ltrb(0.0, 0.0, 100.0, 100.0)),
            0.0
        );
        let zero_height = AreaTrapezoid {
            x0: 10.0,
            x1: 50.0,
            top_y0: 30.0,
            top_y1: 30.0,
            bot_y0: 30.0,
            bot_y1: 30.0,
        };
        assert_eq!(
            zero_height.overlap_area(Aabb::from_ltrb(0.0, 0.0, 100.0, 100.0)),
            0.0
        );
        let nan_trap = AreaTrapezoid {
            x0: f64::NAN,
            x1: 50.0,
            top_y0: 10.0,
            top_y1: 10.0,
            bot_y0: 50.0,
            bot_y1: 50.0,
        };
        assert_eq!(
            nan_trap.overlap_area(Aabb::from_ltrb(0.0, 0.0, 100.0, 100.0)),
            0.0
        );
        assert_eq!(
            rect_trap.overlap_area(Aabb::from_ltrb(0.0, 0.0, f64::INFINITY, 100.0)),
            0.0
        );
    }
}
