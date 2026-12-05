//! Pure-Rust `multiScenarioLines` Cartesian line-series preset with sparse gaps,
//! exact `f64` vertical slab clipping, typed markers + halo, `FontMeasurer`-measured
//! endpoint padding, exact box-constrained 1D PAV relaxation, and shared overlay marks.

use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::num::NonZeroUsize;

use crate::charts::cartesian::{
    CartesianFrameSpec, ChartLegendLoc, ChartOrientation, LegendEntry, LegendSwatch,
    ValueDomainMode, frame_outer_pad_pt, render_cartesian_frame_with_premeasured,
};
use crate::charts::marks::{
    Aabb, ChartMark, LabelSlotScore, Segment2D, SeriesObstacles, collect_mark_domain_values,
    compute_series_overlap_score, detect_chart_label_collisions, emit_label_backdrop,
    expand_label_backdrop, render_overlay_marks, score_label_slot, validate_marks,
};
use crate::charts::scales::{normalize_f64_zero, validate_categories};
use crate::charts::scene::{
    ChartClipState, ChartError, ChartMarkerShape, ChartOutput, ChartPrimitive, ChartStroke,
    ChartText, ChartTextAnchor, ChartTextBaseline, ChartViewport, PathCommand, TextBoxMetrics,
    chart_text_aabb, marker_primitive, pt_from_f64, pt_non_neg_from_f64,
};
use crate::charts::theme::ChartTheme;
use crate::format::{ValueFormatSpec, format_number};
use crate::geometry::{Point, Pt, Rect};
use crate::spec::{EndLabelMode, Rgba, SeriesMarker, StrokeStyle};
use crate::text::{FontMeasurer, MissingGlyph, TextMeasureStyle};

const LINE_STROKE_REGULAR_PT: f64 = 1.75;
const LINE_STROKE_COMPACT_PT: f64 = 1.4;
const MARKER_RADIUS_REGULAR_PT: f64 = 3.0;
const MARKER_RADIUS_COMPACT_PT: f64 = 2.5;
const MARKER_HALO_STROKE_PT: f64 = 0.75;

const END_LABEL_WEIGHT: u16 = 500;
const END_LABEL_GAP_REGULAR_PT: f64 = 8.0;
const END_LABEL_GAP_COMPACT_PT: f64 = 6.0;
const END_LABEL_MIN_GAP_REGULAR_PT: f64 = 2.0;
const END_LABEL_MIN_GAP_COMPACT_PT: f64 = 1.5;
const END_LABEL_CONNECTOR_INSET_PT: f64 = 1.5;
const END_LABEL_CONNECTOR_STROKE_PT: f64 = 0.6;
const END_LABEL_CONNECTOR_SHIFT_THRESHOLD_PT: f64 = 1.0;

const EARLY_LABEL_CLEARANCE_REGULAR_PT: f64 = 3.5;
const EARLY_LABEL_CLEARANCE_COMPACT_PT: f64 = 2.5;
const PAV_QUANT_MARGIN_PT: f64 = 0.01;

/// Bound, theme-token-free sparse line series inside `MultiScenarioLinesInput`.
#[derive(Debug, Clone, PartialEq)]
pub struct LineSeriesInput {
    pub name: String,
    pub values: Vec<Option<f64>>,
    pub color: Option<Rgba>,
    pub line_style: Option<StrokeStyle>,
    pub marker: SeriesMarker,
}

/// Bound, theme-token-free input for the `multiScenarioLines` chart preset.
#[derive(Debug, Clone, PartialEq)]
pub struct MultiScenarioLinesInput {
    pub categories: Vec<String>,
    pub series: Vec<LineSeriesInput>,
    pub forecast_start: Option<usize>,
    pub axis_label: Option<String>,
    pub value_fmt: Option<ValueFormatSpec>,
    pub y_lim: Option<(f64, f64)>,
    pub domain_mode: Option<ValueDomainMode>,
    pub end_labels: EndLabelMode,
    pub legend_loc: Option<ChartLegendLoc>,
    pub legend_ncol: Option<NonZeroUsize>,
    pub marks: Vec<ChartMark>,
}

/// Target center coordinate and exact `chart_text_aabb` vertical extents for 1D PAV relaxation.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct PavLabelInput {
    pub target_y: f64,
    pub top_offset: f64,
    pub bottom_offset: f64,
}

struct PreparedSeries {
    series_idx: usize,
    name: String,
    values: Vec<Option<f64>>,
    color: Rgba,
    line_style: StrokeStyle,
    marker: Option<ChartMarkerShape>,
    last_idx: usize,
    last_val: f64,
    end_label: Option<PreparedEndLabel>,
}

struct PreparedEndLabel {
    text: String,
    metrics: TextBoxMetrics,
    top_offset: f64,
    bottom_offset: f64,
}

/// Renders a `multiScenarioLines` chart at the exact resolved `viewport`.
pub fn render_multi_scenario_lines(
    spec: &MultiScenarioLinesInput,
    viewport: ChartViewport,
    theme: &ChartTheme,
    fonts: &dyn FontMeasurer,
) -> Result<ChartOutput, ChartError> {
    validate_categories(&spec.categories)?;
    if spec.series.is_empty() {
        return Err(ChartError::InvalidInput {
            field: "series",
            message: "series must contain at least one series".to_owned(),
        });
    }
    if let Some(forecast_start) = spec.forecast_start
        && forecast_start >= spec.categories.len()
    {
        return Err(ChartError::InvalidInput {
            field: "forecast_start",
            message: format!(
                "index {forecast_start} out of range for {} categories",
                spec.categories.len()
            ),
        });
    }
    validate_marks(&spec.marks, spec.categories.len())?;

    let resolved_vp = theme.resolve_viewport(viewport)?;
    let is_compact = resolved_vp.is_compact;
    let typo = resolved_vp.typography;
    let family_refs: Vec<&str> = theme.font_families.iter().map(String::as_str).collect();
    let end_label_tnum = match spec.end_labels {
        EndLabelMode::NameAndValue => true,
        EndLabelMode::Name | EndLabelMode::None => false,
    };
    let end_label_style = TextMeasureStyle {
        families: &family_refs,
        size: typo.value_size,
        weight: END_LABEL_WEIGHT,
        italic: false,
        letter_spacing: Pt::ZERO,
        tnum: end_label_tnum,
    };

    let last_cat_idx = spec.categories.len() - 1;
    let mut prepared_series = Vec::with_capacity(spec.series.len());
    let mut all_domain_values = Vec::new();
    let mut premeasured_missing_glyphs: Vec<MissingGlyph> = Vec::new();
    let mut max_right_label_w = 0.0_f64;
    let mut max_right_top_offset = 0.0_f64;
    let mut max_right_bot_offset = 0.0_f64;
    let mut has_right_edge_labels = false;

    for (s_idx, s) in spec.series.iter().enumerate() {
        validate_series_name(&s.name, s_idx)?;
        if s.values.len() != spec.categories.len() {
            return Err(ChartError::InvalidInput {
                field: "series",
                message: format!(
                    "series[{s_idx}].values length ({}) must match categories length ({})",
                    s.values.len(),
                    spec.categories.len()
                ),
            });
        }

        let mut normalized = Vec::with_capacity(s.values.len());
        let mut terminal: Option<(usize, f64)> = None;
        for (v_idx, opt_val) in s.values.iter().enumerate() {
            match opt_val {
                Some(raw) => {
                    if !raw.is_finite() {
                        return Err(ChartError::InvalidInput {
                            field: "series",
                            message: format!(
                                "series[{s_idx}].values[{v_idx}] must be finite (got {raw})"
                            ),
                        });
                    }
                    let val = normalize_f64_zero(*raw);
                    normalized.push(Some(val));
                    all_domain_values.push(val);
                    terminal = Some((v_idx, val));
                }
                None => normalized.push(None),
            }
        }

        let Some((last_idx, last_val)) = terminal else {
            return Err(ChartError::InvalidInput {
                field: "series",
                message: format!("series[{s_idx}].values must contain at least one non-null value"),
            });
        };

        let palette_color = theme
            .series
            .get(s_idx % theme.series.len())
            .copied()
            .unwrap_or(theme.label_color);
        let color = s.color.unwrap_or(palette_color);
        let line_style = s.line_style.unwrap_or(StrokeStyle::Solid);
        let marker = s.marker.resolve(s_idx);

        let end_label_text = match spec.end_labels {
            EndLabelMode::None => None,
            EndLabelMode::Name => Some(s.name.clone()),
            EndLabelMode::NameAndValue => {
                let formatted = format_number(last_val, spec.value_fmt.as_ref())?;
                Some(format!("{} {formatted}", s.name))
            }
        };
        let end_label = end_label_text.map(|text| {
            let measured = fonts.measure_text(&text, &end_label_style);
            premeasured_missing_glyphs.extend(measured.missing_glyphs.iter().copied());
            let metrics = TextBoxMetrics::from_measured(&measured);
            let (top_offset, bottom_offset) = cap_center_offsets(metrics);
            if last_idx == last_cat_idx {
                has_right_edge_labels = true;
                max_right_label_w = max_right_label_w.max(f64::from(metrics.width.get()));
                max_right_top_offset = max_right_top_offset.max(top_offset);
                max_right_bot_offset = max_right_bot_offset.max(bottom_offset);
            }
            PreparedEndLabel {
                text,
                metrics,
                top_offset,
                bottom_offset,
            }
        });

        prepared_series.push(PreparedSeries {
            series_idx: s_idx,
            name: s.name.clone(),
            values: normalized,
            color,
            line_style,
            marker,
            last_idx,
            last_val,
            end_label,
        });
    }

    let end_label_gap = if is_compact {
        END_LABEL_GAP_COMPACT_PT
    } else {
        END_LABEL_GAP_REGULAR_PT
    };
    let right_pad = if has_right_edge_labels {
        pt_non_neg_from_f64("right_pad", end_label_gap + max_right_label_w)?
    } else {
        Pt::ZERO
    };
    let top_pad = if has_right_edge_labels {
        pt_non_neg_from_f64("top_pad", max_right_top_offset)?
    } else {
        Pt::ZERO
    };

    let extra_domain_values = if spec.y_lim.is_some() {
        Vec::new()
    } else {
        collect_mark_domain_values(&spec.marks)?
    };

    let effective_legend_loc = spec.legend_loc.unwrap_or(match spec.end_labels {
        EndLabelMode::NameAndValue | EndLabelMode::Name => ChartLegendLoc::None,
        EndLabelMode::None => ChartLegendLoc::Top,
    });
    let legend_entries: Vec<LegendEntry> = prepared_series
        .iter()
        .map(|s| LegendEntry {
            label: s.name.clone(),
            color: s.color,
            swatch: LegendSwatch::Line {
                style: s.line_style,
                marker: s.marker,
            },
        })
        .collect();

    let frame_spec = CartesianFrameSpec {
        orientation: ChartOrientation::Vertical,
        categories: spec.categories.clone(),
        domain_values: all_domain_values,
        extra_domain_values,
        domain_mode: spec.domain_mode.unwrap_or(ValueDomainMode::AutoFit),
        explicit_lim: spec.y_lim,
        band_padding: 0.0,
        axis_label: spec.axis_label.clone(),
        value_fmt: spec.value_fmt.clone(),
        forecast_start: spec.forecast_start,
        legend_entries,
        legend_loc: Some(effective_legend_loc),
        legend_ncol: spec.legend_ncol,
        top_pad,
        right_pad,
    };

    render_cartesian_frame_with_premeasured(
        &frame_spec,
        viewport,
        theme,
        fonts,
        &premeasured_missing_glyphs,
        |ctx| {
            let (d_min, d_max) = ctx.value_scale.domain();
            let has_explicit_ylim = spec.y_lim.is_some();
            let plot_left_f64 = f64::from(ctx.plot_box.x().get());
            let plot_top_f64 = f64::from(ctx.plot_box.y().get());
            let plot_right_f64 = plot_left_f64 + f64::from(ctx.plot_box.width().get());
            let plot_bottom_f64 = plot_top_f64 + f64::from(ctx.plot_box.height().get());

            let line_width_pt = pt_non_neg_from_f64(
                "line.width",
                if is_compact {
                    LINE_STROKE_COMPACT_PT
                } else {
                    LINE_STROKE_REGULAR_PT
                },
            )?;
            let marker_radius_f64 = if is_compact {
                MARKER_RADIUS_COMPACT_PT
            } else {
                MARKER_RADIUS_REGULAR_PT
            };
            let marker_radius_pt = pt_non_neg_from_f64("marker.radius", marker_radius_f64)?;
            let marker_halo_stroke = ChartStroke {
                color: ctx.theme.marker_halo_color,
                width: pt_non_neg_from_f64("marker.halo_width", MARKER_HALO_STROKE_PT)?,
                style: StrokeStyle::Solid,
            };
            let marker_obstacle_r = marker_radius_f64 + 0.5 * MARKER_HALO_STROKE_PT;

            let mut series_obstacles = SeriesObstacles::default();

            // 1. Emit sparse polylines with exact f64 vertical slab clipping.
            for s in &prepared_series {
                let stroke = ChartStroke {
                    color: s.color,
                    width: line_width_pt,
                    style: s.line_style,
                };
                let mut chain: Vec<Point> = Vec::new();
                let mut prev_point: Option<(f64, f64)> = None;

                for (idx, opt_val) in s.values.iter().enumerate() {
                    match opt_val {
                        Some(val) => {
                            if has_explicit_ylim && (*val < d_min || *val > d_max) {
                                ctx.clip_state = ChartClipState::Clipped;
                            }
                            let x_pt = ctx.category_scale.center(idx).ok_or_else(|| {
                                ChartError::InvalidInput {
                                    field: "categories",
                                    message: format!(
                                        "category index {idx} out of band scale bounds"
                                    ),
                                }
                            })?;
                            let x_f64 = f64::from(x_pt.get());
                            if let Some((prev_x, prev_val)) = prev_point {
                                if let Some(((cx0, cv0), (cx1, cv1))) = clip_segment_to_value_slab(
                                    prev_x, prev_val, x_f64, *val, d_min, d_max,
                                ) {
                                    let p0 = Point {
                                        x: pt_from_f64("line.x", cx0)?,
                                        y: ctx.value_scale.map(cv0)?,
                                    };
                                    let p1 = Point {
                                        x: pt_from_f64("line.x", cx1)?,
                                        y: ctx.value_scale.map(cv1)?,
                                    };
                                    if p1 != p0 {
                                        series_obstacles.segments.push(Segment2D {
                                            x1: f64::from(p0.x.get()),
                                            y1: f64::from(p0.y.get()),
                                            x2: f64::from(p1.x.get()),
                                            y2: f64::from(p1.y.get()),
                                        });
                                    }
                                    if chain.last().copied() == Some(p0) {
                                        if p1 != p0 {
                                            chain.push(p1);
                                        }
                                    } else {
                                        flush_polyline_chain(
                                            &mut ctx.clipped_primitives,
                                            &mut chain,
                                            stroke,
                                        );
                                        chain.push(p0);
                                        if p1 != p0 {
                                            chain.push(p1);
                                        }
                                    }
                                } else {
                                    flush_polyline_chain(
                                        &mut ctx.clipped_primitives,
                                        &mut chain,
                                        stroke,
                                    );
                                }
                            }
                            prev_point = Some((x_f64, *val));
                        }
                        None => {
                            flush_polyline_chain(&mut ctx.clipped_primitives, &mut chain, stroke);
                            prev_point = None;
                        }
                    }
                }
                flush_polyline_chain(&mut ctx.clipped_primitives, &mut chain, stroke);
            }

            // 2. Emit typed point markers with theme.marker_halo_color stroke on top of polylines.
            for s in &prepared_series {
                let Some(shape) = s.marker else {
                    continue;
                };
                for (idx, opt_val) in s.values.iter().enumerate() {
                    let Some(val) = opt_val else {
                        continue;
                    };
                    if *val < d_min || *val > d_max {
                        continue;
                    }
                    let cx =
                        ctx.category_scale
                            .center(idx)
                            .ok_or_else(|| ChartError::InvalidInput {
                                field: "categories",
                                message: format!("category index {idx} out of band scale bounds"),
                            })?;
                    let cy = ctx.value_scale.map(*val)?;
                    let center = Point { x: cx, y: cy };
                    ctx.clipped_primitives.push(marker_primitive(
                        shape,
                        center,
                        marker_radius_pt,
                        s.color,
                        Some(marker_halo_stroke),
                    )?);
                    let cx_f64 = f64::from(cx.get());
                    let cy_f64 = f64::from(cy.get());
                    series_obstacles.rects.push(Aabb::from_ltrb(
                        cx_f64 - marker_obstacle_r,
                        cy_f64 - marker_obstacle_r,
                        cx_f64 + marker_obstacle_r,
                        cy_f64 + marker_obstacle_r,
                    ));
                }
            }

            // 3. Emit endpoint labels (right-edge 1D PAV + connectors, and early-ending labels).
            let mut primary_label_boxes: Vec<Rect> = Vec::new();
            let min_gap = if is_compact {
                END_LABEL_MIN_GAP_COMPACT_PT
            } else {
                END_LABEL_MIN_GAP_REGULAR_PT
            };

            struct RightEdgeCandidate<'a> {
                series: &'a PreparedSeries,
                label: &'a PreparedEndLabel,
                clamped_point_y: f64,
            }
            let mut right_edge_items: Vec<RightEdgeCandidate<'_>> = Vec::new();
            let mut early_groups: BTreeMap<usize, Vec<(&PreparedSeries, &PreparedEndLabel, f64)>> =
                BTreeMap::new();

            for s in &prepared_series {
                let Some(label) = s.end_label.as_ref() else {
                    continue;
                };
                let clamped_val = s.last_val.clamp(d_min, d_max);
                let clamped_point_y = f64::from(ctx.value_scale.map(clamped_val)?.get());
                if s.last_idx == last_cat_idx {
                    right_edge_items.push(RightEdgeCandidate {
                        series: s,
                        label,
                        clamped_point_y,
                    });
                } else {
                    early_groups
                        .entry(s.last_idx)
                        .or_default()
                        .push((s, label, clamped_point_y));
                }
            }

            let pad_outer = frame_outer_pad_pt(ctx.resolved_viewport);

            // 3a. Right-edge endpoint labels with exact box-constrained 1D PAV relaxation.
            if !right_edge_items.is_empty() {
                right_edge_items.sort_by(|a, b| {
                    a.clamped_point_y
                        .total_cmp(&b.clamped_point_y)
                        .then_with(|| a.series.series_idx.cmp(&b.series.series_idx))
                });

                let pav_inputs: Vec<PavLabelInput> = right_edge_items
                    .iter()
                    .map(|item| PavLabelInput {
                        target_y: item.clamped_point_y,
                        top_offset: item.label.top_offset,
                        bottom_offset: item.label.bottom_offset,
                    })
                    .collect();

                let top_from_plot = plot_top_f64 - max_right_top_offset;
                let top_from_legend = ctx
                    .external_legend_boxes
                    .iter()
                    .filter(|b| {
                        f64::from(b.y().get()) + f64::from(b.height().get()) <= plot_top_f64
                    })
                    .map(|b| f64::from(b.y().get()) + f64::from(b.height().get()) + min_gap)
                    .fold(pad_outer, f64::max);
                let allowed_top = top_from_plot.max(top_from_legend) + PAV_QUANT_MARGIN_PT;

                let max_bottom_from_plot = plot_bottom_f64 + max_right_bot_offset;
                let max_bottom_from_viewport =
                    f64::from(ctx.resolved_viewport.viewport.height().get()) - pad_outer;
                let max_bottom_from_legend = ctx
                    .external_legend_boxes
                    .iter()
                    .filter(|b| f64::from(b.y().get()) >= plot_bottom_f64)
                    .map(|b| f64::from(b.y().get()) - min_gap)
                    .fold(max_bottom_from_viewport, f64::min);
                let allowed_bottom =
                    max_bottom_from_plot.min(max_bottom_from_legend) - PAV_QUANT_MARGIN_PT;

                let relaxed_ys = solve_pav_1d(&pav_inputs, min_gap, allowed_top, allowed_bottom);
                let label_x = pt_from_f64("end_label.x", plot_right_f64 + end_label_gap)?;
                let conn_x0 = pt_from_f64(
                    "end_label.connector_x0",
                    plot_right_f64 + END_LABEL_CONNECTOR_INSET_PT,
                )?;
                let conn_x1 = pt_from_f64(
                    "end_label.connector_x1",
                    plot_right_f64 + end_label_gap - END_LABEL_CONNECTOR_INSET_PT,
                )?;
                let conn_width = pt_non_neg_from_f64(
                    "end_label.connector_width",
                    END_LABEL_CONNECTOR_STROKE_PT,
                )?;

                for (item, relaxed_y) in right_edge_items.iter().zip(relaxed_ys) {
                    if (relaxed_y - item.clamped_point_y).abs()
                        > END_LABEL_CONNECTOR_SHIFT_THRESHOLD_PT
                    {
                        ctx.unclipped_primitives.push(ChartPrimitive::Line {
                            start: Point {
                                x: conn_x0,
                                y: pt_from_f64("end_label.connector_y0", item.clamped_point_y)?,
                            },
                            end: Point {
                                x: conn_x1,
                                y: pt_from_f64("end_label.connector_y1", relaxed_y)?,
                            },
                            stroke: ChartStroke {
                                color: item.series.color,
                                width: conn_width,
                                style: StrokeStyle::Solid,
                            },
                        });
                    }

                    let position = Point {
                        x: label_x,
                        y: pt_from_f64("end_label.y", relaxed_y)?,
                    };
                    primary_label_boxes.push(chart_text_aabb(
                        position,
                        ChartTextAnchor::Start,
                        ChartTextBaseline::CapCenter,
                        item.label.metrics,
                    )?);
                    ctx.unclipped_primitives
                        .push(ChartPrimitive::Text(ChartText {
                            content: item.label.text.clone(),
                            position,
                            anchor: ChartTextAnchor::Start,
                            baseline: ChartTextBaseline::CapCenter,
                            size: typo.value_size,
                            weight: END_LABEL_WEIGHT,
                            italic: false,
                            tnum: end_label_tnum,
                            color: item.series.color,
                        }));
                }
            }

            // 3b. Early-ending series endpoint labels (`last_idx < categories.len() - 1`).
            let base_early_clearance = if is_compact {
                EARLY_LABEL_CLEARANCE_COMPACT_PT
            } else {
                EARLY_LABEL_CLEARANCE_REGULAR_PT
            };
            let plot_aabb = Aabb::from_rect(ctx.plot_box);
            let viewport_aabb = Aabb::from_viewport(ctx.resolved_viewport.viewport);
            let mut early_hard_obstacles: Vec<Aabb> = Vec::new();
            if !early_groups.is_empty() {
                if let Some(card) = ctx.legend_card_box {
                    early_hard_obstacles.push(Aabb::from_rect(card));
                }
                early_hard_obstacles.extend(
                    ctx.external_legend_boxes
                        .iter()
                        .copied()
                        .map(Aabb::from_rect),
                );
                early_hard_obstacles
                    .extend(ctx.frame_label_boxes.iter().copied().map(Aabb::from_rect));
                early_hard_obstacles
                    .extend(primary_label_boxes.iter().copied().map(Aabb::from_rect));
            }
            for (last_idx, mut group) in early_groups {
                let anchor_x = ctx.category_scale.center(last_idx).ok_or_else(|| {
                    ChartError::InvalidInput {
                        field: "categories",
                        message: format!("category index {last_idx} out of band scale bounds"),
                    }
                })?;

                if group.len() == 1 {
                    if let Some(&(s, label, clamped_point_y)) = group.first() {
                        let clearance = if s.marker.is_some() {
                            marker_obstacle_r + base_early_clearance
                        } else {
                            base_early_clearance
                        };
                        let y_above = pt_from_f64("early_label.y", clamped_point_y - clearance)?;
                        let y_below = pt_from_f64("early_label.y", clamped_point_y + clearance)?;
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
                        for (slot_idx, (pos_y, anchor, baseline)) in
                            candidates.into_iter().enumerate()
                        {
                            let pos = Point {
                                x: anchor_x,
                                y: pos_y,
                            };
                            let rect = chart_text_aabb(pos, anchor, baseline, label.metrics)?;
                            let (effective, needs_backdrop, score) = score_label_slot(
                                Aabb::from_rect(rect),
                                viewport_aabb,
                                plot_aabb,
                                &early_hard_obstacles,
                                &series_obstacles,
                                is_compact,
                                slot_idx,
                            );
                            let is_better = match best {
                                None => true,
                                Some((_, _, _, _, _, _, best_score)) => {
                                    score.cmp_lex(&best_score) == Ordering::Less
                                }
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
                            let recorded_rect = if needs_backdrop {
                                let pill_rect = effective.to_rect("early_label.backdrop")?;
                                emit_label_backdrop(
                                    &mut ctx.unclipped_primitives,
                                    pill_rect,
                                    ctx.theme.callout_fill,
                                )?;
                                pill_rect
                            } else {
                                chosen_rect
                            };
                            primary_label_boxes.push(recorded_rect);
                            early_hard_obstacles.push(Aabb::from_rect(recorded_rect));
                            ctx.unclipped_primitives
                                .push(ChartPrimitive::Text(ChartText {
                                    content: label.text.clone(),
                                    position: chosen_pos,
                                    anchor: chosen_anchor,
                                    baseline: chosen_baseline,
                                    size: typo.value_size,
                                    weight: END_LABEL_WEIGHT,
                                    italic: false,
                                    tnum: end_label_tnum,
                                    color: s.color,
                                }));
                        }
                    }
                } else {
                    // Multiple series terminate at the same `last_idx`: 1D PAV separation at `anchor_x`.
                    let mut candidates: Vec<(&PreparedSeries, &PreparedEndLabel, f64)> =
                        Vec::with_capacity(group.len());
                    for (s, label, clamped_point_y) in group.drain(..) {
                        let clearance = if s.marker.is_some() {
                            marker_obstacle_r + base_early_clearance
                        } else {
                            base_early_clearance
                        };
                        let above_center = clamped_point_y - clearance - label.bottom_offset;
                        let target_y = if above_center - label.top_offset < plot_top_f64 {
                            clamped_point_y + clearance + label.top_offset
                        } else {
                            above_center
                        };
                        candidates.push((s, label, target_y));
                    }
                    candidates.sort_by(|a, b| {
                        a.2.total_cmp(&b.2)
                            .then_with(|| a.0.series_idx.cmp(&b.0.series_idx))
                    });
                    let pav_inputs: Vec<PavLabelInput> = candidates
                        .iter()
                        .map(|(_, label, target_y)| PavLabelInput {
                            target_y: *target_y,
                            top_offset: label.top_offset,
                            bottom_offset: label.bottom_offset,
                        })
                        .collect();
                    let early_top = (plot_top_f64 + PAV_QUANT_MARGIN_PT).min(plot_bottom_f64);
                    let early_bottom = (plot_bottom_f64 - PAV_QUANT_MARGIN_PT).max(early_top);
                    let relaxed_ys = solve_pav_1d(&pav_inputs, min_gap, early_top, early_bottom);
                    for ((s, label, _), relaxed_y) in candidates.iter().zip(relaxed_ys) {
                        let position = Point {
                            x: anchor_x,
                            y: pt_from_f64("early_label.y", relaxed_y)?,
                        };
                        let raw_rect = chart_text_aabb(
                            position,
                            ChartTextAnchor::Middle,
                            ChartTextBaseline::CapCenter,
                            label.metrics,
                        )?;
                        let raw_aabb = Aabb::from_rect(raw_rect);
                        let recorded_rect =
                            if compute_series_overlap_score(raw_aabb, &series_obstacles) > 0.0 {
                                let pill_rect = expand_label_backdrop(raw_aabb, is_compact)
                                    .to_rect("early_label.backdrop")?;
                                emit_label_backdrop(
                                    &mut ctx.unclipped_primitives,
                                    pill_rect,
                                    ctx.theme.callout_fill,
                                )?;
                                pill_rect
                            } else {
                                raw_rect
                            };
                        primary_label_boxes.push(recorded_rect);
                        early_hard_obstacles.push(Aabb::from_rect(recorded_rect));
                        ctx.unclipped_primitives
                            .push(ChartPrimitive::Text(ChartText {
                                content: label.text.clone(),
                                position,
                                anchor: ChartTextAnchor::Middle,
                                baseline: ChartTextBaseline::CapCenter,
                                size: typo.value_size,
                                weight: END_LABEL_WEIGHT,
                                italic: false,
                                tnum: end_label_tnum,
                                color: s.color,
                            }));
                    }
                }
            }

            // 4. Shared overlay marks (`referenceLine`, `callout`) & unified collision diagnostics.
            let marks_outcome =
                render_overlay_marks(ctx, &spec.marks, &primary_label_boxes, &series_obstacles)?;
            if has_explicit_ylim {
                match marks_outcome.clip_state {
                    ChartClipState::Clipped => ctx.clip_state = ChartClipState::Clipped,
                    ChartClipState::Unclipped => {}
                }
            }
            if let Some(collision_diag) = detect_chart_label_collisions(
                ctx,
                "chart labels overlap",
                &primary_label_boxes,
                &marks_outcome,
            ) {
                ctx.diagnostics.push(collision_diag);
            }

            Ok(())
        },
    )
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

/// Clips a polyline segment `(x0, v0) -> (x1, v1)` against `[d_min, d_max]` in overflow-safe `f64`
/// data coordinates, preserving exact entry/exit slopes even for `±f64::MAX` values.
pub(crate) fn clip_segment_to_value_slab(
    x0: f64,
    v0: f64,
    x1: f64,
    v1: f64,
    d_min: f64,
    d_max: f64,
) -> Option<((f64, f64), (f64, f64))> {
    if (v0 > d_max && v1 > d_max) || (v0 < d_min && v1 < d_min) {
        return None;
    }

    let half_dv = 0.5 * v1 - 0.5 * v0;
    if half_dv == 0.0 {
        let clamped = normalize_f64_zero(v0.clamp(d_min, d_max));
        return Some(((x0, clamped), (x1, clamped)));
    }

    let t_lo = (0.5 * d_min - 0.5 * v0) / half_dv;
    let t_hi = (0.5 * d_max - 0.5 * v0) / half_dv;
    let (slab_enter, slab_exit, enter_val, exit_val) = if half_dv > 0.0 {
        (t_lo, t_hi, d_min, d_max)
    } else {
        (t_hi, t_lo, d_max, d_min)
    };

    let t0 = 0.0_f64.max(slab_enter);
    let t1 = 1.0_f64.min(slab_exit);
    if t0 > t1 {
        return None;
    }

    let cx0 = x0 + t0 * (x1 - x0);
    let cv0 = if t0 == 0.0 { v0 } else { enter_val };

    let cx1 = x0 + t1 * (x1 - x0);
    let cv1 = if t1 == 1.0 { v1 } else { exit_val };

    Some((
        (
            normalize_f64_zero(cx0),
            normalize_f64_zero(cv0.clamp(d_min, d_max)),
        ),
        (
            normalize_f64_zero(cx1),
            normalize_f64_zero(cv1.clamp(d_min, d_max)),
        ),
    ))
}

fn cap_center_offsets(metrics: TextBoxMetrics) -> (f64, f64) {
    let cap_h = f64::from(metrics.cap_height.get());
    let asc = f64::from(metrics.ascent.get()).max(cap_h);
    let desc = f64::from(metrics.descent.get());
    let top_offset = (asc - 0.5 * cap_h).max(0.0);
    let bottom_offset = (0.5 * cap_h + desc).max(0.0);
    (top_offset, bottom_offset)
}

fn flush_polyline_chain(
    primitives: &mut Vec<ChartPrimitive>,
    chain: &mut Vec<Point>,
    stroke: ChartStroke,
) {
    if chain.len() >= 2 {
        let mut commands = Vec::with_capacity(chain.len());
        for (idx, &pt) in chain.iter().enumerate() {
            if idx == 0 {
                commands.push(PathCommand::MoveTo(pt));
            } else {
                commands.push(PathCommand::LineTo(pt));
            }
        }
        primitives.push(ChartPrimitive::Path {
            commands,
            fill: None,
            stroke: Some(stroke),
        });
    }
    chain.clear();
}

pub(crate) fn validate_series_name(name: &str, idx: usize) -> Result<(), ChartError> {
    if let Some(ctrl) = name.chars().find(|ch| ch.is_control()) {
        return Err(ChartError::InvalidInput {
            field: "series",
            message: format!(
                "series[{idx}].name contains forbidden control character U+{:04X}",
                u32::from(ctrl)
            ),
        });
    }
    if name.trim().is_empty() {
        return Err(ChartError::InvalidInput {
            field: "series",
            message: format!("series[{idx}].name must not be blank"),
        });
    }
    Ok(())
}
