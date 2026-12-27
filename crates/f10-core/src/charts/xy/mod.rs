//! Shared dual-linear XY chart engine supporting `scatter`, `bubble`, and `xyLines` presets.

pub mod bubble;
pub mod lines;
pub mod scatter;

use std::cmp::Ordering;
use std::f64::consts::FRAC_1_SQRT_2;

use crate::charts::cartesian::{ValueDomainMode, XyPlotContext};
use crate::charts::marks::{
    Aabb, AxisLimitKind, LabelSlotScore, Segment2D, SeriesObstacles, XyAxisLimitKinds,
    emit_label_backdrop, point_marker_label_candidates, score_label_slot, segment_intersects_aabb,
    segments_intersect,
};
use crate::charts::scales::{normalize_f64_zero, validate_multiline_chart_text};
use crate::charts::scene::{
    ChartClipState, ChartError, ChartPrimitive, ChartStroke, ChartTextAnchor, ChartTextBaseline,
    ChartTextRenderStyle, LabeledRect, MeasuredMultilineText, chart_text_block_aabb,
    layout_multiline_text, measure_multiline_text, point_from_f64, pt_non_neg_from_f64,
};
use crate::charts::tag::{ChartPart, ChartTag, ChartTarget};
use crate::charts::theme::ChartTheme;
use crate::geometry::{Point, Rect};
use crate::spec::{NumericScaleKind, Rgba, StrokeStyle};
use crate::text::{FontMeasurer, MissingGlyph, TextMeasureStyle};

/// Auto-domain data headroom fraction for `scatter` axes when explicit limits are omitted.
pub(crate) const SCATTER_AUTO_PAD_FRACTION: f64 = 0.05;

/// Auto-domain data headroom fraction for `bubble` axes when explicit limits are omitted.
pub(crate) const BUBBLE_AUTO_PAD_FRACTION: f64 = 0.12;

pub(super) const POINT_LABEL_WEIGHT: u16 = 500;
pub(super) const XY_COLLISION_PREFIX: &str = "chart labels overlap";

const POINT_LEADER_STROKE_PT: f64 = 0.6;
const POINT_LEADER_TIERS_REGULAR_PT: [f64; 3] = [12.0, 22.0, 34.0];
const POINT_LEADER_TIERS_COMPACT_PT: [f64; 3] = [9.0, 17.0, 26.0];
const POINT_LEADER_TRIM_REGULAR_PT: f64 = 2.0;
const POINT_LEADER_TRIM_COMPACT_PT: f64 = 1.5;
const POINT_LEADER_MIN_SPAN_PT: f64 = 1e-6;

#[derive(Debug, Clone)]
pub(super) struct PreparedPointLabel {
    pub(super) target: ChartTarget,
    pub(super) measured: MeasuredMultilineText,
}

#[derive(Clone, Copy)]
pub(super) struct PointLabelEnv<'a> {
    pub(super) plot_aabb: Aabb,
    pub(super) viewport_aabb: Aabb,
    pub(super) series_obstacles: &'a SeriesObstacles,
}

/// Computes Pass-1-deterministic auto-domain headroom values for an XY axis before
/// `solve_axis_domain`.
///
/// For `Linear`, returns `Ok(Vec::new())` on degenerate zero-span inputs so
/// `compute_nice_linear_domain` applies its standard expansion, and under `ZeroAnchored`
/// preserves `0.0` strictly when all data values share one sign.
/// For `Log10`, rejects `ValueDomainMode::ZeroAnchored` and non-positive values, returns
/// `Ok(Vec::new())` when `log_span == 0.0`, else applies multiplicative headroom
/// `factor = 10^(log_span * pad_fraction)` returning `[min_v / factor, max_v * factor]`.
pub(crate) fn compute_xy_auto_headroom(
    values: &[f64],
    scale: NumericScaleKind,
    mode: ValueDomainMode,
    pad_fraction: f64,
    field: &'static str,
) -> Result<Vec<f64>, ChartError> {
    match (scale, mode) {
        (NumericScaleKind::Log10, ValueDomainMode::ZeroAnchored) => {
            return Err(ChartError::InvalidInput {
                field,
                message: "zeroAnchored domain mode is incompatible with log10 scale".to_owned(),
            });
        }
        (NumericScaleKind::Linear, ValueDomainMode::ZeroAnchored | ValueDomainMode::AutoFit)
        | (NumericScaleKind::Log10, ValueDomainMode::AutoFit) => {}
    }

    let mut min_v = f64::INFINITY;
    let mut max_v = f64::NEG_INFINITY;
    let mut saw_any = false;
    for &raw in values {
        if !raw.is_finite() {
            return Err(ChartError::InvalidInput {
                field,
                message: format!("auto-domain value must be finite (got {raw})"),
            });
        }
        let v = normalize_f64_zero(raw);
        match scale {
            NumericScaleKind::Linear => {}
            NumericScaleKind::Log10 => {
                if v <= 0.0 {
                    return Err(ChartError::InvalidInput {
                        field,
                        message: format!("auto-domain value must be > 0 for log10 scale (got {v})"),
                    });
                }
            }
        }
        saw_any = true;
        if v < min_v {
            min_v = v;
        }
        if v > max_v {
            max_v = v;
        }
    }
    if !saw_any {
        return Err(ChartError::InvalidInput {
            field,
            message: "at least one finite domain value is required".to_owned(),
        });
    }

    match scale {
        NumericScaleKind::Linear => {
            let (lo, hi) = match mode {
                ValueDomainMode::AutoFit => (min_v, max_v),
                ValueDomainMode::ZeroAnchored => (min_v.min(0.0), max_v.max(0.0)),
            };
            let span = hi - lo;
            if !span.is_finite() {
                return Err(ChartError::InvalidInput {
                    field,
                    message: "auto-domain span overflows finite f64 range".to_owned(),
                });
            }
            if span == 0.0 {
                return Ok(Vec::new());
            }
            let pad = span * pad_fraction;
            if !pad.is_finite() {
                return Err(ChartError::InvalidInput {
                    field,
                    message: "auto-domain headroom overflows finite f64 range".to_owned(),
                });
            }

            let (pad_lo, pad_hi) = match mode {
                ValueDomainMode::AutoFit => (true, true),
                ValueDomainMode::ZeroAnchored => {
                    if min_v >= 0.0 {
                        (false, true)
                    } else if max_v <= 0.0 {
                        (true, false)
                    } else {
                        (true, true)
                    }
                }
            };

            let mut extra = Vec::with_capacity(usize::from(pad_lo) + usize::from(pad_hi));
            if pad_lo {
                let padded = lo - pad;
                if !padded.is_finite() {
                    return Err(ChartError::InvalidInput {
                        field,
                        message: "lower auto-domain headroom overflows finite f64 range".to_owned(),
                    });
                }
                extra.push(normalize_f64_zero(padded));
            }
            if pad_hi {
                let padded = hi + pad;
                if !padded.is_finite() {
                    return Err(ChartError::InvalidInput {
                        field,
                        message: "upper auto-domain headroom overflows finite f64 range".to_owned(),
                    });
                }
                extra.push(normalize_f64_zero(padded));
            }
            Ok(extra)
        }
        NumericScaleKind::Log10 => {
            let log_min = min_v.log10();
            let log_max = max_v.log10();
            if !log_min.is_finite() || !log_max.is_finite() {
                return Err(ChartError::InvalidInput {
                    field,
                    message: "auto-domain log10 bounds must be finite".to_owned(),
                });
            }
            let log_span = log_max - log_min;
            if !log_span.is_finite() || log_span < 0.0 {
                return Err(ChartError::InvalidInput {
                    field,
                    message: "auto-domain log10 span must be finite and non-negative".to_owned(),
                });
            }
            if log_span == 0.0 {
                return Ok(Vec::new());
            }
            let factor = 10.0_f64.powf(log_span * pad_fraction);
            if !factor.is_finite() || factor <= 0.0 {
                return Err(ChartError::InvalidInput {
                    field,
                    message: "auto-domain log10 headroom factor overflowed finite positive range"
                        .to_owned(),
                });
            }
            let padded_lo = (min_v / factor).min(min_v);
            let padded_hi = (max_v * factor).max(max_v);
            if !padded_lo.is_finite() || padded_lo <= 0.0 {
                return Err(ChartError::InvalidInput {
                    field,
                    message: "lower log10 auto-domain headroom underflowed positive f64 range"
                        .to_owned(),
                });
            }
            if !padded_hi.is_finite() {
                return Err(ChartError::InvalidInput {
                    field,
                    message: "upper log10 auto-domain headroom overflowed finite f64 range"
                        .to_owned(),
                });
            }
            Ok(vec![
                normalize_f64_zero(padded_lo),
                normalize_f64_zero(padded_hi),
            ])
        }
    }
}

pub(super) fn build_xy_extra_domain_values(
    values: &[f64],
    explicit_lim: Option<(f64, f64)>,
    scale: NumericScaleKind,
    mode: ValueDomainMode,
    pad_fraction: f64,
    mark_values: Vec<f64>,
    field: &'static str,
) -> Result<Vec<f64>, ChartError> {
    if explicit_lim.is_some() {
        return Ok(Vec::new());
    }
    let mut extra = compute_xy_auto_headroom(values, scale, mode, pad_fraction, field)?;
    extra.extend(mark_values);
    Ok(extra)
}

pub(super) fn resolve_series_color(
    explicit: Option<Rgba>,
    series_idx: usize,
    theme: &ChartTheme,
) -> Rgba {
    explicit.unwrap_or_else(|| {
        theme
            .series
            .get(series_idx % theme.series.len())
            .copied()
            .unwrap_or(theme.label_color)
    })
}

pub(super) fn validate_xy_coord(
    series_idx: usize,
    point_idx: usize,
    coord: &str,
    raw: f64,
    scale: NumericScaleKind,
) -> Result<f64, ChartError> {
    if !raw.is_finite() {
        return Err(ChartError::InvalidInput {
            field: "series",
            message: format!(
                "series[{series_idx}].points[{point_idx}].{coord} must be finite (got {raw})"
            ),
        });
    }
    let val = normalize_f64_zero(raw);
    match scale {
        NumericScaleKind::Linear => Ok(val),
        NumericScaleKind::Log10 => {
            if val <= 0.0 {
                return Err(ChartError::InvalidInput {
                    field: "series",
                    message: format!(
                        "series[{series_idx}].points[{point_idx}].{coord} must be > 0 for log10 scale (got {val})"
                    ),
                });
            }
            Ok(val)
        }
    }
}

pub(super) fn premeasure_point_label(
    label: Option<&str>,
    series_idx: usize,
    point_idx: usize,
    style: &TextMeasureStyle<'_>,
    fonts: &dyn FontMeasurer,
    missing_glyphs: &mut Vec<MissingGlyph>,
) -> Result<Option<PreparedPointLabel>, ChartError> {
    let Some(text) = label else {
        return Ok(None);
    };
    validate_multiline_chart_text(
        "series",
        &format!("series[{series_idx}].points[{point_idx}].label"),
        text,
    )?;
    let measured = measure_multiline_text(text, style, fonts, missing_glyphs)?;
    Ok(Some(PreparedPointLabel {
        target: ChartTarget::XyPoint {
            series_index: series_idx,
            point_index: point_idx,
        },
        measured,
    }))
}

pub(super) fn clamp_marker_aabb(
    cx: f64,
    cy: f64,
    obstacle_r: f64,
    plot_aabb: Aabb,
) -> Option<Aabb> {
    let vis_l = (cx - obstacle_r).clamp(plot_aabb.left, plot_aabb.right);
    let vis_r = (cx + obstacle_r).clamp(plot_aabb.left, plot_aabb.right);
    let vis_t = (cy - obstacle_r).clamp(plot_aabb.top, plot_aabb.bottom);
    let vis_b = (cy + obstacle_r).clamp(plot_aabb.top, plot_aabb.bottom);
    (vis_r > vis_l && vis_b > vis_t).then_some(Aabb::from_ltrb(vis_l, vis_t, vis_r, vis_b))
}

pub(super) fn check_point_in_bounds(
    x: f64,
    y: f64,
    ctx: &mut XyPlotContext<'_>,
    limits: XyAxisLimitKinds,
) -> bool {
    let (x_min, x_max) = ctx.x_scale.domain();
    let (y_min, y_max) = ctx.y_scale.domain();
    let x_out = x < x_min || x > x_max;
    let y_out = y < y_min || y > y_max;
    if x_out && limits.x == AxisLimitKind::Explicit {
        ctx.clip_state = ChartClipState::Clipped;
    }
    if y_out && limits.y == AxisLimitKind::Explicit {
        ctx.clip_state = ChartClipState::Clipped;
    }
    !x_out && !y_out
}

fn cmp_tier0_with_leader_tiebreak(
    a_score: &LabelSlotScore,
    a_leader_hits: usize,
    b_score: &LabelSlotScore,
    b_leader_hits: usize,
) -> Ordering {
    normalize_f64_zero(a_score.viewport_overflow_area)
        .total_cmp(&normalize_f64_zero(b_score.viewport_overflow_area))
        .then_with(|| {
            normalize_f64_zero(a_score.plot_outside_area)
                .total_cmp(&normalize_f64_zero(b_score.plot_outside_area))
        })
        .then_with(|| {
            normalize_f64_zero(a_score.hard_overlap_area)
                .total_cmp(&normalize_f64_zero(b_score.hard_overlap_area))
        })
        .then_with(|| a_score.needs_backdrop.cmp(&b_score.needs_backdrop))
        .then_with(|| {
            normalize_f64_zero(a_score.hard_clearance_overlap_area)
                .total_cmp(&normalize_f64_zero(b_score.hard_clearance_overlap_area))
        })
        .then_with(|| {
            normalize_f64_zero(a_score.series_overlap_score)
                .total_cmp(&normalize_f64_zero(b_score.series_overlap_score))
        })
        .then_with(|| a_leader_hits.cmp(&b_leader_hits))
        .then_with(|| a_score.slot_idx.cmp(&b_score.slot_idx))
}

#[derive(Debug, Clone, Copy)]
struct RadialLeaderScore {
    viewport_overflow_area: f64,
    hard_overlap_area: f64,
    leader_hard_crossings: usize,
    leader_prior_crossings: usize,
    series_overlap_score: f64,
    plot_outside_area: f64,
    tier_idx: usize,
    dir_idx: usize,
}

impl RadialLeaderScore {
    fn cmp_lex(&self, other: &Self) -> Ordering {
        normalize_f64_zero(self.viewport_overflow_area)
            .total_cmp(&normalize_f64_zero(other.viewport_overflow_area))
            .then_with(|| {
                normalize_f64_zero(self.hard_overlap_area)
                    .total_cmp(&normalize_f64_zero(other.hard_overlap_area))
            })
            .then_with(|| self.leader_hard_crossings.cmp(&other.leader_hard_crossings))
            .then_with(|| {
                self.leader_prior_crossings
                    .cmp(&other.leader_prior_crossings)
            })
            .then_with(|| {
                normalize_f64_zero(self.series_overlap_score)
                    .total_cmp(&normalize_f64_zero(other.series_overlap_score))
            })
            .then_with(|| {
                normalize_f64_zero(self.plot_outside_area)
                    .total_cmp(&normalize_f64_zero(other.plot_outside_area))
            })
            .then_with(|| self.tier_idx.cmp(&other.tier_idx))
            .then_with(|| self.dir_idx.cmp(&other.dir_idx))
    }

    fn strictly_improves_tier0(&self, t0: &LabelSlotScore) -> bool {
        normalize_f64_zero(self.viewport_overflow_area)
            .total_cmp(&normalize_f64_zero(t0.viewport_overflow_area))
            .then_with(|| {
                normalize_f64_zero(self.hard_overlap_area)
                    .total_cmp(&normalize_f64_zero(t0.hard_overlap_area))
            })
            == Ordering::Less
    }
}

struct ChosenPointLabel {
    pos: Point,
    text_anchor: ChartTextAnchor,
    baseline: ChartTextBaseline,
    text_rect: Rect,
    effective: Aabb,
    needs_backdrop: bool,
    leader: Option<Segment2D>,
}

const RADIAL_DIRECTIONS: [(f64, f64, ChartTextAnchor, ChartTextBaseline); 8] = [
    (
        0.0,
        -1.0,
        ChartTextAnchor::Middle,
        ChartTextBaseline::Alphabetic,
    ),
    (
        FRAC_1_SQRT_2,
        -FRAC_1_SQRT_2,
        ChartTextAnchor::Start,
        ChartTextBaseline::Alphabetic,
    ),
    (
        -FRAC_1_SQRT_2,
        -FRAC_1_SQRT_2,
        ChartTextAnchor::End,
        ChartTextBaseline::Alphabetic,
    ),
    (
        1.0,
        0.0,
        ChartTextAnchor::Start,
        ChartTextBaseline::CapCenter,
    ),
    (
        -1.0,
        0.0,
        ChartTextAnchor::End,
        ChartTextBaseline::CapCenter,
    ),
    (
        FRAC_1_SQRT_2,
        FRAC_1_SQRT_2,
        ChartTextAnchor::Start,
        ChartTextBaseline::Hanging,
    ),
    (
        -FRAC_1_SQRT_2,
        FRAC_1_SQRT_2,
        ChartTextAnchor::End,
        ChartTextBaseline::Hanging,
    ),
    (
        0.0,
        1.0,
        ChartTextAnchor::Middle,
        ChartTextBaseline::Hanging,
    ),
];

pub(super) struct PointLabelPlacement<'a> {
    pub(super) anchor: (f64, f64),
    pub(super) anchor_r: f64,
    pub(super) label_gap: f64,
    pub(super) env: PointLabelEnv<'a>,
}

pub(super) fn place_perimeter_point_label(
    ctx: &mut XyPlotContext<'_>,
    label: &PreparedPointLabel,
    placement: PointLabelPlacement<'_>,
    hard_obstacles: &mut Vec<Aabb>,
    placed_leaders: &mut Vec<Segment2D>,
    primary_label_boxes: &mut Vec<LabeledRect>,
) -> Result<(), ChartError> {
    let is_compact = ctx.resolved_viewport.is_compact;
    let value_size = ctx.resolved_viewport.typography.value_size;
    let (ax, ay) = placement.anchor;
    let anchor_r = placement.anchor_r;
    let env = placement.env;
    let candidates = point_marker_label_candidates(ax, ay, anchor_r + placement.label_gap)?;

    let mut best_t0: Option<(ChosenPointLabel, LabelSlotScore, usize)> = None;
    for (slot_idx, (pos, text_anchor, baseline)) in candidates.into_iter().enumerate() {
        let rect = chart_text_block_aabb(pos, text_anchor, baseline, label.measured.block)?;
        let cand = Aabb::from_rect(rect);
        let (effective, needs_backdrop, score) = score_label_slot(
            cand,
            env.viewport_aabb,
            env.plot_aabb,
            hard_obstacles,
            env.series_obstacles,
            is_compact,
            slot_idx,
        );
        let leader_hits = if placed_leaders.is_empty() {
            0
        } else {
            placed_leaders
                .iter()
                .filter(|&&seg| segment_intersects_aabb(seg, effective))
                .count()
        };
        let is_better = match &best_t0 {
            None => true,
            Some((_, best_score, best_hits)) => {
                cmp_tier0_with_leader_tiebreak(&score, leader_hits, best_score, *best_hits)
                    == Ordering::Less
            }
        };
        if is_better {
            best_t0 = Some((
                ChosenPointLabel {
                    pos,
                    text_anchor,
                    baseline,
                    text_rect: rect,
                    effective,
                    needs_backdrop,
                    leader: None,
                },
                score,
                leader_hits,
            ));
        }
    }

    let Some((t0_choice, t0_score, _)) = best_t0 else {
        return Ok(());
    };

    let mut chosen = t0_choice;
    if t0_score.viewport_overflow_area > 0.0 || t0_score.hard_overlap_area > 0.0 {
        let tiers = if is_compact {
            POINT_LEADER_TIERS_COMPACT_PT
        } else {
            POINT_LEADER_TIERS_REGULAR_PT
        };
        let unbacked_trim = if is_compact {
            POINT_LEADER_TRIM_COMPACT_PT
        } else {
            POINT_LEADER_TRIM_REGULAR_PT
        };

        let mut best_radial: Option<(ChosenPointLabel, RadialLeaderScore)> = None;
        for (tier_idx, tier_offset) in tiers.into_iter().enumerate() {
            let dist = anchor_r + tier_offset;
            for (dir_idx, (ux, uy, text_anchor, baseline)) in
                RADIAL_DIRECTIONS.into_iter().enumerate()
            {
                let pos = point_from_f64("point_label.radial", ax + ux * dist, ay + uy * dist)?;
                let rect = chart_text_block_aabb(pos, text_anchor, baseline, label.measured.block)?;
                let cand = Aabb::from_rect(rect);
                let (effective, needs_backdrop, slot_score) = score_label_slot(
                    cand,
                    env.viewport_aabb,
                    env.plot_aabb,
                    hard_obstacles,
                    env.series_obstacles,
                    is_compact,
                    dir_idx,
                );

                let (box_x, box_y) = effective.closest_point(ax, ay);
                let dx = box_x - ax;
                let dy = box_y - ay;
                let dist_to_box = dx.hypot(dy);
                let end_trim = if needs_backdrop { 0.0 } else { unbacked_trim };
                if dist_to_box <= anchor_r + end_trim + POINT_LEADER_MIN_SPAN_PT {
                    continue;
                }
                let ray_x = dx / dist_to_box;
                let ray_y = dy / dist_to_box;
                let leader = Segment2D {
                    x1: ax + ray_x * anchor_r,
                    y1: ay + ray_y * anchor_r,
                    x2: box_x - ray_x * end_trim,
                    y2: box_y - ray_y * end_trim,
                };

                let leader_hard_crossings = hard_obstacles
                    .iter()
                    .filter(|&&obs| segment_intersects_aabb(leader, obs))
                    .count();
                let leader_prior_crossings = placed_leaders
                    .iter()
                    .filter(|&&prev| segments_intersect(leader, prev))
                    .count()
                    + placed_leaders
                        .iter()
                        .filter(|&&prev| segment_intersects_aabb(prev, effective))
                        .count();

                let score = RadialLeaderScore {
                    viewport_overflow_area: slot_score.viewport_overflow_area,
                    hard_overlap_area: slot_score.hard_overlap_area,
                    leader_hard_crossings,
                    leader_prior_crossings,
                    series_overlap_score: slot_score.series_overlap_score,
                    plot_outside_area: slot_score.plot_outside_area,
                    tier_idx,
                    dir_idx,
                };

                let is_better = match &best_radial {
                    None => true,
                    Some((_, best_score)) => score.cmp_lex(best_score) == Ordering::Less,
                };
                if is_better {
                    best_radial = Some((
                        ChosenPointLabel {
                            pos,
                            text_anchor,
                            baseline,
                            text_rect: rect,
                            effective,
                            needs_backdrop,
                            leader: Some(leader),
                        },
                        score,
                    ));
                }
            }
        }

        if let Some((radial_choice, radial_score)) = best_radial
            && radial_score.strictly_improves_tier0(&t0_score)
        {
            chosen = radial_choice;
        }
    }

    if let Some(leader) = chosen.leader {
        let start = point_from_f64("point_label.leader.start", leader.x1, leader.y1)?;
        let end = point_from_f64("point_label.leader.end", leader.x2, leader.y2)?;
        ctx.unclipped_primitives.push(ChartPrimitive::tagged_one(
            ChartTag::target(label.target.clone(), ChartPart::Leader, None),
            ChartPrimitive::Line {
                start,
                end,
                stroke: ChartStroke {
                    color: ctx.theme.muted_label_color,
                    width: pt_non_neg_from_f64("point_label.leader.width", POINT_LEADER_STROKE_PT)?,
                    style: StrokeStyle::Solid,
                },
            },
        ));
        placed_leaders.push(leader);
    }

    let recorded_rect = if chosen.needs_backdrop {
        let pill_rect = chosen.effective.to_rect("point_label.backdrop")?;
        emit_label_backdrop(
            &mut ctx.unclipped_primitives,
            pill_rect,
            ctx.theme.callout_fill,
            label.target.clone(),
        )?;
        pill_rect
    } else {
        chosen.text_rect
    };
    primary_label_boxes.push(LabeledRect {
        rect: recorded_rect,
        text: label.measured.text.clone(),
    });
    hard_obstacles.push(Aabb::from_rect(recorded_rect));
    let (leaves, _) = layout_multiline_text(
        &label.measured,
        chosen.pos,
        chosen.text_anchor,
        chosen.baseline,
        ChartTextRenderStyle {
            size: value_size,
            weight: POINT_LABEL_WEIGHT,
            italic: false,
            tnum: false,
            color: ctx.theme.label_color,
        },
    )?;
    ChartPrimitive::push_tagged(
        &mut ctx.unclipped_primitives,
        ChartTag::target(label.target.clone(), ChartPart::Label, None),
        leaves,
    );
    Ok(())
}
