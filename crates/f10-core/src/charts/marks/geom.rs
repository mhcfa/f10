//! 2D AABB and segment intersection primitives used by chart mark placement and collisions.

use crate::charts::scene::{ChartError, ChartViewport, pt_from_f64, pt_non_neg_from_f64};
use crate::geometry::Rect;

const COLLINEAR_EPS: f64 = 1e-9;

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

/// Series geometry obstacles supplied by Cartesian presets to label and callout placement.
#[derive(Debug, Clone, Default)]
pub(crate) struct SeriesObstacles {
    pub rects: Vec<Aabb>,
    pub segments: Vec<Segment2D>,
}

/// Liang–Barsky parametric segment-AABB intersection returning `Some((t0, t1))` in `[0, 1]`.
fn liang_barsky_clip(seg: Segment2D, rect: Aabb) -> Option<(f64, f64)> {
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
