//! Direct right-edge 1D PAV endpoint label placement and early-ending series label scoring.

use std::cmp::Ordering;
use std::collections::BTreeMap;

use crate::charts::cartesian::CartesianPlotContext;
use crate::charts::legend::frame_outer_pad_pt;
use crate::charts::marks::{
    Aabb, LabelBackdrop, LabelSlotScore, PlotCanvas, PrimaryLabelEntry, SeriesObstacles,
    compute_hard_overlap_area, compute_series_overlap_score, emit_label_backdrop,
    expand_label_backdrop, score_label_slot,
};
use crate::charts::scales::normalize_f64_zero;
#[cfg(any(feature = "raster", test))]
use crate::charts::scene::ChartNumericText;
use crate::charts::scene::{
    ChartEndLabelStats, ChartError, ChartPrimitive, ChartStroke, ChartText, ChartTextAnchor,
    ChartTextBaseline, TextBoxMetrics, chart_text_aabb, pt_from_f64, pt_non_neg_from_f64,
};
use crate::charts::tag::{ChartPart, ChartTag, ChartTarget};
use crate::charts::theme::resolve_legible_label_color;
use crate::geometry::{Point, Pt, Rect};
use crate::spec::{Rgba, SeriesEmphasis, StrokeStyle};

use super::series::{
    emphasis_label_fallback_color, emphasis_label_weight, emphasis_marker_radius_pt,
    marker_obstacle_extent, should_draw_series_marker,
};
use super::{PreparedSeries, category_center};

const END_LABEL_CONNECTOR_INSET_PT: f64 = 1.5;
const END_LABEL_CONNECTOR_STROKE_PT: f64 = 0.6;
const END_LABEL_CONNECTOR_SHIFT_THRESHOLD_PT: f64 = 1.0;

const EARLY_LABEL_CLEARANCE_REGULAR_PT: f64 = 3.5;
const EARLY_LABEL_CLEARANCE_COMPACT_PT: f64 = 2.5;
const PAV_QUANT_MARGIN_PT: f64 = 0.01;

/// Target center coordinate and exact `chart_text_aabb` vertical extents for 1D PAV relaxation.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct PavLabelInput {
    pub target_y: f64,
    pub top_offset: f64,
    pub bottom_offset: f64,
}

/// Tie-break order for right-edge PAV endpoint labels sharing an identical `target_y`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RightEdgeTieBreak {
    SeriesIndexAscending,
    SeriesIndexDescending,
    Custom,
}

/// One right-edge direct endpoint label candidate relaxed via 1D PAV and emitted outside `plot_box`.
pub(crate) struct RightEdgeEndLabelItem<'a> {
    pub(crate) series_idx: usize,
    pub(crate) target: ChartTarget,
    pub(crate) tie_key: isize,
    pub(crate) text: &'a str,
    #[cfg(any(feature = "raster", test))]
    pub(crate) numeric: Option<&'a ChartNumericText>,
    pub(crate) color: Rgba,
    pub(crate) emphasis: SeriesEmphasis,
    pub(crate) metrics: TextBoxMetrics,
    pub(crate) top_offset: f64,
    pub(crate) bottom_offset: f64,
    pub(crate) target_y: f64,
    pub(crate) marker_clearance_pt: f64,
}

/// One inline early-ending endpoint label candidate placed at `EarlyEndLabelGroup::anchor_x`.
#[derive(Debug, Clone, Copy)]
pub(crate) struct EarlyEndLabelItem<'a> {
    pub(crate) series_idx: usize,
    pub(crate) text: &'a str,
    #[cfg(any(feature = "raster", test))]
    pub(crate) numeric: Option<&'a ChartNumericText>,
    pub(crate) color: Rgba,
    pub(crate) emphasis: SeriesEmphasis,
    pub(crate) metrics: TextBoxMetrics,
    pub(crate) top_offset: f64,
    pub(crate) bottom_offset: f64,
    pub(crate) target_y: f64,
    pub(crate) marker_clearance_pt: f64,
}

/// Group of early-ending series sharing one horizontal `anchor_x` coordinate.
pub(crate) struct EarlyEndLabelGroup<'a> {
    pub(crate) anchor_x: Pt,
    pub(crate) items: Vec<EarlyEndLabelItem<'a>>,
}

pub(super) struct PartitionedEndLabels<'a> {
    pub(super) right_edge: Vec<RightEdgeEndLabelItem<'a>>,
    pub(super) early_groups: Vec<EarlyEndLabelGroup<'a>>,
}

pub(crate) struct RightEdgeLabelParams {
    pub(crate) anchor_x_f64: f64,
    pub(crate) end_label_gap: f64,
    pub(crate) min_gap: f64,
    pub(crate) max_right_top_offset: f64,
    pub(crate) max_right_bot_offset: f64,
    pub(crate) end_label_tnum: bool,
    pub(crate) tie_break: RightEdgeTieBreak,
}

pub(crate) struct EarlyEndLabelParams {
    pub(crate) min_gap: f64,
    pub(crate) end_label_tnum: bool,
}

struct EarlyLabelEmit<'a> {
    item: EarlyEndLabelItem<'a>,
    position: Point,
    anchor: ChartTextAnchor,
    baseline: ChartTextBaseline,
    raw_rect: Rect,
    effective: Aabb,
    needs_backdrop: bool,
    end_label_tnum: bool,
}

pub(super) fn partition_end_labels<'a>(
    ctx: &CartesianPlotContext<'_>,
    prepared_series: &'a [PreparedSeries],
    last_cat_idx: usize,
) -> Result<PartitionedEndLabels<'a>, ChartError> {
    let (d_min, d_max) = ctx.value_scale.domain();
    let is_compact = ctx.resolved_viewport.is_compact;
    let mut right_edge: Vec<RightEdgeEndLabelItem<'a>> = Vec::new();
    let mut early_by_idx: BTreeMap<usize, Vec<EarlyEndLabelItem<'a>>> = BTreeMap::new();
    for s in prepared_series {
        let Some(label) = s.end_label.as_ref() else {
            continue;
        };
        let clamped_point_y = f64::from(ctx.value_scale.map(s.last_val.clamp(d_min, d_max))?.get());
        let drew_marker = s.marker.filter(|_| {
            s.last_val >= d_min
                && s.last_val <= d_max
                && should_draw_series_marker(
                    s.last_idx,
                    s.first_idx,
                    s.last_idx,
                    s.marker_placement,
                )
        });
        let marker_clearance_pt = match drew_marker {
            Some(shape) => {
                marker_obstacle_extent(shape, emphasis_marker_radius_pt(s.emphasis, is_compact))
            }
            None => 0.0,
        };
        if s.last_idx == last_cat_idx {
            right_edge.push(RightEdgeEndLabelItem {
                series_idx: s.series_idx,
                target: ChartTarget::Series {
                    series_index: s.series_idx,
                },
                tie_key: s.series_idx as isize,
                text: &label.label.text,
                #[cfg(any(feature = "raster", test))]
                numeric: label.label.numeric.as_ref(),
                color: s.color,
                emphasis: s.emphasis,
                metrics: label.metrics,
                top_offset: label.top_offset,
                bottom_offset: label.bottom_offset,
                target_y: clamped_point_y,
                marker_clearance_pt,
            });
        } else {
            early_by_idx
                .entry(s.last_idx)
                .or_default()
                .push(EarlyEndLabelItem {
                    series_idx: s.series_idx,
                    text: &label.label.text,
                    #[cfg(any(feature = "raster", test))]
                    numeric: label.label.numeric.as_ref(),
                    color: s.color,
                    emphasis: s.emphasis,
                    metrics: label.metrics,
                    top_offset: label.top_offset,
                    bottom_offset: label.bottom_offset,
                    target_y: clamped_point_y,
                    marker_clearance_pt,
                });
        }
    }
    let mut early_groups = Vec::with_capacity(early_by_idx.len());
    for (last_idx, items) in early_by_idx {
        early_groups.push(EarlyEndLabelGroup {
            anchor_x: category_center(ctx, last_idx)?,
            items,
        });
    }
    Ok(PartitionedEndLabels {
        right_edge,
        early_groups,
    })
}

pub(crate) fn emit_right_edge_end_labels(
    canvas: &mut PlotCanvas<'_>,
    right_edge_items: &mut [RightEdgeEndLabelItem<'_>],
    params: RightEdgeLabelParams,
    primary_labels: &mut Vec<PrimaryLabelEntry>,
) -> Result<Option<ChartEndLabelStats>, ChartError> {
    if right_edge_items.is_empty() {
        return Ok(None);
    }

    let plot_left_f64 = f64::from(canvas.plot_box.x().get());
    let plot_top_f64 = f64::from(canvas.plot_box.y().get());
    let plot_right_f64 = plot_left_f64 + f64::from(canvas.plot_box.width().get());
    let plot_bottom_f64 = plot_top_f64 + f64::from(canvas.plot_box.height().get());
    let pad_outer = frame_outer_pad_pt(canvas.resolved_viewport);
    let value_size = canvas.resolved_viewport.typography.value_size;

    right_edge_items.sort_by(|a, b| {
        a.target_y
            .total_cmp(&b.target_y)
            .then_with(|| match params.tie_break {
                RightEdgeTieBreak::SeriesIndexAscending => a.series_idx.cmp(&b.series_idx),
                RightEdgeTieBreak::SeriesIndexDescending => b.series_idx.cmp(&a.series_idx),
                RightEdgeTieBreak::Custom => a
                    .tie_key
                    .cmp(&b.tie_key)
                    .then_with(|| a.series_idx.cmp(&b.series_idx)),
            })
    });

    let pav_inputs: Vec<PavLabelInput> = right_edge_items
        .iter()
        .map(|item| PavLabelInput {
            target_y: item.target_y,
            top_offset: item.top_offset,
            bottom_offset: item.bottom_offset,
        })
        .collect();

    let label_x_f64 = plot_right_f64 + params.end_label_gap;
    let max_right_label_w = right_edge_items
        .iter()
        .map(|item| f64::from(item.metrics.width.get()))
        .fold(0.0_f64, f64::max);
    let label_right_f64 = label_x_f64 + max_right_label_w;
    let overlaps_label_x = |rect: &Rect| -> bool {
        let left = f64::from(rect.x().get());
        let right = left + f64::from(rect.width().get());
        right > label_x_f64 && left < label_right_f64
    };

    let plot_mid_y = 0.5 * (plot_top_f64 + plot_bottom_f64);

    let top_from_plot = plot_top_f64 - params.max_right_top_offset;
    let top_from_legend = canvas
        .external_legend_boxes
        .iter()
        .filter(|b| f64::from(b.rect.y().get()) + f64::from(b.rect.height().get()) <= plot_top_f64)
        .map(|b| f64::from(b.rect.y().get()) + f64::from(b.rect.height().get()) + params.min_gap)
        .fold(pad_outer, f64::max);
    let top_from_frame = canvas
        .frame_label_boxes
        .iter()
        .filter_map(|b| {
            if !overlaps_label_x(b) {
                return None;
            }
            let top = f64::from(b.y().get());
            let bottom = top + f64::from(b.height().get());
            let center_y = 0.5 * (top + bottom);
            (top < plot_top_f64 && center_y < plot_mid_y).then_some(bottom + params.min_gap)
        })
        .fold(pad_outer, f64::max);
    let allowed_top = top_from_plot.max(top_from_legend).max(top_from_frame) + PAV_QUANT_MARGIN_PT;

    let max_bottom_from_plot = plot_bottom_f64 + params.max_right_bot_offset;
    let max_bottom_from_viewport =
        f64::from(canvas.resolved_viewport.viewport.height().get()) - pad_outer;
    let max_bottom_from_legend = canvas
        .external_legend_boxes
        .iter()
        .filter(|b| f64::from(b.rect.y().get()) >= plot_bottom_f64)
        .map(|b| f64::from(b.rect.y().get()) - params.min_gap)
        .fold(max_bottom_from_viewport, f64::min);
    let max_bottom_from_frame = canvas
        .frame_label_boxes
        .iter()
        .filter_map(|b| {
            if !overlaps_label_x(b) {
                return None;
            }
            let top = f64::from(b.y().get());
            let bottom = top + f64::from(b.height().get());
            let center_y = 0.5 * (top + bottom);
            (bottom > plot_bottom_f64 && center_y >= plot_mid_y).then_some(top - params.min_gap)
        })
        .fold(max_bottom_from_viewport, f64::min);
    let allowed_bottom = max_bottom_from_plot
        .min(max_bottom_from_legend)
        .min(max_bottom_from_frame)
        - PAV_QUANT_MARGIN_PT;

    let relaxed_ys = solve_pav_1d(&pav_inputs, params.min_gap, allowed_top, allowed_bottom);
    let label_x = pt_from_f64("end_label.x", label_x_f64)?;
    let conn_x1_f64 = label_x_f64 - END_LABEL_CONNECTOR_INSET_PT;
    let conn_x1 = pt_from_f64("end_label.connector_x1", conn_x1_f64)?;
    let conn_width =
        pt_non_neg_from_f64("end_label.connector_width", END_LABEL_CONNECTOR_STROKE_PT)?;

    let mut displaced = 0_usize;
    let mut max_shift_f64 = 0.0_f64;
    for (item, relaxed_y) in right_edge_items.iter().zip(relaxed_ys) {
        let target = item.target.clone();
        let shift = (relaxed_y - item.target_y).abs();
        if shift > END_LABEL_CONNECTOR_SHIFT_THRESHOLD_PT {
            displaced += 1;
            max_shift_f64 = max_shift_f64.max(shift);
            let conn_x0 = pt_from_f64(
                "end_label.connector_x0",
                ((params.anchor_x_f64 + item.marker_clearance_pt).min(plot_right_f64)
                    + END_LABEL_CONNECTOR_INSET_PT)
                    .min(conn_x1_f64),
            )?;
            canvas.unclipped_primitives.push(ChartPrimitive::tagged_one(
                ChartTag::target(target.clone(), ChartPart::Leader, None),
                ChartPrimitive::Line {
                    start: Point {
                        x: conn_x0,
                        y: pt_from_f64("end_label.connector_y0", item.target_y)?,
                    },
                    end: Point {
                        x: conn_x1,
                        y: pt_from_f64("end_label.connector_y1", relaxed_y)?,
                    },
                    stroke: ChartStroke {
                        color: item.color,
                        width: conn_width,
                        style: StrokeStyle::Solid,
                    },
                },
            ));
        }

        let position = Point {
            x: label_x,
            y: pt_from_f64("end_label.y", relaxed_y)?,
        };
        let rect = chart_text_aabb(
            position,
            ChartTextAnchor::Start,
            ChartTextBaseline::CapCenter,
            item.metrics,
        )?;
        let label_color = resolve_legible_label_color(
            item.color,
            canvas.theme.marker_halo_color,
            emphasis_label_fallback_color(item.emphasis, canvas.theme),
        );
        let text_prim_idx = canvas.unclipped_primitives.len();
        canvas.unclipped_primitives.push(ChartPrimitive::tagged_one(
            ChartTag::target(target.clone(), ChartPart::Label, None),
            ChartPrimitive::Text(ChartText {
                content: item.text.to_owned(),
                position,
                anchor: ChartTextAnchor::Start,
                baseline: ChartTextBaseline::CapCenter,
                size: value_size,
                weight: emphasis_label_weight(item.emphasis),
                italic: false,
                tnum: params.end_label_tnum,
                color: label_color,
                #[cfg(any(feature = "raster", test))]
                numeric: item.numeric.cloned().map(Box::new),
            }),
        ));
        primary_labels.push(PrimaryLabelEntry::new(
            rect,
            text_prim_idx,
            item.text.to_owned(),
            target,
        ));
    }

    let max_shift = if displaced == 0 {
        Pt::ZERO
    } else {
        pt_non_neg_from_f64("end_label.max_shift", max_shift_f64)?
    };
    Ok(Some(ChartEndLabelStats::new(
        right_edge_items.len(),
        displaced,
        max_shift,
    )?))
}

struct EarlyLabelEnv<'a> {
    base_early_clearance: f64,
    plot_aabb: Aabb,
    viewport_aabb: Aabb,
    series_obstacles: &'a SeriesObstacles,
    params: EarlyEndLabelParams,
}

pub(crate) fn emit_early_ending_labels(
    canvas: &mut PlotCanvas<'_>,
    early_groups: Vec<EarlyEndLabelGroup<'_>>,
    series_obstacles: &SeriesObstacles,
    params: EarlyEndLabelParams,
    primary_labels: &mut Vec<PrimaryLabelEntry>,
) -> Result<(), ChartError> {
    if early_groups.is_empty() {
        return Ok(());
    }

    let env = EarlyLabelEnv {
        base_early_clearance: if canvas.resolved_viewport.is_compact {
            EARLY_LABEL_CLEARANCE_COMPACT_PT
        } else {
            EARLY_LABEL_CLEARANCE_REGULAR_PT
        },
        plot_aabb: Aabb::from_rect(canvas.plot_box),
        viewport_aabb: Aabb::from_viewport(canvas.resolved_viewport.viewport),
        series_obstacles,
        params,
    };
    let early_label_count = early_groups.iter().map(|group| group.items.len()).sum();
    let (mut early_hard_obstacles, _) = canvas.collect_hard_obstacles(
        primary_labels.iter().map(|entry| entry.rect),
        early_label_count,
    );

    for EarlyEndLabelGroup { anchor_x, items } in early_groups {
        if let &[entry] = items.as_slice() {
            emit_single_early_end_label(
                canvas,
                entry,
                anchor_x,
                &env,
                &mut early_hard_obstacles,
                primary_labels,
            )?;
        } else {
            emit_multi_early_end_label_group(
                canvas,
                items,
                anchor_x,
                &env,
                &mut early_hard_obstacles,
                primary_labels,
            )?;
        }
    }

    Ok(())
}

fn emit_early_label_with_backdrop(
    canvas: &mut PlotCanvas<'_>,
    emit: EarlyLabelEmit<'_>,
    early_hard_obstacles: &mut Vec<Aabb>,
    primary_labels: &mut Vec<PrimaryLabelEntry>,
) -> Result<(), ChartError> {
    let target = ChartTarget::Series {
        series_index: emit.item.series_idx,
    };
    let (recorded_rect, backdrop) = if emit.needs_backdrop {
        let pill_rect = emit.effective.to_rect("early_label.backdrop")?;
        emit_label_backdrop(
            canvas.unclipped_primitives,
            pill_rect,
            canvas.theme.callout_fill,
            target.clone(),
        )?;
        (pill_rect, LabelBackdrop::PreEmitted)
    } else {
        (emit.raw_rect, LabelBackdrop::None)
    };
    early_hard_obstacles.push(Aabb::from_rect(recorded_rect));
    let label_color = resolve_legible_label_color(
        emit.item.color,
        canvas.theme.marker_halo_color,
        emphasis_label_fallback_color(emit.item.emphasis, canvas.theme),
    );
    let text_prim_idx = canvas.unclipped_primitives.len();
    canvas.unclipped_primitives.push(ChartPrimitive::tagged_one(
        ChartTag::target(target.clone(), ChartPart::Label, None),
        ChartPrimitive::Text(ChartText {
            content: emit.item.text.to_owned(),
            position: emit.position,
            anchor: emit.anchor,
            baseline: emit.baseline,
            size: canvas.resolved_viewport.typography.value_size,
            weight: emphasis_label_weight(emit.item.emphasis),
            italic: false,
            tnum: emit.end_label_tnum,
            color: label_color,
            #[cfg(any(feature = "raster", test))]
            numeric: emit.item.numeric.cloned().map(Box::new),
        }),
    ));
    primary_labels.push(PrimaryLabelEntry::with_backdrop(
        recorded_rect,
        text_prim_idx,
        backdrop,
        emit.item.text.to_owned(),
        target,
    ));
    Ok(())
}

fn emit_single_early_end_label(
    canvas: &mut PlotCanvas<'_>,
    item: EarlyEndLabelItem<'_>,
    anchor_x: Pt,
    env: &EarlyLabelEnv<'_>,
    early_hard_obstacles: &mut Vec<Aabb>,
    primary_labels: &mut Vec<PrimaryLabelEntry>,
) -> Result<(), ChartError> {
    let is_compact = canvas.resolved_viewport.is_compact;
    let clearance = item.marker_clearance_pt + env.base_early_clearance;
    let y_above = pt_from_f64("early_label.y", item.target_y - clearance)?;
    let y_below = pt_from_f64("early_label.y", item.target_y + clearance)?;
    let candidates = [
        (
            y_above,
            ChartTextAnchor::Middle,
            ChartTextBaseline::Alphabetic,
        ),
        (y_below, ChartTextAnchor::Middle, ChartTextBaseline::Hanging),
        (y_above, ChartTextAnchor::End, ChartTextBaseline::Alphabetic),
        (y_below, ChartTextAnchor::End, ChartTextBaseline::Hanging),
        (
            y_above,
            ChartTextAnchor::Start,
            ChartTextBaseline::Alphabetic,
        ),
        (y_below, ChartTextAnchor::Start, ChartTextBaseline::Hanging),
    ];
    let mut best: Option<(
        Point,
        ChartTextAnchor,
        ChartTextBaseline,
        Rect,
        Aabb,
        bool,
        LabelSlotScore,
    )> = None;
    for (slot_idx, (pos_y, anchor, baseline)) in candidates.into_iter().enumerate() {
        let pos = Point {
            x: anchor_x,
            y: pos_y,
        };
        let rect = chart_text_aabb(pos, anchor, baseline, item.metrics)?;
        let (effective, needs_backdrop, score) = score_label_slot(
            Aabb::from_rect(rect),
            env.viewport_aabb,
            env.plot_aabb,
            early_hard_obstacles,
            env.series_obstacles,
            is_compact,
            slot_idx,
        );
        let is_better = match best {
            None => true,
            Some((_, _, _, _, _, _, best_score)) => score.cmp_lex(&best_score) == Ordering::Less,
        };
        if is_better {
            best = Some((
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
    )) = best
    {
        emit_early_label_with_backdrop(
            canvas,
            EarlyLabelEmit {
                item,
                position: chosen_pos,
                anchor: chosen_anchor,
                baseline: chosen_baseline,
                raw_rect: chosen_rect,
                effective,
                needs_backdrop,
                end_label_tnum: env.params.end_label_tnum,
            },
            early_hard_obstacles,
            primary_labels,
        )?;
    }
    Ok(())
}

fn emit_multi_early_end_label_group(
    canvas: &mut PlotCanvas<'_>,
    group: Vec<EarlyEndLabelItem<'_>>,
    anchor_x: Pt,
    env: &EarlyLabelEnv<'_>,
    early_hard_obstacles: &mut Vec<Aabb>,
    primary_labels: &mut Vec<PrimaryLabelEntry>,
) -> Result<(), ChartError> {
    let is_compact = canvas.resolved_viewport.is_compact;
    let plot_top_f64 = f64::from(canvas.plot_box.y().get());
    let plot_bottom_f64 = plot_top_f64 + f64::from(canvas.plot_box.height().get());

    // Multiple series terminate at the same horizontal `anchor_x`: evaluate horizontal anchor
    // candidates with corner-legend-aware 1D PAV vertical separation at `anchor_x`.
    let mut candidates: Vec<(EarlyEndLabelItem<'_>, f64)> = Vec::with_capacity(group.len());
    for item in group {
        let clearance = item.marker_clearance_pt + env.base_early_clearance;
        let above_center = item.target_y - clearance - item.bottom_offset;
        let target_y = if above_center - item.top_offset < plot_top_f64 {
            item.target_y + clearance + item.top_offset
        } else {
            above_center
        };
        candidates.push((item, target_y));
    }
    candidates.sort_by(|a, b| {
        a.1.total_cmp(&b.1)
            .then_with(|| a.0.series_idx.cmp(&b.0.series_idx))
    });
    let pav_inputs: Vec<PavLabelInput> = candidates
        .iter()
        .map(|(item, target_y)| PavLabelInput {
            target_y: *target_y,
            top_offset: item.top_offset,
            bottom_offset: item.bottom_offset,
        })
        .collect();
    let base_top = (plot_top_f64 + PAV_QUANT_MARGIN_PT).min(plot_bottom_f64);
    let base_bottom = (plot_bottom_f64 - PAV_QUANT_MARGIN_PT).max(base_top);
    let required_h: f64 = pav_inputs
        .iter()
        .map(|item| item.top_offset + item.bottom_offset)
        .sum::<f64>()
        + ((pav_inputs.len().saturating_sub(1)) as f64) * env.params.min_gap;
    let max_label_w = candidates
        .iter()
        .map(|(item, _)| f64::from(item.metrics.width.get()))
        .fold(0.0_f64, f64::max);
    let anchor_x_f64 = f64::from(anchor_x.get());
    let legend_card_aabb = canvas.legend_card_box.map(Aabb::from_rect);

    const ANCHORS: [ChartTextAnchor; 3] = [
        ChartTextAnchor::Middle,
        ChartTextAnchor::Start,
        ChartTextAnchor::End,
    ];

    struct PlacedEarlyItem {
        position: Point,
        raw_rect: Rect,
        effective: Aabb,
        needs_backdrop: bool,
    }
    let mut best_group: Option<(ChartTextAnchor, Vec<PlacedEarlyItem>, EarlyGroupScore)> = None;

    for (anchor_idx, anchor) in ANCHORS.into_iter().enumerate() {
        let (raw_left, raw_right) = match anchor {
            ChartTextAnchor::Middle => (
                anchor_x_f64 - 0.5 * max_label_w,
                anchor_x_f64 + 0.5 * max_label_w,
            ),
            ChartTextAnchor::Start => (anchor_x_f64, anchor_x_f64 + max_label_w),
            ChartTextAnchor::End => (anchor_x_f64 - max_label_w, anchor_x_f64),
        };
        let padded_span = expand_label_backdrop(
            Aabb::from_ltrb(raw_left, base_top, raw_right, base_bottom),
            is_compact,
        );
        let (mut early_top, mut early_bottom) = (base_top, base_bottom);
        if let Some(card) = legend_card_aabb
            && padded_span.right > card.left
            && padded_span.left < card.right
        {
            let is_upper = (card.top - plot_top_f64) <= (plot_bottom_f64 - card.bottom);
            if is_upper {
                let clamped_top =
                    base_top.max(card.bottom + env.params.min_gap + PAV_QUANT_MARGIN_PT);
                if base_bottom - clamped_top >= required_h {
                    early_top = clamped_top;
                }
            } else {
                let clamped_bottom =
                    base_bottom.min(card.top - env.params.min_gap - PAV_QUANT_MARGIN_PT);
                if clamped_bottom - base_top >= required_h {
                    early_bottom = clamped_bottom;
                }
            }
        }

        let relaxed_ys = solve_pav_1d(&pav_inputs, env.params.min_gap, early_top, early_bottom);
        let mut placed = Vec::with_capacity(candidates.len());
        let mut sum_viewport_overflow = 0.0_f64;
        let mut sum_hard_overlap = 0.0_f64;
        let mut sum_series_overlap = 0.0_f64;
        let mut sum_displacement_pt = 0.0_f64;
        for ((item, target_y), relaxed_y) in candidates.iter().zip(relaxed_ys) {
            let position = Point {
                x: anchor_x,
                y: pt_from_f64("early_label.y", relaxed_y)?,
            };
            let raw_rect =
                chart_text_aabb(position, anchor, ChartTextBaseline::CapCenter, item.metrics)?;
            let raw_aabb = Aabb::from_rect(raw_rect);
            let series_overlap = compute_series_overlap_score(raw_aabb, env.series_obstacles);
            let needs_backdrop = series_overlap > 0.0;
            let effective = if needs_backdrop {
                expand_label_backdrop(raw_aabb, is_compact)
            } else {
                raw_aabb
            };
            sum_viewport_overflow += effective.outside_area(env.viewport_aabb);
            sum_hard_overlap += compute_hard_overlap_area(effective, early_hard_obstacles);
            sum_series_overlap += series_overlap;
            sum_displacement_pt += (relaxed_y - *target_y).abs();
            placed.push(PlacedEarlyItem {
                position,
                raw_rect,
                effective,
                needs_backdrop,
            });
        }
        let score = EarlyGroupScore {
            viewport_overflow_area: sum_viewport_overflow,
            hard_overlap_area: sum_hard_overlap,
            series_overlap_score: sum_series_overlap,
            total_displacement_pt: sum_displacement_pt,
            anchor_idx,
        };
        let is_better = match &best_group {
            None => true,
            Some((_, _, best_score)) => score.cmp_lex(best_score) == Ordering::Less,
        };
        if is_better {
            best_group = Some((anchor, placed, score));
        }
    }

    if let Some((chosen_anchor, placed_items, _)) = best_group {
        for ((item, _), placed) in candidates.into_iter().zip(placed_items) {
            emit_early_label_with_backdrop(
                canvas,
                EarlyLabelEmit {
                    item,
                    position: placed.position,
                    anchor: chosen_anchor,
                    baseline: ChartTextBaseline::CapCenter,
                    raw_rect: placed.raw_rect,
                    effective: placed.effective,
                    needs_backdrop: placed.needs_backdrop,
                    end_label_tnum: env.params.end_label_tnum,
                },
                early_hard_obstacles,
                primary_labels,
            )?;
        }
    }
    Ok(())
}

/// Exact box-constrained 1D Pool Adjacent Violators (PAV) vertical label relaxation (`O(K)`).
///
/// Inputs must be ordered top-to-bottom. When feasible (`sum(heights) + (K - 1) * min_gap <=
/// allowed_bottom - allowed_top`), returns the unique L2-optimal coordinates satisfying
/// `y[i + 1] - top_offset[i + 1] >= y[i] + bottom_offset[i] + min_gap` and
/// `[allowed_top, allowed_bottom]`. When infeasible, distributes centers linearly across
/// `[allowed_top + top_offset[0], allowed_bottom - bottom_offset[K - 1]]` so downstream collision
/// checks surface `CHART_LABEL_COLLISION`.
pub(crate) fn solve_pav_1d(
    items: &[PavLabelInput],
    min_gap: f64,
    allowed_top: f64,
    allowed_bottom: f64,
) -> Vec<f64> {
    let (first, last) = match items {
        [] => return Vec::new(),
        [item] => {
            let lo = allowed_top + item.top_offset;
            let hi = allowed_bottom - item.bottom_offset;
            let y = if lo <= hi {
                item.target_y.clamp(lo, hi)
            } else {
                0.5 * (allowed_top + allowed_bottom)
            };
            return vec![normalize_f64_zero(y)];
        }
        [first, .., last] => (*first, *last),
    };
    let k = items.len();

    let mut cum_sep = Vec::with_capacity(k);
    let mut total_sep = 0.0_f64;
    cum_sep.push(total_sep);
    for pair in items.windows(2) {
        if let [prev, curr] = pair {
            total_sep += prev.bottom_offset + min_gap + curr.top_offset;
            cum_sep.push(total_sep);
        }
    }

    let lo_0 = allowed_top + first.top_offset;
    let hi_last = allowed_bottom - last.bottom_offset - total_sep;

    if lo_0 <= hi_last {
        struct Block {
            count: usize,
            sum: f64,
        }
        impl Block {
            fn mean(&self) -> f64 {
                self.sum / (self.count as f64)
            }
        }

        let mut blocks: Vec<Block> = Vec::with_capacity(k);
        for (item, &shift) in items.iter().zip(&cum_sep) {
            blocks.push(Block {
                count: 1,
                sum: item.target_y - shift,
            });
            while blocks.len() >= 2 {
                let len = blocks.len();
                let violates = blocks
                    .get(len - 2)
                    .zip(blocks.get(len - 1))
                    .is_some_and(|(prev, curr)| prev.mean() > curr.mean());
                if violates {
                    if let Some(last) = blocks.pop()
                        && let Some(prev) = blocks.last_mut()
                    {
                        prev.count += last.count;
                        prev.sum += last.sum;
                    }
                } else {
                    break;
                }
            }
        }

        let mut out = Vec::with_capacity(k);
        let mut cursor = 0_usize;
        for block in blocks {
            let z = block.mean().clamp(lo_0, hi_last);
            for _ in 0..block.count {
                if let Some(&shift) = cum_sep.get(cursor) {
                    out.push(normalize_f64_zero(z + shift));
                }
                cursor += 1;
            }
        }
        return out;
    }

    // Infeasible with `min_gap`: distribute linearly within available bounds so overlapping
    // boxes remain bounded and trigger `CHART_LABEL_COLLISION` when height cannot fit.
    let lo_y = allowed_top + first.top_offset;
    let hi_y = allowed_bottom - last.bottom_offset;
    if hi_y <= lo_y {
        let mid = normalize_f64_zero(0.5 * (allowed_top + allowed_bottom));
        return vec![mid; k];
    }

    let mut cum_zero = Vec::with_capacity(k);
    let mut total_zero = 0.0_f64;
    cum_zero.push(total_zero);
    for pair in items.windows(2) {
        if let [prev, curr] = pair {
            total_zero += prev.bottom_offset + curr.top_offset;
            cum_zero.push(total_zero);
        }
    }

    let mut out = Vec::with_capacity(k);
    for (idx, &cz) in cum_zero.iter().enumerate() {
        let frac = if total_zero > 0.0 {
            cz / total_zero
        } else {
            (idx as f64) / ((k - 1) as f64)
        };
        out.push(normalize_f64_zero(lo_y + (hi_y - lo_y) * frac));
    }
    out
}

#[derive(Debug, Clone, Copy)]
struct EarlyGroupScore {
    viewport_overflow_area: f64,
    hard_overlap_area: f64,
    series_overlap_score: f64,
    total_displacement_pt: f64,
    anchor_idx: usize,
}

impl EarlyGroupScore {
    fn cmp_lex(&self, other: &Self) -> Ordering {
        normalize_f64_zero(self.viewport_overflow_area)
            .total_cmp(&normalize_f64_zero(other.viewport_overflow_area))
            .then_with(|| {
                normalize_f64_zero(self.hard_overlap_area)
                    .total_cmp(&normalize_f64_zero(other.hard_overlap_area))
            })
            .then_with(|| {
                normalize_f64_zero(self.series_overlap_score)
                    .total_cmp(&normalize_f64_zero(other.series_overlap_score))
            })
            .then_with(|| {
                normalize_f64_zero(self.total_displacement_pt)
                    .total_cmp(&normalize_f64_zero(other.total_displacement_pt))
            })
            .then_with(|| self.anchor_idx.cmp(&other.anchor_idx))
    }
}

pub(crate) fn cap_center_offsets(metrics: TextBoxMetrics) -> (f64, f64) {
    let cap_h = f64::from(metrics.cap_height.get());
    let asc = f64::from(metrics.ascent.get()).max(cap_h);
    let desc = f64::from(metrics.descent.get());
    let top_offset = (asc - 0.5 * cap_h).max(0.0);
    let bottom_offset = (0.5 * cap_h + desc).max(0.0);
    (top_offset, bottom_offset)
}
