//! Overlay mark placement and rendering (`band`, `referenceLine`, `pointMarker`, `callout`).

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
use crate::charts::marks::{
    BandMark, BandSpan, CalloutMark, ChartMark, DEFAULT_BAND_OPACITY, DEFAULT_POINT_MARKER_SHAPE,
    MarkLabelPlacement, OverlayMarksOutcome, PointMarkerMark, ReferenceLineMark,
    default_mark_accent_color, scale_rgba_alpha,
};
use crate::charts::scales::normalize_f64_zero;
use crate::charts::scene::{
    ChartClipState, ChartError, ChartPrimitive, ChartStroke, ChartText, ChartTextAnchor,
    ChartTextBaseline, TextBoxMetrics, chart_text_aabb, marker_primitive, point_from_f64,
    pt_from_f64, pt_non_neg_from_f64,
};
use crate::charts::theme::ResolvedChartViewport;
use crate::geometry::{Point, Pt, Rect};
use crate::spec::{Rgba, StrokeStyle};
use crate::text::TextMeasureStyle;

const REF_LINE_WIDTH_REGULAR_PT: f64 = 1.0;
const REF_LINE_WIDTH_COMPACT_PT: f64 = 0.75;
const BAND_EDGE_WIDTH_REGULAR_PT: f64 = 0.75;
const BAND_EDGE_WIDTH_COMPACT_PT: f64 = 0.5;

pub(crate) const fn ref_line_stroke_width_pt(resolved_vp: ResolvedChartViewport) -> f64 {
    if resolved_vp.is_compact {
        REF_LINE_WIDTH_COMPACT_PT
    } else {
        REF_LINE_WIDTH_REGULAR_PT
    }
}

const REF_LINE_BREAK_PAD_ALONG_PT: f64 = 1.5;
const REF_LINE_BREAK_PAD_PERP_PT: f64 = 0.5;
const MARK_LABEL_EDGE_INSET_PT: f64 = 4.0;
const MARK_LABEL_GAP_REGULAR_PT: f64 = 3.0;
const MARK_LABEL_GAP_COMPACT_PT: f64 = 2.5;
const MARK_LABEL_WEIGHT: u16 = 500;

const POINT_MARKER_RADIUS_REGULAR_PT: f64 = 3.5;
const POINT_MARKER_RADIUS_COMPACT_PT: f64 = 2.75;
const POINT_MARKER_HALO_STROKE_PT: f64 = 0.75;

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

const fn mark_label_gap_pt(is_compact: bool) -> f64 {
    if is_compact {
        MARK_LABEL_GAP_COMPACT_PT
    } else {
        MARK_LABEL_GAP_REGULAR_PT
    }
}

fn inline_label(label: Option<&str>, placement: Option<MarkLabelPlacement>) -> Option<&str> {
    let text = label?;
    match placement.unwrap_or(MarkLabelPlacement::Inline) {
        MarkLabelPlacement::Inline => Some(text),
        MarkLabelPlacement::Legend => None,
    }
}

/// Visual strip direction unifying `(chart orientation, band span)` across all presets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BandStripOrientation {
    HorizontalStrip,
    VerticalStrip,
}

impl BandStripOrientation {
    const fn resolve(chart_orientation: ChartOrientation, span: BandSpan) -> Self {
        match (chart_orientation, span) {
            (ChartOrientation::Vertical, BandSpan::Value { .. })
            | (ChartOrientation::Horizontal, BandSpan::Category { .. }) => Self::HorizontalStrip,
            (ChartOrientation::Vertical, BandSpan::Category { .. })
            | (ChartOrientation::Horizontal, BandSpan::Value { .. }) => Self::VerticalStrip,
        }
    }
}

struct PendingBandLabel<'a> {
    text: &'a str,
    color: Rgba,
    strip_orientation: BandStripOrientation,
    band_aabb: Aabb,
}

struct PendingPointMarkerLabel<'a> {
    text: &'a str,
    color: Rgba,
    ax: f64,
    ay: f64,
}

struct InlineLabelRequest<'a> {
    text: &'a str,
    color: Rgba,
    backdrop_field: &'static str,
    series_obstacles: &'a SeriesObstacles,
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
                plot_aabb.right - MARK_LABEL_EDGE_INSET_PT,
                axis_pos_f64 - ref_gap,
                ChartTextAnchor::End,
                ChartTextBaseline::Alphabetic,
            ),
            Self::LeftAbove => (
                plot_aabb.left + MARK_LABEL_EDGE_INSET_PT,
                axis_pos_f64 - ref_gap,
                ChartTextAnchor::Start,
                ChartTextBaseline::Alphabetic,
            ),
            Self::RightBelow => (
                plot_aabb.right - MARK_LABEL_EDGE_INSET_PT,
                axis_pos_f64 + ref_gap,
                ChartTextAnchor::End,
                ChartTextBaseline::Hanging,
            ),
            Self::LeftBelow => (
                plot_aabb.left + MARK_LABEL_EDGE_INSET_PT,
                axis_pos_f64 + ref_gap,
                ChartTextAnchor::Start,
                ChartTextBaseline::Hanging,
            ),
            Self::TopRight => (
                axis_pos_f64 + ref_gap,
                plot_aabb.top + MARK_LABEL_EDGE_INSET_PT,
                ChartTextAnchor::Start,
                ChartTextBaseline::Hanging,
            ),
            Self::TopLeft => (
                axis_pos_f64 - ref_gap,
                plot_aabb.top + MARK_LABEL_EDGE_INSET_PT,
                ChartTextAnchor::End,
                ChartTextBaseline::Hanging,
            ),
            Self::BottomRight => (
                axis_pos_f64 + ref_gap,
                plot_aabb.bottom - MARK_LABEL_EDGE_INSET_PT,
                ChartTextAnchor::Start,
                ChartTextBaseline::Alphabetic,
            ),
            Self::BottomLeft => (
                axis_pos_f64 - ref_gap,
                plot_aabb.bottom - MARK_LABEL_EDGE_INSET_PT,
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

/// Renders all overlay marks (`band` background behind series, `referenceLine`, `band` inline
/// labels, `pointMarker`, then `callout`) into `ctx`.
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

    let mut bands = Vec::new();
    let mut ref_lines = Vec::new();
    let mut point_markers = Vec::new();
    let mut callouts = Vec::new();
    for mark in marks {
        match mark {
            ChartMark::ReferenceLine(rl) => ref_lines.push(rl),
            ChartMark::Band(band) => bands.push(band),
            ChartMark::PointMarker(pm) => point_markers.push(pm),
            ChartMark::Callout(co) => callouts.push(co),
        }
    }

    // Shared hard obstacles across referenceLine, band, pointMarker, and callout placement:
    // legend_card_box + external_legend_boxes + frame_label_boxes + primary_label_boxes
    // (extended incrementally with placed inline mark label boxes and callout cards).
    let mut hard_obstacles: Vec<Aabb> = Vec::with_capacity(
        usize::from(legend_card_aabb.is_some())
            + ctx.external_legend_boxes.len()
            + ctx.frame_label_boxes.len()
            + primary_label_boxes.len()
            + ref_lines.len()
            + bands.len()
            + point_markers.len()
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

    // 1. Prepend `band` fills and optional boundary edge strokes strictly behind preset series.
    let pending_band_labels = render_bands_background(ctx, &bands, &env, &mut outcome)?;

    // 3. `referenceLine` segments (broken around primary + prior ref labels) + inline labels.
    render_reference_lines(
        ctx,
        &ref_lines,
        primary_label_boxes,
        &env,
        &mut hard_obstacles,
        &mut outcome,
    )?;

    // 4. `band` inline labels (unclipped; band geometry stays excluded from `series_obstacles`).
    render_band_inline_labels(
        ctx,
        &pending_band_labels,
        &env,
        &mut hard_obstacles,
        &mut outcome,
    )?;

    // 5. `pointMarker` clipped shapes (all in-range AABBs added to augmented `SeriesObstacles`)
    //    followed by `pointMarker` inline labels.
    let augmented_obstacles =
        render_point_markers(ctx, &point_markers, &env, &mut hard_obstacles, &mut outcome)?;
    let callout_obstacles = augmented_obstacles.as_ref().unwrap_or(env.series_obstacles);

    // 6. `callout` leaders + anchor dots + cards + text avoiding `pointMarker` shapes and prior
    //    inline mark labels.
    render_callouts(
        ctx,
        &callouts,
        &env,
        callout_obstacles,
        &mut hard_obstacles,
        &mut outcome,
    )?;

    Ok(outcome)
}

struct MarkRenderEnv<'a> {
    plot_aabb: Aabb,
    viewport_aabb: Aabb,
    family_refs: &'a [&'a str],
    series_obstacles: &'a SeriesObstacles,
}

fn place_scored_inline_label<I, F>(
    ctx: &mut CartesianPlotContext<'_>,
    env: &MarkRenderEnv<'_>,
    req: InlineLabelRequest<'_>,
    hard_obstacles: &mut Vec<Aabb>,
    outcome: &mut OverlayMarksOutcome,
    build_candidates: F,
) -> Result<(), ChartError>
where
    I: IntoIterator<Item = (Point, ChartTextAnchor, ChartTextBaseline)>,
    F: FnOnce(TextBoxMetrics) -> Result<I, ChartError>,
{
    let is_compact = ctx.resolved_viewport.is_compact;
    let typo = ctx.resolved_viewport.typography;
    let label_style = TextMeasureStyle {
        families: env.family_refs,
        size: typo.value_size,
        weight: MARK_LABEL_WEIGHT,
        italic: false,
        letter_spacing: Pt::ZERO,
        tnum: false,
    };
    let measured = ctx.fonts.measure_text(req.text, &label_style);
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
    for (slot_idx, (pos, anchor, baseline)) in build_candidates(metrics)?.into_iter().enumerate() {
        let rect = chart_text_aabb(pos, anchor, baseline, metrics)?;
        let cand = Aabb::from_rect(rect);
        let (effective, needs_backdrop, score) = score_label_slot(
            cand,
            env.viewport_aabb,
            env.plot_aabb,
            hard_obstacles,
            req.series_obstacles,
            is_compact,
            slot_idx,
        );
        let is_better = match best_slot {
            None => true,
            Some((_, _, _, _, _, _, best_score)) => score.cmp_lex(&best_score) == Ordering::Less,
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
            let pill_rect = effective.to_rect(req.backdrop_field)?;
            emit_label_backdrop(
                &mut ctx.unclipped_primitives,
                pill_rect,
                ctx.theme.callout_fill,
            )?;
            pill_rect
        } else {
            chosen_rect
        };
        outcome.mark_label_boxes.push(recorded_rect);
        hard_obstacles.push(Aabb::from_rect(recorded_rect));
        ctx.unclipped_primitives
            .push(ChartPrimitive::Text(ChartText {
                content: req.text.to_owned(),
                position: chosen_pos,
                anchor: chosen_anchor,
                baseline: chosen_baseline,
                size: typo.value_size,
                weight: MARK_LABEL_WEIGHT,
                italic: false,
                tnum: false,
                color: req.color,
            }));
    }
    Ok(())
}

fn make_band_edge_line(
    strip_orientation: BandStripOrientation,
    edge_pt: Pt,
    plot_left: Pt,
    plot_top: Pt,
    plot_right: Pt,
    plot_bottom: Pt,
    stroke: ChartStroke,
) -> ChartPrimitive {
    let (start, end) = match strip_orientation {
        BandStripOrientation::HorizontalStrip => (
            Point {
                x: plot_left,
                y: edge_pt,
            },
            Point {
                x: plot_right,
                y: edge_pt,
            },
        ),
        BandStripOrientation::VerticalStrip => (
            Point {
                x: edge_pt,
                y: plot_top,
            },
            Point {
                x: edge_pt,
                y: plot_bottom,
            },
        ),
    };
    ChartPrimitive::Line { start, end, stroke }
}

/// Pass 1: Prepend `band` background fills and optional boundary edges to `ctx.clipped_primitives`.
fn render_bands_background<'a>(
    ctx: &mut CartesianPlotContext<'_>,
    bands: &[&'a BandMark],
    env: &MarkRenderEnv<'_>,
    outcome: &mut OverlayMarksOutcome,
) -> Result<Vec<PendingBandLabel<'a>>, ChartError> {
    if bands.is_empty() {
        return Ok(Vec::new());
    }

    let (d_min, d_max) = ctx.value_scale.domain();
    let edge_width_pt = pt_non_neg_from_f64(
        "band.edge_width",
        if ctx.resolved_viewport.is_compact {
            BAND_EDGE_WIDTH_COMPACT_PT
        } else {
            BAND_EDGE_WIDTH_REGULAR_PT
        },
    )?;
    let plot_left = ctx.plot_box.x();
    let plot_top = ctx.plot_box.y();
    let plot_right = ctx
        .plot_box
        .right()
        .ok_or_else(|| ChartError::InvalidInput {
            field: "plot_box",
            message: "plot_box right edge overflowed f32".to_owned(),
        })?;
    let plot_bottom = ctx
        .plot_box
        .bottom()
        .ok_or_else(|| ChartError::InvalidInput {
            field: "plot_box",
            message: "plot_box bottom edge overflowed f32".to_owned(),
        })?;

    let mut band_clipped = Vec::new();
    let mut pending_labels = Vec::new();

    for &band in bands {
        let strip_orientation = BandStripOrientation::resolve(ctx.orientation, band.span);
        let (start_pt, end_pt, emit_start, emit_end) = match band.span {
            BandSpan::Value { start, end } => {
                let s = normalize_f64_zero(start);
                let e = normalize_f64_zero(end);
                if e <= d_min || s >= d_max {
                    outcome.clip_state = ChartClipState::Clipped;
                    continue;
                }
                if s < d_min || e > d_max {
                    outcome.clip_state = ChartClipState::Clipped;
                }
                let vis_start = s.clamp(d_min, d_max);
                let vis_end = e.clamp(d_min, d_max);
                (
                    ctx.value_scale.map(vis_start)?,
                    ctx.value_scale.map(vis_end)?,
                    s >= d_min && s <= d_max,
                    e >= d_min && e <= d_max,
                )
            }
            BandSpan::Category {
                start_index,
                end_index,
            } => {
                let start_pt = ctx.category_scale.slot_start(start_index).ok_or_else(|| {
                    ChartError::InvalidInput {
                        field: "marks",
                        message: format!(
                            "band span.start_index {start_index} out of band scale bounds"
                        ),
                    }
                })?;
                let end_pt = ctx.category_scale.slot_end(end_index).ok_or_else(|| {
                    ChartError::InvalidInput {
                        field: "marks",
                        message: format!(
                            "band span.end_index {end_index} out of band scale bounds"
                        ),
                    }
                })?;
                (start_pt, end_pt, true, true)
            }
        };

        let lo_pt = start_pt.min(end_pt);
        let hi_pt = start_pt.max(end_pt);
        let lo_f64 = f64::from(lo_pt.get());
        let hi_f64 = f64::from(hi_pt.get());
        let span_size_f64 = (hi_f64 - lo_f64).max(0.0);

        let (fill_rect, band_aabb) = match strip_orientation {
            BandStripOrientation::HorizontalStrip => (
                Rect::new(
                    plot_left,
                    lo_pt,
                    ctx.plot_box.width(),
                    pt_non_neg_from_f64("band.height", span_size_f64)?,
                )?,
                Aabb::from_ltrb(env.plot_aabb.left, lo_f64, env.plot_aabb.right, hi_f64),
            ),
            BandStripOrientation::VerticalStrip => (
                Rect::new(
                    lo_pt,
                    plot_top,
                    pt_non_neg_from_f64("band.width", span_size_f64)?,
                    ctx.plot_box.height(),
                )?,
                Aabb::from_ltrb(lo_f64, env.plot_aabb.top, hi_f64, env.plot_aabb.bottom),
            ),
        };

        let base_color = band.color.unwrap_or(ctx.theme.reference_line_color);
        let opacity = band.opacity.unwrap_or(DEFAULT_BAND_OPACITY);
        let fill_color = scale_rgba_alpha(base_color, opacity);
        if fill_color.a > 0 && fill_rect.width().is_positive() && fill_rect.height().is_positive() {
            band_clipped.push(ChartPrimitive::Rect {
                rect: fill_rect,
                radius: Pt::ZERO,
                fill: Some(fill_color),
                stroke: None,
            });
        }

        if let Some(edge_style) = band.edge_style {
            let stroke = ChartStroke {
                color: base_color,
                width: edge_width_pt,
                style: edge_style,
            };
            if emit_start {
                band_clipped.push(make_band_edge_line(
                    strip_orientation,
                    start_pt,
                    plot_left,
                    plot_top,
                    plot_right,
                    plot_bottom,
                    stroke,
                ));
            }
            if emit_end && (!emit_start || end_pt != start_pt) {
                band_clipped.push(make_band_edge_line(
                    strip_orientation,
                    end_pt,
                    plot_left,
                    plot_top,
                    plot_right,
                    plot_bottom,
                    stroke,
                ));
            }
        }

        if let Some(text) = inline_label(band.label.as_deref(), band.label_placement) {
            pending_labels.push(PendingBandLabel {
                text,
                color: base_color,
                strip_orientation,
                band_aabb,
            });
        }
    }

    if !band_clipped.is_empty() {
        ctx.clipped_primitives.splice(0..0, band_clipped);
    }
    Ok(pending_labels)
}

fn band_label_candidates(
    strip_orientation: BandStripOrientation,
    plot_aabb: Aabb,
    band_aabb: Aabb,
    metrics: TextBoxMetrics,
    gap: f64,
) -> Result<[(Point, ChartTextAnchor, ChartTextBaseline); 4], ChartError> {
    let label_w = f64::from(metrics.width.get());
    let cap_h = f64::from(metrics.cap_height.get());
    let asc = f64::from(metrics.ascent.get()).max(cap_h);
    let desc = f64::from(metrics.descent.get());
    let label_h = asc + desc;

    let raw = match strip_orientation {
        BandStripOrientation::HorizontalStrip => {
            let band_h = band_aabb.bottom - band_aabb.top;
            let left_x = plot_aabb.left + MARK_LABEL_EDGE_INSET_PT;
            let right_x = plot_aabb.right - MARK_LABEL_EDGE_INSET_PT;
            if band_h >= label_h + 2.0 * gap {
                let top_y = band_aabb.top + gap + (asc - cap_h);
                let bot_y = band_aabb.bottom - gap - desc;
                [
                    (
                        right_x,
                        top_y,
                        ChartTextAnchor::End,
                        ChartTextBaseline::Hanging,
                    ),
                    (
                        left_x,
                        top_y,
                        ChartTextAnchor::Start,
                        ChartTextBaseline::Hanging,
                    ),
                    (
                        right_x,
                        bot_y,
                        ChartTextAnchor::End,
                        ChartTextBaseline::Alphabetic,
                    ),
                    (
                        left_x,
                        bot_y,
                        ChartTextAnchor::Start,
                        ChartTextBaseline::Alphabetic,
                    ),
                ]
            } else {
                let above_y = band_aabb.top - gap;
                let below_y = band_aabb.bottom + gap;
                [
                    (
                        right_x,
                        above_y,
                        ChartTextAnchor::End,
                        ChartTextBaseline::Alphabetic,
                    ),
                    (
                        left_x,
                        above_y,
                        ChartTextAnchor::Start,
                        ChartTextBaseline::Alphabetic,
                    ),
                    (
                        right_x,
                        below_y,
                        ChartTextAnchor::End,
                        ChartTextBaseline::Hanging,
                    ),
                    (
                        left_x,
                        below_y,
                        ChartTextAnchor::Start,
                        ChartTextBaseline::Hanging,
                    ),
                ]
            }
        }
        BandStripOrientation::VerticalStrip => {
            let band_w = band_aabb.right - band_aabb.left;
            let top_y = plot_aabb.top + MARK_LABEL_EDGE_INSET_PT;
            let bot_y = plot_aabb.bottom - MARK_LABEL_EDGE_INSET_PT;
            if band_w >= label_w + 2.0 * gap {
                let left_x = band_aabb.left + gap;
                let right_x = band_aabb.right - gap;
                [
                    (
                        left_x,
                        top_y,
                        ChartTextAnchor::Start,
                        ChartTextBaseline::Hanging,
                    ),
                    (
                        right_x,
                        top_y,
                        ChartTextAnchor::End,
                        ChartTextBaseline::Hanging,
                    ),
                    (
                        left_x,
                        bot_y,
                        ChartTextAnchor::Start,
                        ChartTextBaseline::Alphabetic,
                    ),
                    (
                        right_x,
                        bot_y,
                        ChartTextAnchor::End,
                        ChartTextBaseline::Alphabetic,
                    ),
                ]
            } else {
                let right_x = band_aabb.right + gap;
                let left_x = band_aabb.left - gap;
                [
                    (
                        right_x,
                        top_y,
                        ChartTextAnchor::Start,
                        ChartTextBaseline::Hanging,
                    ),
                    (
                        left_x,
                        top_y,
                        ChartTextAnchor::End,
                        ChartTextBaseline::Hanging,
                    ),
                    (
                        right_x,
                        bot_y,
                        ChartTextAnchor::Start,
                        ChartTextBaseline::Alphabetic,
                    ),
                    (
                        left_x,
                        bot_y,
                        ChartTextAnchor::End,
                        ChartTextBaseline::Alphabetic,
                    ),
                ]
            }
        }
    };

    Ok([
        (
            point_from_f64("band_label", raw[0].0, raw[0].1)?,
            raw[0].2,
            raw[0].3,
        ),
        (
            point_from_f64("band_label", raw[1].0, raw[1].1)?,
            raw[1].2,
            raw[1].3,
        ),
        (
            point_from_f64("band_label", raw[2].0, raw[2].1)?,
            raw[2].2,
            raw[2].3,
        ),
        (
            point_from_f64("band_label", raw[3].0, raw[3].1)?,
            raw[3].2,
            raw[3].3,
        ),
    ])
}

/// Pass 4: `band` inline labels placed inside wide strips or outside-adjacent on thin strips.
fn render_band_inline_labels(
    ctx: &mut CartesianPlotContext<'_>,
    pending_labels: &[PendingBandLabel<'_>],
    env: &MarkRenderEnv<'_>,
    hard_obstacles: &mut Vec<Aabb>,
    outcome: &mut OverlayMarksOutcome,
) -> Result<(), ChartError> {
    let gap = mark_label_gap_pt(ctx.resolved_viewport.is_compact);
    for pending in pending_labels {
        place_scored_inline_label(
            ctx,
            env,
            InlineLabelRequest {
                text: pending.text,
                color: pending.color,
                backdrop_field: "band_label.backdrop",
                series_obstacles: env.series_obstacles,
            },
            hard_obstacles,
            outcome,
            |metrics| {
                band_label_candidates(
                    pending.strip_orientation,
                    env.plot_aabb,
                    pending.band_aabb,
                    metrics,
                    gap,
                )
            },
        )?;
    }
    Ok(())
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

/// Pass 3: `referenceLine` marks (clipped orientation-aware line + 4-slot auto-scored unclipped label).
fn render_reference_lines(
    ctx: &mut CartesianPlotContext<'_>,
    ref_lines: &[&ReferenceLineMark],
    primary_label_boxes: &[Rect],
    env: &MarkRenderEnv<'_>,
    hard_obstacles: &mut Vec<Aabb>,
    outcome: &mut OverlayMarksOutcome,
) -> Result<(), ChartError> {
    let (d_min, d_max) = ctx.value_scale.domain();
    let ref_stroke_w = ref_line_stroke_width_pt(ctx.resolved_viewport);
    let ref_gap = mark_label_gap_pt(ctx.resolved_viewport.is_compact);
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
                .chain(outcome.mark_label_boxes.iter()),
        )?;

        if let Some(label_text) = inline_label(rl.label.as_deref(), rl.label_placement) {
            place_scored_inline_label(
                ctx,
                env,
                InlineLabelRequest {
                    text: label_text,
                    color,
                    backdrop_field: "ref_label.backdrop",
                    series_obstacles: env.series_obstacles,
                },
                hard_obstacles,
                outcome,
                |_| {
                    Ok([
                        slots[0].geometry(env.plot_aabb, axis_pos_f64, ref_gap)?,
                        slots[1].geometry(env.plot_aabb, axis_pos_f64, ref_gap)?,
                        slots[2].geometry(env.plot_aabb, axis_pos_f64, ref_gap)?,
                        slots[3].geometry(env.plot_aabb, axis_pos_f64, ref_gap)?,
                    ])
                },
            )?;
        }
    }
    Ok(())
}

fn point_marker_label_candidates(
    ax: f64,
    ay: f64,
    offset: f64,
) -> Result<[(Point, ChartTextAnchor, ChartTextBaseline); 8], ChartError> {
    let diag = offset * FRAC_1_SQRT_2;
    let raw = [
        (
            ax,
            ay - offset,
            ChartTextAnchor::Middle,
            ChartTextBaseline::Alphabetic,
        ),
        (
            ax + offset,
            ay,
            ChartTextAnchor::Start,
            ChartTextBaseline::CapCenter,
        ),
        (
            ax - offset,
            ay,
            ChartTextAnchor::End,
            ChartTextBaseline::CapCenter,
        ),
        (
            ax,
            ay + offset,
            ChartTextAnchor::Middle,
            ChartTextBaseline::Hanging,
        ),
        (
            ax + diag,
            ay - diag,
            ChartTextAnchor::Start,
            ChartTextBaseline::Alphabetic,
        ),
        (
            ax - diag,
            ay - diag,
            ChartTextAnchor::End,
            ChartTextBaseline::Alphabetic,
        ),
        (
            ax + diag,
            ay + diag,
            ChartTextAnchor::Start,
            ChartTextBaseline::Hanging,
        ),
        (
            ax - diag,
            ay + diag,
            ChartTextAnchor::End,
            ChartTextBaseline::Hanging,
        ),
    ];

    Ok([
        (
            point_from_f64("point_marker_label", raw[0].0, raw[0].1)?,
            raw[0].2,
            raw[0].3,
        ),
        (
            point_from_f64("point_marker_label", raw[1].0, raw[1].1)?,
            raw[1].2,
            raw[1].3,
        ),
        (
            point_from_f64("point_marker_label", raw[2].0, raw[2].1)?,
            raw[2].2,
            raw[2].3,
        ),
        (
            point_from_f64("point_marker_label", raw[3].0, raw[3].1)?,
            raw[3].2,
            raw[3].3,
        ),
        (
            point_from_f64("point_marker_label", raw[4].0, raw[4].1)?,
            raw[4].2,
            raw[4].3,
        ),
        (
            point_from_f64("point_marker_label", raw[5].0, raw[5].1)?,
            raw[5].2,
            raw[5].3,
        ),
        (
            point_from_f64("point_marker_label", raw[6].0, raw[6].1)?,
            raw[6].2,
            raw[6].3,
        ),
        (
            point_from_f64("point_marker_label", raw[7].0, raw[7].1)?,
            raw[7].2,
            raw[7].3,
        ),
    ])
}

/// Pass 5: `pointMarker` clipped shapes (added to augmented `SeriesObstacles`) + 8-slot inline
/// labels avoiding all placed `pointMarker` shapes.
fn render_point_markers(
    ctx: &mut CartesianPlotContext<'_>,
    point_markers: &[&PointMarkerMark],
    env: &MarkRenderEnv<'_>,
    hard_obstacles: &mut Vec<Aabb>,
    outcome: &mut OverlayMarksOutcome,
) -> Result<Option<SeriesObstacles>, ChartError> {
    if point_markers.is_empty() {
        return Ok(None);
    }

    let (d_min, d_max) = ctx.value_scale.domain();
    let is_compact = ctx.resolved_viewport.is_compact;
    let radius_f64 = if is_compact {
        POINT_MARKER_RADIUS_COMPACT_PT
    } else {
        POINT_MARKER_RADIUS_REGULAR_PT
    };
    let radius_pt = pt_non_neg_from_f64("point_marker.radius", radius_f64)?;
    let halo_stroke = ChartStroke {
        color: ctx.theme.marker_halo_color,
        width: pt_non_neg_from_f64("point_marker.halo_width", POINT_MARKER_HALO_STROKE_PT)?,
        style: StrokeStyle::Solid,
    };
    let obstacle_r = radius_f64 + 0.5 * POINT_MARKER_HALO_STROKE_PT;
    let label_offset = obstacle_r + mark_label_gap_pt(is_compact);
    let default_accent = default_mark_accent_color(ctx.theme);

    let mut marker_aabbs = Vec::with_capacity(point_markers.len());
    let mut pending_labels = Vec::new();

    for &pm in point_markers {
        let val = normalize_f64_zero(pm.value);
        if val < d_min || val > d_max {
            outcome.clip_state = ChartClipState::Clipped;
            continue;
        }
        let cat_pos_pt = ctx
            .category_scale
            .center(pm.category_index)
            .ok_or_else(|| ChartError::InvalidInput {
                field: "marks",
                message: format!(
                    "pointMarker category_index {} out of band scale bounds",
                    pm.category_index
                ),
            })?;
        let val_pos_pt = ctx.value_scale.map(val)?;
        let (anchor_x_pt, anchor_y_pt) = match ctx.orientation {
            ChartOrientation::Vertical => (cat_pos_pt, val_pos_pt),
            ChartOrientation::Horizontal => (val_pos_pt, cat_pos_pt),
        };
        let color = pm.color.unwrap_or(default_accent);
        let shape = pm.shape.unwrap_or(DEFAULT_POINT_MARKER_SHAPE);
        ctx.clipped_primitives.push(marker_primitive(
            shape,
            Point {
                x: anchor_x_pt,
                y: anchor_y_pt,
            },
            radius_pt,
            color,
            Some(halo_stroke),
        )?);

        let ax = f64::from(anchor_x_pt.get());
        let ay = f64::from(anchor_y_pt.get());
        marker_aabbs.push(Aabb::from_ltrb(
            ax - obstacle_r,
            ay - obstacle_r,
            ax + obstacle_r,
            ay + obstacle_r,
        ));

        if let Some(text) = inline_label(pm.label.as_deref(), pm.label_placement) {
            pending_labels.push(PendingPointMarkerLabel {
                text,
                color,
                ax,
                ay,
            });
        }
    }

    if marker_aabbs.is_empty() {
        return Ok(None);
    }

    let mut augmented = env.series_obstacles.clone();
    augmented.rects.extend(marker_aabbs);

    for pending in &pending_labels {
        place_scored_inline_label(
            ctx,
            env,
            InlineLabelRequest {
                text: pending.text,
                color: pending.color,
                backdrop_field: "point_marker_label.backdrop",
                series_obstacles: &augmented,
            },
            hard_obstacles,
            outcome,
            |_| point_marker_label_candidates(pending.ax, pending.ay, label_offset),
        )?;
    }

    Ok(Some(augmented))
}

/// Pass 6: `callout` marks (3 tiers x 8 directions obstacle-avoiding placement).
fn render_callouts(
    ctx: &mut CartesianPlotContext<'_>,
    callouts: &[&CalloutMark],
    env: &MarkRenderEnv<'_>,
    series_obstacles: &SeriesObstacles,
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
    let default_accent = default_mark_accent_color(ctx.theme);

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
