//! Pure-Rust `xyLines` dual-linear numeric-X multi-series line chart preset with overflow-free
//! dominant-axis 2D slab clipping, typed haloed markers, shared `PlotCanvas` 1D PAV right-edge
//! and early-ending labels, and dual-numeric XY overlay marks.

use std::cmp::Ordering;
use std::num::NonZeroUsize;

use crate::charts::cartesian::{
    ChartLegendLoc, LegendEntry, LegendLineStroke, LegendSwatch, ValueDomainMode,
    XyCartesianFrameSpec, XyChrome, XyPlotContext, max_ticks_for_compact,
    render_xy_cartesian_frame_with_premeasured, solve_axis_domain,
};
use crate::charts::curves::{CurveXAxis, emit_monotone_cubic_run};
use crate::charts::marks::{
    Aabb, AxisLimitKind, PlotCanvas, PresetLegendDefault, PrimaryLabelEntry, Segment2D,
    SeriesObstacles, XyAxisLimitKinds, XyChartMark, collect_xy_mark_domain_values,
    finalize_xy_overlay_marks_and_collisions, resolve_xy_chart_legend, validate_xy_marks,
};
use crate::charts::multi_scenario_lines::series::{
    EMPHASIS_PAINT_TIERS, MARKER_HALO_STROKE_PT, clamped_sparse_marker_aabb, emphasis_color,
    emphasis_label_weight, emphasis_marker_radius_pt, flush_polyline_chain, marker_obstacle_extent,
    should_draw_series_marker, validate_series_marker_placement,
};
use crate::charts::multi_scenario_lines::{
    EarlyEndLabelGroup, EarlyEndLabelItem, EarlyEndLabelParams, RightEdgeEndLabelItem,
    RightEdgeLabelParams, RightEdgeTieBreak, emit_early_ending_labels, emit_right_edge_end_labels,
    end_label_gap_pt, end_label_min_gap_pt,
};
use crate::charts::scales::{transform_axis_value, validate_series_name};
use crate::charts::scene::{
    ChartError, ChartMarkerShape, ChartNumericText, ChartOutput, ChartPrimitive, ChartStroke,
    ChartViewport, LabeledRect, ResolvedChartLabelText, TextBoxMetrics, cap_center_offsets,
    marker_primitive, pt_non_neg_from_f64,
};
use crate::charts::tag::{ChartGeometryAnchor, ChartPart, ChartTag, ChartTarget};
use crate::charts::theme::ChartTheme;
use crate::format::{NumericSignMode, ValueFormatSpec};
use crate::geometry::{Point, Pt, normalize_f64_zero};
use crate::spec::{
    ChartVisibility, EndLabelMode, LineInterpolation, MarkerPlacement, NumericScaleKind, Rgba,
    SeriesEmphasis, SeriesMarker, StrokeStyle, XAxisPosition,
};
use crate::text::{FontMeasurer, MissingGlyph, TextMeasureStyle};

use super::{XY_COLLISION_PREFIX, check_point_in_bounds, resolve_series_color, validate_xy_coord};

/// Maximum relative gap `(x_max - last_x) / (x_max - x_min)` allowing outside right-edge PAV
/// end-label placement before routing series to inline early-ending placement.
const RIGHT_EDGE_PROXIMITY_FRACTION: f64 = 0.15;

/// Bound `(x, y)` datum inside `XyLineSeriesInput`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct XyLinePointInput {
    pub x: f64,
    pub y: f64,
}

/// Bound named numeric-X line series inside `XyLinesInput`.
#[derive(Debug, Clone, PartialEq)]
pub struct XyLineSeriesInput {
    pub name: String,
    pub points: Vec<XyLinePointInput>,
    pub color: Option<Rgba>,
    pub line_style: Option<StrokeStyle>,
    pub marker: SeriesMarker,
    pub emphasis: SeriesEmphasis,
    pub marker_placement: Option<MarkerPlacement>,
}

/// Bound, theme-token-free input for the `xyLines` chart preset.
#[derive(Debug, Clone, PartialEq)]
pub struct XyLinesInput {
    pub series: Vec<XyLineSeriesInput>,
    pub x_axis_label: Option<String>,
    pub y_axis_label: Option<String>,
    pub x_value_fmt: Option<ValueFormatSpec>,
    pub y_value_fmt: Option<ValueFormatSpec>,
    pub x_lim: Option<(f64, f64)>,
    pub y_lim: Option<(f64, f64)>,
    pub x_domain_mode: Option<ValueDomainMode>,
    pub y_domain_mode: Option<ValueDomainMode>,
    pub x_scale: NumericScaleKind,
    pub y_scale: NumericScaleKind,
    pub interpolation: LineInterpolation,
    pub end_labels: EndLabelMode,
    pub legend_loc: Option<ChartLegendLoc>,
    pub legend_ncol: Option<NonZeroUsize>,
    pub chrome: XyChrome,
    pub marks: Vec<XyChartMark>,
}

struct PreparedEndLabel {
    label: ResolvedChartLabelText,
    metrics: TextBoxMetrics,
    top_offset: f64,
    bottom_offset: f64,
}

struct PreparedXyLineSeries {
    series_idx: usize,
    name: String,
    points: Vec<XyLinePointInput>,
    color: Rgba,
    line_style: StrokeStyle,
    marker: Option<ChartMarkerShape>,
    emphasis: SeriesEmphasis,
    marker_placement: MarkerPlacement,
    last_x: f64,
    last_y: f64,
    end_label: Option<PreparedEndLabel>,
}

/// Renders an `xyLines` dual-linear numeric-X multi-series line chart at the exact `viewport`.
pub fn render_xy_lines(
    spec: &XyLinesInput,
    viewport: ChartViewport,
    theme: &ChartTheme,
    fonts: &dyn FontMeasurer,
) -> Result<ChartOutput, ChartError> {
    if spec.series.is_empty() {
        return Err(ChartError::InvalidInput {
            field: "series",
            message: "series must contain at least one series".to_owned(),
        });
    }
    validate_xy_marks(&spec.marks, spec.x_scale, spec.y_scale)?;
    let resolved_vp = theme.resolve_viewport(viewport)?;
    let is_compact = resolved_vp.is_compact;
    let end_label_tnum = match spec.end_labels {
        EndLabelMode::NameAndValue => true,
        EndLabelMode::Name | EndLabelMode::None => false,
    };

    let mut prepared_series = Vec::with_capacity(spec.series.len());
    let mut x_values = Vec::new();
    let mut y_values = Vec::new();

    for (s_idx, series) in spec.series.iter().enumerate() {
        validate_series_name(&series.name, s_idx)?;
        validate_series_marker_placement(
            "series",
            &format!("series[{s_idx}]"),
            series.marker,
            series.marker_placement,
        )?;
        if series.points.is_empty() {
            return Err(ChartError::InvalidInput {
                field: "series",
                message: format!("series[{s_idx}].points must not be empty"),
            });
        }
        let color = emphasis_color(
            resolve_series_color(series.color, s_idx, theme),
            series.emphasis,
        );
        let line_style = series.line_style.unwrap_or(StrokeStyle::Solid);
        let marker = series.marker.resolve(s_idx);
        let marker_placement = series.marker_placement.unwrap_or(MarkerPlacement::All);
        let mut points = Vec::with_capacity(series.points.len());
        for (p_idx, pt) in series.points.iter().enumerate() {
            let x = validate_xy_coord(s_idx, p_idx, "x", pt.x, spec.x_scale)?;
            let y = validate_xy_coord(s_idx, p_idx, "y", pt.y, spec.y_scale)?;
            x_values.push(x);
            y_values.push(y);
            points.push(XyLinePointInput { x, y });
        }
        match spec.interpolation {
            LineInterpolation::Linear => {}
            LineInterpolation::Smooth => {
                for (p_idx, pair) in points.windows(2).enumerate() {
                    if let [prev, next] = pair {
                        if prev.x >= next.x {
                            return Err(ChartError::InvalidInput {
                                field: "series",
                                message: format!(
                                    "series[{s_idx}].points[{}].x ({}) must be strictly greater than points[{p_idx}].x ({}) when interpolation is Smooth",
                                    p_idx + 1,
                                    next.x,
                                    prev.x
                                ),
                            });
                        }
                        match spec.x_scale {
                            NumericScaleKind::Linear => {}
                            NumericScaleKind::Log10 => {
                                let prev_tx = transform_axis_value(
                                    NumericScaleKind::Log10,
                                    "series",
                                    prev.x,
                                )?;
                                let next_tx = transform_axis_value(
                                    NumericScaleKind::Log10,
                                    "series",
                                    next.x,
                                )?;
                                if prev_tx >= next_tx {
                                    return Err(ChartError::InvalidInput {
                                        field: "series",
                                        message: format!(
                                            "series[{s_idx}].points[{}].x ({}) collapses to the same log10 coordinate as points[{p_idx}].x ({}) when interpolation is Smooth",
                                            p_idx + 1,
                                            next.x,
                                            prev.x
                                        ),
                                    });
                                }
                            }
                        }
                    }
                }
            }
        }
        let Some(&last_pt) = points.last() else {
            return Err(ChartError::InvalidInput {
                field: "series",
                message: format!("series[{s_idx}].points must not be empty"),
            });
        };
        prepared_series.push(PreparedXyLineSeries {
            series_idx: s_idx,
            name: series.name.clone(),
            points,
            color,
            line_style,
            marker,
            emphasis: series.emphasis,
            marker_placement,
            last_x: last_pt.x,
            last_y: last_pt.y,
            end_label: None,
        });
    }

    let (mark_x, mark_y) = if spec.x_lim.is_none() || spec.y_lim.is_none() {
        collect_xy_mark_domain_values(&spec.marks)?
    } else {
        (Vec::new(), Vec::new())
    };
    let x_domain_mode = spec.x_domain_mode.unwrap_or(ValueDomainMode::AutoFit);
    let y_domain_mode = spec.y_domain_mode.unwrap_or(ValueDomainMode::AutoFit);
    let x_extra_domain_values = if spec.x_lim.is_some() {
        Vec::new()
    } else {
        mark_x
    };
    let y_extra_domain_values = if spec.y_lim.is_some() {
        Vec::new()
    } else {
        mark_y
    };

    // Pre-solve `x_domain` identically to `XyCartesianFrameSpec` (`is_narrow` tick budget, 0%
    // headroom) to gate out-of-X-range end labels and right-edge PAV pad reservation.
    let pre_x_domain = solve_axis_domain(
        spec.x_scale,
        &x_values,
        &x_extra_domain_values,
        x_domain_mode,
        spec.x_lim,
        max_ticks_for_compact(resolved_vp.is_narrow),
    )?;
    let pre_x_min = pre_x_domain.min();
    let pre_x_max = pre_x_domain.max();
    let pre_tx_min = transform_axis_value(spec.x_scale, "x_domain.min", pre_x_min)?;
    let pre_tx_max = transform_axis_value(spec.x_scale, "x_domain.max", pre_x_max)?;
    let pre_tx_span = pre_tx_max - pre_tx_min;

    let mut max_in_range_terminal_x: Option<f64> = None;
    let mut max_in_range_point_x: Option<f64> = None;
    for s in &prepared_series {
        if s.last_x >= pre_x_min && s.last_x <= pre_x_max {
            max_in_range_terminal_x = Some(match max_in_range_terminal_x {
                None => s.last_x,
                Some(cur) => cur.max(s.last_x),
            });
        }
        for pt in &s.points {
            if pt.x >= pre_x_min && pt.x <= pre_x_max {
                max_in_range_point_x = Some(match max_in_range_point_x {
                    None => pt.x,
                    Some(cur) => cur.max(pt.x),
                });
            }
        }
    }

    let right_edge_x = match spec.end_labels {
        EndLabelMode::None => None,
        EndLabelMode::NameAndValue | EndLabelMode::Name => {
            match (max_in_range_terminal_x, max_in_range_point_x) {
                (Some(term_x), Some(point_x)) if term_x.to_bits() == point_x.to_bits() => {
                    let term_tx = transform_axis_value(spec.x_scale, "x", term_x)?;
                    if pre_tx_span.is_finite()
                        && pre_tx_span > 0.0
                        && (pre_tx_max - term_tx) <= RIGHT_EDGE_PROXIMITY_FRACTION * pre_tx_span
                    {
                        Some(term_x)
                    } else {
                        None
                    }
                }
                (Some(_), Some(_)) | (Some(_), None) | (None, Some(_)) | (None, None) => None,
            }
        }
    };

    let family_refs: Vec<&str> = theme.font_families.iter().map(String::as_str).collect();

    let mut premeasured_missing_glyphs: Vec<MissingGlyph> = Vec::new();
    let mut max_right_label_w = 0.0_f64;
    let mut max_right_top_offset = 0.0_f64;
    let mut max_right_bot_offset = 0.0_f64;
    let mut has_right_edge_labels = false;

    if spec.end_labels != EndLabelMode::None {
        for s in &mut prepared_series {
            if s.last_x < pre_x_min || s.last_x > pre_x_max {
                continue;
            }
            let label = match spec.end_labels {
                EndLabelMode::None => continue,
                EndLabelMode::Name => ResolvedChartLabelText::plain(s.name.clone()),
                EndLabelMode::NameAndValue => {
                    ResolvedChartLabelText::from_numeric(ChartNumericText::single(
                        format!("{} ", s.name),
                        s.last_y,
                        spec.y_value_fmt.clone(),
                        NumericSignMode::Standard,
                        String::new(),
                    )?)?
                }
            };
            let end_label_style = TextMeasureStyle {
                families: &family_refs,
                size: resolved_vp.typography.value_size,
                weight: emphasis_label_weight(s.emphasis),
                italic: false,
                letter_spacing: Pt::ZERO,
                tnum: end_label_tnum,
            };
            let measured = fonts.measure_text(&label.text, &end_label_style);
            premeasured_missing_glyphs.extend(measured.missing_glyphs.iter().copied());
            let metrics = TextBoxMetrics::from_measured(&measured);
            let (top_offset, bottom_offset) = cap_center_offsets(metrics);
            if right_edge_x.is_some_and(|rx| s.last_x.to_bits() == rx.to_bits()) {
                has_right_edge_labels = true;
                max_right_label_w = max_right_label_w.max(f64::from(metrics.width.get()));
                max_right_top_offset = max_right_top_offset.max(top_offset);
                max_right_bot_offset = max_right_bot_offset.max(bottom_offset);
            }
            s.end_label = Some(PreparedEndLabel {
                label,
                metrics,
                top_offset,
                bottom_offset,
            });
        }
    }

    let end_label_gap = end_label_gap_pt(is_compact);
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
    let bottom_pad = if has_right_edge_labels
        && (spec.chrome.x_axis_position == XAxisPosition::Top
            || spec.chrome.x_axis == ChartVisibility::Hidden)
    {
        pt_non_neg_from_f64("bottom_pad", max_right_bot_offset)?
    } else {
        Pt::ZERO
    };

    let legend_default = match spec.end_labels {
        EndLabelMode::NameAndValue | EndLabelMode::Name => PresetLegendDefault::SuppressByDefault,
        EndLabelMode::None => PresetLegendDefault::ShowWhenNonEmpty,
    };
    let preset_entries: Vec<LegendEntry> = prepared_series
        .iter()
        .map(|s| LegendEntry {
            label: s.name.clone(),
            color: s.color,
            swatch: LegendSwatch::Line {
                style: s.line_style,
                marker: s.marker,
                stroke: LegendLineStroke::Emphasis(s.emphasis),
            },
        })
        .collect();
    let (legend_entries, legend_loc) = resolve_xy_chart_legend(
        preset_entries,
        &spec.marks,
        spec.legend_loc,
        legend_default,
        theme,
    );

    let frame_spec = XyCartesianFrameSpec {
        x_domain_values: x_values,
        x_extra_domain_values,
        x_scale: spec.x_scale,
        x_domain_mode,
        x_explicit_lim: spec.x_lim,
        x_axis_label: spec.x_axis_label.clone(),
        x_value_fmt: spec.x_value_fmt.clone(),
        y_domain_values: y_values,
        y_extra_domain_values,
        y_scale: spec.y_scale,
        y_domain_mode,
        y_explicit_lim: spec.y_lim,
        y_axis_label: spec.y_axis_label.clone(),
        y_value_fmt: spec.y_value_fmt.clone(),
        legend_entries,
        legend_loc,
        legend_ncol: spec.legend_ncol,
        size_legend: None,
        chrome: spec.chrome,
        top_pad,
        bottom_pad,
        right_pad,
        left_pad: Pt::ZERO,
    };

    let limits = XyAxisLimitKinds {
        x: AxisLimitKind::from_explicit(spec.x_lim),
        y: AxisLimitKind::from_explicit(spec.y_lim),
    };
    let min_gap = end_label_min_gap_pt(is_compact);
    let mut end_label_stats = None;

    let mut output = render_xy_cartesian_frame_with_premeasured(
        &frame_spec,
        viewport,
        theme,
        fonts,
        &premeasured_missing_glyphs,
        |ctx| {
            // 1-2. 2D slab-clipped polylines (or smooth monotone cubics) and haloed in-bounds markers.
            let series_obstacles =
                emit_xy_polylines_and_markers(ctx, &prepared_series, spec.interpolation, limits)?;

            // 3. Shared right-edge 1D PAV and inline early-ending endpoint labels.
            let (x_min, x_max) = ctx.x_scale.domain();
            let (y_min, y_max) = ctx.y_scale.domain();
            let mut right_edge_items: Vec<RightEdgeEndLabelItem<'_>> = Vec::new();
            let mut early_entries: Vec<(f64, EarlyEndLabelItem<'_>)> = Vec::new();
            for s in &prepared_series {
                let Some(label) = s.end_label.as_ref() else {
                    continue;
                };
                if s.last_x < x_min || s.last_x > x_max {
                    continue;
                }
                let clamped_y = f64::from(ctx.y_scale.map(s.last_y.clamp(y_min, y_max))?.get());
                let last_pt_idx = s.points.len().saturating_sub(1);
                let drew_marker = s.marker.filter(|_| {
                    s.last_y >= y_min
                        && s.last_y <= y_max
                        && should_draw_series_marker(
                            last_pt_idx,
                            0,
                            last_pt_idx,
                            s.marker_placement,
                        )
                });
                let marker_clearance_pt = match drew_marker {
                    Some(shape) => marker_obstacle_extent(
                        shape,
                        emphasis_marker_radius_pt(s.emphasis, is_compact),
                    ),
                    None => 0.0,
                };
                if right_edge_x.is_some_and(|rx| s.last_x.to_bits() == rx.to_bits()) {
                    right_edge_items.push(RightEdgeEndLabelItem {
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
                        target_y: clamped_y,
                        marker_clearance_pt,
                    });
                } else {
                    early_entries.push((
                        s.last_x,
                        EarlyEndLabelItem {
                            series_idx: s.series_idx,
                            text: &label.label.text,
                            #[cfg(any(feature = "raster", test))]
                            numeric: label.label.numeric.as_ref(),
                            color: s.color,
                            emphasis: s.emphasis,
                            metrics: label.metrics,
                            top_offset: label.top_offset,
                            bottom_offset: label.bottom_offset,
                            target_y: clamped_y,
                            marker_clearance_pt,
                        },
                    ));
                }
            }

            early_entries.sort_by(|a, b| {
                a.0.total_cmp(&b.0)
                    .then_with(|| a.1.series_idx.cmp(&b.1.series_idx))
            });
            let mut early_groups: Vec<EarlyEndLabelGroup<'_>> = Vec::new();
            let mut prev_bits: Option<u64> = None;
            for (last_x, item) in early_entries {
                let bits = last_x.to_bits();
                if let Some((pb, group)) = prev_bits.zip(early_groups.last_mut())
                    && pb == bits
                {
                    group.items.push(item);
                } else {
                    early_groups.push(EarlyEndLabelGroup {
                        anchor_x: ctx.x_scale.map(last_x)?,
                        items: vec![item],
                    });
                    prev_bits = Some(bits);
                }
            }

            let right_edge_anchor_x_f64 = match right_edge_x {
                Some(rx) if !right_edge_items.is_empty() => {
                    Some(f64::from(ctx.x_scale.map(rx)?.get()))
                }
                Some(_) | None => None,
            };

            let mut primary_labels: Vec<PrimaryLabelEntry> = Vec::new();
            {
                let mut canvas = PlotCanvas::from_xy(ctx);
                if let Some(anchor_x_f64) = right_edge_anchor_x_f64 {
                    end_label_stats = emit_right_edge_end_labels(
                        &mut canvas,
                        &mut right_edge_items,
                        RightEdgeLabelParams {
                            anchor_x_f64,
                            end_label_gap,
                            min_gap,
                            max_right_top_offset,
                            max_right_bot_offset,
                            end_label_tnum,
                            tie_break: RightEdgeTieBreak::SeriesIndexAscending,
                        },
                        &mut primary_labels,
                    )?;
                }
                emit_early_ending_labels(
                    &mut canvas,
                    early_groups,
                    &series_obstacles,
                    EarlyEndLabelParams {
                        min_gap,
                        end_label_tnum,
                    },
                    &mut primary_labels,
                )?;
            }

            let primary_label_boxes: Vec<LabeledRect> = primary_labels
                .into_iter()
                .map(|entry| LabeledRect {
                    rect: entry.rect,
                    text: entry.text,
                })
                .collect();

            // 4. Shared XY overlay marks & unified collision diagnostics.
            finalize_xy_overlay_marks_and_collisions(
                ctx,
                &spec.marks,
                limits,
                XY_COLLISION_PREFIX,
                &primary_label_boxes,
                &series_obstacles,
            )
        },
    )?;
    output.scene.end_labels = end_label_stats;
    Ok(output)
}

fn emit_xy_polylines_and_markers(
    ctx: &mut XyPlotContext<'_>,
    prepared_series: &[PreparedXyLineSeries],
    interpolation: LineInterpolation,
    limits: XyAxisLimitKinds,
) -> Result<SeriesObstacles, ChartError> {
    let (x_min, x_max) = ctx.x_scale.domain();
    let (y_min, y_max) = ctx.y_scale.domain();
    let tx_scale = ctx.x_scale.as_transformed_linear_scale();
    let ty_scale = ctx.y_scale.as_transformed_linear_scale();
    let (tx_min, tx_max) = tx_scale.domain();
    let (ty_min, ty_max) = ty_scale.domain();
    let is_compact = ctx.resolved_viewport.is_compact;
    let marker_halo_stroke = ChartStroke {
        color: ctx.theme.marker_halo_color,
        width: pt_non_neg_from_f64("marker.halo_width", MARKER_HALO_STROKE_PT)?,
        style: StrokeStyle::Solid,
    };
    let plot_aabb = Aabb::from_rect(ctx.plot_box);
    let mut series_obstacles = SeriesObstacles::default();

    // Emit 2D slab-clipped polylines (or smooth monotone cubics) then typed haloed markers per
    // emphasis tier (`Muted` -> `Secondary` -> `Primary`) in authored declaration order.
    for tier in EMPHASIS_PAINT_TIERS {
        let line_width_pt = ctx.resolved_viewport.line_widths.for_emphasis(tier);
        let marker_radius_f64 = emphasis_marker_radius_pt(tier, is_compact);
        let marker_radius_pt = pt_non_neg_from_f64("marker.radius", marker_radius_f64)?;

        for s in prepared_series.iter().filter(|s| s.emphasis == tier) {
            for pt in &s.points {
                let _ = check_point_in_bounds(pt.x, pt.y, ctx, limits);
            }

            let stroke = ChartStroke {
                color: s.color,
                width: line_width_pt,
                style: s.line_style,
            };
            let mut stroke_primitives: Vec<ChartPrimitive> = Vec::new();

            match interpolation {
                LineInterpolation::Linear => {
                    let mut chain: Vec<Point> = Vec::new();

                    for pair in s.points.windows(2) {
                        let [prev_pt, pt] = pair else {
                            continue;
                        };
                        let prev_tx = ctx.x_scale.transform(prev_pt.x)?;
                        let prev_ty = ctx.y_scale.transform(prev_pt.y)?;
                        let curr_tx = ctx.x_scale.transform(pt.x)?;
                        let curr_ty = ctx.y_scale.transform(pt.y)?;
                        if let Some(((cx0, cy0), (cx1, cy1))) = clip_segment_2d(
                            (prev_tx, prev_ty),
                            (curr_tx, curr_ty),
                            (tx_min, tx_max),
                            (ty_min, ty_max),
                        ) {
                            let p0 = Point {
                                x: tx_scale.map(cx0)?,
                                y: ty_scale.map(cy0)?,
                            };
                            let p1 = Point {
                                x: tx_scale.map(cx1)?,
                                y: ty_scale.map(cy1)?,
                            };
                            if p0 == p1 {
                                let prev_out = prev_tx < tx_min
                                    || prev_tx > tx_max
                                    || prev_ty < ty_min
                                    || prev_ty > ty_max;
                                let curr_out = curr_tx < tx_min
                                    || curr_tx > tx_max
                                    || curr_ty < ty_min
                                    || curr_ty > ty_max;
                                if prev_out || curr_out {
                                    flush_polyline_chain(
                                        &mut stroke_primitives,
                                        &mut chain,
                                        stroke,
                                    );
                                }
                                continue;
                            }
                            series_obstacles.segments.push(Segment2D {
                                x1: f64::from(p0.x.get()),
                                y1: f64::from(p0.y.get()),
                                x2: f64::from(p1.x.get()),
                                y2: f64::from(p1.y.get()),
                            });
                            if chain.last().copied() == Some(p0) {
                                chain.push(p1);
                            } else {
                                flush_polyline_chain(&mut stroke_primitives, &mut chain, stroke);
                                chain.push(p0);
                                chain.push(p1);
                            }
                        } else {
                            flush_polyline_chain(&mut stroke_primitives, &mut chain, stroke);
                        }
                    }
                    flush_polyline_chain(&mut stroke_primitives, &mut chain, stroke);
                }
                LineInterpolation::Smooth => {
                    let mut run = Vec::with_capacity(s.points.len());
                    for pt in &s.points {
                        run.push((ctx.x_scale.transform(pt.x)?, ctx.y_scale.transform(pt.y)?));
                    }
                    emit_monotone_cubic_run(
                        &run,
                        CurveXAxis::Linear { x_scale: &tx_scale },
                        &ty_scale,
                        plot_aabb,
                        stroke,
                        &mut stroke_primitives,
                        &mut series_obstacles,
                    )?;
                }
            }
            ChartPrimitive::push_tagged(
                &mut ctx.clipped_primitives,
                ChartTag::target(
                    ChartTarget::Series {
                        series_index: s.series_idx,
                    },
                    ChartPart::Stroke,
                    None,
                ),
                stroke_primitives,
            );
        }

        for s in prepared_series.iter().filter(|s| s.emphasis == tier) {
            let Some(shape) = s.marker else {
                continue;
            };
            let target = ChartTarget::Series {
                series_index: s.series_idx,
            };
            let last_pt_idx = s.points.len().saturating_sub(1);
            for (p_idx, pt) in s.points.iter().enumerate() {
                if !should_draw_series_marker(p_idx, 0, last_pt_idx, s.marker_placement) {
                    continue;
                }
                if pt.x < x_min || pt.x > x_max || pt.y < y_min || pt.y > y_max {
                    continue;
                }
                let cx = ctx.x_scale.map(pt.x)?;
                let cy = ctx.y_scale.map(pt.y)?;
                let center = Point { x: cx, y: cy };
                ctx.clipped_primitives.push(ChartPrimitive::tagged_one(
                    ChartTag::target(
                        target.clone(),
                        ChartPart::Marker,
                        Some(ChartGeometryAnchor::Center(center)),
                    ),
                    marker_primitive(
                        shape,
                        center,
                        marker_radius_pt,
                        s.color,
                        Some(marker_halo_stroke),
                    )?,
                ));
                if let Some(aabb) =
                    clamped_sparse_marker_aabb(shape, cx, cy, marker_radius_f64, plot_aabb)
                {
                    series_obstacles.rects.push(aabb);
                }
            }
        }
    }

    Ok(series_obstacles)
}

/// Clips a 2D line segment `(x0, y0) -> (x1, y1)` against `[x_min, x_max] x [y_min, y_max]`
/// using overflow-free dominant-axis 2-stage slab clipping, preserving exact entry/exit slopes
/// and authored segment direction even for `±f64::MAX` opposite-signed endpoints.
pub(crate) fn clip_segment_2d(
    (x0, y0): (f64, f64),
    (x1, y1): (f64, f64),
    (x_min, x_max): (f64, f64),
    (y_min, y_max): (f64, f64),
) -> Option<((f64, f64), (f64, f64))> {
    if (x0 < x_min && x1 < x_min)
        || (x0 > x_max && x1 > x_max)
        || (y0 < y_min && y1 < y_min)
        || (y0 > y_max && y1 > y_max)
    {
        return None;
    }

    let raw_dx = x1 - x0;
    let raw_dy = y1 - y0;
    let (dx, dy) = if raw_dx.is_finite() && raw_dy.is_finite() {
        (raw_dx, raw_dy)
    } else {
        (0.5 * x1 - 0.5 * x0, 0.5 * y1 - 0.5 * y0)
    };

    if dx == 0.0 && dy == 0.0 {
        let cx = normalize_f64_zero(x0.clamp(x_min, x_max));
        let cy = normalize_f64_zero(y0.clamp(y_min, y_max));
        return Some(((cx, cy), (cx, cy)));
    }

    // Stage 1: clip along the dominant axis so `|m| <= 1.0`.
    let x_dominant = dx.abs() >= dy.abs();
    let (a0, b0, a1, b1, da, db, a_min, a_max, b_min, b_max) = if x_dominant {
        (x0, y0, x1, y1, dx, dy, x_min, x_max, y_min, y_max)
    } else {
        (y0, x0, y1, x1, dy, dx, y_min, y_max, x_min, x_max)
    };

    let m = db / da;
    let (s1_a0, s1_b0) = if a0 < a_min {
        (a_min, eval_dominant_secondary(a0, b0, a1, b1, m, a_min))
    } else if a0 > a_max {
        (a_max, eval_dominant_secondary(a0, b0, a1, b1, m, a_max))
    } else {
        (a0, b0)
    };
    let (s1_a1, s1_b1) = if a1 < a_min {
        (a_min, eval_dominant_secondary(a0, b0, a1, b1, m, a_min))
    } else if a1 > a_max {
        (a_max, eval_dominant_secondary(a0, b0, a1, b1, m, a_max))
    } else {
        (a1, b1)
    };

    // Stage 2: clip the Stage-1 segment against the remaining axis slab `[b_min, b_max]`.
    let ((ca0, cb0), (ca1, cb1)) =
        clip_secondary_slab(s1_a0, s1_b0, s1_a1, s1_b1, (a_min, a_max), (b_min, b_max))?;

    let (rx0, ry0, rx1, ry1) = if x_dominant {
        (ca0, cb0, ca1, cb1)
    } else {
        (cb0, ca0, cb1, ca1)
    };
    Some((
        (
            normalize_f64_zero(rx0.clamp(x_min, x_max)),
            normalize_f64_zero(ry0.clamp(y_min, y_max)),
        ),
        (
            normalize_f64_zero(rx1.clamp(x_min, x_max)),
            normalize_f64_zero(ry1.clamp(y_min, y_max)),
        ),
    ))
}

fn anchor_distance_key(a_edge: f64, ra: f64) -> (bool, f64) {
    let diff = a_edge - ra;
    if diff.is_finite() {
        (false, diff.abs())
    } else {
        (true, (0.5 * a_edge - 0.5 * ra).abs())
    }
}

fn cmp_anchor_key(a: (bool, f64), b: (bool, f64)) -> Ordering {
    a.0.cmp(&b.0).then_with(|| a.1.total_cmp(&b.1))
}

fn eval_secondary_via_nearer_t(a0: f64, b0: f64, a1: f64, b1: f64, a_edge: f64) -> f64 {
    let key0 = anchor_distance_key(a_edge, a0);
    let key1 = anchor_distance_key(a_edge, a1);
    let use_zero_as_near = match cmp_anchor_key(key0, key1) {
        Ordering::Less => true,
        Ordering::Greater => false,
        Ordering::Equal => a0.total_cmp(&a1).then_with(|| b0.total_cmp(&b1)) != Ordering::Greater,
    };
    let ((near_a, near_b), (far_a, far_b)) = if use_zero_as_near {
        ((a0, b0), (a1, b1))
    } else {
        ((a1, b1), (a0, b0))
    };

    let raw_num = a_edge - near_a;
    let raw_den = far_a - near_a;
    let (num, den) = if raw_num.is_finite() && raw_den.is_finite() {
        (raw_num, raw_den)
    } else {
        (0.5 * a_edge - 0.5 * near_a, 0.5 * far_a - 0.5 * near_a)
    };
    let t = (num / den).clamp(0.0, 1.0);
    let db = far_b - near_b;
    let candidate = if db.is_finite() {
        t.mul_add(db, near_b)
    } else {
        (1.0 - t) * near_b + t * far_b
    };
    if candidate.is_finite() {
        candidate
    } else {
        0.5 * b0 + 0.5 * b1
    }
}

fn eval_dominant_secondary(a0: f64, b0: f64, a1: f64, b1: f64, m: f64, a_edge: f64) -> f64 {
    let b_lo = b0.min(b1);
    let b_hi = b0.max(b1);
    if b_lo == b_hi {
        return normalize_f64_zero(b0);
    }

    let resolved = if m.abs() < f64::MIN_POSITIVE {
        eval_secondary_via_nearer_t(a0, b0, a1, b1, a_edge)
    } else {
        let a_mid = 0.5 * a0 + 0.5 * a1;
        let b_mid = 0.5 * b0 + 0.5 * b1;
        let anchors = [(a0, b0), (a1, b1), (a_mid, b_mid)];
        let mut best = anchors[0];
        let mut best_key = anchor_distance_key(a_edge, best.0);
        for &cand in &anchors[1..] {
            let key = anchor_distance_key(a_edge, cand.0);
            if cmp_anchor_key(key, best_key) == Ordering::Less {
                best = cand;
                best_key = key;
            }
        }

        let (ra, rb) = best;
        let delta = a_edge - ra;
        let candidate =
            if ra.abs() > a_edge.abs() && (!delta.is_finite() || delta.abs() > a_edge.abs()) {
                let intercept = (-m).mul_add(ra, rb);
                if intercept.is_finite() {
                    m.mul_add(a_edge, intercept)
                } else if delta.is_finite() {
                    m.mul_add(delta, rb)
                } else {
                    f64::NAN
                }
            } else if delta.is_finite() {
                m.mul_add(delta, rb)
            } else {
                f64::NAN
            };

        if candidate.is_finite() {
            candidate
        } else {
            eval_secondary_via_nearer_t(a0, b0, a1, b1, a_edge)
        }
    };

    normalize_f64_zero(resolved.clamp(b_lo, b_hi))
}

fn clip_secondary_slab(
    a0: f64,
    b0: f64,
    a1: f64,
    b1: f64,
    (a_min, a_max): (f64, f64),
    (b_min, b_max): (f64, f64),
) -> Option<((f64, f64), (f64, f64))> {
    if (b0 < b_min && b1 < b_min) || (b0 > b_max && b1 > b_max) {
        return None;
    }

    let raw_db = b1 - b0;
    let raw_lo = b_min - b0;
    let raw_hi = b_max - b0;
    let (db, d_lo, d_hi) = if raw_db.is_finite() && raw_lo.is_finite() && raw_hi.is_finite() {
        (raw_db, raw_lo, raw_hi)
    } else {
        (
            0.5 * b1 - 0.5 * b0,
            0.5 * b_min - 0.5 * b0,
            0.5 * b_max - 0.5 * b0,
        )
    };

    if db == 0.0 {
        let clamped_b = normalize_f64_zero(b0.clamp(b_min, b_max));
        return Some((
            (normalize_f64_zero(a0.clamp(a_min, a_max)), clamped_b),
            (normalize_f64_zero(a1.clamp(a_min, a_max)), clamped_b),
        ));
    }

    let t_lo = d_lo / db;
    let t_hi = d_hi / db;
    let (slab_enter, slab_exit, enter_b, exit_b) = if db > 0.0 {
        (t_lo, t_hi, b_min, b_max)
    } else {
        (t_hi, t_lo, b_max, b_min)
    };

    let t0 = 0.0_f64.max(slab_enter);
    let t1 = 1.0_f64.min(slab_exit);
    if !t0.is_finite() || !t1.is_finite() || t0 > t1 {
        return None;
    }

    let a_lo = a0.min(a1).clamp(a_min, a_max);
    let a_hi = a0.max(a1).clamp(a_min, a_max);
    let da = a1 - a0;

    let ca0 = if t0 == 0.0 {
        a0.clamp(a_min, a_max)
    } else {
        (a0 + t0 * da).clamp(a_lo, a_hi)
    };
    let cb0 = if t0 == 0.0 {
        b0.clamp(b_min, b_max)
    } else {
        enter_b
    };

    let ca1 = if t1 == 1.0 {
        a1.clamp(a_min, a_max)
    } else {
        (a0 + t1 * da).clamp(a_lo, a_hi)
    };
    let cb1 = if t1 == 1.0 {
        b1.clamp(b_min, b_max)
    } else {
        exit_b
    };

    Some((
        (normalize_f64_zero(ca0), normalize_f64_zero(cb0)),
        (normalize_f64_zero(ca1), normalize_f64_zero(cb1)),
    ))
}
