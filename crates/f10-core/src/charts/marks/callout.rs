//! `callout` overlay mark rendering (3-tier x 8-direction obstacle-avoiding cards and leaders).

use std::cmp::Ordering;
use std::f64::consts::{FRAC_1_SQRT_2, SQRT_2};

use crate::charts::cartesian::CartesianPlotContext;
use crate::charts::marks::common::{CanvasMarkEnv, MarkRenderEnv, PlotCanvas, resolve_mark_anchor};
use crate::charts::marks::geom::{
    Aabb, Segment2D, SeriesObstacles, segment_interior_overlap_length, segment_intersects_aabb,
    segments_intersect,
};
use crate::charts::marks::point_marker::{
    POINT_MARKER_HALO_STROKE_PT, POINT_MARKER_RADIUS_COMPACT_PT, POINT_MARKER_RADIUS_REGULAR_PT,
};
use crate::charts::marks::scoring::{compute_hard_overlap_area, compute_series_overlap_score};
use crate::charts::marks::{CalloutMark, OverlayMarksOutcome, resolve_callout_color};
use crate::charts::scales::normalize_f64_zero;
use crate::charts::scene::{
    ChartError, ChartPrimitive, ChartStroke, ChartText, ChartTextAnchor, ChartTextBaseline,
    MAX_MARKER_OPTICAL_SCALE, point_from_f64, pt_non_neg_from_f64,
};
use crate::charts::theme::ResolvedChartViewport;
use crate::geometry::{Point, Pt};
use crate::spec::{Rgba, StrokeStyle};
use crate::text::TextMeasureStyle;

const CALLOUT_TIERS_REGULAR_PT: [f64; 3] = [14.0, 28.0, 44.0];
const CALLOUT_TIERS_COMPACT_PT: [f64; 3] = [10.0, 20.0, 32.0];
const CALLOUT_DOT_RADIUS_REGULAR_PT: f64 = 2.5;
const CALLOUT_DOT_RADIUS_COMPACT_PT: f64 = 2.0;
const CALLOUT_ANCHOR_CLEARANCE_REGULAR_PT: f64 = 6.3;
const CALLOUT_ANCHOR_CLEARANCE_COMPACT_PT: f64 = 5.1;

const _: () = {
    let reg_diag = (POINT_MARKER_RADIUS_REGULAR_PT * MAX_MARKER_OPTICAL_SCALE
        + 0.5 * POINT_MARKER_HALO_STROKE_PT)
        * SQRT_2
        + 0.05;
    let cmp_diag = (POINT_MARKER_RADIUS_COMPACT_PT * MAX_MARKER_OPTICAL_SCALE
        + 0.5 * POINT_MARKER_HALO_STROKE_PT)
        * SQRT_2
        + 0.05;
    assert!(CALLOUT_ANCHOR_CLEARANCE_REGULAR_PT >= reg_diag);
    assert!(CALLOUT_ANCHOR_CLEARANCE_REGULAR_PT < CALLOUT_TIERS_REGULAR_PT[0]);
    assert!(CALLOUT_ANCHOR_CLEARANCE_COMPACT_PT >= cmp_diag);
    assert!(CALLOUT_ANCHOR_CLEARANCE_COMPACT_PT < CALLOUT_TIERS_COMPACT_PT[0]);
};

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

struct CalloutMetrics {
    tiers: [f64; 3],
    dot_radius: f64,
    trim_start: f64,
    pad_x: f64,
    pad_y: f64,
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
            }
        } else {
            Self {
                tiers: CALLOUT_TIERS_REGULAR_PT,
                dot_radius: CALLOUT_DOT_RADIUS_REGULAR_PT,
                trim_start: CALLOUT_ANCHOR_CLEARANCE_REGULAR_PT,
                pad_x: CALLOUT_CARD_PAD_X_REGULAR_PT,
                pad_y: CALLOUT_CARD_PAD_Y_REGULAR_PT,
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct LeaderCrossings {
    hard: usize,
    series: usize,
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

pub(super) struct ResolvedCallout<'a> {
    pub(super) anchor_x_pt: Pt,
    pub(super) anchor_y_pt: Pt,
    pub(super) text: &'a str,
    pub(super) accent: Rgba,
}

/// Shared 3-tier x 8-direction obstacle-avoiding placement for resolved `callout` marks.
pub(super) fn render_resolved_callouts(
    canvas: &mut PlotCanvas<'_>,
    resolved: &[ResolvedCallout<'_>],
    env: CanvasMarkEnv<'_>,
    series_obstacles: &SeriesObstacles,
    hard_obstacles: &mut Vec<Aabb>,
    outcome: &mut OverlayMarksOutcome,
) -> Result<(), ChartError> {
    let metrics = CalloutMetrics::for_viewport(canvas.resolved_viewport);
    let typo = canvas.resolved_viewport.typography;
    let mut placed_leaders: Vec<Segment2D> = Vec::new();
    let callout_text_style = TextMeasureStyle {
        families: env.family_refs,
        size: typo.value_size,
        weight: CALLOUT_TEXT_WEIGHT,
        italic: false,
        letter_spacing: Pt::ZERO,
        tnum: false,
    };

    for co in resolved {
        let ax = f64::from(co.anchor_x_pt.get());
        let ay = f64::from(co.anchor_y_pt.get());

        let measured = canvas.fonts.measure_text(co.text, &callout_text_style);
        canvas
            .missing_glyphs
            .extend(measured.missing_glyphs.iter().copied());
        let text_w = f64::from(measured.width.get());
        let asc = f64::from(measured.ascent.get()).max(f64::from(measured.cap_height.get()));
        let desc = f64::from(measured.descent.get());
        let cap_h = f64::from(measured.cap_height.get());
        let card_w = text_w + 2.0 * metrics.pad_x;
        let card_h = (asc + desc).max(cap_h) + 2.0 * metrics.pad_y;

        let mut best: Option<(Aabb, (f64, f64), CalloutScore)> = None;

        for (tier_idx, &tier_dist) in metrics.tiers.iter().enumerate() {
            for (dir_idx, &dir) in CalloutDirection::ALL.iter().enumerate() {
                let cand = dir.place_box(ax, ay, tier_dist, card_w, card_h);
                let viewport_overflow_area = cand.outside_area(env.viewport_aabb);
                let plot_outside_area = cand.outside_area(env.plot_aabb);

                let hard_overlap = compute_hard_overlap_area(cand, hard_obstacles);
                let residual_overlap_score = HARD_OBSTACLE_OVERLAP_WEIGHT * hard_overlap
                    + compute_series_overlap_score(cand, series_obstacles);

                let (bx, by) = cand.closest_point(ax, ay);
                let leader_crossings = count_leader_crossings(
                    LeaderRayQuery {
                        ax,
                        ay,
                        bx,
                        by,
                        trim_start: metrics.trim_start,
                    },
                    hard_obstacles,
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
            // Unclipped primitives in `leader -> dot -> card -> text` z-order so leaders are
            // never severed when a card lands outside `plot_box`.
            canvas.unclipped_primitives.push(ChartPrimitive::Line {
                start: Point {
                    x: co.anchor_x_pt,
                    y: co.anchor_y_pt,
                },
                end: point_from_f64("callout.leader_end", bx, by)?,
                stroke: ChartStroke {
                    color: co.accent,
                    width: pt_non_neg_from_f64("callout.leader_width", CALLOUT_LEADER_STROKE_PT)?,
                    style: StrokeStyle::Solid,
                },
            });
            canvas.unclipped_primitives.push(ChartPrimitive::Circle {
                center: Point {
                    x: co.anchor_x_pt,
                    y: co.anchor_y_pt,
                },
                radius: pt_non_neg_from_f64("callout.dot_radius", metrics.dot_radius)?,
                fill: Some(co.accent),
                stroke: Some(ChartStroke {
                    color: canvas.theme.marker_halo_color,
                    width: pt_non_neg_from_f64("callout.halo_width", CALLOUT_HALO_STROKE_PT)?,
                    style: StrokeStyle::Solid,
                }),
            });

            let card_rect = card_aabb.to_rect("callout.card")?;
            canvas.unclipped_primitives.push(ChartPrimitive::Rect {
                rect: card_rect,
                radius: pt_non_neg_from_f64("callout.card_radius", CALLOUT_CARD_RADIUS_PT)?,
                fill: Some(canvas.theme.callout_fill),
                stroke: Some(ChartStroke {
                    color: co.accent,
                    width: pt_non_neg_from_f64("callout.card_stroke", CALLOUT_CARD_STROKE_PT)?,
                    style: StrokeStyle::Solid,
                }),
            });

            let text_x = card_aabb.left + 0.5 * card_w;
            let text_y = card_aabb.top + metrics.pad_y + asc - 0.5 * cap_h;
            canvas
                .unclipped_primitives
                .push(ChartPrimitive::Text(ChartText {
                    content: co.text.to_owned(),
                    position: point_from_f64("callout.text", text_x, text_y)?,
                    anchor: ChartTextAnchor::Middle,
                    baseline: ChartTextBaseline::CapCenter,
                    size: typo.value_size,
                    weight: CALLOUT_TEXT_WEIGHT,
                    italic: false,
                    tnum: false,
                    color: canvas.theme.label_color,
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
            if best_score.viewport_overflow_area > 0.0 || card_aabb.exceeds(env.viewport_aabb) {
                outcome.callout_out_of_bounds_count += 1;
            }
        }
    }
    Ok(())
}

/// Pass 6: categorical `callout` marks delegating to `render_resolved_callouts`.
pub(super) fn render_callouts(
    ctx: &mut CartesianPlotContext<'_>,
    callouts: &[&CalloutMark],
    env: &MarkRenderEnv<'_>,
    series_obstacles: &SeriesObstacles,
    hard_obstacles: &mut Vec<Aabb>,
    outcome: &mut OverlayMarksOutcome,
) -> Result<(), ChartError> {
    let mut resolved = Vec::with_capacity(callouts.len());
    for &co in callouts {
        let Some((anchor_x_pt, anchor_y_pt)) =
            resolve_mark_anchor(ctx, "callout", co.category_index, co.value, outcome)?
        else {
            continue;
        };
        resolved.push(ResolvedCallout {
            anchor_x_pt,
            anchor_y_pt,
            text: &co.text,
            accent: resolve_callout_color(co.color, ctx.theme),
        });
    }
    render_resolved_callouts(
        &mut PlotCanvas::from_cartesian(ctx),
        &resolved,
        env.as_canvas_env(),
        series_obstacles,
        hard_obstacles,
        outcome,
    )
}
