//! Iterative Bruls-Huizing-van Wijk squarified treemap layout, structural interior gutter
//! insetting, and inward `f64 -> Pt` quantization.

use crate::charts::scene::ChartError;
use crate::geometry::{GeometryError, GeometryErrorKind, Pt, Rect};

/// Axis-aligned rectangle in `f64` viewport-local top-left `pt` coordinates.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct RectF64 {
    pub(super) left: f64,
    pub(super) top: f64,
    pub(super) right: f64,
    pub(super) bottom: f64,
}

impl RectF64 {
    pub(super) fn from_rect(rect: Rect) -> Self {
        let left = f64::from(rect.x().get());
        let top = f64::from(rect.y().get());
        Self {
            left,
            top,
            right: left + f64::from(rect.width().get()),
            bottom: top + f64::from(rect.height().get()),
        }
    }

    pub(super) fn width(self) -> f64 {
        (self.right - self.left).max(0.0)
    }

    pub(super) fn height(self) -> f64 {
        (self.bottom - self.top).max(0.0)
    }
}

/// Structural flags indicating which edges of a tiled cell lie on the outer target boundary.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct OuterEdges {
    pub(super) left: bool,
    pub(super) right: bool,
    pub(super) top: bool,
    pub(super) bottom: bool,
}

/// Single positive normalized share entry input to `squarify`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct SquarifyItem {
    pub(super) index: usize,
    pub(super) share: f64,
}

/// Solved un-inset `f64` tile rectangle paired with structural outer-edge boundary flags.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct SquarifyTile {
    pub(super) index: usize,
    pub(super) raw_rect: RectF64,
    pub(super) outer_edges: OuterEdges,
}

/// Closed-form, non-recursive Bruls-Huizing-van Wijk squarified partition of `bounds`.
///
/// Expects already-validated positive normalized shares (`in (0.0, 1.0]`). Uses right-to-left
/// suffix share sums and dimensionless depth/length ratios so neither suffix sums nor aspect
/// calculations can overflow or underflow `f64` across the full finite input range.
pub(super) fn squarify(bounds: RectF64, items: &[SquarifyItem]) -> Vec<SquarifyTile> {
    let n = items.len();
    if n == 0 || bounds.width() <= 0.0 || bounds.height() <= 0.0 {
        return Vec::new();
    }

    let mut suffix_rem = vec![0.0_f64; n];
    let mut suffix_acc = 0.0_f64;
    for idx in (0..n).rev() {
        suffix_acc += items[idx].share;
        suffix_rem[idx] = suffix_acc;
    }

    let mut out = Vec::with_capacity(n);
    let mut rem_left = bounds.left;
    let mut rem_top = bounds.top;
    let rem_right = bounds.right;
    let rem_bottom = bounds.bottom;
    let mut outer_left = true;
    let outer_right = true;
    let mut outer_top = true;
    let outer_bottom = true;

    let mut start = 0_usize;
    while start < n {
        let rem_w = (rem_right - rem_left).max(0.0);
        let rem_h = (rem_bottom - rem_top).max(0.0);
        let w_rem = suffix_rem[start];
        let vertical_strip = rem_w >= rem_h;
        let (s, l) = if vertical_strip {
            (rem_h, rem_w)
        } else {
            (rem_w, rem_h)
        };

        let first_w = items[start].share;
        let mut end = start + 1;
        let mut r_sum = first_w;
        let mut w_min = first_w;
        let mut w_max = first_w;
        let mut cur_worst = strip_worst_aspect(s, l, w_rem, r_sum, w_min, w_max);

        while end < n {
            let next_w = items[end].share;
            let cand_r = r_sum + next_w;
            let cand_min = w_min.min(next_w);
            let cand_max = w_max.max(next_w);
            let cand_worst = strip_worst_aspect(s, l, w_rem, cand_r, cand_min, cand_max);
            if cand_worst.is_finite() && cand_worst <= cur_worst {
                r_sum = cand_r;
                w_min = cand_min;
                w_max = cand_max;
                cur_worst = cand_worst;
                end += 1;
            } else {
                break;
            }
        }

        let is_final_strip = end == n;
        let strip_len = end - start;
        let frac = if w_rem > 0.0 {
            (r_sum / w_rem).clamp(0.0, 1.0)
        } else {
            1.0
        };

        if vertical_strip {
            let strip_right = if is_final_strip {
                rem_right
            } else {
                (rem_left + rem_w * frac).clamp(rem_left, rem_right)
            };
            let mut cursor_y = rem_top;
            let mut cum = 0.0_f64;
            for (k, item) in items[start..end].iter().enumerate() {
                cum += item.share;
                let y1 = if k + 1 == strip_len {
                    rem_bottom
                } else {
                    let t = if r_sum > 0.0 {
                        (cum / r_sum).clamp(0.0, 1.0)
                    } else {
                        1.0
                    };
                    (rem_top + rem_h * t).clamp(cursor_y, rem_bottom)
                };
                out.push(SquarifyTile {
                    index: item.index,
                    raw_rect: RectF64 {
                        left: rem_left,
                        top: cursor_y,
                        right: strip_right,
                        bottom: y1,
                    },
                    outer_edges: OuterEdges {
                        left: outer_left,
                        right: is_final_strip && outer_right,
                        top: k == 0 && outer_top,
                        bottom: k + 1 == strip_len && outer_bottom,
                    },
                });
                cursor_y = y1;
            }
            rem_left = strip_right;
            outer_left = false;
        } else {
            let strip_bottom = if is_final_strip {
                rem_bottom
            } else {
                (rem_top + rem_h * frac).clamp(rem_top, rem_bottom)
            };
            let mut cursor_x = rem_left;
            let mut cum = 0.0_f64;
            for (k, item) in items[start..end].iter().enumerate() {
                cum += item.share;
                let x1 = if k + 1 == strip_len {
                    rem_right
                } else {
                    let t = if r_sum > 0.0 {
                        (cum / r_sum).clamp(0.0, 1.0)
                    } else {
                        1.0
                    };
                    (rem_left + rem_w * t).clamp(cursor_x, rem_right)
                };
                out.push(SquarifyTile {
                    index: item.index,
                    raw_rect: RectF64 {
                        left: cursor_x,
                        top: rem_top,
                        right: x1,
                        bottom: strip_bottom,
                    },
                    outer_edges: OuterEdges {
                        left: k == 0 && outer_left,
                        right: k + 1 == strip_len && outer_right,
                        top: outer_top,
                        bottom: is_final_strip && outer_bottom,
                    },
                });
                cursor_x = x1;
            }
            rem_top = strip_bottom;
            outer_top = false;
        }

        start = end;
    }

    out
}

/// Computes exact worst aspect ratio across a candidate strip without squaring sums.
fn strip_worst_aspect(s: f64, l: f64, w_rem: f64, r_sum: f64, w_min: f64, w_max: f64) -> f64 {
    if s <= 0.0 || l <= 0.0 || w_rem <= 0.0 || r_sum <= 0.0 {
        return f64::INFINITY;
    }
    let d = l * (r_sum / w_rem).clamp(0.0, 1.0);
    if d <= 0.0 {
        return f64::INFINITY;
    }
    let len_min = s * (w_min / r_sum);
    let len_max = s * (w_max / r_sum);
    if len_min <= 0.0 {
        return f64::INFINITY;
    }
    (d / len_min).max(len_max / d)
}

/// Insets shared interior edges by `0.5 * gap` (clamped per side to `0.25 * dim`), leaving outer
/// boundary edges strictly flush with the target rectangle.
pub(super) fn inset_interior_gutters(tile: SquarifyTile, gap: f64) -> RectF64 {
    let raw_w = tile.raw_rect.width();
    let raw_h = tile.raw_rect.height();
    let half_gap = 0.5 * gap.max(0.0);
    let inset_x = half_gap.min(0.25 * raw_w);
    let inset_y = half_gap.min(0.25 * raw_h);
    RectF64 {
        left: if tile.outer_edges.left {
            tile.raw_rect.left
        } else {
            tile.raw_rect.left + inset_x
        },
        top: if tile.outer_edges.top {
            tile.raw_rect.top
        } else {
            tile.raw_rect.top + inset_y
        },
        right: if tile.outer_edges.right {
            tile.raw_rect.right
        } else {
            tile.raw_rect.right - inset_x
        },
        bottom: if tile.outer_edges.bottom {
            tile.raw_rect.bottom
        } else {
            tile.raw_rect.bottom - inset_y
        },
    }
}

/// Quantizes an `f64` rectangle strictly inward to `Pt` (`x0 >= left`, `x0 + w <= x1 <= right`,
/// `y0 >= top`, `y0 + h <= y1 <= bottom`), returning `Ok(None)` when either quantized dimension
/// collapses to `<= 0`.
pub(super) fn quantize_rect_inward(rect: RectF64) -> Result<Option<Rect>, ChartError> {
    let Some((x0, w)) = quantize_span_inward("treemap.x", rect.left, rect.right)? else {
        return Ok(None);
    };
    let Some((y0, h)) = quantize_span_inward("treemap.y", rect.top, rect.bottom)? else {
        return Ok(None);
    };
    Ok(Some(Rect::new(
        Pt::new("treemap.x", x0)?,
        Pt::new("treemap.y", y0)?,
        Pt::non_negative("treemap.width", w)?,
        Pt::non_negative("treemap.height", h)?,
    )?))
}

pub(super) fn quantize_span_inward(
    field: &'static str,
    lo: f64,
    hi: f64,
) -> Result<Option<(f32, f32)>, ChartError> {
    let max_f32 = f64::from(f32::MAX);
    if !lo.is_finite() || lo.abs() > max_f32 {
        return Err(ChartError::Geometry(GeometryError {
            field,
            value: lo as f32,
            kind: GeometryErrorKind::NonFinite,
        }));
    }
    if !hi.is_finite() || hi.abs() > max_f32 {
        return Err(ChartError::Geometry(GeometryError {
            field,
            value: hi as f32,
            kind: GeometryErrorKind::NonFinite,
        }));
    }
    if hi <= lo {
        return Ok(None);
    }

    let x0 = f64_to_f32_ceil(lo);
    let x1 = f64_to_f32_floor(hi);
    if !x0.is_finite() || !x1.is_finite() {
        return Err(ChartError::Geometry(GeometryError {
            field,
            value: f32::INFINITY,
            kind: GeometryErrorKind::NonFinite,
        }));
    }
    if x1 <= x0 {
        return Ok(None);
    }

    let mut span = x1 - x0;
    while span > 0.0 && f64::from(x0) + f64::from(span) > f64::from(x1) {
        span = span.next_down();
    }
    if span <= 0.0 || !span.is_finite() {
        return Ok(None);
    }
    let x0 = if x0 == 0.0 { 0.0 } else { x0 };
    Ok(Some((x0, span)))
}

fn f64_to_f32_ceil(v: f64) -> f32 {
    let mut x = v as f32;
    if f64::from(x) < v {
        x = x.next_up();
    }
    if x == 0.0 { 0.0 } else { x }
}

fn f64_to_f32_floor(v: f64) -> f32 {
    let mut x = v as f32;
    if f64::from(x) > v {
        x = x.next_down();
    }
    if x == 0.0 { 0.0 } else { x }
}
