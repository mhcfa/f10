//! Overlay mark placement and rendering (`referenceLine`, `callout`).

use std::cmp::Ordering;
use std::f64::consts::FRAC_1_SQRT_2;

use crate::charts::cartesian::{CartesianPlotContext, ChartOrientation};
use crate::charts::marks::geom::{
    Aabb, Segment2D, SeriesObstacles, segment_interior_overlap_length, segment_intersects_aabb,
    segments_intersect,
};
use crate::charts::marks::scoring::{
    LabelSlotScore, compute_hard_overlap_area, compute_series_overlap_score, emit_label_backdrop,
    score_label_slot,
};
use crate::charts::marks::{CalloutMark, ChartMark, OverlayMarksOutcome, ReferenceLineMark};
use crate::charts::scales::normalize_f64_zero;
use crate::charts::scene::{
    ChartClipState, ChartError, ChartPrimitive, ChartStroke, ChartText, ChartTextAnchor,
    ChartTextBaseline, TextBoxMetrics, chart_text_aabb, point_from_f64, pt_from_f64,
    pt_non_neg_from_f64,
};
use crate::charts::theme::ResolvedChartViewport;
use crate::geometry::{Point, Pt, Rect};
use crate::spec::StrokeStyle;
use crate::text::TextMeasureStyle;

const REF_LINE_WIDTH_REGULAR_PT: f64 = 1.0;
const REF_LINE_WIDTH_COMPACT_PT: f64 = 0.75;

pub(crate) const fn ref_line_stroke_width_pt(resolved_vp: ResolvedChartViewport) -> f64 {
    if resolved_vp.is_compact {
        REF_LINE_WIDTH_COMPACT_PT
    } else {
        REF_LINE_WIDTH_REGULAR_PT
    }
}
const REF_LINE_BREAK_PAD_ALONG_PT: f64 = 1.5;
const REF_LINE_BREAK_PAD_PERP_PT: f64 = 0.5;
const REF_LABEL_EDGE_INSET_PT: f64 = 4.0;
const REF_LABEL_GAP_REGULAR_PT: f64 = 3.0;
const REF_LABEL_GAP_COMPACT_PT: f64 = 2.5;
const REF_LABEL_WEIGHT: u16 = 500;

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
    TopRight,
    TopLeft,
    BottomRight,
    BottomLeft,
}

impl RefLabelSlot {
    const VERTICAL: [Self; 4] = [
        Self::RightAbove,
        Self::LeftAbove,
        Self::RightBelow,
        Self::LeftBelow,
    ];

    const HORIZONTAL: [Self; 4] = [
        Self::TopRight,
        Self::TopLeft,
        Self::BottomRight,
        Self::BottomLeft,
    ];

    const fn for_orientation(orientation: ChartOrientation) -> &'static [Self; 4] {
        match orientation {
            ChartOrientation::Vertical => &Self::VERTICAL,
            ChartOrientation::Horizontal => &Self::HORIZONTAL,
        }
    }

    fn geometry(
        self,
        plot_aabb: Aabb,
        axis_pos_f64: f64,
        ref_gap: f64,
    ) -> Result<(Point, ChartTextAnchor, ChartTextBaseline), ChartError> {
        let (x, y, anchor, baseline) = match self {
            Self::RightAbove => (
                plot_aabb.right - REF_LABEL_EDGE_INSET_PT,
                axis_pos_f64 - ref_gap,
                ChartTextAnchor::End,
                ChartTextBaseline::Alphabetic,
            ),
            Self::LeftAbove => (
                plot_aabb.left + REF_LABEL_EDGE_INSET_PT,
                axis_pos_f64 - ref_gap,
                ChartTextAnchor::Start,
                ChartTextBaseline::Alphabetic,
            ),
            Self::RightBelow => (
                plot_aabb.right - REF_LABEL_EDGE_INSET_PT,
                axis_pos_f64 + ref_gap,
                ChartTextAnchor::End,
                ChartTextBaseline::Hanging,
            ),
            Self::LeftBelow => (
                plot_aabb.left + REF_LABEL_EDGE_INSET_PT,
                axis_pos_f64 + ref_gap,
                ChartTextAnchor::Start,
                ChartTextBaseline::Hanging,
            ),
            Self::TopRight => (
                axis_pos_f64 + ref_gap,
                plot_aabb.top + REF_LABEL_EDGE_INSET_PT,
                ChartTextAnchor::Start,
                ChartTextBaseline::Hanging,
            ),
            Self::TopLeft => (
                axis_pos_f64 - ref_gap,
                plot_aabb.top + REF_LABEL_EDGE_INSET_PT,
                ChartTextAnchor::End,
                ChartTextBaseline::Hanging,
            ),
            Self::BottomRight => (
                axis_pos_f64 + ref_gap,
                plot_aabb.bottom - REF_LABEL_EDGE_INSET_PT,
                ChartTextAnchor::Start,
                ChartTextBaseline::Alphabetic,
            ),
            Self::BottomLeft => (
                axis_pos_f64 - ref_gap,
                plot_aabb.bottom - REF_LABEL_EDGE_INSET_PT,
                ChartTextAnchor::End,
                ChartTextBaseline::Alphabetic,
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

/// Renders all overlay marks (`referenceLine` then `callout`) into `ctx`.
pub(super) fn render_overlay_marks(
    ctx: &mut CartesianPlotContext<'_>,
    marks: &[ChartMark],
    primary_label_boxes: &[Rect],
    series_obstacles: &SeriesObstacles,
) -> Result<OverlayMarksOutcome, ChartError> {
    if marks.is_empty() {
        return Ok(OverlayMarksOutcome::default());
    }

    let plot_aabb = Aabb::from_rect(ctx.plot_box);
    let viewport_aabb = Aabb::from_viewport(ctx.resolved_viewport.viewport);
    let legend_card_aabb = ctx.legend_card_box.map(Aabb::from_rect);
    let family_refs: Vec<&str> = ctx.theme.font_families.iter().map(String::as_str).collect();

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

    let mut outcome = OverlayMarksOutcome::default();
    let env = MarkRenderEnv {
        plot_aabb,
        viewport_aabb,
        family_refs: &family_refs,
        series_obstacles,
    };

    render_reference_lines(
        ctx,
        &ref_lines,
        primary_label_boxes,
        &env,
        &mut hard_obstacles,
        &mut outcome,
    )?;
    render_callouts(ctx, &callouts, &env, &mut hard_obstacles, &mut outcome)?;

    Ok(outcome)
}

struct MarkRenderEnv<'a> {
    plot_aabb: Aabb,
    viewport_aabb: Aabb,
    family_refs: &'a [&'a str],
    series_obstacles: &'a SeriesObstacles,
}

fn make_ref_line_point(orientation: ChartOrientation, fixed_pt: Pt, along_pt: Pt) -> Point {
    match orientation {
        ChartOrientation::Vertical => Point {
            x: along_pt,
            y: fixed_pt,
        },
        ChartOrientation::Horizontal => Point {
            x: fixed_pt,
            y: along_pt,
        },
    }
}

/// Breaks `[span_start, span_end]` around any label box whose perpendicular extent intersects the
/// stroke band (`0.5 * stroke_w + 0.5pt`), padded by `1.5pt` along the line axis.
fn break_reference_line_intervals<'a>(
    orientation: ChartOrientation,
    span_start: f64,
    span_end: f64,
    axis_pos_f64: f64,
    ref_stroke_w: f64,
    label_boxes: impl Iterator<Item = &'a Rect>,
) -> Result<Vec<(Pt, Pt)>, ChartError> {
    let band_half = 0.5 * ref_stroke_w + REF_LINE_BREAK_PAD_PERP_PT;
    let band_lo = axis_pos_f64 - band_half;
    let band_hi = axis_pos_f64 + band_half;

    let mut gaps: Vec<(f64, f64)> = Vec::new();
    for &rect in label_boxes {
        let lb = Aabb::from_rect(rect);
        let (perp_lo, perp_hi, along_lo, along_hi) = match orientation {
            ChartOrientation::Vertical => (lb.top, lb.bottom, lb.left, lb.right),
            ChartOrientation::Horizontal => (lb.left, lb.right, lb.top, lb.bottom),
        };
        if perp_hi > band_lo && perp_lo < band_hi {
            let start = (along_lo - REF_LINE_BREAK_PAD_ALONG_PT).clamp(span_start, span_end);
            let end = (along_hi + REF_LINE_BREAK_PAD_ALONG_PT).clamp(span_start, span_end);
            if end > start {
                gaps.push((start, end));
            }
        }
    }

    if gaps.is_empty() {
        let (start_field, end_field) = match orientation {
            ChartOrientation::Vertical => ("ref_line.left", "ref_line.right"),
            ChartOrientation::Horizontal => ("ref_line.top", "ref_line.bottom"),
        };
        return Ok(vec![(
            pt_from_f64(start_field, span_start)?,
            pt_from_f64(end_field, span_end)?,
        )]);
    }

    gaps.sort_by(|a, b| a.0.total_cmp(&b.0).then_with(|| a.1.total_cmp(&b.1)));
    let mut segments = Vec::with_capacity(gaps.len() + 1);
    let mut cursor = span_start;
    for (gap_start, gap_end) in gaps {
        if gap_start > cursor {
            let seg_start = pt_from_f64("ref_line.seg_start", cursor)?;
            let seg_end = pt_from_f64("ref_line.seg_end", gap_start)?;
            if seg_end.get() > seg_start.get() {
                segments.push((seg_start, seg_end));
            }
        }
        cursor = cursor.max(gap_end);
    }
    if span_end > cursor {
        let seg_start = pt_from_f64("ref_line.seg_start", cursor)?;
        let seg_end = pt_from_f64("ref_line.seg_end", span_end)?;
        if seg_end.get() > seg_start.get() {
            segments.push((seg_start, seg_end));
        }
    }
    Ok(segments)
}

/// Emits reference-line segments across the plot axis perpendicular to values (horizontal on
/// `Vertical` charts, vertical on `Horizontal` charts), breaking around intersecting label boxes.
fn emit_reference_line_segments<'a>(
    clipped_primitives: &mut Vec<ChartPrimitive>,
    orientation: ChartOrientation,
    plot_aabb: Aabb,
    axis_pos_pt: Pt,
    stroke: ChartStroke,
    label_boxes: impl Iterator<Item = &'a Rect>,
) -> Result<(), ChartError> {
    let (span_start, span_end) = match orientation {
        ChartOrientation::Vertical => (plot_aabb.left, plot_aabb.right),
        ChartOrientation::Horizontal => (plot_aabb.top, plot_aabb.bottom),
    };
    let segments = break_reference_line_intervals(
        orientation,
        span_start,
        span_end,
        f64::from(axis_pos_pt.get()),
        f64::from(stroke.width.get()),
        label_boxes,
    )?;
    for (seg_start, seg_end) in segments {
        clipped_primitives.push(ChartPrimitive::Line {
            start: make_ref_line_point(orientation, axis_pos_pt, seg_start),
            end: make_ref_line_point(orientation, axis_pos_pt, seg_end),
            stroke,
        });
    }
    Ok(())
}

/// Pass 1: `referenceLine` marks (clipped orientation-aware line + 4-slot auto-scored unclipped label).
fn render_reference_lines(
    ctx: &mut CartesianPlotContext<'_>,
    ref_lines: &[&ReferenceLineMark],
    primary_label_boxes: &[Rect],
    env: &MarkRenderEnv<'_>,
    hard_obstacles: &mut Vec<Aabb>,
    outcome: &mut OverlayMarksOutcome,
) -> Result<(), ChartError> {
    let (d_min, d_max) = ctx.value_scale.domain();
    let is_compact = ctx.resolved_viewport.is_compact;
    let typo = ctx.resolved_viewport.typography;
    let ref_stroke_w = ref_line_stroke_width_pt(ctx.resolved_viewport);
    let ref_gap = if is_compact {
        REF_LABEL_GAP_COMPACT_PT
    } else {
        REF_LABEL_GAP_REGULAR_PT
    };
    let ref_label_style = TextMeasureStyle {
        families: env.family_refs,
        size: typo.value_size,
        weight: REF_LABEL_WEIGHT,
        italic: false,
        letter_spacing: Pt::ZERO,
        tnum: false,
    };
    let slots = RefLabelSlot::for_orientation(ctx.orientation);

    for &rl in ref_lines {
        let val = normalize_f64_zero(rl.value);
        if val < d_min || val > d_max {
            outcome.clip_state = ChartClipState::Clipped;
            continue;
        }
        let axis_pos_pt = ctx.value_scale.map(val)?;
        let axis_pos_f64 = f64::from(axis_pos_pt.get());
        let color = rl.color.unwrap_or(ctx.theme.reference_line_color);
        let style = rl.line_style.unwrap_or(StrokeStyle::Dashed);

        let stroke = ChartStroke {
            color,
            width: pt_non_neg_from_f64("ref_line.width", ref_stroke_w)?,
            style,
        };
        emit_reference_line_segments(
            &mut ctx.clipped_primitives,
            ctx.orientation,
            env.plot_aabb,
            axis_pos_pt,
            stroke,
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
            for (slot_idx, &slot) in slots.iter().enumerate() {
                let (pos, anchor, baseline) =
                    slot.geometry(env.plot_aabb, axis_pos_f64, ref_gap)?;
                let rect = chart_text_aabb(pos, anchor, baseline, metrics)?;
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
    Ok(())
}

/// Pass 2: `callout` marks (3 tiers x 8 directions obstacle-avoiding placement).
fn render_callouts(
    ctx: &mut CartesianPlotContext<'_>,
    callouts: &[&CalloutMark],
    env: &MarkRenderEnv<'_>,
    hard_obstacles: &mut Vec<Aabb>,
    outcome: &mut OverlayMarksOutcome,
) -> Result<(), ChartError> {
    let (d_min, d_max) = ctx.value_scale.domain();
    let is_compact = ctx.resolved_viewport.is_compact;
    let typo = ctx.resolved_viewport.typography;
    let mut placed_leaders: Vec<Segment2D> = Vec::new();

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
        families: env.family_refs,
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

    for &co in callouts {
        let val = normalize_f64_zero(co.value);
        if val < d_min || val > d_max {
            outcome.clip_state = ChartClipState::Clipped;
            continue;
        }
        let cat_pos_pt = ctx
            .category_scale
            .center(co.category_index)
            .ok_or_else(|| ChartError::InvalidInput {
                field: "marks",
                message: format!(
                    "callout category_index {} out of band scale bounds",
                    co.category_index
                ),
            })?;
        let val_pos_pt = ctx.value_scale.map(val)?;
        let (anchor_x_pt, anchor_y_pt) = match ctx.orientation {
            ChartOrientation::Vertical => (cat_pos_pt, val_pos_pt),
            ChartOrientation::Horizontal => (val_pos_pt, cat_pos_pt),
        };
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
                let viewport_overflow_area = cand.outside_area(env.viewport_aabb);
                let plot_outside_area = cand.outside_area(env.plot_aabb);

                let hard_overlap = compute_hard_overlap_area(cand, hard_obstacles);
                let residual_overlap_score = HARD_OBSTACLE_OVERLAP_WEIGHT * hard_overlap
                    + compute_series_overlap_score(cand, env.series_obstacles);

                let (bx, by) = cand.closest_point(ax, ay);
                let leader_crossings = count_leader_crossings(
                    LeaderRayQuery {
                        ax,
                        ay,
                        bx,
                        by,
                        trim_start,
                    },
                    hard_obstacles,
                    env.series_obstacles,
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
            if best_score.viewport_overflow_area > 0.0 || card_aabb.exceeds(env.viewport_aabb) {
                outcome.callout_out_of_bounds_count += 1;
            }
        }
    }
    Ok(())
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
