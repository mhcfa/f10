//! `band` overlay mark rendering (background fills, boundary edge lines, and inline labels).

use crate::charts::cartesian::{CartesianPlotContext, ChartOrientation};
use crate::charts::marks::common::{
    CanvasMarkEnv, InlineLabelColor, InlineLabelRequest, MARK_LABEL_EDGE_INSET_PT,
    MARK_LABEL_WEIGHT, MarkRenderEnv, PlotCanvas, inline_label, mark_label_gap_pt,
    place_scored_inline_label, resolve_raw_label_candidates,
};
use crate::charts::marks::geom::{
    Aabb, AxisSpanOrientation, SeriesObstacles, break_axis_aligned_intervals,
};
use crate::charts::marks::{
    BandMark, BandSpan, DEFAULT_BAND_OPACITY, OverlayMarksOutcome, resolve_band_color,
    scale_rgba_alpha,
};
use crate::charts::scales::normalize_f64_zero;
use crate::charts::scene::{
    ChartClipState, ChartError, ChartPrimitive, ChartStroke, ChartTextAnchor, ChartTextBaseline,
    LabeledRect, TextBoxMetrics, pt_non_neg_from_f64,
};
use crate::charts::tag::{ChartPart, ChartTag, ChartTarget};
use crate::geometry::{Point, Pt, Rect};
use crate::spec::{Rgba, StrokeStyle};

const BAND_EDGE_WIDTH_REGULAR_PT: f64 = 0.75;
const BAND_EDGE_WIDTH_COMPACT_PT: f64 = 0.5;

/// Visual strip direction unifying `(chart orientation, band span)` across all presets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum BandStripOrientation {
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
    band_idx: usize,
    mark_index: usize,
    text: &'a str,
    color: Rgba,
    strip_orientation: BandStripOrientation,
    band_aabb: Aabb,
}

pub(super) struct PendingBandEdge {
    pub(super) insert_idx: usize,
    pub(super) strip_orientation: BandStripOrientation,
    pub(super) edge_pt: Pt,
    pub(super) stroke: ChartStroke,
    pub(super) band_idx: usize,
    pub(super) mark_index: usize,
}

fn make_band_edge_point(
    strip_orientation: BandStripOrientation,
    fixed_pt: Pt,
    along_pt: Pt,
) -> Point {
    match strip_orientation {
        BandStripOrientation::HorizontalStrip => Point {
            x: along_pt,
            y: fixed_pt,
        },
        BandStripOrientation::VerticalStrip => Point {
            x: fixed_pt,
            y: along_pt,
        },
    }
}

/// Emits gap-broken boundary edge segments for a single deferred `band` edge.
pub(super) fn emit_band_edge_segments<'a>(
    out: &mut Vec<ChartPrimitive>,
    edge: &PendingBandEdge,
    plot_aabb: Aabb,
    label_boxes: impl Iterator<Item = &'a Rect>,
) -> Result<(), ChartError> {
    let (span_orientation, span_start, span_end) = match edge.strip_orientation {
        BandStripOrientation::HorizontalStrip => (
            AxisSpanOrientation::Horizontal,
            plot_aabb.left,
            plot_aabb.right,
        ),
        BandStripOrientation::VerticalStrip => (
            AxisSpanOrientation::Vertical,
            plot_aabb.top,
            plot_aabb.bottom,
        ),
    };
    let segments = break_axis_aligned_intervals(
        span_orientation,
        span_start,
        span_end,
        f64::from(edge.edge_pt.get()),
        f64::from(edge.stroke.width.get()),
        label_boxes.copied().map(Aabb::from_rect),
    )?;
    let mut edge_lines = Vec::with_capacity(segments.len());
    for (seg_start, seg_end) in segments {
        edge_lines.push(ChartPrimitive::Line {
            start: make_band_edge_point(edge.strip_orientation, edge.edge_pt, seg_start),
            end: make_band_edge_point(edge.strip_orientation, edge.edge_pt, seg_end),
            stroke: edge.stroke,
        });
    }
    ChartPrimitive::push_tagged(
        out,
        ChartTag::target(
            ChartTarget::Mark {
                mark_index: edge.mark_index,
            },
            ChartPart::Stroke,
            None,
        ),
        edge_lines,
    );
    Ok(())
}

pub(super) struct ResolvedBand<'a> {
    pub(super) band_idx: usize,
    pub(super) mark_index: usize,
    pub(super) strip_orientation: BandStripOrientation,
    pub(super) start_pt: Pt,
    pub(super) end_pt: Pt,
    pub(super) emit_start: bool,
    pub(super) emit_end: bool,
    pub(super) base_color: Rgba,
    pub(super) opacity: f32,
    pub(super) edge_style: Option<StrokeStyle>,
    pub(super) inline_label: Option<&'a str>,
}

/// Splices deferred gap-broken `band` boundary edges into `clipped_primitives` in reverse
/// `insert_idx` order preserving `[fill_0, edges_0..., fill_1, edges_1..., series...]` z-order.
pub(super) fn splice_band_edge_segments<'a>(
    clipped_primitives: &mut Vec<ChartPrimitive>,
    pending_band_edges: &[PendingBandEdge],
    band_own_labels: &[Option<usize>],
    plot_aabb: Aabb,
    primary_label_boxes: impl Iterator<Item = &'a Rect> + Clone,
    mark_label_boxes: &'a [LabeledRect],
) -> Result<(), ChartError> {
    if pending_band_edges.is_empty() {
        return Ok(());
    }
    let mut edge_prims = Vec::new();
    for edge in pending_band_edges.iter().rev() {
        edge_prims.clear();
        let own_idx = band_own_labels.get(edge.band_idx).copied().flatten();
        let other_mark_labels = mark_label_boxes
            .iter()
            .enumerate()
            .filter_map(|(idx, entry)| (own_idx != Some(idx)).then_some(&entry.rect));
        emit_band_edge_segments(
            &mut edge_prims,
            edge,
            plot_aabb,
            primary_label_boxes.clone().chain(other_mark_labels),
        )?;
        if !edge_prims.is_empty() {
            clipped_primitives.splice(edge.insert_idx..edge.insert_idx, edge_prims.drain(..));
        }
    }
    Ok(())
}

/// Shared background fill prepend and deferred boundary edge recording for resolved `band` marks.
pub(super) fn emit_resolved_bands_background<'a>(
    canvas: &mut PlotCanvas<'_>,
    resolved: &[ResolvedBand<'a>],
    plot_aabb: Aabb,
) -> Result<(Vec<PendingBandLabel<'a>>, Vec<PendingBandEdge>), ChartError> {
    if resolved.is_empty() {
        return Ok((Vec::new(), Vec::new()));
    }

    let edge_width_pt = pt_non_neg_from_f64(
        "band.edge_width",
        if canvas.resolved_viewport.is_compact {
            BAND_EDGE_WIDTH_COMPACT_PT
        } else {
            BAND_EDGE_WIDTH_REGULAR_PT
        },
    )?;
    let plot_left = canvas.plot_box.x();
    let plot_top = canvas.plot_box.y();

    let mut band_fills = Vec::new();
    let mut pending_labels = Vec::new();
    let mut pending_edges = Vec::new();

    for band in resolved {
        let lo_pt = band.start_pt.min(band.end_pt);
        let hi_pt = band.start_pt.max(band.end_pt);
        let lo_f64 = f64::from(lo_pt.get());
        let hi_f64 = f64::from(hi_pt.get());
        let span_size_f64 = (hi_f64 - lo_f64).max(0.0);

        let (fill_rect, band_aabb) = match band.strip_orientation {
            BandStripOrientation::HorizontalStrip => (
                Rect::new(
                    plot_left,
                    lo_pt,
                    canvas.plot_box.width(),
                    pt_non_neg_from_f64("band.height", span_size_f64)?,
                )?,
                Aabb::from_ltrb(plot_aabb.left, lo_f64, plot_aabb.right, hi_f64),
            ),
            BandStripOrientation::VerticalStrip => (
                Rect::new(
                    lo_pt,
                    plot_top,
                    pt_non_neg_from_f64("band.width", span_size_f64)?,
                    canvas.plot_box.height(),
                )?,
                Aabb::from_ltrb(lo_f64, plot_aabb.top, hi_f64, plot_aabb.bottom),
            ),
        };

        let fill_color = scale_rgba_alpha(band.base_color, band.opacity);
        let mut emitted_fill = false;
        if fill_color.a > 0 && fill_rect.width().is_positive() && fill_rect.height().is_positive() {
            band_fills.push(ChartPrimitive::tagged_one(
                ChartTag::target(
                    ChartTarget::Mark {
                        mark_index: band.mark_index,
                    },
                    ChartPart::Shape,
                    None,
                ),
                ChartPrimitive::Rect {
                    rect: fill_rect,
                    radius: Pt::ZERO,
                    fill: Some(fill_color),
                    stroke: None,
                },
            ));
            emitted_fill = true;
        }

        let mut has_in_domain_edge = false;
        if let Some(edge_style) = band.edge_style
            && band.base_color.a > 0
        {
            let stroke = ChartStroke {
                color: band.base_color,
                width: edge_width_pt,
                style: edge_style,
            };
            let insert_idx = band_fills.len();
            if band.emit_start {
                pending_edges.push(PendingBandEdge {
                    insert_idx,
                    strip_orientation: band.strip_orientation,
                    edge_pt: band.start_pt,
                    stroke,
                    band_idx: band.band_idx,
                    mark_index: band.mark_index,
                });
                has_in_domain_edge = true;
            }
            if band.emit_end && (!band.emit_start || band.end_pt != band.start_pt) {
                pending_edges.push(PendingBandEdge {
                    insert_idx,
                    strip_orientation: band.strip_orientation,
                    edge_pt: band.end_pt,
                    stroke,
                    band_idx: band.band_idx,
                    mark_index: band.mark_index,
                });
                has_in_domain_edge = true;
            }
        }

        if (emitted_fill || has_in_domain_edge)
            && let Some(text) = band.inline_label
        {
            pending_labels.push(PendingBandLabel {
                band_idx: band.band_idx,
                mark_index: band.mark_index,
                text,
                color: band.base_color,
                strip_orientation: band.strip_orientation,
                band_aabb,
            });
        }
    }

    if !band_fills.is_empty() {
        canvas.clipped_primitives.splice(0..0, band_fills);
    }
    Ok((pending_labels, pending_edges))
}

/// Pass 1: Prepend categorical `band` background fills behind series via `emit_resolved_bands_background`.
pub(super) fn render_bands_background<'a>(
    ctx: &mut CartesianPlotContext<'_>,
    bands: &[(usize, &'a BandMark)],
    env: &MarkRenderEnv<'_>,
    outcome: &mut OverlayMarksOutcome,
) -> Result<(Vec<PendingBandLabel<'a>>, Vec<PendingBandEdge>), ChartError> {
    if bands.is_empty() {
        return Ok((Vec::new(), Vec::new()));
    }

    let (d_min, d_max) = ctx.value_scale.domain();
    let mut resolved = Vec::with_capacity(bands.len());

    for (band_idx, &(mark_index, band)) in bands.iter().enumerate() {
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
        resolved.push(ResolvedBand {
            band_idx,
            mark_index,
            strip_orientation,
            start_pt,
            end_pt,
            emit_start,
            emit_end,
            base_color: resolve_band_color(band.color, ctx.theme),
            opacity: band.opacity.unwrap_or(DEFAULT_BAND_OPACITY),
            edge_style: band.edge_style,
            inline_label: inline_label(band.label.as_deref(), band.label_placement),
        });
    }

    emit_resolved_bands_background(
        &mut PlotCanvas::from_cartesian(ctx),
        &resolved,
        env.plot_aabb,
    )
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

    resolve_raw_label_candidates("band_label", raw)
}

/// Step 5: `band` inline labels placed inside wide strips or outside-adjacent on thin strips.
/// Returns `own_label_idx` (index into `outcome.mark_label_boxes`) per `band_idx`.
pub(super) fn render_band_inline_labels(
    canvas: &mut PlotCanvas<'_>,
    pending_labels: &[PendingBandLabel<'_>],
    band_count: usize,
    env: CanvasMarkEnv<'_>,
    series_obstacles: &SeriesObstacles,
    hard_obstacles: &mut Vec<Aabb>,
    outcome: &mut OverlayMarksOutcome,
) -> Result<Vec<Option<usize>>, ChartError> {
    let gap = mark_label_gap_pt(canvas.resolved_viewport.is_compact);
    let mut own_labels = vec![None; band_count];
    for pending in pending_labels {
        let before_len = outcome.mark_label_boxes.len();
        place_scored_inline_label(
            canvas,
            env,
            InlineLabelRequest {
                mark_index: pending.mark_index,
                text: pending.text,
                #[cfg(any(feature = "raster", test))]
                numeric: None,
                color: InlineLabelColor::Fixed(pending.color),
                weight: MARK_LABEL_WEIGHT,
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
        if outcome.mark_label_boxes.len() > before_len
            && let Some(slot) = own_labels.get_mut(pending.band_idx)
        {
            *slot = Some(before_len);
        }
    }
    Ok(own_labels)
}
