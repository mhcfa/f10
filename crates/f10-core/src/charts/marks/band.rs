//! `band` overlay mark rendering (background fills, boundary edge lines, and inline labels).

use crate::charts::cartesian::{CartesianPlotContext, ChartOrientation};
use crate::charts::marks::common::{
    InlineLabelColor, InlineLabelRequest, MARK_LABEL_EDGE_INSET_PT, MarkRenderEnv, inline_label,
    mark_label_gap_pt, place_scored_inline_label,
};
use crate::charts::marks::geom::{Aabb, SeriesObstacles};
use crate::charts::marks::{
    BandMark, BandSpan, DEFAULT_BAND_OPACITY, OverlayMarksOutcome, resolve_band_color,
    scale_rgba_alpha,
};
use crate::charts::scales::normalize_f64_zero;
use crate::charts::scene::{
    ChartClipState, ChartError, ChartPrimitive, ChartStroke, ChartTextAnchor, ChartTextBaseline,
    TextBoxMetrics, point_from_f64, pt_non_neg_from_f64,
};
use crate::geometry::{Point, Pt, Rect};
use crate::spec::Rgba;

const BAND_EDGE_WIDTH_REGULAR_PT: f64 = 0.75;
const BAND_EDGE_WIDTH_COMPACT_PT: f64 = 0.5;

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

pub(super) struct PendingBandLabel<'a> {
    text: &'a str,
    color: Rgba,
    strip_orientation: BandStripOrientation,
    band_aabb: Aabb,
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
pub(super) fn render_bands_background<'a>(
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

        let base_color = resolve_band_color(band.color, ctx.theme);
        let opacity = band.opacity.unwrap_or(DEFAULT_BAND_OPACITY);
        let fill_color = scale_rgba_alpha(base_color, opacity);
        let mut emitted_fill = false;
        if fill_color.a > 0 && fill_rect.width().is_positive() && fill_rect.height().is_positive() {
            band_clipped.push(ChartPrimitive::Rect {
                rect: fill_rect,
                radius: Pt::ZERO,
                fill: Some(fill_color),
                stroke: None,
            });
            emitted_fill = true;
        }

        let mut emitted_edge = false;
        if let Some(edge_style) = band.edge_style
            && base_color.a > 0
        {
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
                emitted_edge = true;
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
                emitted_edge = true;
            }
        }

        if (emitted_fill || emitted_edge)
            && let Some(text) = inline_label(band.label.as_deref(), band.label_placement)
        {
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

/// Step 5: `band` inline labels placed inside wide strips or outside-adjacent on thin strips.
pub(super) fn render_band_inline_labels(
    ctx: &mut CartesianPlotContext<'_>,
    pending_labels: &[PendingBandLabel<'_>],
    env: &MarkRenderEnv<'_>,
    series_obstacles: &SeriesObstacles,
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
                color: InlineLabelColor::Fixed(pending.color),
                tnum: false,
                backdrop_field: "band_label.backdrop",
                series_obstacles,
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
