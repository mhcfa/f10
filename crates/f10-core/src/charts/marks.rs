//! Pure-Rust Cartesian overlay marks (`referenceLine`, `callout`) and shared collision/geometry engine.

use std::cmp::Ordering;
use std::f64::consts::FRAC_1_SQRT_2;

use crate::charts::cartesian::CartesianPlotContext;
use crate::charts::scales::normalize_f64_zero;
use crate::charts::scene::{
    ChartClipState, ChartDiagnostic, ChartError, ChartPrimitive, ChartStroke, ChartText,
    ChartTextAnchor, ChartTextBaseline, ChartViewport, TextBoxMetrics, chart_text_aabb,
    point_from_f64, pt_from_f64, pt_non_neg_from_f64,
};
use crate::diagnostic::{DiagnosticCode, Severity};
use crate::geometry::{Point, Pt, Rect};
use crate::spec::{Rgba, StrokeStyle};
use crate::text::TextMeasureStyle;

const REF_LINE_WIDTH_REGULAR_PT: f64 = 1.0;
const REF_LINE_WIDTH_COMPACT_PT: f64 = 0.75;
const REF_LINE_LABEL_BREAK_PAD_X_PT: f64 = 1.5;
const REF_LINE_LABEL_BREAK_PAD_Y_PT: f64 = 0.5;
const REF_LABEL_X_INSET_PT: f64 = 4.0;
const REF_LABEL_GAP_REGULAR_PT: f64 = 3.0;
const REF_LABEL_GAP_COMPACT_PT: f64 = 2.5;
const REF_LABEL_WEIGHT: u16 = 500;

const LABEL_BACKDROP_PAD_X_REGULAR_PT: f64 = 2.5;
const LABEL_BACKDROP_PAD_X_COMPACT_PT: f64 = 2.0;
const LABEL_BACKDROP_PAD_Y_REGULAR_PT: f64 = 0.75;
const LABEL_BACKDROP_PAD_Y_COMPACT_PT: f64 = 0.5;
const LABEL_BACKDROP_RADIUS_PT: f64 = 1.5;

const CALLOUT_TIERS_REGULAR_PT: [f64; 3] = [14.0, 28.0, 44.0];
const CALLOUT_TIERS_COMPACT_PT: [f64; 3] = [10.0, 20.0, 32.0];
const CALLOUT_DOT_RADIUS_REGULAR_PT: f64 = 2.5;
const CALLOUT_DOT_RADIUS_COMPACT_PT: f64 = 2.0;
const CALLOUT_ANCHOR_CLEARANCE_REGULAR_PT: f64 = 5.2;
const CALLOUT_ANCHOR_CLEARANCE_COMPACT_PT: f64 = 4.5;
const CALLOUT_LEADER_STROKE_PT: f64 = 0.75;
const CALLOUT_HALO_STROKE_PT: f64 = 0.75;
const CALLOUT_CARD_STROKE_PT: f64 = 0.75;
const CALLOUT_CARD_RADIUS_PT: f64 = 2.0;
const CALLOUT_CARD_PAD_X_REGULAR_PT: f64 = 6.0;
const CALLOUT_CARD_PAD_X_COMPACT_PT: f64 = 4.5;
const CALLOUT_CARD_PAD_Y_REGULAR_PT: f64 = 3.5;
const CALLOUT_CARD_PAD_Y_COMPACT_PT: f64 = 2.5;
const CALLOUT_TEXT_WEIGHT: u16 = 500;

const HARD_OBSTACLE_OVERLAP_WEIGHT: f64 = 10.0;
const SERIES_SEGMENT_OVERLAP_WEIGHT: f64 = 2.0;
const COLLINEAR_EPS: f64 = 1e-9;

/// Bound value-axis horizontal reference-line overlay mark.
#[derive(Debug, Clone, PartialEq)]
pub struct ReferenceLineMark {
    pub value: f64,
    pub label: Option<String>,
    pub color: Option<Rgba>,
    pub line_style: Option<StrokeStyle>,
}

/// Bound targeted point callout overlay mark anchored at `(category_index, value)`.
#[derive(Debug, Clone, PartialEq)]
pub struct CalloutMark {
    pub category_index: usize,
    pub value: f64,
    pub text: String,
    pub color: Option<Rgba>,
}

/// Bound Cartesian chart overlay mark.
#[derive(Debug, Clone, PartialEq)]
pub enum ChartMark {
    ReferenceLine(ReferenceLineMark),
    Callout(CalloutMark),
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

/// Series geometry obstacles supplied by Cartesian presets to callout placement.
#[derive(Debug, Clone, Default)]
pub(crate) struct SeriesObstacles {
    pub rects: Vec<Aabb>,
    pub segments: Vec<Segment2D>,
}

/// Overlay mark rendering summary consumed by unified collision diagnostics.
#[derive(Debug, Clone, Default)]
pub(crate) struct OverlayMarksOutcome {
    pub ref_label_boxes: Vec<Rect>,
    pub callout_overlap_count: usize,
    pub callout_out_of_bounds_count: usize,
    pub clip_state: ChartClipState,
}

/// Collects normalized finite value-axis domain values from all overlay marks.
pub fn collect_mark_domain_values(marks: &[ChartMark]) -> Result<Vec<f64>, ChartError> {
    let mut out = Vec::with_capacity(marks.len());
    for (idx, mark) in marks.iter().enumerate() {
        let val = match mark {
            ChartMark::ReferenceLine(rl) => rl.value,
            ChartMark::Callout(co) => co.value,
        };
        if !val.is_finite() {
            return Err(ChartError::InvalidInput {
                field: "marks",
                message: format!("marks[{idx}].value must be finite (got {val})"),
            });
        }
        out.push(normalize_f64_zero(val));
    }
    Ok(out)
}

/// Validates programmatic `ChartMark` entries against `category_count` and text hygiene rules.
pub(crate) fn validate_marks(marks: &[ChartMark], category_count: usize) -> Result<(), ChartError> {
    for (idx, mark) in marks.iter().enumerate() {
        match mark {
            ChartMark::ReferenceLine(rl) => {
                if !rl.value.is_finite() {
                    return Err(ChartError::InvalidInput {
                        field: "marks",
                        message: format!("marks[{idx}].value must be finite (got {})", rl.value),
                    });
                }
                if let Some(label) = &rl.label {
                    validate_mark_text(label, idx, "label")?;
                }
            }
            ChartMark::Callout(co) => {
                if co.category_index >= category_count {
                    return Err(ChartError::InvalidInput {
                        field: "marks",
                        message: format!(
                            "marks[{idx}].category_index ({}) out of range for {category_count} categories",
                            co.category_index
                        ),
                    });
                }
                if !co.value.is_finite() {
                    return Err(ChartError::InvalidInput {
                        field: "marks",
                        message: format!("marks[{idx}].value must be finite (got {})", co.value),
                    });
                }
                validate_mark_text(&co.text, idx, "text")?;
            }
        }
    }
    Ok(())
}

fn validate_mark_text(raw: &str, idx: usize, field_name: &str) -> Result<(), ChartError> {
    if let Some(ctrl) = raw.chars().find(|ch| ch.is_control()) {
        return Err(ChartError::InvalidInput {
            field: "marks",
            message: format!(
                "marks[{idx}].{field_name} contains forbidden control character U+{:04X}",
                u32::from(ctrl)
            ),
        });
    }
    if raw.trim().is_empty() {
        return Err(ChartError::InvalidInput {
            field: "marks",
            message: format!("marks[{idx}].{field_name} must not be blank"),
        });
    }
    Ok(())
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
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RefLabelSlot {
    RightAbove,
    LeftAbove,
    RightBelow,
    LeftBelow,
}

impl RefLabelSlot {
    const ALL: [Self; 4] = [
        Self::RightAbove,
        Self::LeftAbove,
        Self::RightBelow,
        Self::LeftBelow,
    ];

    fn geometry(
        self,
        plot_aabb: Aabb,
        y_f64: f64,
        ref_gap: f64,
    ) -> Result<(Point, ChartTextAnchor, ChartTextBaseline), ChartError> {
        let (x, y, anchor, baseline) = match self {
            Self::RightAbove => (
                plot_aabb.right - REF_LABEL_X_INSET_PT,
                y_f64 - ref_gap,
                ChartTextAnchor::End,
                ChartTextBaseline::Alphabetic,
            ),
            Self::LeftAbove => (
                plot_aabb.left + REF_LABEL_X_INSET_PT,
                y_f64 - ref_gap,
                ChartTextAnchor::Start,
                ChartTextBaseline::Alphabetic,
            ),
            Self::RightBelow => (
                plot_aabb.right - REF_LABEL_X_INSET_PT,
                y_f64 + ref_gap,
                ChartTextAnchor::End,
                ChartTextBaseline::Hanging,
            ),
            Self::LeftBelow => (
                plot_aabb.left + REF_LABEL_X_INSET_PT,
                y_f64 + ref_gap,
                ChartTextAnchor::Start,
                ChartTextBaseline::Hanging,
            ),
        };
        Ok((
            Point {
                x: pt_from_f64("ref_label.x", x)?,
                y: pt_from_f64("ref_label.y", y)?,
            },
            anchor,
            baseline,
        ))
    }
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct LabelSlotScore {
    pub viewport_overflow_area: f64,
    pub plot_outside_area: f64,
    pub hard_overlap_area: f64,
    pub series_overlap_score: f64,
    pub slot_idx: usize,
}

impl LabelSlotScore {
    pub(crate) fn cmp_lex(&self, other: &Self) -> Ordering {
        normalize_f64_zero(self.viewport_overflow_area)
            .total_cmp(&normalize_f64_zero(other.viewport_overflow_area))
            .then_with(|| {
                normalize_f64_zero(self.plot_outside_area)
                    .total_cmp(&normalize_f64_zero(other.plot_outside_area))
            })
            .then_with(|| {
                normalize_f64_zero(self.hard_overlap_area)
                    .total_cmp(&normalize_f64_zero(other.hard_overlap_area))
            })
            .then_with(|| {
                normalize_f64_zero(self.series_overlap_score)
                    .total_cmp(&normalize_f64_zero(other.series_overlap_score))
            })
            .then_with(|| self.slot_idx.cmp(&other.slot_idx))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct LeaderCrossings {
    hard: usize,
    series: usize,
}

pub(crate) fn compute_hard_overlap_area(cand: Aabb, hard_obstacles: &[Aabb]) -> f64 {
    let mut overlap = 0.0_f64;
    for &obs in hard_obstacles {
        overlap += cand.overlap_area(obs);
    }
    overlap
}

pub(crate) fn compute_series_overlap_score(cand: Aabb, series_obstacles: &SeriesObstacles) -> f64 {
    let mut score = 0.0_f64;
    for &rect in &series_obstacles.rects {
        score += cand.overlap_area(rect);
    }
    for &seg in &series_obstacles.segments {
        score += segment_interior_overlap_length(seg, cand) * SERIES_SEGMENT_OVERLAP_WEIGHT;
    }
    score
}

/// Expands a label text AABB into its opaque backdrop pill bounds for occluded labels.
pub(crate) fn expand_label_backdrop(cand: Aabb, is_compact: bool) -> Aabb {
    let (pad_x, pad_y) = if is_compact {
        (
            LABEL_BACKDROP_PAD_X_COMPACT_PT,
            LABEL_BACKDROP_PAD_Y_COMPACT_PT,
        )
    } else {
        (
            LABEL_BACKDROP_PAD_X_REGULAR_PT,
            LABEL_BACKDROP_PAD_Y_REGULAR_PT,
        )
    };
    cand.expand(pad_x, pad_y)
}

/// Scores a candidate in-plot label slot, accounting for backdrop expansion when series overlap > 0.
pub(crate) fn score_label_slot(
    cand: Aabb,
    viewport_aabb: Aabb,
    plot_aabb: Aabb,
    hard_obstacles: &[Aabb],
    series_obstacles: &SeriesObstacles,
    is_compact: bool,
    slot_idx: usize,
) -> (Aabb, bool, LabelSlotScore) {
    let series_overlap_score = compute_series_overlap_score(cand, series_obstacles);
    let needs_backdrop = series_overlap_score > 0.0;
    let effective = if needs_backdrop {
        expand_label_backdrop(cand, is_compact)
    } else {
        cand
    };
    let score = LabelSlotScore {
        viewport_overflow_area: effective.outside_area(viewport_aabb),
        plot_outside_area: effective.outside_area(plot_aabb),
        hard_overlap_area: compute_hard_overlap_area(effective, hard_obstacles),
        series_overlap_score,
        slot_idx,
    };
    (effective, needs_backdrop, score)
}

/// Emits a tight opaque rounded backdrop pill directly behind an occluded in-plot text label.
pub(crate) fn emit_label_backdrop(
    primitives: &mut Vec<ChartPrimitive>,
    rect: Rect,
    fill: Rgba,
) -> Result<(), ChartError> {
    primitives.push(ChartPrimitive::Rect {
        rect,
        radius: pt_non_neg_from_f64("label_backdrop.radius", LABEL_BACKDROP_RADIUS_PT)?,
        fill: Some(fill),
        stroke: None,
    });
    Ok(())
}

/// Emits horizontal reference-line segments across `[plot_left, plot_right]`, breaking around any
/// label box whose vertical extent intersects the stroke band.
fn emit_reference_line_segments<'a>(
    clipped_primitives: &mut Vec<ChartPrimitive>,
    plot_aabb: Aabb,
    y_pt: Pt,
    y_f64: f64,
    stroke: ChartStroke,
    ref_stroke_w: f64,
    label_boxes: impl Iterator<Item = &'a Rect>,
) -> Result<(), ChartError> {
    let band_half = 0.5 * ref_stroke_w + REF_LINE_LABEL_BREAK_PAD_Y_PT;
    let band_top = y_f64 - band_half;
    let band_bottom = y_f64 + band_half;

    let mut gaps: Vec<(f64, f64)> = Vec::new();
    for &rect in label_boxes {
        let lb = Aabb::from_rect(rect);
        if lb.bottom > band_top && lb.top < band_bottom {
            let start =
                (lb.left - REF_LINE_LABEL_BREAK_PAD_X_PT).clamp(plot_aabb.left, plot_aabb.right);
            let end =
                (lb.right + REF_LINE_LABEL_BREAK_PAD_X_PT).clamp(plot_aabb.left, plot_aabb.right);
            if end > start {
                gaps.push((start, end));
            }
        }
    }

    if gaps.is_empty() {
        clipped_primitives.push(ChartPrimitive::Line {
            start: Point {
                x: pt_from_f64("ref_line.left", plot_aabb.left)?,
                y: y_pt,
            },
            end: Point {
                x: pt_from_f64("ref_line.right", plot_aabb.right)?,
                y: y_pt,
            },
            stroke,
        });
        return Ok(());
    }

    gaps.sort_by(|a, b| a.0.total_cmp(&b.0).then_with(|| a.1.total_cmp(&b.1)));
    let mut cursor = plot_aabb.left;
    for (gap_start, gap_end) in gaps {
        if gap_start > cursor {
            let start_x = pt_from_f64("ref_line.seg_start", cursor)?;
            let end_x = pt_from_f64("ref_line.seg_end", gap_start)?;
            if end_x.get() > start_x.get() {
                clipped_primitives.push(ChartPrimitive::Line {
                    start: Point {
                        x: start_x,
                        y: y_pt,
                    },
                    end: Point { x: end_x, y: y_pt },
                    stroke,
                });
            }
        }
        cursor = cursor.max(gap_end);
    }
    if plot_aabb.right > cursor {
        let start_x = pt_from_f64("ref_line.seg_start", cursor)?;
        let end_x = pt_from_f64("ref_line.seg_end", plot_aabb.right)?;
        if end_x.get() > start_x.get() {
            clipped_primitives.push(ChartPrimitive::Line {
                start: Point {
                    x: start_x,
                    y: y_pt,
                },
                end: Point { x: end_x, y: y_pt },
                stroke,
            });
        }
    }
    Ok(())
}

#[derive(Debug, Clone, Copy)]
struct CalloutScore {
    viewport_overflow_area: f64,
    residual_overlap_score: f64,
    leader_crossings: LeaderCrossings,
    plot_outside_area: f64,
    tier_idx: usize,
    dir_idx: usize,
}

impl CalloutScore {
    fn cmp_lex(&self, other: &Self) -> Ordering {
        normalize_f64_zero(self.viewport_overflow_area)
            .total_cmp(&normalize_f64_zero(other.viewport_overflow_area))
            .then_with(|| {
                normalize_f64_zero(self.residual_overlap_score)
                    .total_cmp(&normalize_f64_zero(other.residual_overlap_score))
            })
            .then_with(|| self.leader_crossings.cmp(&other.leader_crossings))
            .then_with(|| {
                normalize_f64_zero(self.plot_outside_area)
                    .total_cmp(&normalize_f64_zero(other.plot_outside_area))
            })
            .then_with(|| self.tier_idx.cmp(&other.tier_idx))
            .then_with(|| self.dir_idx.cmp(&other.dir_idx))
    }
}

/// Renders all overlay marks (`referenceLine` then `callout`) into `ctx`.
fn render_overlay_marks(
    ctx: &mut CartesianPlotContext<'_>,
    marks: &[ChartMark],
    primary_label_boxes: &[Rect],
    series_obstacles: &SeriesObstacles,
) -> Result<OverlayMarksOutcome, ChartError> {
    if marks.is_empty() {
        return Ok(OverlayMarksOutcome::default());
    }

    let (d_min, d_max) = ctx.value_scale.domain();
    let plot_aabb = Aabb::from_rect(ctx.plot_box);
    let viewport_aabb = Aabb::from_viewport(ctx.resolved_viewport.viewport);
    let legend_card_aabb = ctx.legend_card_box.map(Aabb::from_rect);
    let is_compact = ctx.resolved_viewport.is_compact;
    let typo = ctx.resolved_viewport.typography;
    let family_refs: Vec<&str> = ctx.theme.font_families.iter().map(String::as_str).collect();

    let mut outcome = OverlayMarksOutcome::default();

    let mut ref_lines = Vec::new();
    let mut callouts = Vec::new();
    for mark in marks {
        match mark {
            ChartMark::ReferenceLine(rl) => ref_lines.push(rl),
            ChartMark::Callout(co) => callouts.push(co),
        }
    }

    // Shared hard obstacles across referenceLine and callout placement:
    // legend_card_box + external_legend_boxes + frame_label_boxes + primary_label_boxes
    // (extended incrementally with placed ref_label_boxes and callout cards).
    let mut hard_obstacles: Vec<Aabb> = Vec::with_capacity(
        usize::from(legend_card_aabb.is_some())
            + ctx.external_legend_boxes.len()
            + ctx.frame_label_boxes.len()
            + primary_label_boxes.len()
            + ref_lines.len()
            + callouts.len(),
    );
    if let Some(card) = legend_card_aabb {
        hard_obstacles.push(card);
    }
    hard_obstacles.extend(
        ctx.external_legend_boxes
            .iter()
            .copied()
            .map(Aabb::from_rect),
    );
    hard_obstacles.extend(ctx.frame_label_boxes.iter().copied().map(Aabb::from_rect));
    hard_obstacles.extend(primary_label_boxes.iter().copied().map(Aabb::from_rect));

    // Pass 1: referenceLine marks (clipped horizontal line + 4-slot auto-scored unclipped label).
    let ref_stroke_w = if is_compact {
        REF_LINE_WIDTH_COMPACT_PT
    } else {
        REF_LINE_WIDTH_REGULAR_PT
    };
    let ref_gap = if is_compact {
        REF_LABEL_GAP_COMPACT_PT
    } else {
        REF_LABEL_GAP_REGULAR_PT
    };
    let ref_label_style = TextMeasureStyle {
        families: &family_refs,
        size: typo.value_size,
        weight: REF_LABEL_WEIGHT,
        italic: false,
        letter_spacing: Pt::ZERO,
        tnum: false,
    };

    for rl in ref_lines {
        let val = normalize_f64_zero(rl.value);
        if val < d_min || val > d_max {
            outcome.clip_state = ChartClipState::Clipped;
            continue;
        }
        let y_pt = ctx.value_scale.map(val)?;
        let y_f64 = f64::from(y_pt.get());
        let color = rl.color.unwrap_or(ctx.theme.reference_line_color);
        let style = rl.line_style.unwrap_or(StrokeStyle::Dashed);

        let stroke = ChartStroke {
            color,
            width: pt_non_neg_from_f64("ref_line.width", ref_stroke_w)?,
            style,
        };
        emit_reference_line_segments(
            &mut ctx.clipped_primitives,
            plot_aabb,
            y_pt,
            y_f64,
            stroke,
            ref_stroke_w,
            primary_label_boxes
                .iter()
                .chain(outcome.ref_label_boxes.iter()),
        )?;

        if let Some(label_text) = &rl.label {
            let measured = ctx.fonts.measure_text(label_text, &ref_label_style);
            ctx.missing_glyphs
                .extend(measured.missing_glyphs.iter().copied());
            let metrics = TextBoxMetrics::from_measured(&measured);

            let mut best_slot: Option<(
                Point,
                ChartTextAnchor,
                ChartTextBaseline,
                Rect,
                Aabb,
                bool,
                LabelSlotScore,
            )> = None;
            for (slot_idx, &slot) in RefLabelSlot::ALL.iter().enumerate() {
                let (pos, anchor, baseline) = slot.geometry(plot_aabb, y_f64, ref_gap)?;
                let rect = chart_text_aabb(pos, anchor, baseline, metrics)?;
                let cand = Aabb::from_rect(rect);
                let (effective, needs_backdrop, score) = score_label_slot(
                    cand,
                    viewport_aabb,
                    plot_aabb,
                    &hard_obstacles,
                    series_obstacles,
                    is_compact,
                    slot_idx,
                );
                let is_better = match best_slot {
                    None => true,
                    Some((_, _, _, _, _, _, best_score)) => {
                        score.cmp_lex(&best_score) == Ordering::Less
                    }
                };
                if is_better {
                    best_slot = Some((
                        pos,
                        anchor,
                        baseline,
                        rect,
                        effective,
                        needs_backdrop,
                        score,
                    ));
                }
            }

            if let Some((
                chosen_pos,
                chosen_anchor,
                chosen_baseline,
                chosen_rect,
                effective,
                needs_backdrop,
                _,
            )) = best_slot
            {
                let recorded_rect = if needs_backdrop {
                    let pill_rect = effective.to_rect("ref_label.backdrop")?;
                    emit_label_backdrop(
                        &mut ctx.unclipped_primitives,
                        pill_rect,
                        ctx.theme.callout_fill,
                    )?;
                    pill_rect
                } else {
                    chosen_rect
                };
                outcome.ref_label_boxes.push(recorded_rect);
                hard_obstacles.push(Aabb::from_rect(recorded_rect));
                ctx.unclipped_primitives
                    .push(ChartPrimitive::Text(ChartText {
                        content: label_text.clone(),
                        position: chosen_pos,
                        anchor: chosen_anchor,
                        baseline: chosen_baseline,
                        size: typo.value_size,
                        weight: REF_LABEL_WEIGHT,
                        italic: false,
                        tnum: false,
                        color,
                    }));
            }
        }
    }

    let mut placed_leaders: Vec<Segment2D> = Vec::new();

    // Pass 2: callout marks (3 tiers x 8 directions obstacle-avoiding placement).
    let tiers = if is_compact {
        CALLOUT_TIERS_COMPACT_PT
    } else {
        CALLOUT_TIERS_REGULAR_PT
    };
    let dot_radius = if is_compact {
        CALLOUT_DOT_RADIUS_COMPACT_PT
    } else {
        CALLOUT_DOT_RADIUS_REGULAR_PT
    };
    let trim_start = if is_compact {
        CALLOUT_ANCHOR_CLEARANCE_COMPACT_PT
    } else {
        CALLOUT_ANCHOR_CLEARANCE_REGULAR_PT
    };
    let pad_x = if is_compact {
        CALLOUT_CARD_PAD_X_COMPACT_PT
    } else {
        CALLOUT_CARD_PAD_X_REGULAR_PT
    };
    let pad_y = if is_compact {
        CALLOUT_CARD_PAD_Y_COMPACT_PT
    } else {
        CALLOUT_CARD_PAD_Y_REGULAR_PT
    };
    let callout_text_style = TextMeasureStyle {
        families: &family_refs,
        size: typo.value_size,
        weight: CALLOUT_TEXT_WEIGHT,
        italic: false,
        letter_spacing: Pt::ZERO,
        tnum: false,
    };
    let default_accent = ctx
        .theme
        .series
        .first()
        .copied()
        .unwrap_or(ctx.theme.label_color);

    for co in callouts {
        let val = normalize_f64_zero(co.value);
        if val < d_min || val > d_max {
            outcome.clip_state = ChartClipState::Clipped;
            continue;
        }
        let anchor_x_pt = ctx
            .category_scale
            .center(co.category_index)
            .ok_or_else(|| ChartError::InvalidInput {
                field: "marks",
                message: format!(
                    "callout category_index {} out of band scale bounds",
                    co.category_index
                ),
            })?;
        let anchor_y_pt = ctx.value_scale.map(val)?;
        let ax = f64::from(anchor_x_pt.get());
        let ay = f64::from(anchor_y_pt.get());

        let measured = ctx.fonts.measure_text(&co.text, &callout_text_style);
        ctx.missing_glyphs
            .extend(measured.missing_glyphs.iter().copied());
        let text_w = f64::from(measured.width.get());
        let asc = f64::from(measured.ascent.get()).max(f64::from(measured.cap_height.get()));
        let desc = f64::from(measured.descent.get());
        let cap_h = f64::from(measured.cap_height.get());
        let card_w = text_w + 2.0 * pad_x;
        let card_h = (asc + desc).max(cap_h) + 2.0 * pad_y;

        let mut best: Option<(Aabb, (f64, f64), CalloutScore)> = None;

        for (tier_idx, &tier_dist) in tiers.iter().enumerate() {
            for (dir_idx, &dir) in CalloutDirection::ALL.iter().enumerate() {
                let cand = dir.place_box(ax, ay, tier_dist, card_w, card_h);
                let viewport_overflow_area = cand.outside_area(viewport_aabb);
                let plot_outside_area = cand.outside_area(plot_aabb);

                let hard_overlap = compute_hard_overlap_area(cand, &hard_obstacles);
                let residual_overlap_score = HARD_OBSTACLE_OVERLAP_WEIGHT * hard_overlap
                    + compute_series_overlap_score(cand, series_obstacles);

                let (bx, by) = cand.closest_point(ax, ay);
                let leader_crossings = count_leader_crossings(
                    LeaderRayQuery {
                        ax,
                        ay,
                        bx,
                        by,
                        trim_start,
                    },
                    &hard_obstacles,
                    series_obstacles,
                    &placed_leaders,
                );

                let score = CalloutScore {
                    viewport_overflow_area,
                    residual_overlap_score,
                    leader_crossings,
                    plot_outside_area,
                    tier_idx,
                    dir_idx,
                };

                let is_better = match best {
                    None => true,
                    Some((_, _, best_score)) => score.cmp_lex(&best_score) == Ordering::Less,
                };
                if is_better {
                    best = Some((cand, (bx, by), score));
                }
            }
        }

        if let Some((card_aabb, (bx, by), best_score)) = best {
            let accent = co.color.unwrap_or(default_accent);

            // Clipped primitives: leader line then target dot with halo.
            ctx.clipped_primitives.push(ChartPrimitive::Line {
                start: Point {
                    x: anchor_x_pt,
                    y: anchor_y_pt,
                },
                end: point_from_f64("callout.leader_end", bx, by)?,
                stroke: ChartStroke {
                    color: accent,
                    width: pt_non_neg_from_f64("callout.leader_width", CALLOUT_LEADER_STROKE_PT)?,
                    style: StrokeStyle::Solid,
                },
            });
            ctx.clipped_primitives.push(ChartPrimitive::Circle {
                center: Point {
                    x: anchor_x_pt,
                    y: anchor_y_pt,
                },
                radius: pt_non_neg_from_f64("callout.dot_radius", dot_radius)?,
                fill: Some(accent),
                stroke: Some(ChartStroke {
                    color: ctx.theme.marker_halo_color,
                    width: pt_non_neg_from_f64("callout.halo_width", CALLOUT_HALO_STROKE_PT)?,
                    style: StrokeStyle::Solid,
                }),
            });

            // Unclipped primitives: rounded card then centered label text.
            let card_rect = card_aabb.to_rect("callout.card")?;
            ctx.unclipped_primitives.push(ChartPrimitive::Rect {
                rect: card_rect,
                radius: pt_non_neg_from_f64("callout.card_radius", CALLOUT_CARD_RADIUS_PT)?,
                fill: Some(ctx.theme.callout_fill),
                stroke: Some(ChartStroke {
                    color: accent,
                    width: pt_non_neg_from_f64("callout.card_stroke", CALLOUT_CARD_STROKE_PT)?,
                    style: StrokeStyle::Solid,
                }),
            });

            let text_x = card_aabb.left + 0.5 * card_w;
            let text_y = card_aabb.top + pad_y + asc - 0.5 * cap_h;
            ctx.unclipped_primitives
                .push(ChartPrimitive::Text(ChartText {
                    content: co.text.clone(),
                    position: point_from_f64("callout.text", text_x, text_y)?,
                    anchor: ChartTextAnchor::Middle,
                    baseline: ChartTextBaseline::CapCenter,
                    size: typo.value_size,
                    weight: CALLOUT_TEXT_WEIGHT,
                    italic: false,
                    tnum: false,
                    color: ctx.theme.label_color,
                }));

            // Record placed callout card & leader as obstacles for subsequent callouts.
            hard_obstacles.push(card_aabb);
            placed_leaders.push(Segment2D {
                x1: ax,
                y1: ay,
                x2: bx,
                y2: by,
            });

            if best_score.residual_overlap_score > 0.0 {
                outcome.callout_overlap_count += 1;
            }
            if best_score.viewport_overflow_area > 0.0 || card_aabb.exceeds(viewport_aabb) {
                outcome.callout_out_of_bounds_count += 1;
            }
        }
    }

    Ok(outcome)
}

struct LeaderRayQuery {
    ax: f64,
    ay: f64,
    bx: f64,
    by: f64,
    trim_start: f64,
}

fn count_leader_crossings(
    query: LeaderRayQuery,
    hard_obstacles: &[Aabb],
    series_obstacles: &SeriesObstacles,
    placed_leaders: &[Segment2D],
) -> LeaderCrossings {
    let dx = query.bx - query.ax;
    let dy = query.by - query.ay;
    let dist = dx.hypot(dy);
    if dist <= query.trim_start {
        return LeaderCrossings { hard: 0, series: 0 };
    }
    let inv = 1.0 / dist;
    let seg = Segment2D {
        x1: query.ax + dx * inv * query.trim_start,
        y1: query.ay + dy * inv * query.trim_start,
        x2: query.bx,
        y2: query.by,
    };

    let mut hard = 0_usize;
    for &obs in hard_obstacles {
        if segment_intersects_aabb(seg, obs) {
            hard += 1;
        }
    }
    let mut series = 0_usize;
    for &rect in &series_obstacles.rects {
        if segment_interior_overlap_length(seg, rect) > 0.0 {
            series += 1;
        }
    }
    for &series_seg in &series_obstacles.segments {
        if segments_intersect(seg, series_seg) {
            series += 1;
        }
    }
    for &prior_leader in placed_leaders {
        if segments_intersect(seg, prior_leader) {
            series += 1;
        }
    }
    LeaderCrossings { hard, series }
}

/// Shared collision detector covering primary labels, reference-line labels, legends, axis labels,
/// viewport bounds, and callout residual overlaps / viewport exits.
fn detect_chart_label_collisions(
    ctx: &CartesianPlotContext<'_>,
    message_prefix: &str,
    primary_label_boxes: &[Rect],
    marks_outcome: &OverlayMarksOutcome,
) -> Option<ChartDiagnostic> {
    let viewport_aabb = Aabb::from_viewport(ctx.resolved_viewport.viewport);
    let legend_card_aabb = ctx.legend_card_box.map(Aabb::from_rect);
    let ext_aabbs: Vec<Aabb> = ctx
        .external_legend_boxes
        .iter()
        .copied()
        .map(Aabb::from_rect)
        .collect();
    let frame_aabbs: Vec<Aabb> = ctx
        .frame_label_boxes
        .iter()
        .copied()
        .map(Aabb::from_rect)
        .collect();

    let label_aabbs: Vec<Aabb> = primary_label_boxes
        .iter()
        .chain(marks_outcome.ref_label_boxes.iter())
        .copied()
        .map(Aabb::from_rect)
        .collect();

    let mut label_pairs = 0_usize;
    for (idx, &left_box) in label_aabbs.iter().enumerate() {
        if let Some(rest) = label_aabbs.get(idx + 1..) {
            for &right_box in rest {
                if left_box.overlaps(right_box) {
                    label_pairs += 1;
                }
            }
        }
    }

    let legend_overlaps = label_aabbs
        .iter()
        .filter(|&&lb| {
            legend_card_aabb.is_some_and(|card| lb.overlaps(card))
                || ext_aabbs.iter().any(|&entry_box| lb.overlaps(entry_box))
        })
        .count();

    let axis_label_overlaps = label_aabbs
        .iter()
        .filter(|&&lb| frame_aabbs.iter().any(|&frame_box| lb.overlaps(frame_box)))
        .count();

    let out_of_bounds = label_aabbs
        .iter()
        .filter(|&&lb| lb.exceeds(viewport_aabb))
        .count();

    let mut reasons = Vec::new();
    if label_pairs > 0 {
        let unit = if label_pairs == 1 { "pair" } else { "pairs" };
        reasons.push(format!("{label_pairs} overlapping label {unit}"));
    }
    if legend_overlaps > 0 {
        let unit = if legend_overlaps == 1 {
            "label"
        } else {
            "labels"
        };
        reasons.push(format!("{legend_overlaps} {unit} overlapping legend"));
    }
    if axis_label_overlaps > 0 {
        let unit = if axis_label_overlaps == 1 {
            "label"
        } else {
            "labels"
        };
        reasons.push(format!(
            "{axis_label_overlaps} {unit} overlapping axis labels"
        ));
    }
    if out_of_bounds > 0 {
        let unit = if out_of_bounds == 1 {
            "label"
        } else {
            "labels"
        };
        reasons.push(format!("{out_of_bounds} {unit} outside chart bounds"));
    }
    if marks_outcome.callout_overlap_count > 0 {
        let n = marks_outcome.callout_overlap_count;
        let unit = if n == 1 { "callout" } else { "callouts" };
        reasons.push(format!("{n} {unit} with residual overlap"));
    }
    if marks_outcome.callout_out_of_bounds_count > 0 {
        let n = marks_outcome.callout_out_of_bounds_count;
        let unit = if n == 1 { "callout" } else { "callouts" };
        reasons.push(format!("{n} {unit} outside chart bounds"));
    }

    if reasons.is_empty() {
        return None;
    }

    Some(ChartDiagnostic {
        code: DiagnosticCode::ChartLabelCollision,
        severity: Severity::Error,
        message: format!("{message_prefix} ({})", reasons.join(", ")),
    })
}

/// Whether the active value axis uses auto-solved or explicit caller bounds (`yLim` / `xLim`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AxisLimitKind {
    Auto,
    Explicit,
}

impl AxisLimitKind {
    pub(crate) const fn from_explicit(explicit_lim: Option<(f64, f64)>) -> Self {
        match explicit_lim {
            Some(_) => Self::Explicit,
            None => Self::Auto,
        }
    }
}

/// Renders overlay marks, propagates explicit-limit `ChartClipState::Clipped`, and appends any
/// resulting `CHART_LABEL_COLLISION` diagnostic onto `ctx`.
pub(crate) fn finalize_overlay_marks_and_collisions(
    ctx: &mut CartesianPlotContext<'_>,
    marks: &[ChartMark],
    limit_kind: AxisLimitKind,
    collision_prefix: &str,
    primary_label_boxes: &[Rect],
    series_obstacles: &SeriesObstacles,
) -> Result<(), ChartError> {
    let marks_outcome = render_overlay_marks(ctx, marks, primary_label_boxes, series_obstacles)?;
    match limit_kind {
        AxisLimitKind::Explicit => match marks_outcome.clip_state {
            ChartClipState::Clipped => ctx.clip_state = ChartClipState::Clipped,
            ChartClipState::Unclipped => {}
        },
        AxisLimitKind::Auto => {}
    }
    if let Some(collision_diag) =
        detect_chart_label_collisions(ctx, collision_prefix, primary_label_boxes, &marks_outcome)
    {
        ctx.diagnostics.push(collision_diag);
    }
    Ok(())
}
