//! In-plot label slot scoring and opaque backdrop pill helpers shared across marks and line presets.

use std::cmp::Ordering;

use crate::charts::marks::geom::{Aabb, SeriesObstacles, segment_interior_overlap_length};
use crate::charts::scales::normalize_f64_zero;
use crate::charts::scene::{ChartError, ChartPrimitive, pt_non_neg_from_f64};
use crate::geometry::Rect;
use crate::spec::Rgba;

const LABEL_BACKDROP_PAD_X_REGULAR_PT: f64 = 2.5;
const LABEL_BACKDROP_PAD_X_COMPACT_PT: f64 = 2.0;
const LABEL_BACKDROP_PAD_Y_REGULAR_PT: f64 = 0.75;
const LABEL_BACKDROP_PAD_Y_COMPACT_PT: f64 = 0.5;
const LABEL_BACKDROP_RADIUS_PT: f64 = 1.5;

const SERIES_SEGMENT_OVERLAP_WEIGHT: f64 = 2.0;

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

pub(crate) fn compute_hard_overlap_area(cand: Aabb, hard_obstacles: &[Aabb]) -> f64 {
    let mut overlap = 0.0_f64;
    for &obs in hard_obstacles {
        overlap += cand.overlap_area(obs);
    }
    overlap
}

/// Overlap score against hard series geometry (`rects` + `segments`: bars, markers, polylines,
/// and area top-edge strokes), excluding translucent filled area interiors (`areas`).
pub(crate) fn compute_series_hard_overlap_score(
    cand: Aabb,
    series_obstacles: &SeriesObstacles,
) -> f64 {
    let mut score = 0.0_f64;
    for &rect in &series_obstacles.rects {
        score += cand.overlap_area(rect);
    }
    for &seg in &series_obstacles.segments {
        score += segment_interior_overlap_length(seg, cand) * SERIES_SEGMENT_OVERLAP_WEIGHT;
    }
    score
}

/// Exact overlap area against filled translucent series bands (`areas`).
pub(crate) fn compute_series_area_overlap(cand: Aabb, series_obstacles: &SeriesObstacles) -> f64 {
    let mut area = 0.0_f64;
    for &trap in &series_obstacles.areas {
        area += trap.overlap_area(cand);
    }
    area
}

pub(crate) fn compute_series_overlap_score(cand: Aabb, series_obstacles: &SeriesObstacles) -> f64 {
    compute_series_hard_overlap_score(cand, series_obstacles)
        + compute_series_area_overlap(cand, series_obstacles)
}

/// Vertical expansion padding applied to opaque in-plot label backdrop pills (`0.75pt` regular /
/// `0.5pt` compact), shared with `collect_fixed_mark_marker_obstacles`.
pub(crate) const fn label_backdrop_pad_y_pt(is_compact: bool) -> f64 {
    if is_compact {
        LABEL_BACKDROP_PAD_Y_COMPACT_PT
    } else {
        LABEL_BACKDROP_PAD_Y_REGULAR_PT
    }
}

/// Expands a label text AABB into its opaque backdrop pill bounds for occluded labels.
pub(crate) fn expand_label_backdrop(cand: Aabb, is_compact: bool) -> Aabb {
    let pad_x = if is_compact {
        LABEL_BACKDROP_PAD_X_COMPACT_PT
    } else {
        LABEL_BACKDROP_PAD_X_REGULAR_PT
    };
    cand.expand(pad_x, label_backdrop_pad_y_pt(is_compact))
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
