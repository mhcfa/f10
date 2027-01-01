//! `callout` overlay mark rendering (3-tier x 8-direction obstacle-avoiding cards, cross-axis
//! cardinal clamping, 3-stage bar-label routing, and untrimmed leader/anchor collision checks).

use std::cmp::Ordering;
use std::f64::consts::{FRAC_1_SQRT_2, SQRT_2};

use crate::charts::bars::{bar_label_gap_pt, max_stem_dot_outer_radius_pt};
use crate::charts::cartesian::CartesianPlotContext;
use crate::charts::marks::bar_label::{
    BarLabelHost, BarLabelOutwardSide, PrimaryLabelPlacementState, PrimaryLabelTable,
    RelocatedLabel, RelocationEnv, try_relocate_bar_label_crown,
};
use crate::charts::marks::common::{
    CanvasMarkEnv, HardObstacleRanges, MARK_LABEL_EDGE_INSET_PT, MarkRenderEnv, PlotCanvas,
    mark_label_gap_pt, resolve_mark_anchor,
};
use crate::charts::marks::geom::{
    Aabb, Segment2D, SeriesObstacles, segment_interior_overlap_length, segment_intersects_aabb,
    segments_intersect,
};
use crate::charts::marks::point_marker::{
    POINT_MARKER_HALO_STROKE_PT, POINT_MARKER_RADIUS_COMPACT_PT, POINT_MARKER_RADIUS_REGULAR_PT,
};
use crate::charts::marks::scoring::{
    compute_hard_overlap_area, compute_series_area_overlap, compute_series_hard_overlap_score,
};
use crate::charts::marks::{CalloutMark, OverlayMarksOutcome, resolve_callout_color};
use crate::charts::scene::{
    ChartError, ChartPrimitive, ChartStroke, ChartTextAnchor, ChartTextBaseline,
    ChartTextRenderStyle, MAX_MARKER_OPTICAL_SCALE, MeasuredMultilineText, PathCommand,
    layout_multiline_text, measure_multiline_text, point_from_f64, pt_non_neg_from_f64,
    quote_collision_text,
};
use crate::charts::tag::{ChartGeometryAnchor, ChartPart, ChartTag, ChartTarget};
use crate::charts::theme::ResolvedChartViewport;
use crate::geometry::{Point, Pt, Rect, normalize_f64_zero};
use crate::spec::{CalloutLeaderStyle, CalloutPointer, CalloutStyle, Rgba, StrokeStyle};
use crate::text::TextMeasureStyle;

const CALLOUT_TIERS_REGULAR_PT: [f64; 3] = [14.0, 28.0, 44.0];
const CALLOUT_TIERS_COMPACT_PT: [f64; 3] = [10.0, 20.0, 32.0];
const CALLOUT_DOT_RADIUS_REGULAR_PT: f64 = 2.5;
const CALLOUT_DOT_RADIUS_COMPACT_PT: f64 = 2.0;
const CALLOUT_ANCHOR_CLEARANCE_REGULAR_PT: f64 = 6.3;
const CALLOUT_ANCHOR_CLEARANCE_COMPACT_PT: f64 = 5.2;

const CALLOUT_LEADER_STROKE_PT: f64 = 0.75;
const CALLOUT_HALO_STROKE_PT: f64 = 0.75;
const CALLOUT_CARD_STROKE_PT: f64 = 0.75;
const CALLOUT_CARD_RADIUS_PT: f64 = 2.0;
const CALLOUT_CARD_PAD_X_REGULAR_PT: f64 = 6.0;
const CALLOUT_CARD_PAD_X_COMPACT_PT: f64 = 4.5;
const CALLOUT_CARD_PAD_Y_REGULAR_PT: f64 = 3.5;
const CALLOUT_CARD_PAD_Y_COMPACT_PT: f64 = 2.5;
const CALLOUT_PLAIN_LEADER_GAP_REGULAR_PT: f64 = 2.5;
const CALLOUT_PLAIN_LEADER_GAP_COMPACT_PT: f64 = 2.0;
const CALLOUT_ANCHOR_POINTER_LEN_REGULAR_PT: f64 = 5.0;
const CALLOUT_ANCHOR_POINTER_LEN_COMPACT_PT: f64 = 4.0;
const CALLOUT_ANCHOR_POINTER_HALF_W_REGULAR_PT: f64 = 2.75;
const CALLOUT_ANCHOR_POINTER_HALF_W_COMPACT_PT: f64 = 2.2;
const CALLOUT_LABEL_POINTER_H_REGULAR_PT: f64 = 3.5;
const CALLOUT_LABEL_POINTER_H_COMPACT_PT: f64 = 2.75;
const CALLOUT_LABEL_POINTER_HALF_W_REGULAR_PT: f64 = 2.5;
const CALLOUT_LABEL_POINTER_HALF_W_COMPACT_PT: f64 = 2.0;
const CALLOUT_LABEL_POINTER_GAP_REGULAR_PT: f64 = 2.0;
const CALLOUT_LABEL_POINTER_GAP_COMPACT_PT: f64 = 1.5;
const CURVED_LEADER_BOW_RATIO: f64 = 0.22;
const CURVED_LEADER_ARC_RATIO: f64 = 1.031_388_936_493_221;
const CURVED_LEADER_T_START_MAX: f64 = 0.45;
const LEADER_DIST_EPS_PT: f64 = 1e-6;
const LEADER_T_EPS: f64 = 1e-4;
const CALLOUT_TEXT_WEIGHT: u16 = 500;

const CLAMP_SHIFT_EPS_PT: f64 = 1e-6;
const HOST_NEAR_MIN_PT: f64 = -0.5;
const HOST_NEAR_EXTRA_PT: f64 = 4.5;
const HOST_ENDPOINT_TOL_PT: f64 = 0.5;

const _: () = {
    let reg_diag = (POINT_MARKER_RADIUS_REGULAR_PT * MAX_MARKER_OPTICAL_SCALE
        + 0.5 * POINT_MARKER_HALO_STROKE_PT)
        * SQRT_2
        + 0.05;
    let cmp_diag = (POINT_MARKER_RADIUS_COMPACT_PT * MAX_MARKER_OPTICAL_SCALE
        + 0.5 * POINT_MARKER_HALO_STROKE_PT)
        * SQRT_2
        + 0.05;
    let stem_dot_outer_reg = max_stem_dot_outer_radius_pt(false);
    let stem_dot_outer_cmp = max_stem_dot_outer_radius_pt(true);
    let stem_dot_diag_reg = stem_dot_outer_reg * SQRT_2 + 0.05;
    let stem_dot_diag_cmp = stem_dot_outer_cmp * SQRT_2 + 0.05;
    assert!(CALLOUT_ANCHOR_CLEARANCE_REGULAR_PT >= reg_diag);
    assert!(CALLOUT_ANCHOR_CLEARANCE_REGULAR_PT >= stem_dot_diag_reg);
    assert!(CALLOUT_ANCHOR_CLEARANCE_REGULAR_PT < CALLOUT_TIERS_REGULAR_PT[0]);
    assert!(CALLOUT_ANCHOR_CLEARANCE_COMPACT_PT >= cmp_diag);
    assert!(CALLOUT_ANCHOR_CLEARANCE_COMPACT_PT >= stem_dot_diag_cmp);
    assert!(CALLOUT_ANCHOR_CLEARANCE_COMPACT_PT < CALLOUT_TIERS_COMPACT_PT[0]);
    assert!(HOST_NEAR_EXTRA_PT >= stem_dot_outer_reg + 0.05);
    assert!(HOST_NEAR_EXTRA_PT >= stem_dot_outer_cmp + 0.05);
};

/// Outer radius of the haloed callout anchor dot (`dot_radius + 0.5 * halo_stroke`: `2.875pt`
/// regular / `2.375pt` compact), shared across `callout.rs` and `xy/bubble.rs`.
pub(crate) const fn callout_dot_outer_radius_pt(is_compact: bool) -> f64 {
    let dot_radius = if is_compact {
        CALLOUT_DOT_RADIUS_COMPACT_PT
    } else {
        CALLOUT_DOT_RADIUS_REGULAR_PT
    };
    dot_radius + 0.5 * CALLOUT_HALO_STROKE_PT
}

/// Returns `true` iff `(style, pointer)` draws an anchor-side visual (haloed dot or anchor
/// pointer triangle), so fixed-obstacle collectors skip anchor-dot reservation only for dotless
/// plain callouts (`Plain` + `None | Label`).
pub(crate) const fn callout_has_anchor_visual(
    style: CalloutStyle,
    pointer: CalloutPointer,
) -> bool {
    match (style, pointer) {
        (CalloutStyle::Plain, CalloutPointer::None | CalloutPointer::Label) => false,
        (
            CalloutStyle::Card,
            CalloutPointer::None | CalloutPointer::Anchor | CalloutPointer::Label,
        )
        | (CalloutStyle::Plain, CalloutPointer::Anchor) => true,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CalloutDirection {
    N,
    NE,
    NW,
    E,
    W,
    SE,
    SW,
    S,
}

fn clamp_within_span(start: f64, size: f64, lo: f64, hi: f64) -> Option<f64> {
    let max_start = hi - size;
    (lo <= max_start).then(|| start.clamp(lo, max_start))
}

fn clamp_card_axis(start: f64, size: f64, vp_min: f64, vp_max: f64) -> f64 {
    if let Some(clamped) = clamp_within_span(
        start,
        size,
        vp_min + MARK_LABEL_EDGE_INSET_PT,
        vp_max - MARK_LABEL_EDGE_INSET_PT,
    ) {
        return clamped;
    }
    if let Some(clamped) = clamp_within_span(start, size, vp_min, vp_max) {
        return clamped;
    }
    0.5 * (vp_min + vp_max) - 0.5 * size
}

impl CalloutDirection {
    const ALL: [Self; 8] = [
        Self::N,
        Self::NE,
        Self::NW,
        Self::E,
        Self::W,
        Self::SE,
        Self::SW,
        Self::S,
    ];

    fn place_box(self, ax: f64, ay: f64, dist: f64, w: f64, h: f64) -> Aabb {
        let diag = dist * FRAC_1_SQRT_2;
        let (left, top) = match self {
            Self::N => (ax - 0.5 * w, ay - dist - h),
            Self::NE => (ax + diag, ay - diag - h),
            Self::NW => (ax - diag - w, ay - diag - h),
            Self::E => (ax + dist, ay - 0.5 * h),
            Self::W => (ax - dist - w, ay - 0.5 * h),
            Self::SE => (ax + diag, ay + diag),
            Self::SW => (ax - diag - w, ay + diag),
            Self::S => (ax - 0.5 * w, ay + dist),
        };
        Aabb::from_ltrb(left, top, left + w, top + h)
    }

    fn plot_clamped_box(self, raw: Aabb, plot_aabb: Aabb) -> Option<Aabb> {
        match self {
            Self::N | Self::S => {
                let w = raw.right - raw.left;
                let clamped_left = clamp_within_span(raw.left, w, plot_aabb.left, plot_aabb.right)?;
                ((clamped_left - raw.left).abs() > CLAMP_SHIFT_EPS_PT)
                    .then(|| Aabb::from_ltrb(clamped_left, raw.top, clamped_left + w, raw.bottom))
            }
            Self::E | Self::W => {
                let h = raw.bottom - raw.top;
                let clamped_top = clamp_within_span(raw.top, h, plot_aabb.top, plot_aabb.bottom)?;
                ((clamped_top - raw.top).abs() > CLAMP_SHIFT_EPS_PT)
                    .then(|| Aabb::from_ltrb(raw.left, clamped_top, raw.right, clamped_top + h))
            }
            Self::NE | Self::NW | Self::SE | Self::SW => None,
        }
    }

    fn viewport_clamped_box(self, raw: Aabb, viewport_aabb: Aabb) -> Option<Aabb> {
        match self {
            Self::N | Self::S => {
                let w = raw.right - raw.left;
                let clamped_left =
                    clamp_card_axis(raw.left, w, viewport_aabb.left, viewport_aabb.right);
                ((clamped_left - raw.left).abs() > CLAMP_SHIFT_EPS_PT)
                    .then(|| Aabb::from_ltrb(clamped_left, raw.top, clamped_left + w, raw.bottom))
            }
            Self::E | Self::W => {
                let h = raw.bottom - raw.top;
                let clamped_top =
                    clamp_card_axis(raw.top, h, viewport_aabb.top, viewport_aabb.bottom);
                ((clamped_top - raw.top).abs() > CLAMP_SHIFT_EPS_PT)
                    .then(|| Aabb::from_ltrb(raw.left, clamped_top, raw.right, clamped_top + h))
            }
            Self::NE | Self::NW | Self::SE | Self::SW => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum CardinalClamp {
    Unclamped,
    Clamped,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CalloutAnchorVisual {
    Dot,
    PointerTriangle,
    None,
}

const fn stage0_anchor_visual(style: CalloutStyle, pointer: CalloutPointer) -> CalloutAnchorVisual {
    match (style, pointer) {
        (CalloutStyle::Card, CalloutPointer::None | CalloutPointer::Label) => {
            CalloutAnchorVisual::Dot
        }
        (CalloutStyle::Card | CalloutStyle::Plain, CalloutPointer::Anchor) => {
            CalloutAnchorVisual::PointerTriangle
        }
        (CalloutStyle::Plain, CalloutPointer::None | CalloutPointer::Label) => {
            CalloutAnchorVisual::None
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct CalloutLeaderGeom {
    chords: [Segment2D; 8],
    len: usize,
}

impl CalloutLeaderGeom {
    const fn straight(seg: Segment2D) -> Self {
        Self {
            chords: [seg; 8],
            len: 1,
        }
    }

    const fn curved(chords: [Segment2D; 8]) -> Self {
        Self { chords, len: 8 }
    }

    fn segments(&self) -> &[Segment2D] {
        self.chords.get(..self.len).unwrap_or(&[])
    }

    fn intersects_aabb(&self, aabb: Aabb) -> bool {
        self.segments()
            .iter()
            .any(|&seg| segment_intersects_aabb(seg, aabb))
    }

    fn overlaps_rect_interior(&self, rect: Aabb) -> bool {
        self.segments()
            .iter()
            .any(|&seg| segment_interior_overlap_length(seg, rect) > 0.0)
    }

    fn intersects_segment(&self, other: Segment2D) -> bool {
        self.segments()
            .iter()
            .any(|&seg| segments_intersect(seg, other))
    }

    fn intersects_leader(&self, other: &Self) -> bool {
        self.segments()
            .iter()
            .any(|&a| other.segments().iter().any(|&b| segments_intersect(a, b)))
    }
}

#[derive(Debug, Clone, Copy)]
enum EmittedLeaderStroke {
    Straight {
        start: (f64, f64),
        end: (f64, f64),
    },
    Curved {
        s0: (f64, f64),
        c1: (f64, f64),
        c2: (f64, f64),
        s2: (f64, f64),
    },
}

#[derive(Debug, Clone, Copy)]
struct AnchorTriangleGeom {
    vertices: [(f64, f64); 3],
    aabb: Aabb,
}

#[derive(Debug, Clone, Copy)]
struct ComputedLeader {
    stroke: Option<EmittedLeaderStroke>,
    hard_geom: Option<CalloutLeaderGeom>,
    series_geom: Option<CalloutLeaderGeom>,
    anchor_triangle: Option<AnchorTriangleGeom>,
}

struct CalloutMetrics {
    tiers: [f64; 3],
    dot_radius: f64,
    trim_start: f64,
    pad_x: f64,
    pad_y: f64,
    plain_leader_gap: f64,
    anchor_ptr_len: f64,
    anchor_ptr_half_w: f64,
    label_ptr_h: f64,
    label_ptr_half_w: f64,
    label_ptr_gap: f64,
}

impl CalloutMetrics {
    const fn for_viewport(resolved_vp: ResolvedChartViewport) -> Self {
        if resolved_vp.is_compact {
            Self {
                tiers: CALLOUT_TIERS_COMPACT_PT,
                dot_radius: CALLOUT_DOT_RADIUS_COMPACT_PT,
                trim_start: CALLOUT_ANCHOR_CLEARANCE_COMPACT_PT,
                pad_x: CALLOUT_CARD_PAD_X_COMPACT_PT,
                pad_y: CALLOUT_CARD_PAD_Y_COMPACT_PT,
                plain_leader_gap: CALLOUT_PLAIN_LEADER_GAP_COMPACT_PT,
                anchor_ptr_len: CALLOUT_ANCHOR_POINTER_LEN_COMPACT_PT,
                anchor_ptr_half_w: CALLOUT_ANCHOR_POINTER_HALF_W_COMPACT_PT,
                label_ptr_h: CALLOUT_LABEL_POINTER_H_COMPACT_PT,
                label_ptr_half_w: CALLOUT_LABEL_POINTER_HALF_W_COMPACT_PT,
                label_ptr_gap: CALLOUT_LABEL_POINTER_GAP_COMPACT_PT,
            }
        } else {
            Self {
                tiers: CALLOUT_TIERS_REGULAR_PT,
                dot_radius: CALLOUT_DOT_RADIUS_REGULAR_PT,
                trim_start: CALLOUT_ANCHOR_CLEARANCE_REGULAR_PT,
                pad_x: CALLOUT_CARD_PAD_X_REGULAR_PT,
                pad_y: CALLOUT_CARD_PAD_Y_REGULAR_PT,
                plain_leader_gap: CALLOUT_PLAIN_LEADER_GAP_REGULAR_PT,
                anchor_ptr_len: CALLOUT_ANCHOR_POINTER_LEN_REGULAR_PT,
                anchor_ptr_half_w: CALLOUT_ANCHOR_POINTER_HALF_W_REGULAR_PT,
                label_ptr_h: CALLOUT_LABEL_POINTER_H_REGULAR_PT,
                label_ptr_half_w: CALLOUT_LABEL_POINTER_HALF_W_REGULAR_PT,
                label_ptr_gap: CALLOUT_LABEL_POINTER_GAP_REGULAR_PT,
            }
        }
    }
}

fn quad_eval(p0: (f64, f64), q: (f64, f64), p2: (f64, f64), t: f64) -> (f64, f64) {
    let mt = 1.0 - t;
    (
        mt * mt * p0.0 + 2.0 * mt * t * q.0 + t * t * p2.0,
        mt * mt * p0.1 + 2.0 * mt * t * q.1 + t * t * p2.1,
    )
}

fn sample_quad_chords(
    p0: (f64, f64),
    q: (f64, f64),
    p2: (f64, f64),
    t_lo: f64,
    t_hi: f64,
) -> [Segment2D; 8] {
    let mut prev = quad_eval(p0, q, p2, t_lo);
    let mut chords = [Segment2D {
        x1: 0.0,
        y1: 0.0,
        x2: 0.0,
        y2: 0.0,
    }; 8];
    let dt = (t_hi - t_lo) / 8.0;
    for (idx, slot) in chords.iter_mut().enumerate() {
        let t = t_lo + ((idx + 1) as f64) * dt;
        let cur = quad_eval(p0, q, p2, t);
        *slot = Segment2D {
            x1: prev.0,
            y1: prev.1,
            x2: cur.0,
            y2: cur.1,
        };
        prev = cur;
    }
    chords
}

fn build_anchor_triangle(
    tip: (f64, f64),
    base_center: (f64, f64),
    half_w: f64,
) -> Option<AnchorTriangleGeom> {
    let vx = base_center.0 - tip.0;
    let vy = base_center.1 - tip.1;
    let len = vx.hypot(vy);
    if len <= 1e-9 {
        return None;
    }
    let ux = vx / len;
    let uy = vy / len;
    let px = -uy * half_w;
    let py = ux * half_w;
    let v1 = (base_center.0 + px, base_center.1 + py);
    let v2 = (base_center.0 - px, base_center.1 - py);
    let aabb = Aabb::from_ltrb(
        tip.0.min(v1.0).min(v2.0),
        tip.1.min(v1.1).min(v2.1),
        tip.0.max(v1.0).max(v2.0),
        tip.1.max(v1.1).max(v2.1),
    );
    Some(AnchorTriangleGeom {
        vertices: [tip, v1, v2],
        aabb,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LabelPointerSide {
    Bottom,
    Top,
    Left,
    Right,
}

impl LabelPointerSide {
    const fn for_direction(dir: CalloutDirection) -> Self {
        match dir {
            CalloutDirection::N | CalloutDirection::NE | CalloutDirection::NW => Self::Bottom,
            CalloutDirection::S | CalloutDirection::SE | CalloutDirection::SW => Self::Top,
            CalloutDirection::E => Self::Left,
            CalloutDirection::W => Self::Right,
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct LabelPointerGeom {
    content_box: Aabb,
    vertices: [(f64, f64); 3],
    tip: (f64, f64),
}

fn candidate_box_size(
    content_w: f64,
    content_h: f64,
    pointer: CalloutPointer,
    dir: CalloutDirection,
    metrics: &CalloutMetrics,
) -> (f64, f64) {
    match pointer {
        CalloutPointer::Label => {
            let strip = metrics.label_ptr_gap + metrics.label_ptr_h;
            let min_span = 2.0 * metrics.label_ptr_half_w;
            match LabelPointerSide::for_direction(dir) {
                LabelPointerSide::Bottom | LabelPointerSide::Top => {
                    (content_w.max(min_span), content_h + strip)
                }
                LabelPointerSide::Left | LabelPointerSide::Right => {
                    (content_w + strip, content_h.max(min_span))
                }
            }
        }
        CalloutPointer::None | CalloutPointer::Anchor => (content_w, content_h),
    }
}

fn clamp_pointer_center(target: f64, edge_min: f64, edge_max: f64, half_w: f64) -> f64 {
    let lo = edge_min + half_w;
    let hi = edge_max - half_w;
    if lo <= hi {
        target.clamp(lo, hi)
    } else {
        0.5 * (edge_min + edge_max)
    }
}

fn compute_label_pointer_geom(
    eff: Aabb,
    side: LabelPointerSide,
    ax: f64,
    ay: f64,
    content_w: f64,
    content_h: f64,
    metrics: &CalloutMetrics,
) -> LabelPointerGeom {
    let hw = metrics.label_ptr_half_w;
    let h = metrics.label_ptr_h;
    match side {
        LabelPointerSide::Bottom => {
            let c_left = (0.5 * (eff.left + eff.right) - 0.5 * content_w)
                .clamp(eff.left, (eff.right - content_w).max(eff.left));
            let content_box = Aabb::from_ltrb(
                c_left,
                eff.top,
                (c_left + content_w).min(eff.right),
                (eff.top + content_h).min(eff.bottom),
            );
            let cx = clamp_pointer_center(ax, eff.left, eff.right, hw);
            let x_lo = (cx - hw).clamp(eff.left, eff.right);
            let x_hi = (cx + hw).clamp(eff.left, eff.right);
            let base_y = (eff.bottom - h).max(eff.top);
            let tip = (cx, eff.bottom);
            LabelPointerGeom {
                content_box,
                vertices: [(x_lo, base_y), (x_hi, base_y), tip],
                tip,
            }
        }
        LabelPointerSide::Top => {
            let c_left = (0.5 * (eff.left + eff.right) - 0.5 * content_w)
                .clamp(eff.left, (eff.right - content_w).max(eff.left));
            let content_box = Aabb::from_ltrb(
                c_left,
                (eff.bottom - content_h).max(eff.top),
                (c_left + content_w).min(eff.right),
                eff.bottom,
            );
            let cx = clamp_pointer_center(ax, eff.left, eff.right, hw);
            let x_lo = (cx - hw).clamp(eff.left, eff.right);
            let x_hi = (cx + hw).clamp(eff.left, eff.right);
            let base_y = (eff.top + h).min(eff.bottom);
            let tip = (cx, eff.top);
            LabelPointerGeom {
                content_box,
                vertices: [(x_hi, base_y), (x_lo, base_y), tip],
                tip,
            }
        }
        LabelPointerSide::Left => {
            let c_top = (0.5 * (eff.top + eff.bottom) - 0.5 * content_h)
                .clamp(eff.top, (eff.bottom - content_h).max(eff.top));
            let content_box = Aabb::from_ltrb(
                (eff.right - content_w).max(eff.left),
                c_top,
                eff.right,
                (c_top + content_h).min(eff.bottom),
            );
            let cy = clamp_pointer_center(ay, eff.top, eff.bottom, hw);
            let y_lo = (cy - hw).clamp(eff.top, eff.bottom);
            let y_hi = (cy + hw).clamp(eff.top, eff.bottom);
            let base_x = (eff.left + h).min(eff.right);
            let tip = (eff.left, cy);
            LabelPointerGeom {
                content_box,
                vertices: [(base_x, y_lo), (base_x, y_hi), tip],
                tip,
            }
        }
        LabelPointerSide::Right => {
            let c_top = (0.5 * (eff.top + eff.bottom) - 0.5 * content_h)
                .clamp(eff.top, (eff.bottom - content_h).max(eff.top));
            let content_box = Aabb::from_ltrb(
                eff.left,
                c_top,
                (eff.left + content_w).min(eff.right),
                (c_top + content_h).min(eff.bottom),
            );
            let cy = clamp_pointer_center(ay, eff.top, eff.bottom, hw);
            let y_lo = (cy - hw).clamp(eff.top, eff.bottom);
            let y_hi = (cy + hw).clamp(eff.top, eff.bottom);
            let base_x = (eff.right - h).max(eff.left);
            let tip = (eff.right, cy);
            LabelPointerGeom {
                content_box,
                vertices: [(base_x, y_hi), (base_x, y_lo), tip],
                tip,
            }
        }
    }
}

struct LeaderGeomParams<'a> {
    ax: f64,
    ay: f64,
    bx: f64,
    by: f64,
    style: CalloutStyle,
    leader_style: CalloutLeaderStyle,
    pointer: CalloutPointer,
    anchor_visual: CalloutAnchorVisual,
    series_trim_start: f64,
    plot_aabb: Aabb,
    metrics: &'a CalloutMetrics,
}

fn compute_leader_geometry(params: LeaderGeomParams<'_>) -> ComputedLeader {
    let dx = params.bx - params.ax;
    let dy = params.by - params.ay;
    let dist = dx.hypot(dy);
    if dist <= LEADER_DIST_EPS_PT {
        return ComputedLeader {
            stroke: None,
            hard_geom: None,
            series_geom: None,
            anchor_triangle: None,
        };
    }

    let start_trim = match params.anchor_visual {
        CalloutAnchorVisual::PointerTriangle => params.metrics.anchor_ptr_len,
        CalloutAnchorVisual::Dot | CalloutAnchorVisual::None => 0.0,
    };
    let end_trim = match (params.style, params.pointer) {
        (CalloutStyle::Plain, CalloutPointer::None | CalloutPointer::Anchor) => {
            params.metrics.plain_leader_gap
        }
        (
            CalloutStyle::Card,
            CalloutPointer::None | CalloutPointer::Anchor | CalloutPointer::Label,
        )
        | (CalloutStyle::Plain, CalloutPointer::Label) => 0.0,
    };
    let p0 = (params.ax, params.ay);
    let p2 = (params.bx, params.by);

    match params.leader_style {
        CalloutLeaderStyle::Straight => {
            let arc_len = dist;
            let t_start = (start_trim / arc_len).min(CURVED_LEADER_T_START_MAX);
            let t_end = 1.0 - end_trim / arc_len;
            let inv = 1.0 / dist;
            if t_end <= t_start + LEADER_T_EPS {
                let anchor_triangle = match params.anchor_visual {
                    CalloutAnchorVisual::PointerTriangle => {
                        let tri_len = params.metrics.anchor_ptr_len.min(dist);
                        let base_center = (p0.0 + dx * inv * tri_len, p0.1 + dy * inv * tri_len);
                        build_anchor_triangle(p0, base_center, params.metrics.anchor_ptr_half_w)
                    }
                    CalloutAnchorVisual::Dot | CalloutAnchorVisual::None => None,
                };
                return ComputedLeader {
                    stroke: None,
                    hard_geom: None,
                    series_geom: None,
                    anchor_triangle,
                };
            }
            let s0 = if t_start > 0.0 {
                (p0.0 + dx * t_start, p0.1 + dy * t_start)
            } else {
                p0
            };
            let s2 = if end_trim > 0.0 {
                (p0.0 + dx * t_end, p0.1 + dy * t_end)
            } else {
                p2
            };
            let anchor_triangle = match params.anchor_visual {
                CalloutAnchorVisual::PointerTriangle => {
                    build_anchor_triangle(p0, s0, params.metrics.anchor_ptr_half_w)
                }
                CalloutAnchorVisual::Dot | CalloutAnchorVisual::None => None,
            };
            let hard_geom = Some(CalloutLeaderGeom::straight(Segment2D {
                x1: p0.0,
                y1: p0.1,
                x2: s2.0,
                y2: s2.1,
            }));
            let t_series_start = (params.series_trim_start / arc_len).min(1.0);
            let series_geom = if t_end > t_series_start {
                let ss = if params.series_trim_start > 0.0 {
                    (
                        p0.0 + dx * inv * params.series_trim_start,
                        p0.1 + dy * inv * params.series_trim_start,
                    )
                } else {
                    p0
                };
                Some(CalloutLeaderGeom::straight(Segment2D {
                    x1: ss.0,
                    y1: ss.1,
                    x2: s2.0,
                    y2: s2.1,
                }))
            } else {
                None
            };
            ComputedLeader {
                stroke: Some(EmittedLeaderStroke::Straight { start: s0, end: s2 }),
                hard_geom,
                series_geom,
                anchor_triangle,
            }
        }
        CalloutLeaderStyle::Curved => {
            let mid = (0.5 * (p0.0 + p2.0), 0.5 * (p0.1 + p2.1));
            let normal = if dx.abs() > LEADER_DIST_EPS_PT {
                let inv = 1.0 / dist;
                let ux = dx * inv;
                let uy = dy * inv;
                if ux > 0.0 { (uy, -ux) } else { (-uy, ux) }
            } else {
                let plot_cx = 0.5 * (params.plot_aabb.left + params.plot_aabb.right);
                if params.ax < plot_cx {
                    (1.0, 0.0)
                } else {
                    (-1.0, 0.0)
                }
            };
            let q = (
                mid.0 + CURVED_LEADER_BOW_RATIO * dist * normal.0,
                mid.1 + CURVED_LEADER_BOW_RATIO * dist * normal.1,
            );
            let arc_len = dist * CURVED_LEADER_ARC_RATIO;
            let t_start = (start_trim / arc_len).min(CURVED_LEADER_T_START_MAX);
            let t_end = 1.0 - end_trim / arc_len;
            if t_end <= t_start + LEADER_T_EPS {
                let anchor_triangle = match params.anchor_visual {
                    CalloutAnchorVisual::PointerTriangle => {
                        let qx = q.0 - p0.0;
                        let qy = q.1 - p0.1;
                        let qlen = qx.hypot(qy);
                        let (ux, uy) = if qlen > 1e-9 {
                            (qx / qlen, qy / qlen)
                        } else {
                            (dx / dist, dy / dist)
                        };
                        let tri_len = params.metrics.anchor_ptr_len.min(dist);
                        let base_center = (p0.0 + ux * tri_len, p0.1 + uy * tri_len);
                        build_anchor_triangle(p0, base_center, params.metrics.anchor_ptr_half_w)
                    }
                    CalloutAnchorVisual::Dot | CalloutAnchorVisual::None => None,
                };
                return ComputedLeader {
                    stroke: None,
                    hard_geom: None,
                    series_geom: None,
                    anchor_triangle,
                };
            }
            let s0 = quad_eval(p0, q, p2, t_start);
            let s2 = quad_eval(p0, q, p2, t_end);
            let q_a = (
                (1.0 - t_end) * p0.0 + t_end * q.0,
                (1.0 - t_end) * p0.1 + t_end * q.1,
            );
            let q_b = (
                (1.0 - t_end) * q.0 + t_end * p2.0,
                (1.0 - t_end) * q.1 + t_end * p2.1,
            );
            let sq = (
                (1.0 - t_start) * q_a.0 + t_start * q_b.0,
                (1.0 - t_start) * q_a.1 + t_start * q_b.1,
            );
            let c1 = (
                s0.0 + (2.0 / 3.0) * (sq.0 - s0.0),
                s0.1 + (2.0 / 3.0) * (sq.1 - s0.1),
            );
            let c2 = (
                s2.0 + (2.0 / 3.0) * (sq.0 - s2.0),
                s2.1 + (2.0 / 3.0) * (sq.1 - s2.1),
            );
            let anchor_triangle = match params.anchor_visual {
                CalloutAnchorVisual::PointerTriangle => {
                    build_anchor_triangle(p0, s0, params.metrics.anchor_ptr_half_w)
                }
                CalloutAnchorVisual::Dot | CalloutAnchorVisual::None => None,
            };
            let hard_geom = Some(CalloutLeaderGeom::curved(sample_quad_chords(
                p0, q, p2, 0.0, t_end,
            )));
            let t_series_start = (params.series_trim_start / arc_len).min(1.0);
            let series_geom = (t_end > t_series_start).then(|| {
                CalloutLeaderGeom::curved(sample_quad_chords(p0, q, p2, t_series_start, t_end))
            });
            ComputedLeader {
                stroke: Some(EmittedLeaderStroke::Curved { s0, c1, c2, s2 }),
                hard_geom,
                series_geom,
                anchor_triangle,
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct LeaderCrossings {
    hard: usize,
    series: usize,
}

#[derive(Debug, Clone, Copy)]
struct CalloutScore {
    viewport_overflow_area: f64,
    card_hard_overlap_area: f64,
    anchor_dot_hard_hits: usize,
    leader_hard_crossings: usize,
    card_series_overlap_score: f64,
    card_area_overlap_area: f64,
    leader_series_crossings: usize,
    plot_outside_area: f64,
    tier_idx: usize,
    dir_idx: usize,
    clamp: CardinalClamp,
}

impl CalloutScore {
    fn cmp_lex(&self, other: &Self) -> Ordering {
        normalize_f64_zero(self.viewport_overflow_area)
            .total_cmp(&normalize_f64_zero(other.viewport_overflow_area))
            .then_with(|| {
                normalize_f64_zero(self.card_hard_overlap_area)
                    .total_cmp(&normalize_f64_zero(other.card_hard_overlap_area))
            })
            .then_with(|| self.anchor_dot_hard_hits.cmp(&other.anchor_dot_hard_hits))
            .then_with(|| self.leader_hard_crossings.cmp(&other.leader_hard_crossings))
            .then_with(|| {
                normalize_f64_zero(self.card_series_overlap_score)
                    .total_cmp(&normalize_f64_zero(other.card_series_overlap_score))
            })
            .then_with(|| {
                normalize_f64_zero(self.card_area_overlap_area)
                    .total_cmp(&normalize_f64_zero(other.card_area_overlap_area))
            })
            .then_with(|| {
                self.leader_series_crossings
                    .cmp(&other.leader_series_crossings)
            })
            .then_with(|| {
                normalize_f64_zero(self.plot_outside_area)
                    .total_cmp(&normalize_f64_zero(other.plot_outside_area))
            })
            .then_with(|| self.tier_idx.cmp(&other.tier_idx))
            .then_with(|| self.dir_idx.cmp(&other.dir_idx))
            .then_with(|| self.clamp.cmp(&other.clamp))
    }
}

#[derive(Debug, Clone, Copy)]
struct CalloutPlacement {
    origin_x_pt: Pt,
    origin_y_pt: Pt,
    card_aabb: Aabb,
    label_pointer: Option<LabelPointerGeom>,
    leader: ComputedLeader,
    score: CalloutScore,
    anchor_visual: CalloutAnchorVisual,
}

fn is_placement_clean(placement: CalloutPlacement, viewport_aabb: Aabb) -> bool {
    placement.score.viewport_overflow_area == 0.0
        && !placement.card_aabb.exceeds(viewport_aabb)
        && placement.score.card_hard_overlap_area == 0.0
        && placement.score.card_series_overlap_score == 0.0
        && placement.score.anchor_dot_hard_hits == 0
        && placement.score.leader_hard_crossings == 0
}

fn count_leader_crossings(
    hard_geom: Option<&CalloutLeaderGeom>,
    series_geom: Option<&CalloutLeaderGeom>,
    hard_obstacles: &[Aabb],
    series_obstacles: &SeriesObstacles,
    placed_leaders: &[CalloutLeaderGeom],
) -> LeaderCrossings {
    let hard = match hard_geom {
        Some(geom) => hard_obstacles
            .iter()
            .filter(|&&obs| geom.intersects_aabb(obs))
            .count(),
        None => 0,
    };
    let Some(seg_geom) = series_geom else {
        return LeaderCrossings { hard, series: 0 };
    };
    let mut series = 0_usize;
    for &rect in &series_obstacles.rects {
        if seg_geom.overlaps_rect_interior(rect) {
            series += 1;
        }
    }
    for &series_seg in &series_obstacles.segments {
        if seg_geom.intersects_segment(series_seg) {
            series += 1;
        }
    }
    for prior_leader in placed_leaders {
        if seg_geom.intersects_leader(prior_leader) {
            series += 1;
        }
    }
    LeaderCrossings { hard, series }
}

struct CandidateScoringEnv<'a> {
    content_w: f64,
    content_h: f64,
    style: CalloutStyle,
    leader_style: CalloutLeaderStyle,
    pointer: CalloutPointer,
    metrics: &'a CalloutMetrics,
    is_compact: bool,
    canvas_env: CanvasMarkEnv<'a>,
    series_obstacles: &'a SeriesObstacles,
    placed_leaders: &'a [CalloutLeaderGeom],
}

fn score_callout_candidates(
    origin_x_pt: Pt,
    origin_y_pt: Pt,
    anchor_visual: CalloutAnchorVisual,
    series_trim_start: f64,
    hard_obstacles: &[Aabb],
    scoring_env: &CandidateScoringEnv<'_>,
) -> Option<CalloutPlacement> {
    let ax = f64::from(origin_x_pt.get());
    let ay = f64::from(origin_y_pt.get());
    let precomputed_dot_hits = match anchor_visual {
        CalloutAnchorVisual::Dot => {
            let dot_r = callout_dot_outer_radius_pt(scoring_env.is_compact);
            hard_obstacles
                .iter()
                .filter(|&&obs| obs.intersects_circle(ax, ay, dot_r))
                .count()
        }
        CalloutAnchorVisual::PointerTriangle | CalloutAnchorVisual::None => 0,
    };

    let mut best: Option<CalloutPlacement> = None;
    let mut consider = |cand: Aabb,
                        dir: CalloutDirection,
                        tier_idx: usize,
                        dir_idx: usize,
                        clamp: CardinalClamp| {
        let viewport_overflow_area = cand.outside_area(scoring_env.canvas_env.viewport_aabb);
        let plot_outside_area = cand.outside_area(scoring_env.canvas_env.plot_aabb);
        let card_hard_overlap_area = compute_hard_overlap_area(cand, hard_obstacles);
        let card_series_overlap_score =
            compute_series_hard_overlap_score(cand, scoring_env.series_obstacles);
        let card_area_overlap_area =
            compute_series_area_overlap(cand, scoring_env.series_obstacles);

        let label_pointer = match scoring_env.pointer {
            CalloutPointer::Label => Some(compute_label_pointer_geom(
                cand,
                LabelPointerSide::for_direction(dir),
                ax,
                ay,
                scoring_env.content_w,
                scoring_env.content_h,
                scoring_env.metrics,
            )),
            CalloutPointer::None | CalloutPointer::Anchor => None,
        };
        let (bx, by) = match label_pointer {
            Some(lp) => lp.tip,
            None => cand.closest_point(ax, ay),
        };
        let leader = compute_leader_geometry(LeaderGeomParams {
            ax,
            ay,
            bx,
            by,
            style: scoring_env.style,
            leader_style: scoring_env.leader_style,
            pointer: scoring_env.pointer,
            anchor_visual,
            series_trim_start,
            plot_aabb: scoring_env.canvas_env.plot_aabb,
            metrics: scoring_env.metrics,
        });
        let anchor_dot_hard_hits = match anchor_visual {
            CalloutAnchorVisual::Dot => precomputed_dot_hits,
            CalloutAnchorVisual::PointerTriangle => leader.anchor_triangle.map_or(0, |tri| {
                hard_obstacles
                    .iter()
                    .filter(|&&obs| tri.aabb.overlaps(obs))
                    .count()
            }),
            CalloutAnchorVisual::None => 0,
        };
        let leader_crossings = count_leader_crossings(
            leader.hard_geom.as_ref(),
            leader.series_geom.as_ref(),
            hard_obstacles,
            scoring_env.series_obstacles,
            scoring_env.placed_leaders,
        );

        let score = CalloutScore {
            viewport_overflow_area,
            card_hard_overlap_area,
            anchor_dot_hard_hits,
            leader_hard_crossings: leader_crossings.hard,
            card_series_overlap_score,
            card_area_overlap_area,
            leader_series_crossings: leader_crossings.series,
            plot_outside_area,
            tier_idx,
            dir_idx,
            clamp,
        };
        let is_better = match best {
            None => true,
            Some(best_place) => score.cmp_lex(&best_place.score) == Ordering::Less,
        };
        if is_better {
            best = Some(CalloutPlacement {
                origin_x_pt,
                origin_y_pt,
                card_aabb: cand,
                label_pointer,
                leader,
                score,
                anchor_visual,
            });
        }
    };

    for (tier_idx, &tier_dist) in scoring_env.metrics.tiers.iter().enumerate() {
        for (dir_idx, &dir) in CalloutDirection::ALL.iter().enumerate() {
            let (eff_w, eff_h) = candidate_box_size(
                scoring_env.content_w,
                scoring_env.content_h,
                scoring_env.pointer,
                dir,
                scoring_env.metrics,
            );
            let raw_cand = dir.place_box(ax, ay, tier_dist, eff_w, eff_h);
            consider(raw_cand, dir, tier_idx, dir_idx, CardinalClamp::Unclamped);
            if let Some(plot_clamped) =
                dir.plot_clamped_box(raw_cand, scoring_env.canvas_env.plot_aabb)
            {
                consider(plot_clamped, dir, tier_idx, dir_idx, CardinalClamp::Clamped);
            }
            if let Some(vp_clamped) =
                dir.viewport_clamped_box(raw_cand, scoring_env.canvas_env.viewport_aabb)
            {
                consider(vp_clamped, dir, tier_idx, dir_idx, CardinalClamp::Clamped);
            }
        }
    }

    best
}

fn host_is_on_endpoint_side(host: BarLabelHost, ax: f64, ay: f64) -> bool {
    let Some(bar) = host.bar_rect.aabb() else {
        return true;
    };
    match host.outward_side() {
        BarLabelOutwardSide::Above => {
            ay <= bar.top + HOST_ENDPOINT_TOL_PT && ay <= 0.5 * (bar.top + bar.bottom)
        }
        BarLabelOutwardSide::Below => {
            ay >= bar.bottom - HOST_ENDPOINT_TOL_PT && ay >= 0.5 * (bar.top + bar.bottom)
        }
        BarLabelOutwardSide::Right => {
            ax >= bar.right - HOST_ENDPOINT_TOL_PT && ax >= 0.5 * (bar.left + bar.right)
        }
        BarLabelOutwardSide::Left => {
            ax <= bar.left + HOST_ENDPOINT_TOL_PT && ax <= 0.5 * (bar.left + bar.right)
        }
    }
}

fn host_matches_anchor(
    host: BarLabelHost,
    obs: Aabb,
    ax: f64,
    ay: f64,
    anchor_visual: CalloutAnchorVisual,
    resolved_vp: ResolvedChartViewport,
) -> bool {
    match anchor_visual {
        CalloutAnchorVisual::Dot | CalloutAnchorVisual::PointerTriangle => {
            let dot_r = callout_dot_outer_radius_pt(resolved_vp.is_compact);
            if obs.intersects_circle(ax, ay, dot_r) {
                return true;
            }
        }
        CalloutAnchorVisual::None => {}
    }

    let max_near = bar_label_gap_pt(resolved_vp) + HOST_NEAR_EXTRA_PT;
    let side = host.outward_side();
    let (in_cross_axis, near_dist) = match side {
        BarLabelOutwardSide::Above => (obs.left <= ax && ax <= obs.right, ay - obs.bottom),
        BarLabelOutwardSide::Below => (obs.left <= ax && ax <= obs.right, obs.top - ay),
        BarLabelOutwardSide::Right => (obs.top <= ay && ay <= obs.bottom, obs.left - ax),
        BarLabelOutwardSide::Left => (obs.top <= ay && ay <= obs.bottom, ax - obs.right),
    };
    if !in_cross_axis || near_dist < HOST_NEAR_MIN_PT || near_dist > max_near {
        return false;
    }

    host_is_on_endpoint_side(host, ax, ay)
}

fn find_matching_hosts(
    ax: f64,
    ay: f64,
    anchor_visual: CalloutAnchorVisual,
    primary_labels: &PrimaryLabelTable<'_>,
    hard_obstacles: &[Aabb],
    resolved_vp: ResolvedChartViewport,
) -> Vec<(usize, BarLabelHost)> {
    let mut matched = Vec::new();
    for (i, slot) in primary_labels.slots.iter().enumerate() {
        let Some(host) = slot.host else {
            continue;
        };
        if slot.state == PrimaryLabelPlacementState::RelocatedCrown {
            continue;
        }
        let Some(&obs) = hard_obstacles.get(primary_labels.obs_idx(i)) else {
            continue;
        };
        if host_matches_anchor(host, obs, ax, ay, anchor_visual, resolved_vp) {
            matched.push((i, host));
        }
    }
    matched
}

fn compute_lifted_origin(
    ax: f64,
    ay: f64,
    matching_hosts: &[(usize, BarLabelHost)],
    primary_labels: &PrimaryLabelTable<'_>,
    hard_obstacles: &[Aabb],
    is_compact: bool,
) -> Result<Option<Point>, ChartError> {
    let Some((_, first_host)) = matching_hosts.first().copied() else {
        return Ok(None);
    };
    let side = first_host.outward_side();
    if !matching_hosts
        .iter()
        .all(|&(_, h)| h.outward_side() == side && host_is_on_endpoint_side(h, ax, ay))
    {
        return Ok(None);
    }

    let gap = mark_label_gap_pt(is_compact);
    let raw_coords = match side {
        BarLabelOutwardSide::Above => matching_hosts
            .iter()
            .filter_map(|&(i, _)| hard_obstacles.get(primary_labels.obs_idx(i)))
            .map(|obs| obs.top)
            .reduce(f64::min)
            .map(|min_top| (ax, min_top - gap)),
        BarLabelOutwardSide::Below => matching_hosts
            .iter()
            .filter_map(|&(i, _)| hard_obstacles.get(primary_labels.obs_idx(i)))
            .map(|obs| obs.bottom)
            .reduce(f64::max)
            .map(|max_bottom| (ax, max_bottom + gap)),
        BarLabelOutwardSide::Right => matching_hosts
            .iter()
            .filter_map(|&(i, _)| hard_obstacles.get(primary_labels.obs_idx(i)))
            .map(|obs| obs.right)
            .reduce(f64::max)
            .map(|max_right| (max_right + gap, ay)),
        BarLabelOutwardSide::Left => matching_hosts
            .iter()
            .filter_map(|&(i, _)| hard_obstacles.get(primary_labels.obs_idx(i)))
            .map(|obs| obs.left)
            .reduce(f64::min)
            .map(|min_left| (min_left - gap, ay)),
    };

    match raw_coords {
        Some((lx, ly)) => Ok(Some(point_from_f64("callout.lifted_origin", lx, ly)?)),
        None => Ok(None),
    }
}

struct BarLabelCalloutCtx<'a, 'b> {
    primary_labels: &'a mut PrimaryLabelTable<'b>,
    marker_obstacles: &'a [Aabb],
    line_overlay_segments: &'a [Segment2D],
}

struct PendingCrownRelocation {
    label_idx: usize,
    relocated: RelocatedLabel,
}

struct Stage1Candidate {
    placement: CalloutPlacement,
    relocations: Vec<PendingCrownRelocation>,
}

fn apply_crown_relocations(
    relocations: Vec<PendingCrownRelocation>,
    canvas: &mut PlotCanvas<'_>,
    bl_ctx: &mut BarLabelCalloutCtx<'_, '_>,
    hard_obstacles: &mut [Aabb],
) {
    for pending in relocations {
        bl_ctx.primary_labels.apply_relocation(
            pending.label_idx,
            pending.relocated,
            PrimaryLabelPlacementState::RelocatedCrown,
            canvas.unclipped_primitives,
            hard_obstacles,
        );
    }
}

#[derive(Debug, Clone, Copy)]
enum PlacedCalloutAnchor {
    Dot { x: f64, y: f64 },
    PointerTriangle(Aabb),
    None,
}

#[derive(Debug, Clone)]
struct PlacedCallout {
    text: String,
    anchor: PlacedCalloutAnchor,
    card_aabb: Aabb,
    card_hard_obs_idx: usize,
    leader: Option<CalloutLeaderGeom>,
    card_series_overlap_score: f64,
    viewport_overflow_area: f64,
}

struct EmitCalloutSpec<'a> {
    mark_index: usize,
    placement: CalloutPlacement,
    measured: &'a MeasuredMultilineText,
    accent: Rgba,
    style: CalloutStyle,
    content_w: f64,
    pad_y: f64,
    asc: f64,
    cap_h: f64,
    metrics: &'a CalloutMetrics,
}

fn emit_callout_placement(
    canvas: &mut PlotCanvas<'_>,
    spec: EmitCalloutSpec<'_>,
    hard_obstacles: &mut Vec<Aabb>,
    placed_leaders: &mut Vec<CalloutLeaderGeom>,
) -> Result<PlacedCallout, ChartError> {
    let placement = spec.placement;
    let origin = Point {
        x: placement.origin_x_pt,
        y: placement.origin_y_pt,
    };
    let target = ChartTarget::Mark {
        mark_index: spec.mark_index,
    };
    let leader_stroke = ChartStroke {
        color: spec.accent,
        width: pt_non_neg_from_f64("callout.leader_width", CALLOUT_LEADER_STROKE_PT)?,
        style: StrokeStyle::Solid,
    };

    // Unclipped primitives in `leader -> [anchor] -> [backdrop] -> [label pointer] -> text`
    // z-order so leaders are never severed when a card lands outside `plot_box`.
    if let Some(stroke_geom) = placement.leader.stroke {
        let leader_prim = match stroke_geom {
            EmittedLeaderStroke::Straight { start, end } => ChartPrimitive::Line {
                start: point_from_f64("callout.leader_start", start.0, start.1)?,
                end: point_from_f64("callout.leader_end", end.0, end.1)?,
                stroke: leader_stroke,
            },
            EmittedLeaderStroke::Curved { s0, c1, c2, s2 } => ChartPrimitive::Path {
                commands: vec![
                    PathCommand::MoveTo(point_from_f64("callout.leader_start", s0.0, s0.1)?),
                    PathCommand::CubicTo {
                        ctrl1: point_from_f64("callout.leader_ctrl1", c1.0, c1.1)?,
                        ctrl2: point_from_f64("callout.leader_ctrl2", c2.0, c2.1)?,
                        to: point_from_f64("callout.leader_end", s2.0, s2.1)?,
                    },
                ],
                fill: None,
                stroke: Some(leader_stroke),
            },
        };
        canvas.unclipped_primitives.push(ChartPrimitive::tagged_one(
            ChartTag::target(target.clone(), ChartPart::Leader, None),
            leader_prim,
        ));
    }

    let origin_x = f64::from(placement.origin_x_pt.get());
    let origin_y = f64::from(placement.origin_y_pt.get());
    let placed_anchor = match placement.anchor_visual {
        CalloutAnchorVisual::Dot => {
            canvas.unclipped_primitives.push(ChartPrimitive::tagged_one(
                ChartTag::target(
                    target.clone(),
                    ChartPart::Marker,
                    Some(ChartGeometryAnchor::Center(origin)),
                ),
                ChartPrimitive::Circle {
                    center: origin,
                    radius: pt_non_neg_from_f64("callout.dot_radius", spec.metrics.dot_radius)?,
                    fill: Some(spec.accent),
                    stroke: Some(ChartStroke {
                        color: canvas.theme.marker_halo_color,
                        width: pt_non_neg_from_f64("callout.halo_width", CALLOUT_HALO_STROKE_PT)?,
                        style: StrokeStyle::Solid,
                    }),
                },
            ));
            PlacedCalloutAnchor::Dot {
                x: origin_x,
                y: origin_y,
            }
        }
        CalloutAnchorVisual::PointerTriangle => {
            if let Some(tri) = placement.leader.anchor_triangle {
                let [v0, v1, v2] = tri.vertices;
                canvas.unclipped_primitives.push(ChartPrimitive::tagged_one(
                    ChartTag::target(
                        target.clone(),
                        ChartPart::Marker,
                        Some(ChartGeometryAnchor::Center(origin)),
                    ),
                    ChartPrimitive::Polygon {
                        points: vec![
                            point_from_f64("callout.anchor_tip", v0.0, v0.1)?,
                            point_from_f64("callout.anchor_base_a", v1.0, v1.1)?,
                            point_from_f64("callout.anchor_base_b", v2.0, v2.1)?,
                        ],
                        fill: Some(spec.accent),
                        stroke: None,
                    },
                ));
                PlacedCalloutAnchor::PointerTriangle(tri.aabb)
            } else {
                PlacedCalloutAnchor::None
            }
        }
        CalloutAnchorVisual::None => PlacedCalloutAnchor::None,
    };

    let eff = placement.card_aabb;
    let content_box = match placement.label_pointer {
        Some(lp) => lp.content_box,
        None => eff,
    };

    match spec.style {
        CalloutStyle::Card => {
            let card_rect = content_box.to_rect("callout.card")?;
            canvas.unclipped_primitives.push(ChartPrimitive::tagged_one(
                ChartTag::target(target.clone(), ChartPart::Backdrop, None),
                ChartPrimitive::Rect {
                    rect: card_rect,
                    radius: pt_non_neg_from_f64("callout.card_radius", CALLOUT_CARD_RADIUS_PT)?,
                    fill: Some(canvas.theme.callout_fill),
                    stroke: Some(ChartStroke {
                        color: spec.accent,
                        width: pt_non_neg_from_f64("callout.card_stroke", CALLOUT_CARD_STROKE_PT)?,
                        style: StrokeStyle::Solid,
                    }),
                },
            ));
        }
        CalloutStyle::Plain => {}
    }

    if let Some(lp) = placement.label_pointer {
        let [v0, v1, v2] = lp.vertices;
        canvas.unclipped_primitives.push(ChartPrimitive::tagged_one(
            ChartTag::target(target.clone(), ChartPart::Arrowhead, None),
            ChartPrimitive::Polygon {
                points: vec![
                    point_from_f64("callout.label_ptr_base_a", v0.0, v0.1)?,
                    point_from_f64("callout.label_ptr_base_b", v1.0, v1.1)?,
                    point_from_f64("callout.label_ptr_tip", v2.0, v2.1)?,
                ],
                fill: Some(spec.accent),
                stroke: None,
            },
        ));
    }

    let typo = canvas.resolved_viewport.typography;
    let text_x = content_box.left + 0.5 * spec.content_w;
    let text_y = if spec.measured.lines.len() <= 1 {
        content_box.top + spec.pad_y + spec.asc - 0.5 * spec.cap_h
    } else {
        content_box.top + spec.pad_y + 0.5 * f64::from(spec.measured.block.height.get())
    };
    let (leaves, _) = layout_multiline_text(
        spec.measured,
        point_from_f64("callout.text", text_x, text_y)?,
        ChartTextAnchor::Middle,
        ChartTextBaseline::CapCenter,
        ChartTextRenderStyle {
            size: typo.value_size,
            weight: CALLOUT_TEXT_WEIGHT,
            italic: false,
            tnum: false,
            color: canvas.theme.label_color,
        },
    )?;
    ChartPrimitive::push_tagged(
        canvas.unclipped_primitives,
        ChartTag::target(target, ChartPart::Label, None),
        leaves,
    );

    // Record placed effective callout box (including `▾`) & leader geometry for subsequent callouts.
    let card_hard_obs_idx = hard_obstacles.len();
    hard_obstacles.push(eff);
    if let Some(hard_geom) = placement.leader.hard_geom {
        placed_leaders.push(hard_geom);
    }

    Ok(PlacedCallout {
        text: spec.measured.text.clone(),
        anchor: placed_anchor,
        card_aabb: eff,
        card_hard_obs_idx,
        leader: placement.leader.hard_geom,
        card_series_overlap_score: placement.score.card_series_overlap_score,
        viewport_overflow_area: placement.score.viewport_overflow_area,
    })
}

/// Post-hoc Pass 3 collision audit over all placed callouts against finalized `hard_obstacles`
/// (including all primary-label crown relocations across callouts `0..N`).
fn audit_placed_callouts(
    placed_callouts: &[PlacedCallout],
    hard_obstacles: &[Aabb],
    hard_ranges: HardObstacleRanges,
    viewport_aabb: Aabb,
    is_compact: bool,
    outcome: &mut OverlayMarksOutcome,
) {
    let dot_r = callout_dot_outer_radius_pt(is_compact);
    for placed in placed_callouts {
        let active_hard = hard_obstacles
            .get(..placed.card_hard_obs_idx)
            .unwrap_or(hard_obstacles);
        let legend_end = hard_ranges.legend_end.min(active_hard.len());
        let axis_end = hard_ranges.axis_end.min(active_hard.len());
        let hits_legend = active_hard
            .get(..legend_end)
            .unwrap_or_default()
            .iter()
            .any(|&obs| placed.card_aabb.overlaps(obs));
        let hits_axis = active_hard
            .get(legend_end..axis_end)
            .unwrap_or_default()
            .iter()
            .any(|&obs| placed.card_aabb.overlaps(obs));
        let hits_label = active_hard
            .get(axis_end..)
            .unwrap_or_default()
            .iter()
            .any(|&obs| placed.card_aabb.overlaps(obs));
        let hits_series = placed.card_series_overlap_score > 0.0;
        if hits_label || hits_legend || hits_axis || hits_series {
            outcome.callout_overlaps.record(|| {
                let mut kinds = Vec::with_capacity(4);
                if hits_label {
                    kinds.push("label");
                }
                if hits_legend {
                    kinds.push("legend");
                }
                if hits_axis {
                    kinds.push("axis");
                }
                if hits_series {
                    kinds.push("series");
                }
                format!(
                    "{} -> {}",
                    quote_collision_text(&placed.text),
                    kinds.join("/")
                )
            });
        }
        if placed.viewport_overflow_area > 0.0 || placed.card_aabb.exceeds(viewport_aabb) {
            outcome
                .callout_out_of_bounds
                .record(|| quote_collision_text(&placed.text));
        }
        let anchor_hits_hard = match placed.anchor {
            PlacedCalloutAnchor::Dot { x, y } => active_hard
                .iter()
                .any(|&obs| obs.intersects_circle(x, y, dot_r)),
            PlacedCalloutAnchor::PointerTriangle(tri_aabb) => {
                active_hard.iter().any(|&obs| tri_aabb.overlaps(obs))
            }
            PlacedCalloutAnchor::None => false,
        };
        let leader_hits_hard = placed
            .leader
            .as_ref()
            .is_some_and(|geom| active_hard.iter().any(|&obs| geom.intersects_aabb(obs)));
        if anchor_hits_hard || leader_hits_hard {
            outcome
                .callout_leader_or_anchor_overlaps
                .record(|| quote_collision_text(&placed.text));
        }
    }
}

enum ChosenBarCalloutStage {
    Stage0(CalloutPlacement),
    Stage1(Stage1Candidate),
    Stage2(CalloutPlacement),
}

pub(super) struct ResolvedCallout<'a> {
    pub(super) mark_index: usize,
    pub(super) anchor_x_pt: Pt,
    pub(super) anchor_y_pt: Pt,
    pub(super) text: &'a str,
    pub(super) accent: Rgba,
    pub(super) style: CalloutStyle,
    pub(super) leader_style: CalloutLeaderStyle,
    pub(super) pointer: CalloutPointer,
}

fn crown_hits_prior_callout(
    effective: Aabb,
    placed_callouts: &[PlacedCallout],
    dot_r: f64,
) -> bool {
    placed_callouts.iter().any(|prev| {
        let hits_anchor = match prev.anchor {
            PlacedCalloutAnchor::Dot { x, y } => effective.intersects_circle(x, y, dot_r),
            PlacedCalloutAnchor::PointerTriangle(tri_aabb) => effective.overlaps(tri_aabb),
            PlacedCalloutAnchor::None => false,
        };
        let hits_leader = prev
            .leader
            .as_ref()
            .is_some_and(|geom| geom.intersects_aabb(effective));
        hits_anchor || hits_leader
    })
}

fn horizontal_crown_violates_same_bar_sibling_gap(
    label_idx: usize,
    host: BarLabelHost,
    cand_rect: Rect,
    primary_labels: &PrimaryLabelTable<'_>,
    spec_relocations: &[PendingCrownRelocation],
    spec_hard: &[Aabb],
    gap: f64,
) -> bool {
    if !host.placement.is_horizontal() {
        return false;
    }
    let Some(bar) = host.bar_rect.aabb() else {
        return false;
    };
    let cand = Aabb::from_rect(cand_rect);
    primary_labels.slots.iter().enumerate().any(|(j, other)| {
        if j == label_idx {
            return false;
        }
        let is_crown_relocated = other.state == PrimaryLabelPlacementState::RelocatedCrown
            || spec_relocations.iter().any(|p| p.label_idx == j);
        if !is_crown_relocated {
            return false;
        }
        let same_horizontal_bar = other
            .host
            .is_some_and(|oh| oh.bar_rect.aabb() == Some(bar) && oh.placement.is_horizontal());
        if !same_horizontal_bar {
            return false;
        }
        spec_hard
            .get(primary_labels.obs_idx(j))
            .is_some_and(|obs| !(cand.right + gap <= obs.left || cand.left >= obs.right + gap))
    })
}

fn resolve_bar_callout_stage(
    stage0: CalloutPlacement,
    anchor: (Pt, Pt),
    canvas: &mut PlotCanvas<'_>,
    bl_ctx: &mut BarLabelCalloutCtx<'_, '_>,
    placed_callouts: &[PlacedCallout],
    hard_obstacles: &mut [Aabb],
    scoring_env: &CandidateScoringEnv<'_>,
) -> Result<CalloutPlacement, ChartError> {
    let resolved_vp = canvas.resolved_viewport;
    let viewport_aabb = scoring_env.canvas_env.viewport_aabb;
    let stage0_clean = is_placement_clean(stage0, viewport_aabb);
    if stage0_clean && stage0.score.leader_series_crossings == 0 {
        return Ok(stage0);
    }

    let ax = f64::from(anchor.0.get());
    let ay = f64::from(anchor.1.get());
    let stage0_visual = stage0.anchor_visual;
    let matching_hosts = find_matching_hosts(
        ax,
        ay,
        stage0_visual,
        bl_ctx.primary_labels,
        hard_obstacles,
        resolved_vp,
    );

    if matching_hosts.is_empty() {
        return Ok(stage0);
    }

    // Stage 1: speculative inside-bar crown relocation (`bar_label_gap_pt` along-bar inset),
    // guarding against prior callouts' anchor dots/leaders and same-bar horizontal siblings.
    let dot_r = callout_dot_outer_radius_pt(resolved_vp.is_compact);
    let bar_gap = bar_label_gap_pt(resolved_vp);
    let mut spec_hard = hard_obstacles.to_vec();
    let mut spec_relocations: Vec<PendingCrownRelocation> = Vec::new();
    for &(i, host) in &matching_hosts {
        if bl_ctx.primary_labels.text_prim_idx(i).is_none() {
            continue;
        }
        let obs_idx = bl_ctx.primary_labels.obs_idx(i);
        let reloc_env = RelocationEnv {
            resolved_vp,
            theme: canvas.theme,
            viewport_aabb,
            marker_obstacles: bl_ctx.marker_obstacles,
            line_overlay_segments: bl_ctx.line_overlay_segments,
            hard_obstacles: &spec_hard,
            series_bar_rects: &scoring_env.canvas_env.series_obstacles.rects,
        };
        if let Some(relocated) = try_relocate_bar_label_crown(host, obs_idx, reloc_env)? {
            if crown_hits_prior_callout(relocated.effective, placed_callouts, dot_r) {
                continue;
            }
            if horizontal_crown_violates_same_bar_sibling_gap(
                i,
                host,
                relocated.cand_rect,
                bl_ctx.primary_labels,
                &spec_relocations,
                &spec_hard,
                bar_gap,
            ) {
                continue;
            }
            if let Some(obs_slot) = spec_hard.get_mut(obs_idx) {
                *obs_slot = relocated.effective;
            }
            spec_relocations.push(PendingCrownRelocation {
                label_idx: i,
                relocated,
            });
        }
    }

    let stage1 = if spec_relocations.is_empty() {
        None
    } else {
        score_callout_candidates(
            anchor.0,
            anchor.1,
            stage0_visual,
            scoring_env.metrics.trim_start,
            &spec_hard,
            scoring_env,
        )
        .map(|placement| Stage1Candidate {
            placement,
            relocations: spec_relocations,
        })
    };

    if stage1.as_ref().is_some_and(|cand1| {
        is_placement_clean(cand1.placement, viewport_aabb)
            && (!stage0_clean
                || cand1.placement.score.leader_series_crossings
                    < stage0.score.leader_series_crossings)
    }) && let Some(committed) = stage1
    {
        apply_crown_relocations(committed.relocations, canvas, bl_ctx, hard_obstacles);
        return Ok(committed.placement);
    }

    // Stage 2: outward dotless lifted stem past active `hard_obstacles` along a single
    // consistent outward side (gated on endpoint-side alignment so mid-bar callouts never
    // silently detach) when the quantized lifted origin stays inside `viewport_aabb`.
    let stage2 = if let Some(lifted_pt) = compute_lifted_origin(
        ax,
        ay,
        &matching_hosts,
        bl_ctx.primary_labels,
        hard_obstacles,
        resolved_vp.is_compact,
    )? {
        let qx = f64::from(lifted_pt.x.get());
        let qy = f64::from(lifted_pt.y.get());
        if viewport_aabb.contains_point(qx, qy) {
            score_callout_candidates(
                lifted_pt.x,
                lifted_pt.y,
                CalloutAnchorVisual::None,
                0.0,
                hard_obstacles,
                scoring_env,
            )
        } else {
            None
        }
    } else {
        None
    };

    if let Some(p2) = stage2 {
        let stage2_clean = is_placement_clean(p2, viewport_aabb);
        if stage2_clean
            && (!stage0_clean
                || p2.score.leader_series_crossings < stage0.score.leader_series_crossings)
        {
            return Ok(p2);
        }
    }

    // Preserve a clean anchored Stage 0 placement if neither Stage 1 nor Stage 2 strictly
    // reduced `leader_series_crossings` cleanly.
    if stage0_clean {
        return Ok(stage0);
    }

    // Fallback: best lexicographic score with deterministic `Stage 0 > Stage 1 > Stage 2` tie-break.
    match select_fallback_stage(stage0, stage1, stage2) {
        ChosenBarCalloutStage::Stage0(p) | ChosenBarCalloutStage::Stage2(p) => Ok(p),
        ChosenBarCalloutStage::Stage1(cand1) => {
            apply_crown_relocations(cand1.relocations, canvas, bl_ctx, hard_obstacles);
            Ok(cand1.placement)
        }
    }
}

fn select_fallback_stage(
    stage0: CalloutPlacement,
    stage1: Option<Stage1Candidate>,
    stage2: Option<CalloutPlacement>,
) -> ChosenBarCalloutStage {
    let mut chosen = ChosenBarCalloutStage::Stage0(stage0);
    let mut chosen_score = stage0.score;
    if let Some(cand1) = stage1
        && cand1.placement.score.cmp_lex(&chosen_score) == Ordering::Less
    {
        chosen_score = cand1.placement.score;
        chosen = ChosenBarCalloutStage::Stage1(cand1);
    }
    if let Some(p2) = stage2
        && p2.score.cmp_lex(&chosen_score) == Ordering::Less
    {
        chosen = ChosenBarCalloutStage::Stage2(p2);
    }
    chosen
}

/// Mutable hard obstacle vector paired with contiguous category boundaries for callout auditing.
pub(super) struct CalloutHardObstacles<'a> {
    pub(super) obstacles: &'a mut Vec<Aabb>,
    pub(super) ranges: HardObstacleRanges,
}

fn render_callouts_core(
    canvas: &mut PlotCanvas<'_>,
    resolved: &[ResolvedCallout<'_>],
    env: CanvasMarkEnv<'_>,
    mut bar_label_ctx: Option<BarLabelCalloutCtx<'_, '_>>,
    series_obstacles: &SeriesObstacles,
    hard: CalloutHardObstacles<'_>,
    outcome: &mut OverlayMarksOutcome,
) -> Result<(), ChartError> {
    let CalloutHardObstacles {
        obstacles: hard_obstacles,
        ranges: hard_ranges,
    } = hard;
    let resolved_vp = canvas.resolved_viewport;
    let is_compact = resolved_vp.is_compact;
    let metrics = CalloutMetrics::for_viewport(resolved_vp);
    let typo = resolved_vp.typography;
    let mut placed_leaders: Vec<CalloutLeaderGeom> = Vec::with_capacity(resolved.len());
    let mut placed_callouts: Vec<PlacedCallout> = Vec::with_capacity(resolved.len());
    let callout_text_style = TextMeasureStyle {
        families: env.family_refs,
        size: typo.value_size,
        weight: CALLOUT_TEXT_WEIGHT,
        italic: false,
        letter_spacing: Pt::ZERO,
        tnum: false,
    };

    for co in resolved {
        let measured = measure_multiline_text(
            co.text,
            &callout_text_style,
            canvas.fonts,
            canvas.missing_glyphs,
        )?;
        let text_w = f64::from(measured.block.width.get());
        let asc = f64::from(measured.block.first_ascent.get())
            .max(f64::from(measured.block.first_cap_height.get()));
        let desc = f64::from(measured.block.last_descent.get());
        let cap_h = f64::from(measured.block.first_cap_height.get());
        let text_h = if measured.lines.len() <= 1 {
            (asc + desc).max(cap_h)
        } else {
            f64::from(measured.block.height.get())
        };
        let (pad_x, pad_y) = match co.style {
            CalloutStyle::Card => (metrics.pad_x, metrics.pad_y),
            CalloutStyle::Plain => (0.0, 0.0),
        };
        let content_w = text_w + 2.0 * pad_x;
        let content_h = text_h + 2.0 * pad_y;

        let scoring_env = CandidateScoringEnv {
            content_w,
            content_h,
            style: co.style,
            leader_style: co.leader_style,
            pointer: co.pointer,
            metrics: &metrics,
            is_compact,
            canvas_env: env,
            series_obstacles,
            placed_leaders: &placed_leaders,
        };

        // Stage 0: direct anchor with style/pointer anchor visual and `series_trim_start`.
        let stage0_visual = stage0_anchor_visual(co.style, co.pointer);
        let Some(stage0) = score_callout_candidates(
            co.anchor_x_pt,
            co.anchor_y_pt,
            stage0_visual,
            metrics.trim_start,
            hard_obstacles,
            &scoring_env,
        ) else {
            continue;
        };

        let chosen_placement = match bar_label_ctx.as_mut() {
            Some(bl_ctx) => resolve_bar_callout_stage(
                stage0,
                (co.anchor_x_pt, co.anchor_y_pt),
                canvas,
                bl_ctx,
                &placed_callouts,
                hard_obstacles,
                &scoring_env,
            )?,
            None => stage0,
        };

        let placed = emit_callout_placement(
            canvas,
            EmitCalloutSpec {
                mark_index: co.mark_index,
                placement: chosen_placement,
                measured: &measured,
                accent: co.accent,
                style: co.style,
                content_w,
                pad_y,
                asc,
                cap_h,
                metrics: &metrics,
            },
            hard_obstacles,
            &mut placed_leaders,
        )?;
        placed_callouts.push(placed);
    }

    audit_placed_callouts(
        &placed_callouts,
        hard_obstacles,
        hard_ranges,
        env.viewport_aabb,
        is_compact,
        outcome,
    );
    Ok(())
}

/// Shared 3-tier x 8-direction obstacle-avoiding placement for resolved XY `callout` marks.
pub(super) fn render_resolved_callouts(
    canvas: &mut PlotCanvas<'_>,
    resolved: &[ResolvedCallout<'_>],
    env: CanvasMarkEnv<'_>,
    series_obstacles: &SeriesObstacles,
    hard: CalloutHardObstacles<'_>,
    outcome: &mut OverlayMarksOutcome,
) -> Result<(), ChartError> {
    render_callouts_core(canvas, resolved, env, None, series_obstacles, hard, outcome)
}

/// Categorical bar-label state threaded from `render_overlay_marks` into `render_callouts`.
pub(super) struct CategoricalCalloutContext<'a, 'b> {
    pub(super) primary_labels: &'a mut PrimaryLabelTable<'b>,
    pub(super) marker_obstacles: &'a [Aabb],
    pub(super) line_overlay_segments: &'a [Segment2D],
}

/// Pass 8: categorical `callout` marks delegating to the shared scoring/emission core with
/// 3-stage bar-label crown relocation, dotless lifted-stem fallback, and post-hoc collision audit.
pub(super) fn render_callouts(
    ctx: &mut CartesianPlotContext<'_>,
    callouts: &[(usize, &CalloutMark)],
    env: &MarkRenderEnv<'_>,
    cat_ctx: CategoricalCalloutContext<'_, '_>,
    series_obstacles: &SeriesObstacles,
    hard: CalloutHardObstacles<'_>,
    outcome: &mut OverlayMarksOutcome,
) -> Result<(), ChartError> {
    let mut resolved = Vec::with_capacity(callouts.len());
    for &(mark_index, co) in callouts {
        let Some((anchor_x_pt, anchor_y_pt)) =
            resolve_mark_anchor(ctx, "callout", co.category_index, co.value, outcome)?
        else {
            continue;
        };
        resolved.push(ResolvedCallout {
            mark_index,
            anchor_x_pt,
            anchor_y_pt,
            text: &co.text,
            accent: resolve_callout_color(co.color, ctx.theme),
            style: co.style,
            leader_style: co.leader_style,
            pointer: co.pointer,
        });
    }
    let bar_label_ctx = cat_ctx
        .primary_labels
        .has_bar_hosts
        .then_some(BarLabelCalloutCtx {
            primary_labels: cat_ctx.primary_labels,
            marker_obstacles: cat_ctx.marker_obstacles,
            line_overlay_segments: cat_ctx.line_overlay_segments,
        });
    render_callouts_core(
        &mut PlotCanvas::from_cartesian(ctx),
        &resolved,
        env.as_canvas_env(),
        bar_label_ctx,
        series_obstacles,
        hard,
        outcome,
    )
}

#[cfg(test)]
mod tests {
    use super::{
        CALLOUT_ANCHOR_CLEARANCE_REGULAR_PT, CalloutAnchorVisual, CalloutDirection,
        CalloutLeaderGeom, CalloutMetrics, LeaderCrossings, LeaderGeomParams, PlacedCallout,
        PlacedCalloutAnchor, audit_placed_callouts, callout_dot_outer_radius_pt,
        compute_leader_geometry, count_leader_crossings, crown_hits_prior_callout,
    };
    use crate::charts::marks::OverlayMarksOutcome;
    use crate::charts::marks::common::HardObstacleRanges;
    use crate::charts::marks::geom::{Aabb, Segment2D, SeriesObstacles};
    use crate::charts::scene::ChartViewport;
    use crate::charts::tests::{pt, sample_theme};
    use crate::spec::{CalloutLeaderStyle, CalloutPointer, CalloutStyle};

    #[test]
    fn count_leader_crossings_checks_untrimmed_hard_obstacles_while_trimming_series() {
        let trim = CALLOUT_ANCHOR_CLEARANCE_REGULAR_PT; // 6.3pt
        let dot_r = callout_dot_outer_radius_pt(false); // 2.875pt
        let theme = sample_theme();
        let resolved_vp = theme
            .resolve_viewport(ChartViewport::new(pt(400.0), pt(240.0)).unwrap())
            .unwrap();
        let metrics = CalloutMetrics::for_viewport(resolved_vp);
        let plot_aabb = Aabb::from_ltrb(0.0, 0.0, 300.0, 200.0);

        // Obstacle strictly inside `(dot_r, trim]` (`x in [3.2, 5.5]`, `y in [48, 52]`): clear of
        // the anchor dot at `(0, 50)` yet strictly inside `trim_start`.
        let near_box = Aabb::from_ltrb(3.2, 48.0, 5.5, 52.0);
        assert!(!near_box.intersects_circle(0.0, 50.0, dot_r));
        let near_seg = Segment2D {
            x1: 4.5,
            y1: 45.0,
            x2: 4.5,
            y2: 55.0,
        };
        let series_near_only = SeriesObstacles {
            rects: vec![near_box],
            segments: vec![near_seg],
            areas: Vec::new(),
        };
        let placed_near = [CalloutLeaderGeom::straight(near_seg)];

        // 1. Short ray (`dist = 6.0 <= trim_start = 6.3`): untrimmed hard check still counts `hard = 1`,
        // while `series` returns `0` under the `dist <= trim_start` guard.
        let short_geom = compute_leader_geometry(LeaderGeomParams {
            ax: 0.0,
            ay: 50.0,
            bx: 6.0,
            by: 50.0,
            style: CalloutStyle::Card,
            leader_style: CalloutLeaderStyle::Straight,
            pointer: CalloutPointer::None,
            anchor_visual: CalloutAnchorVisual::Dot,
            series_trim_start: trim,
            plot_aabb,
            metrics: &metrics,
        });
        let short_res = count_leader_crossings(
            short_geom.hard_geom.as_ref(),
            short_geom.series_geom.as_ref(),
            &[near_box],
            &series_near_only,
            &placed_near,
        );
        assert_eq!(short_res, LeaderCrossings { hard: 1, series: 0 });

        // 2. Longer ray (`dist = 20.0 > trim_start = 6.3`) whose intersection with `near_box`
        // finishes before `trim_start`: hard obstacle is still counted (`hard = 1`), whereas
        // series rects/segments and prior leaders strictly before `trim_start` remain ignored (`series = 0`).
        let long_geom = compute_leader_geometry(LeaderGeomParams {
            ax: 0.0,
            ay: 50.0,
            bx: 20.0,
            by: 50.0,
            style: CalloutStyle::Card,
            leader_style: CalloutLeaderStyle::Straight,
            pointer: CalloutPointer::None,
            anchor_visual: CalloutAnchorVisual::Dot,
            series_trim_start: trim,
            plot_aabb,
            metrics: &metrics,
        });
        let long_res = count_leader_crossings(
            long_geom.hard_geom.as_ref(),
            long_geom.series_geom.as_ref(),
            &[near_box],
            &series_near_only,
            &placed_near,
        );
        assert_eq!(long_res, LeaderCrossings { hard: 1, series: 0 });

        // 3. With `series_trim_start = 0.0` (Stage 2 dotless lifted stem), near-origin series
        // obstacles and prior leaders are also counted without trimming.
        let dotless_geom = compute_leader_geometry(LeaderGeomParams {
            ax: 0.0,
            ay: 50.0,
            bx: 20.0,
            by: 50.0,
            style: CalloutStyle::Card,
            leader_style: CalloutLeaderStyle::Straight,
            pointer: CalloutPointer::None,
            anchor_visual: CalloutAnchorVisual::None,
            series_trim_start: 0.0,
            plot_aabb,
            metrics: &metrics,
        });
        let dotless_res = count_leader_crossings(
            dotless_geom.hard_geom.as_ref(),
            dotless_geom.series_geom.as_ref(),
            &[near_box],
            &series_near_only,
            &placed_near,
        );
        assert_eq!(dotless_res, LeaderCrossings { hard: 1, series: 3 });

        // 4. Series obstacle past `trim_start` IS counted on trimmed rays.
        let far_series = SeriesObstacles {
            rects: vec![Aabb::from_ltrb(10.0, 48.0, 14.0, 52.0)],
            segments: vec![Segment2D {
                x1: 16.0,
                y1: 45.0,
                x2: 16.0,
                y2: 55.0,
            }],
            areas: Vec::new(),
        };
        let far_res = count_leader_crossings(
            long_geom.hard_geom.as_ref(),
            long_geom.series_geom.as_ref(),
            &[near_box],
            &far_series,
            &[],
        );
        assert_eq!(far_res, LeaderCrossings { hard: 1, series: 2 });
    }

    #[test]
    fn cardinal_clamping_prefers_plot_box_and_handles_oversized_cards_without_panicking() {
        let vp = Aabb::from_ltrb(0.0, 0.0, 200.0, 120.0);
        let plot = Aabb::from_ltrb(40.0, 12.0, 188.0, 96.0);

        // Card fits inside plot_box (width 100 <= 148) -> plot clamp pins to `plot.left = 40.0`.
        let raw_left = Aabb::from_ltrb(-10.0, 20.0, 90.0, 36.0);
        let plot_clamped = CalloutDirection::N
            .plot_clamped_box(raw_left, plot)
            .expect("expected plot-box clamp");
        assert!((plot_clamped.left - 40.0).abs() < 1e-9);
        assert!((plot_clamped.right - 140.0).abs() < 1e-9);

        // Card wider than plot_box (width 170 > 148) -> plot clamp returns None, viewport clamp pins to `4.0`.
        let raw_wide = Aabb::from_ltrb(-20.0, 20.0, 150.0, 36.0);
        assert!(
            CalloutDirection::N
                .plot_clamped_box(raw_wide, plot)
                .is_none()
        );
        let vp_clamped = CalloutDirection::N
            .viewport_clamped_box(raw_wide, vp)
            .expect("expected viewport clamp");
        assert!((vp_clamped.left - 4.0).abs() < 1e-9);
        assert!((vp_clamped.right - 174.0).abs() < 1e-9);

        // Card wider than entire viewport (width 240 > 200) -> centers at `100.0` without panicking.
        let raw_huge = Aabb::from_ltrb(-60.0, 20.0, 180.0, 36.0);
        let huge_clamped = CalloutDirection::N
            .viewport_clamped_box(raw_huge, vp)
            .expect("expected centered fallback for oversized card");
        assert!((0.5 * (huge_clamped.left + huge_clamped.right) - 100.0).abs() < 1e-9);

        // Symmetric vertical clamping on `E`/`W` against `[plot.top, plot.bottom]`.
        let raw_top = Aabb::from_ltrb(100.0, -5.0, 140.0, 25.0);
        let plot_v = CalloutDirection::E
            .plot_clamped_box(raw_top, plot)
            .expect("expected vertical plot clamp");
        assert!((plot_v.top - 12.0).abs() < 1e-9);
        assert!((plot_v.bottom - 42.0).abs() < 1e-9);
    }

    #[test]
    fn crown_hits_prior_callout_detects_dot_and_leader_while_skipping_dotless_origin() {
        let dot_r = callout_dot_outer_radius_pt(false); // 2.875pt
        let with_dot = PlacedCallout {
            text: "Peak".to_owned(),
            anchor: PlacedCalloutAnchor::Dot { x: 100.0, y: 80.0 },
            card_aabb: Aabb::from_ltrb(120.0, 60.0, 160.0, 76.0),
            card_hard_obs_idx: 1,
            leader: Some(CalloutLeaderGeom::straight(Segment2D {
                x1: 100.0,
                y1: 80.0,
                x2: 120.0,
                y2: 76.0,
            })),
            card_series_overlap_score: 0.0,
            viewport_overflow_area: 0.0,
        };
        // Box strictly below `(100, 80)` within `dot_r` (misses leader going NE, hits anchor dot).
        let near_dot_only = Aabb::from_ltrb(95.0, 82.0, 105.0, 90.0);
        assert!(crown_hits_prior_callout(
            near_dot_only,
            std::slice::from_ref(&with_dot),
            dot_r
        ));

        // Same origin with `None` does not trigger dot hit on `near_dot_only`.
        let dotless = PlacedCallout {
            anchor: PlacedCalloutAnchor::None,
            ..with_dot.clone()
        };
        assert!(!crown_hits_prior_callout(
            near_dot_only,
            std::slice::from_ref(&dotless),
            dot_r
        ));

        // Box crossing the leader mid-span triggers for both `Dot` and `None`.
        let on_leader = Aabb::from_ltrb(108.0, 74.0, 114.0, 82.0);
        assert!(crown_hits_prior_callout(
            on_leader,
            std::slice::from_ref(&with_dot),
            dot_r
        ));
        assert!(crown_hits_prior_callout(
            on_leader,
            std::slice::from_ref(&dotless),
            dot_r
        ));

        // Box clear of both dot and leader passes.
        let clear = Aabb::from_ltrb(60.0, 90.0, 80.0, 100.0);
        assert!(!crown_hits_prior_callout(
            clear,
            std::slice::from_ref(&with_dot),
            dot_r
        ));
    }

    #[test]
    fn audit_placed_callouts_catches_post_hoc_primary_label_mutations() {
        let vp = Aabb::from_ltrb(0.0, 0.0, 300.0, 200.0);
        let label_only_ranges = HardObstacleRanges {
            legend_end: 0,
            axis_end: 0,
        };
        let placed0 = PlacedCallout {
            text: "Peak".to_owned(),
            anchor: PlacedCalloutAnchor::Dot { x: 100.0, y: 80.0 },
            card_aabb: Aabb::from_ltrb(120.0, 40.0, 170.0, 56.0),
            card_hard_obs_idx: 1,
            leader: Some(CalloutLeaderGeom::straight(Segment2D {
                x1: 100.0,
                y1: 80.0,
                x2: 120.0,
                y2: 56.0,
            })),
            card_series_overlap_score: 0.0,
            viewport_overflow_area: 0.0,
        };

        // 1. Clean final hard obstacles -> all counts zero.
        let mut out_clean = OverlayMarksOutcome::default();
        audit_placed_callouts(
            std::slice::from_ref(&placed0),
            &[Aabb::from_ltrb(10.0, 10.0, 30.0, 20.0), placed0.card_aabb],
            label_only_ranges,
            vp,
            false,
            &mut out_clean,
        );
        assert_eq!(out_clean.callout_overlaps.count(), 0);
        assert_eq!(out_clean.callout_out_of_bounds.count(), 0);
        assert_eq!(out_clean.callout_leader_or_anchor_overlaps.count(), 0);

        // 2. Post-hoc primary label (index 0 < card_hard_obs_idx) moved onto anchor dot -> caught!
        let mut out_dot = OverlayMarksOutcome::default();
        audit_placed_callouts(
            std::slice::from_ref(&placed0),
            &[Aabb::from_ltrb(95.0, 82.0, 105.0, 90.0), placed0.card_aabb],
            label_only_ranges,
            vp,
            false,
            &mut out_dot,
        );
        assert_eq!(out_dot.callout_overlaps.count(), 0);
        assert_eq!(out_dot.callout_leader_or_anchor_overlaps.count(), 1);
        assert_eq!(
            out_dot.callout_leader_or_anchor_overlaps.suffix(),
            " [\"Peak\"]"
        );

        // 3. Post-hoc primary label moved onto dotless leader -> caught!
        let placed_dotless = PlacedCallout {
            anchor: PlacedCalloutAnchor::None,
            ..placed0.clone()
        };
        let mut out_leader = OverlayMarksOutcome::default();
        audit_placed_callouts(
            &[placed_dotless],
            &[Aabb::from_ltrb(106.0, 62.0, 114.0, 74.0), placed0.card_aabb],
            label_only_ranges,
            vp,
            false,
            &mut out_leader,
        );
        assert_eq!(out_leader.callout_leader_or_anchor_overlaps.count(), 1);

        // 4. Post-hoc primary label moved onto card -> caught with `label` kind!
        let mut out_card = OverlayMarksOutcome::default();
        audit_placed_callouts(
            std::slice::from_ref(&placed0),
            &[Aabb::from_ltrb(130.0, 44.0, 150.0, 52.0), placed0.card_aabb],
            label_only_ranges,
            vp,
            false,
            &mut out_card,
        );
        assert_eq!(out_card.callout_overlaps.count(), 1);
        assert_eq!(out_card.callout_overlaps.suffix(), " [\"Peak\" -> label]");

        // 5. Later callout card (idx > placed0.card_hard_obs_idx) overlapping placed0's card
        // counts only the later callout once (no double counting).
        let placed1 = PlacedCallout {
            text: "Secondary".to_owned(),
            anchor: PlacedCalloutAnchor::Dot { x: 200.0, y: 80.0 },
            card_aabb: Aabb::from_ltrb(160.0, 44.0, 210.0, 60.0),
            card_hard_obs_idx: 2,
            leader: Some(CalloutLeaderGeom::straight(Segment2D {
                x1: 200.0,
                y1: 80.0,
                x2: 200.0,
                y2: 60.0,
            })),
            card_series_overlap_score: 0.0,
            viewport_overflow_area: 0.0,
        };
        let mut out_pair = OverlayMarksOutcome::default();
        audit_placed_callouts(
            &[placed0.clone(), placed1],
            &[
                Aabb::from_ltrb(10.0, 10.0, 30.0, 20.0),
                placed0.card_aabb,
                Aabb::from_ltrb(160.0, 44.0, 210.0, 60.0),
            ],
            label_only_ranges,
            vp,
            false,
            &mut out_pair,
        );
        assert_eq!(out_pair.callout_overlaps.count(), 1);
        assert_eq!(
            out_pair.callout_overlaps.suffix(),
            " [\"Secondary\" -> label]"
        );

        // 6. Overlapping legend + axis + label + series emits fixed output order `label/legend/axis/series`
        // despite memory layout being `legend -> axis -> label`.
        let overlap_box = Aabb::from_ltrb(130.0, 44.0, 150.0, 52.0);
        let placed_all = PlacedCallout {
            text: "Crowded".to_owned(),
            card_hard_obs_idx: 3,
            card_series_overlap_score: 12.0,
            ..placed0
        };
        let mut out_all = OverlayMarksOutcome::default();
        audit_placed_callouts(
            &[placed_all],
            &[overlap_box, overlap_box, overlap_box, placed0.card_aabb],
            HardObstacleRanges {
                legend_end: 1,
                axis_end: 2,
            },
            vp,
            false,
            &mut out_all,
        );
        assert_eq!(out_all.callout_overlaps.count(), 1);
        assert_eq!(
            out_all.callout_overlaps.suffix(),
            " [\"Crowded\" -> label/legend/axis/series]"
        );

        // 7. Callout card overhanging viewport emits exact `callout_out_of_bounds` culprit suffix.
        let oob_card = Aabb::from_ltrb(270.0, 40.0, 320.0, 56.0);
        let placed_oob = PlacedCallout {
            text: "Clipped Note".to_owned(),
            anchor: PlacedCalloutAnchor::Dot { x: 250.0, y: 80.0 },
            card_aabb: oob_card,
            card_hard_obs_idx: 0,
            leader: Some(CalloutLeaderGeom::straight(Segment2D {
                x1: 250.0,
                y1: 80.0,
                x2: 270.0,
                y2: 56.0,
            })),
            card_series_overlap_score: 0.0,
            viewport_overflow_area: 320.0,
        };
        let mut out_oob = OverlayMarksOutcome::default();
        audit_placed_callouts(
            &[placed_oob],
            &[oob_card],
            label_only_ranges,
            vp,
            false,
            &mut out_oob,
        );
        assert_eq!(out_oob.callout_overlaps.count(), 0);
        assert_eq!(out_oob.callout_leader_or_anchor_overlaps.count(), 0);
        assert_eq!(out_oob.callout_out_of_bounds.count(), 1);
        assert_eq!(
            out_oob.callout_out_of_bounds.suffix(),
            " [\"Clipped Note\"]"
        );
    }

    #[test]
    fn host_is_on_endpoint_side_preserves_mid_bar_gating_for_occupied_bar_host_rect() {
        use crate::charts::bars::HorizontalLabelPlacement;
        use crate::charts::marks::bar_label::{
            BarHostRect, BarLabelHost, BarLabelPlacement, BarObstacleSpan,
        };
        use crate::charts::scene::{TextBlockMetrics, TextBoxMetrics};
        use crate::charts::tests::{pt, rgb};

        let bar = Aabb::from_ltrb(100.0, 60.0, 200.0, 80.0);
        let occupied = BarLabelHost {
            bar_rect: BarHostRect::Occupied(bar),
            own_rects: BarObstacleSpan::new(0, 1),
            bar_color: rgb(30, 58, 138),
            placement: BarLabelPlacement::Horizontal {
                placement: HorizontalLabelPlacement::Right,
                y: pt(70.0),
                inner_obstacle_x: None,
            },
            metrics: TextBlockMetrics::from_box(TextBoxMetrics {
                width: pt(20.0),
                ascent: pt(7.0),
                descent: pt(2.0),
                cap_height: pt(6.0),
            }),
            color: rgb(15, 23, 42),
        };
        // Endpoint anchor at `bar.right` matches; off-center mid-bar anchor (`bar.right - 3.0`)
        // does NOT match even though `BarHostRect::Occupied` blocks crown relocation.
        assert!(super::host_is_on_endpoint_side(occupied, 200.0, 70.0));
        assert!(!super::host_is_on_endpoint_side(occupied, 197.0, 70.0));
    }

    #[test]
    fn curved_leader_bows_upward_on_non_vertical_and_inward_toward_plot_cx_on_vertical() {
        use super::EmittedLeaderStroke;

        let theme = sample_theme();
        let resolved_vp = theme
            .resolve_viewport(ChartViewport::new(pt(400.0), pt(240.0)).unwrap())
            .unwrap();
        let metrics = CalloutMetrics::for_viewport(resolved_vp);
        let plot_aabb = Aabb::from_ltrb(0.0, 0.0, 300.0, 200.0); // plot_cx = 150.0

        // 1. Diagonal/horizontal (`dx.abs() > 1e-6`): bows strictly upward (negative Y).
        let diag = compute_leader_geometry(LeaderGeomParams {
            ax: 80.0,
            ay: 100.0,
            bx: 160.0,
            by: 100.0,
            style: CalloutStyle::Plain,
            leader_style: CalloutLeaderStyle::Curved,
            pointer: CalloutPointer::None,
            anchor_visual: CalloutAnchorVisual::None,
            series_trim_start: 0.0,
            plot_aabb,
            metrics: &metrics,
        });
        let Some(EmittedLeaderStroke::Curved { s0, c1, c2, s2 }) = diag.stroke else {
            panic!("expected Curved stroke");
        };
        assert!(
            c1.1 < s0.1 && c2.1 < s2.1,
            "diagonal/horizontal must bow upward (-y)"
        );

        // 2. Vertical (`dx == 0`) left of `plot_cx` (`ax = 80 < 150`): bows inward (+x).
        let vert_left = compute_leader_geometry(LeaderGeomParams {
            ax: 80.0,
            ay: 140.0,
            bx: 80.0,
            by: 80.0,
            style: CalloutStyle::Plain,
            leader_style: CalloutLeaderStyle::Curved,
            pointer: CalloutPointer::None,
            anchor_visual: CalloutAnchorVisual::None,
            series_trim_start: 0.0,
            plot_aabb,
            metrics: &metrics,
        });
        let Some(EmittedLeaderStroke::Curved { c1, c2, .. }) = vert_left.stroke else {
            panic!("expected Curved stroke");
        };
        assert!(c1.0 > 80.0 && c2.0 > 80.0, "left of plot_cx must bow +x");

        // 3. Vertical at `ax == plot_cx` (150.0) and right of `plot_cx` (220.0): bows -x.
        for ax in [150.0, 220.0] {
            let vert_r = compute_leader_geometry(LeaderGeomParams {
                ax,
                ay: 140.0,
                bx: ax,
                by: 80.0,
                style: CalloutStyle::Plain,
                leader_style: CalloutLeaderStyle::Curved,
                pointer: CalloutPointer::None,
                anchor_visual: CalloutAnchorVisual::None,
                series_trim_start: 0.0,
                plot_aabb,
                metrics: &metrics,
            });
            let Some(EmittedLeaderStroke::Curved { c1, c2, .. }) = vert_r.stroke else {
                panic!("expected Curved stroke");
            };
            assert!(
                c1.0 < ax && c2.0 < ax,
                "ax={ax} (>= plot_cx) must bow -x, got c1={c1:?}, c2={c2:?}"
            );
        }
    }

    #[test]
    fn curved_eight_chord_collision_catches_bow_arc_and_counts_each_obstacle_once() {
        let theme = sample_theme();
        let resolved_vp = theme
            .resolve_viewport(ChartViewport::new(pt(400.0), pt(240.0)).unwrap())
            .unwrap();
        let metrics = CalloutMetrics::for_viewport(resolved_vp);
        let plot_aabb = Aabb::from_ltrb(0.0, 0.0, 300.0, 200.0);

        // Horizontal leader from (60, 100) to (140, 100) (dist=80, bow = 0.22 * 80 = 17.6pt,
        // quad apex at y = 100 - 0.5 * 17.6 = 91.2pt).
        let curved = compute_leader_geometry(LeaderGeomParams {
            ax: 60.0,
            ay: 100.0,
            bx: 140.0,
            by: 100.0,
            style: CalloutStyle::Plain,
            leader_style: CalloutLeaderStyle::Curved,
            pointer: CalloutPointer::None,
            anchor_visual: CalloutAnchorVisual::None,
            series_trim_start: 0.0,
            plot_aabb,
            metrics: &metrics,
        });
        let straight = compute_leader_geometry(LeaderGeomParams {
            ax: 60.0,
            ay: 100.0,
            bx: 140.0,
            by: 100.0,
            style: CalloutStyle::Plain,
            leader_style: CalloutLeaderStyle::Straight,
            pointer: CalloutPointer::None,
            anchor_visual: CalloutAnchorVisual::None,
            series_trim_start: 0.0,
            plot_aabb,
            metrics: &metrics,
        });

        // Wide obstacle sitting strictly in the bowed arc (`y in [89, 94]`, spanning x=[80, 120]):
        // crosses MULTIPLE chords of the 8-chord curve yet completely misses the straight chord at y=100!
        let arc_box = Aabb::from_ltrb(80.0, 89.0, 120.0, 94.0);
        let prior_curved = curved.hard_geom.expect("expected curved hard_geom");

        let empty_series = SeriesObstacles {
            rects: Vec::new(),
            segments: Vec::new(),
            areas: Vec::new(),
        };
        let straight_hits = count_leader_crossings(
            straight.hard_geom.as_ref(),
            straight.series_geom.as_ref(),
            &[arc_box],
            &empty_series,
            &[],
        );
        assert_eq!(straight_hits, LeaderCrossings { hard: 0, series: 0 });

        let curved_hits = count_leader_crossings(
            curved.hard_geom.as_ref(),
            curved.series_geom.as_ref(),
            &[arc_box],
            &empty_series,
            &[prior_curved],
        );
        // Counts arc_box at most once (`hard == 1`) and identical prior curved leader at most once (`series == 1`).
        assert_eq!(curved_hits, LeaderCrossings { hard: 1, series: 1 });
    }

    #[test]
    fn degenerate_short_leaders_avoid_reversed_strokes_and_clamp_anchor_triangle() {
        let theme = sample_theme();
        let resolved_vp = theme
            .resolve_viewport(ChartViewport::new(pt(400.0), pt(240.0)).unwrap())
            .unwrap();
        let metrics = CalloutMetrics::for_viewport(resolved_vp);
        let plot_aabb = Aabb::from_ltrb(0.0, 0.0, 300.0, 200.0);

        // 1. Coincident endpoints (`dist == 0 <= 1e-6`): omits stroke, geoms, and anchor triangle.
        let zero = compute_leader_geometry(LeaderGeomParams {
            ax: 100.0,
            ay: 100.0,
            bx: 100.0,
            by: 100.0,
            style: CalloutStyle::Plain,
            leader_style: CalloutLeaderStyle::Curved,
            pointer: CalloutPointer::Anchor,
            anchor_visual: CalloutAnchorVisual::PointerTriangle,
            series_trim_start: metrics.trim_start,
            plot_aabb,
            metrics: &metrics,
        });
        assert!(zero.stroke.is_none());
        assert!(zero.hard_geom.is_none());
        assert!(zero.series_geom.is_none());
        assert!(zero.anchor_triangle.is_none());

        // 2. Very short distance (`dist = 3.0pt < anchor_ptr_len = 5.0pt`): triangle clamps to
        //    length 3.0pt (`min(pointer_len, dist)`) while leader stroke is omitted (`t_end <= t_start + 1e-4`).
        let short = compute_leader_geometry(LeaderGeomParams {
            ax: 100.0,
            ay: 100.0,
            bx: 103.0,
            by: 100.0,
            style: CalloutStyle::Plain,
            leader_style: CalloutLeaderStyle::Curved,
            pointer: CalloutPointer::Anchor,
            anchor_visual: CalloutAnchorVisual::PointerTriangle,
            series_trim_start: metrics.trim_start,
            plot_aabb,
            metrics: &metrics,
        });
        assert!(
            short.stroke.is_none(),
            "short span must not emit reversed stroke"
        );
        let tri = short
            .anchor_triangle
            .expect("clamped triangle still emitted");
        let tip = tri.vertices[0];
        let base_mid_x = 0.5 * (tri.vertices[1].0 + tri.vertices[2].0);
        let base_mid_y = 0.5 * (tri.vertices[1].1 + tri.vertices[2].1);
        let tri_len = (base_mid_x - tip.0).hypot(base_mid_y - tip.1);
        assert!(
            (tri_len - 3.0).abs() < 1e-6,
            "triangle length clamped to dist=3.0, got {tri_len}"
        );
    }

    #[test]
    fn anchor_pointer_triangle_hits_hard_obstacles_in_crown_and_audit() {
        let vp = Aabb::from_ltrb(0.0, 0.0, 300.0, 200.0);
        let tri_aabb = Aabb::from_ltrb(95.0, 77.0, 102.0, 83.0);
        let placed = PlacedCallout {
            text: "Tip".to_owned(),
            anchor: PlacedCalloutAnchor::PointerTriangle(tri_aabb),
            card_aabb: Aabb::from_ltrb(130.0, 40.0, 170.0, 56.0),
            card_hard_obs_idx: 1,
            leader: Some(CalloutLeaderGeom::straight(Segment2D {
                x1: 102.0,
                y1: 77.0,
                x2: 130.0,
                y2: 56.0,
            })),
            card_series_overlap_score: 0.0,
            viewport_overflow_area: 0.0,
        };
        let dot_r = callout_dot_outer_radius_pt(false);

        // Obstacle hitting ONLY the anchor triangle (misses leader and card).
        let hits_tri = Aabb::from_ltrb(90.0, 78.0, 97.0, 82.0);
        assert!(crown_hits_prior_callout(
            hits_tri,
            std::slice::from_ref(&placed),
            dot_r
        ));

        let mut out = OverlayMarksOutcome::default();
        audit_placed_callouts(
            &[placed],
            &[hits_tri, Aabb::from_ltrb(130.0, 40.0, 170.0, 56.0)],
            HardObstacleRanges {
                legend_end: 0,
                axis_end: 0,
            },
            vp,
            false,
            &mut out,
        );
        assert_eq!(out.callout_leader_or_anchor_overlaps.count(), 1);
        assert_eq!(out.callout_leader_or_anchor_overlaps.suffix(), " [\"Tip\"]");
    }

    #[test]
    fn lollipop_scenario_4_compact_diagonal_callout_clears_lollipop_dot_corner() {
        let theme = sample_theme();
        let compact_vp = theme
            .resolve_viewport(ChartViewport::new(pt(220.0), pt(130.0)).unwrap())
            .unwrap();
        assert!(compact_vp.is_compact);
        let metrics = CalloutMetrics::for_viewport(compact_vp);
        assert!((metrics.trim_start - 5.2).abs() < 1e-12);

        let outer_r = super::max_stem_dot_outer_radius_pt(true); // 3.625pt
        let dot_aabb = Aabb::from_ltrb(
            100.0 - outer_r,
            100.0 - outer_r,
            100.0 + outer_r,
            100.0 + outer_r,
        );
        let series_obs = SeriesObstacles {
            rects: vec![dot_aabb],
            segments: Vec::new(),
            areas: Vec::new(),
        };
        let plot_aabb = Aabb::from_ltrb(0.0, 0.0, 220.0, 130.0);

        // 45-degree diagonal leader exiting a compact lollipop dot clears corner `3.625 * sqrt(2) = 5.1265pt`
        // with `metrics.trim_start == 5.2pt` (0 series crossings), whereas old `5.1pt` would collide!
        let diag_ok = compute_leader_geometry(LeaderGeomParams {
            ax: 100.0,
            ay: 100.0,
            bx: 124.0,
            by: 76.0,
            style: CalloutStyle::Plain,
            leader_style: CalloutLeaderStyle::Straight,
            pointer: CalloutPointer::None,
            anchor_visual: CalloutAnchorVisual::None,
            series_trim_start: metrics.trim_start,
            plot_aabb,
            metrics: &metrics,
        });
        let res_ok = count_leader_crossings(
            diag_ok.hard_geom.as_ref(),
            diag_ok.series_geom.as_ref(),
            &[],
            &series_obs,
            &[],
        );
        assert_eq!(res_ok.series, 0);

        let diag_old_trim = compute_leader_geometry(LeaderGeomParams {
            ax: 100.0,
            ay: 100.0,
            bx: 124.0,
            by: 76.0,
            style: CalloutStyle::Plain,
            leader_style: CalloutLeaderStyle::Straight,
            pointer: CalloutPointer::None,
            anchor_visual: CalloutAnchorVisual::None,
            series_trim_start: 5.1,
            plot_aabb,
            metrics: &metrics,
        });
        let res_old = count_leader_crossings(
            diag_old_trim.hard_geom.as_ref(),
            diag_old_trim.series_geom.as_ref(),
            &[],
            &series_obs,
            &[],
        );
        assert_eq!(
            res_old.series, 1,
            "old 5.1pt clearance must hit the 5.1265pt compact dot corner"
        );
    }

    #[test]
    fn phase2_label_pointer_geometry_orientation_clamping_winding_and_tip_attachment() {
        use super::{
            CandidateScoringEnv, EmittedLeaderStroke, LabelPointerSide, candidate_box_size,
            compute_label_pointer_geom, score_callout_candidates,
        };
        use crate::charts::marks::common::CanvasMarkEnv;

        let theme = sample_theme();
        let resolved_vp = theme
            .resolve_viewport(ChartViewport::new(pt(420.0), pt(260.0)).unwrap())
            .unwrap();
        let metrics = CalloutMetrics::for_viewport(resolved_vp);
        let plot_aabb = Aabb::from_ltrb(40.0, 20.0, 380.0, 220.0);
        let viewport_aabb = Aabb::from_ltrb(0.0, 0.0, 420.0, 260.0);

        let check_pointer_invariants =
            |eff: Aabb, lp: super::LabelPointerGeom, side: LabelPointerSide| {
                // 1. `content_box` stays strictly inside `eff` (zero FP overshoot).
                assert!(lp.content_box.left >= eff.left && lp.content_box.right <= eff.right);
                assert!(lp.content_box.top >= eff.top && lp.content_box.bottom <= eff.bottom);
                // 2. `vertices[2] == tip` and every vertex lies inside `eff`.
                assert_eq!(lp.vertices[2], lp.tip);
                for (vx, vy) in lp.vertices {
                    assert!(
                        vx >= eff.left && vx <= eff.right && vy >= eff.top && vy <= eff.bottom,
                        "vertex ({vx}, {vy}) outside eff {eff:?} for {side:?}"
                    );
                }
                // 3. Clockwise winding in top-down screen coords: `(v1 - v0) x (v2 - v0) > 0`.
                let [v0, v1, v2] = lp.vertices;
                let cross = (v1.0 - v0.0) * (v2.1 - v0.1) - (v1.1 - v0.1) * (v2.0 - v0.0);
                assert!(
                    cross > 0.0,
                    "expected clockwise winding for {side:?}, got cross={cross}"
                );
                // 4. Tip pins directly to carrying `eff` edge & points outward from base.
                match side {
                    LabelPointerSide::Bottom => {
                        assert_eq!(lp.tip.1, eff.bottom);
                        assert!(v0.1 < lp.tip.1 && v1.1 < lp.tip.1);
                        assert!(lp.content_box.bottom < v0.1);
                    }
                    LabelPointerSide::Top => {
                        assert_eq!(lp.tip.1, eff.top);
                        assert!(v0.1 > lp.tip.1 && v1.1 > lp.tip.1);
                        assert!(lp.content_box.top > v0.1);
                    }
                    LabelPointerSide::Left => {
                        assert_eq!(lp.tip.0, eff.left);
                        assert!(v0.0 > lp.tip.0 && v1.0 > lp.tip.0);
                        assert!(lp.content_box.left > v0.0);
                    }
                    LabelPointerSide::Right => {
                        assert_eq!(lp.tip.0, eff.right);
                        assert!(v0.0 < lp.tip.0 && v1.0 < lp.tip.0);
                        assert!(lp.content_box.right < v0.0);
                    }
                }
            };

        // 1. All 8 directions with normal and narrow cards + straight & curved leader attachment.
        let ax = 200.0;
        let ay = 120.0;
        for (content_w, content_h) in [(64.0, 18.0), (2.5, 10.0), (40.0, 3.0)] {
            for dir in CalloutDirection::ALL {
                let side = LabelPointerSide::for_direction(dir);
                let (eff_w, eff_h) =
                    candidate_box_size(content_w, content_h, CalloutPointer::Label, dir, &metrics);
                let eff = dir.place_box(ax, ay, metrics.tiers[0], eff_w, eff_h);
                let lp =
                    compute_label_pointer_geom(eff, side, ax, ay, content_w, content_h, &metrics);
                check_pointer_invariants(eff, lp, side);

                // Verify exact pointer center clamping and horizontal shift toward `ax` on
                // Bottom/Top diagonals (including narrow cards where `content_w <= 2 * half_w`),
                // plus unclamped cardinal parity on N/S/E/W.
                let hw = metrics.label_ptr_half_w;
                let eff_cx = 0.5 * (eff.left + eff.right);
                match dir {
                    CalloutDirection::N => {
                        assert!((lp.tip.0 - ax).abs() < 1e-12);
                        assert!((lp.tip.1 - eff.bottom).abs() < 1e-12);
                    }
                    CalloutDirection::S => {
                        assert!((lp.tip.0 - ax).abs() < 1e-12);
                        assert!((lp.tip.1 - eff.top).abs() < 1e-12);
                    }
                    CalloutDirection::NE | CalloutDirection::SE => {
                        let expected_x = ax.clamp(eff.left + hw, eff.right - hw);
                        assert!(
                            (lp.tip.0 - expected_x).abs() < 1e-12,
                            "{dir:?}: expected tip.x={expected_x}, got {}",
                            lp.tip.0
                        );
                        if content_w > 2.0 * hw {
                            assert!(
                                lp.tip.0 < eff_cx,
                                "{dir:?}: expected tip.x ({}) < eff_cx ({eff_cx}) toward ax={ax}",
                                lp.tip.0
                            );
                        } else {
                            assert!((lp.tip.0 - eff_cx).abs() < 1e-12);
                        }
                    }
                    CalloutDirection::NW | CalloutDirection::SW => {
                        let expected_x = ax.clamp(eff.left + hw, eff.right - hw);
                        assert!(
                            (lp.tip.0 - expected_x).abs() < 1e-12,
                            "{dir:?}: expected tip.x={expected_x}, got {}",
                            lp.tip.0
                        );
                        if content_w > 2.0 * hw {
                            assert!(
                                lp.tip.0 > eff_cx,
                                "{dir:?}: expected tip.x ({}) > eff_cx ({eff_cx}) toward ax={ax}",
                                lp.tip.0
                            );
                        } else {
                            assert!((lp.tip.0 - eff_cx).abs() < 1e-12);
                        }
                    }
                    CalloutDirection::E => {
                        assert!((lp.tip.0 - eff.left).abs() < 1e-12);
                        assert!((lp.tip.1 - ay).abs() < 1e-12);
                    }
                    CalloutDirection::W => {
                        assert!((lp.tip.0 - eff.right).abs() < 1e-12);
                        assert!((lp.tip.1 - ay).abs() < 1e-12);
                    }
                }

                // Both Card and Plain with CalloutPointer::Label attach leader directly to `lp.tip`
                // (`end_trim == 0.0`) on both Straight and Curved leaders without crossing `content_box`.
                for style in [CalloutStyle::Card, CalloutStyle::Plain] {
                    for leader_style in [CalloutLeaderStyle::Straight, CalloutLeaderStyle::Curved] {
                        let leader = compute_leader_geometry(LeaderGeomParams {
                            ax,
                            ay,
                            bx: lp.tip.0,
                            by: lp.tip.1,
                            style,
                            leader_style,
                            pointer: CalloutPointer::Label,
                            anchor_visual: super::stage0_anchor_visual(
                                style,
                                CalloutPointer::Label,
                            ),
                            series_trim_start: metrics.trim_start,
                            plot_aabb,
                            metrics: &metrics,
                        });
                        let end_pt = match leader.stroke.expect("expected emitted leader") {
                            EmittedLeaderStroke::Straight { end, .. } => end,
                            EmittedLeaderStroke::Curved { s2, .. } => s2,
                        };
                        assert!(
                            (end_pt.0 - lp.tip.0).hypot(end_pt.1 - lp.tip.1) < 1e-9,
                            "leader end {end_pt:?} != tip {:?} for {dir:?}/{style:?}/{leader_style:?}",
                            lp.tip
                        );
                        let hard = leader.hard_geom.expect("expected hard_geom");
                        assert!(
                            !hard.overlaps_rect_interior(lp.content_box),
                            "leader crossed content_box for {dir:?}/{style:?}/{leader_style:?}"
                        );
                    }
                }
            }
        }

        // 2. Plain + None/Anchor preserves `plain_leader_gap`, whereas Plain + Label uses `end_trim = 0`.
        for (ptr, expected_gap) in [
            (CalloutPointer::None, metrics.plain_leader_gap),
            (CalloutPointer::Anchor, metrics.plain_leader_gap),
            (CalloutPointer::Label, 0.0),
        ] {
            let leader = compute_leader_geometry(LeaderGeomParams {
                ax: 100.0,
                ay: 100.0,
                bx: 100.0,
                by: 70.0,
                style: CalloutStyle::Plain,
                leader_style: CalloutLeaderStyle::Straight,
                pointer: ptr,
                anchor_visual: CalloutAnchorVisual::None,
                series_trim_start: 0.0,
                plot_aabb,
                metrics: &metrics,
            });
            let Some(EmittedLeaderStroke::Straight { end, .. }) = leader.stroke else {
                panic!("expected straight leader");
            };
            assert!((end.1 - (70.0 + expected_gap)).abs() < 1e-9);
        }

        // 3. Clamped N/S near left edge shift pointer horizontally toward ax inside
        //    [eff.left + hw, eff.right - hw]; clamped E/W near top edge shift pointer vertically
        //    toward ay inside [eff.top + hw, eff.bottom - hw] (covering both boundary saturation
        //    and interior tracking).
        let empty_series = SeriesObstacles::default();
        let families = ["Instrument Sans"];
        let env = CanvasMarkEnv {
            plot_aabb,
            viewport_aabb,
            family_refs: &families,
            series_obstacles: &empty_series,
        };
        let scoring = CandidateScoringEnv {
            content_w: 110.0,
            content_h: 18.0,
            style: CalloutStyle::Card,
            leader_style: CalloutLeaderStyle::Straight,
            pointer: CalloutPointer::Label,
            metrics: &metrics,
            is_compact: false,
            canvas_env: env,
            series_obstacles: &empty_series,
            placed_leaders: &[],
        };
        let clamped_n = score_callout_candidates(
            pt(44.0),
            pt(120.0),
            CalloutAnchorVisual::Dot,
            metrics.trim_start,
            &[],
            &scoring,
        )
        .expect("expected clamped N placement");
        let lp_n = clamped_n.label_pointer.expect("expected label_pointer");
        check_pointer_invariants(clamped_n.card_aabb, lp_n, LabelPointerSide::Bottom);
        let card_cx = 0.5 * (clamped_n.card_aabb.left + clamped_n.card_aabb.right);
        assert!(
            lp_n.tip.0 < card_cx - 20.0,
            "clamped N tip ({}) must shift left toward ax=44 away from card center ({card_cx})",
            lp_n.tip.0
        );
        let expected_x = 44.0_f64.clamp(
            clamped_n.card_aabb.left + metrics.label_ptr_half_w,
            clamped_n.card_aabb.right - metrics.label_ptr_half_w,
        );
        assert!((lp_n.tip.0 - expected_x).abs() < 1e-9);

        // Clamped S (`LabelPointerSide::Top`) near top-left with E/SE blocked: horizontal shift
        // tracks interior `ax = 44.0` strictly inside `(eff.left + hw, card_cx)`.
        let block_e_se = [Aabb::from_ltrb(50.0, 20.0, 380.0, 37.0)];
        let clamped_s = score_callout_candidates(
            pt(44.0),
            pt(24.0),
            CalloutAnchorVisual::Dot,
            metrics.trim_start,
            &block_e_se,
            &scoring,
        )
        .expect("expected clamped S placement");
        let lp_s = clamped_s.label_pointer.expect("expected label_pointer");
        check_pointer_invariants(clamped_s.card_aabb, lp_s, LabelPointerSide::Top);
        let s_card_cx = 0.5 * (clamped_s.card_aabb.left + clamped_s.card_aabb.right);
        assert!(
            lp_s.tip.0 < s_card_cx - 20.0,
            "clamped S tip ({}) must shift left toward ax=44 away from card center ({s_card_cx})",
            lp_s.tip.0
        );
        let expected_s_x = 44.0_f64.clamp(
            clamped_s.card_aabb.left + metrics.label_ptr_half_w,
            clamped_s.card_aabb.right - metrics.label_ptr_half_w,
        );
        assert!((lp_s.tip.0 - expected_s_x).abs() < 1e-9);

        // Clamped E (`LabelPointerSide::Left`) near top-left edge at both saturated (`ay = 21`)
        // and interior (`ay = 24`) vertical anchor offsets.
        for ay_e in [21.0_f64, 24.0_f64] {
            let clamped_e = score_callout_candidates(
                pt(44.0),
                pt(ay_e as f32),
                CalloutAnchorVisual::Dot,
                metrics.trim_start,
                &[],
                &scoring,
            )
            .expect("expected clamped E placement");
            let lp_e = clamped_e.label_pointer.expect("expected label_pointer");
            check_pointer_invariants(clamped_e.card_aabb, lp_e, LabelPointerSide::Left);
            let card_cy = 0.5 * (clamped_e.card_aabb.top + clamped_e.card_aabb.bottom);
            assert!(
                lp_e.tip.1 < card_cy,
                "clamped E (ay={ay_e}) tip.y ({}) must shift upward toward ay away from card center ({card_cy})",
                lp_e.tip.1
            );
            let expected_y = ay_e.clamp(
                clamped_e.card_aabb.top + metrics.label_ptr_half_w,
                clamped_e.card_aabb.bottom - metrics.label_ptr_half_w,
            );
            assert!(
                (lp_e.tip.1 - expected_y).abs() < 1e-9,
                "clamped E (ay={ay_e}): expected tip.y={expected_y}, got {}",
                lp_e.tip.1
            );
        }

        // Clamped W (`LabelPointerSide::Right`) near top-right edge at both saturated (`ay = 21`)
        // and interior (`ay = 24`) vertical anchor offsets.
        for ay_w in [21.0_f64, 24.0_f64] {
            let clamped_w = score_callout_candidates(
                pt(376.0),
                pt(ay_w as f32),
                CalloutAnchorVisual::Dot,
                metrics.trim_start,
                &[],
                &scoring,
            )
            .expect("expected clamped W placement");
            let lp_w = clamped_w.label_pointer.expect("expected label_pointer");
            check_pointer_invariants(clamped_w.card_aabb, lp_w, LabelPointerSide::Right);
            let card_cy = 0.5 * (clamped_w.card_aabb.top + clamped_w.card_aabb.bottom);
            assert!(
                lp_w.tip.1 < card_cy,
                "clamped W (ay={ay_w}) tip.y ({}) must shift upward toward ay away from card center ({card_cy})",
                lp_w.tip.1
            );
            let expected_y = ay_w.clamp(
                clamped_w.card_aabb.top + metrics.label_ptr_half_w,
                clamped_w.card_aabb.bottom - metrics.label_ptr_half_w,
            );
            assert!(
                (lp_w.tip.1 - expected_y).abs() < 1e-9,
                "clamped W (ay={ay_w}): expected tip.y={expected_y}, got {}",
                lp_w.tip.1
            );
        }
    }
}
