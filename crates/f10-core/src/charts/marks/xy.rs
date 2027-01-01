//! Dual-linear XY overlay marks (`referenceLine`, `band`, `pointMarker`, `callout`) sharing
//! `PlotCanvas<'_>` placement, scoring, gap-breaking, callout routing, and collision detection.

use crate::charts::cartesian::{ChartLegendLoc, LegendEntry, XyPlotContext};
use crate::charts::marks::band::{
    BandStripOrientation, ResolvedBand, emit_resolved_bands_background, render_band_inline_labels,
    splice_band_edge_segments,
};
use crate::charts::marks::callout::{
    CalloutHardObstacles, ResolvedCallout, render_resolved_callouts,
};
use crate::charts::marks::collision::detect_chart_label_collisions;
use crate::charts::marks::common::{CanvasMarkEnv, PlotCanvas, inline_label};
use crate::charts::marks::geom::{Aabb, AxisSpanOrientation, SeriesObstacles};
use crate::charts::marks::point_marker::{ResolvedPointMarker, render_resolved_point_markers};
use crate::charts::marks::reference_line::{
    ResolvedReferenceLine, render_resolved_reference_lines, splice_reference_line_segments,
};
use crate::charts::marks::scoring::compute_series_overlap_score;
use crate::charts::marks::{
    AxisLimitKind, DEFAULT_BAND_OPACITY, DEFAULT_POINT_MARKER_SHAPE, OverlayMarksOutcome,
    PresetLegendDefault, band_legend_entry, point_marker_legend_entry, reference_line_legend_entry,
    resolve_band_color, resolve_callout_color, resolve_legend_with_entries,
    resolve_point_marker_color, resolve_reference_line_color, validate_band_opacity,
    validate_mark_finite_f64, validate_mark_label_and_placement, validate_numeric_band_span,
};
use crate::charts::scales::{NumericScale, validate_multiline_chart_text};
use crate::charts::scene::{ChartClipState, ChartError, ChartMarkerShape, LabeledRect};
use crate::charts::tag::ChartMarkKind;
use crate::charts::theme::ChartTheme;
use crate::geometry::{Pt, normalize_f64_zero};
use crate::spec::{
    CalloutLeaderStyle, CalloutPointer, CalloutStyle, MarkLabelPlacement, NumericScaleKind, Rgba,
    StrokeStyle, XyAxis,
};

/// Bound span covered by a dual-linear XY `band` overlay mark along either `x` or `y`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum XyBandSpan {
    X { start: f64, end: f64 },
    Y { start: f64, end: f64 },
}

/// Bound numeric-axis reference-line overlay mark for dual-linear XY charts.
#[derive(Debug, Clone, PartialEq)]
pub struct XyReferenceLineMark {
    pub axis: XyAxis,
    pub value: f64,
    pub label: Option<String>,
    pub label_placement: Option<MarkLabelPlacement>,
    pub color: Option<Rgba>,
    pub line_style: Option<StrokeStyle>,
}

/// Bound shaded background band overlay mark for dual-linear XY charts.
#[derive(Debug, Clone, PartialEq)]
pub struct XyBandMark {
    pub span: XyBandSpan,
    pub label: Option<String>,
    pub label_placement: Option<MarkLabelPlacement>,
    pub color: Option<Rgba>,
    pub opacity: Option<f32>,
    pub edge_style: Option<StrokeStyle>,
}

/// Bound standalone point marker overlay mark anchored at `(x, y)` on dual-linear XY charts.
#[derive(Debug, Clone, PartialEq)]
pub struct XyPointMarkerMark {
    pub x: f64,
    pub y: f64,
    pub shape: Option<ChartMarkerShape>,
    pub label: Option<String>,
    pub label_placement: Option<MarkLabelPlacement>,
    pub color: Option<Rgba>,
}

/// Bound targeted point callout overlay mark anchored at `(x, y)` on dual-linear XY charts.
#[derive(Debug, Clone, PartialEq)]
pub struct XyCalloutMark {
    pub x: f64,
    pub y: f64,
    pub text: String,
    pub color: Option<Rgba>,
    pub style: CalloutStyle,
    pub leader_style: CalloutLeaderStyle,
    pub pointer: CalloutPointer,
}

/// Bound dual-linear XY chart overlay mark union.
#[derive(Debug, Clone, PartialEq)]
pub enum XyChartMark {
    ReferenceLine(XyReferenceLineMark),
    Band(XyBandMark),
    PointMarker(XyPointMarkerMark),
    Callout(XyCalloutMark),
}

impl XyChartMark {
    pub(crate) const fn kind(&self) -> ChartMarkKind {
        match self {
            Self::ReferenceLine(_) => ChartMarkKind::ReferenceLine,
            Self::Band(_) => ChartMarkKind::Band,
            Self::PointMarker(_) => ChartMarkKind::PointMarker,
            Self::Callout(_) => ChartMarkKind::Callout,
        }
    }

    pub(crate) fn label(&self) -> Option<&str> {
        match self {
            Self::ReferenceLine(m) => m.label.as_deref(),
            Self::Band(m) => m.label.as_deref(),
            Self::PointMarker(m) => m.label.as_deref(),
            Self::Callout(m) => Some(m.text.as_str()),
        }
    }
}

/// Independent X and Y axis limit kinds controlling explicit-limit `ChartClipState::Clipped`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct XyAxisLimitKinds {
    pub(crate) x: AxisLimitKind,
    pub(crate) y: AxisLimitKind,
}

/// Collects legend entries contributed by XY marks (`label_placement == Some(Legend)`) in
/// declaration order, without deduplication and independent of clipping.
pub fn collect_xy_mark_legend_entries(
    marks: &[XyChartMark],
    theme: &ChartTheme,
) -> Vec<LegendEntry> {
    let mut entries = Vec::new();
    for mark in marks {
        match mark {
            XyChartMark::ReferenceLine(rl) => {
                if let Some(entry) = reference_line_legend_entry(
                    rl.label.as_deref(),
                    rl.label_placement,
                    rl.color,
                    rl.line_style,
                    theme,
                ) {
                    entries.push(entry);
                }
            }
            XyChartMark::Band(band) => {
                if let Some(entry) = band_legend_entry(
                    band.label.as_deref(),
                    band.label_placement,
                    band.color,
                    band.opacity,
                    theme,
                ) {
                    entries.push(entry);
                }
            }
            XyChartMark::PointMarker(pm) => {
                if let Some(entry) = point_marker_legend_entry(
                    pm.label.as_deref(),
                    pm.label_placement,
                    pm.color,
                    pm.shape,
                    theme,
                ) {
                    entries.push(entry);
                }
            }
            XyChartMark::Callout(_) => {}
        }
    }
    entries
}

/// Resolves combined `(legend_entries, legend_loc)` for dual-linear XY charts.
pub(crate) fn resolve_xy_chart_legend(
    preset_entries: Vec<LegendEntry>,
    marks: &[XyChartMark],
    requested_loc: Option<ChartLegendLoc>,
    default_policy: PresetLegendDefault,
    theme: &ChartTheme,
) -> (Vec<LegendEntry>, Option<ChartLegendLoc>) {
    let mark_entries = collect_xy_mark_legend_entries(marks, theme);
    resolve_legend_with_entries(preset_entries, mark_entries, requested_loc, default_policy)
}

/// Collects normalized finite `(x_values, y_values)` contributed by XY overlay marks.
pub fn collect_xy_mark_domain_values(
    marks: &[XyChartMark],
) -> Result<(Vec<f64>, Vec<f64>), ChartError> {
    let mut x_vals = Vec::new();
    let mut y_vals = Vec::new();
    for (idx, mark) in marks.iter().enumerate() {
        match mark {
            XyChartMark::ReferenceLine(rl) => {
                let val = validate_mark_finite_f64(idx, "value", rl.value)?;
                match rl.axis {
                    XyAxis::X => x_vals.push(val),
                    XyAxis::Y => y_vals.push(val),
                }
            }
            XyChartMark::Band(band) => match band.span {
                XyBandSpan::X { start, end } => {
                    x_vals.push(validate_mark_finite_f64(idx, "span.start", start)?);
                    x_vals.push(validate_mark_finite_f64(idx, "span.end", end)?);
                }
                XyBandSpan::Y { start, end } => {
                    y_vals.push(validate_mark_finite_f64(idx, "span.start", start)?);
                    y_vals.push(validate_mark_finite_f64(idx, "span.end", end)?);
                }
            },
            XyChartMark::PointMarker(pm) => {
                x_vals.push(validate_mark_finite_f64(idx, "x", pm.x)?);
                y_vals.push(validate_mark_finite_f64(idx, "y", pm.y)?);
            }
            XyChartMark::Callout(co) => {
                x_vals.push(validate_mark_finite_f64(idx, "x", co.x)?);
                y_vals.push(validate_mark_finite_f64(idx, "y", co.y)?);
            }
        }
    }
    Ok((x_vals, y_vals))
}

fn validate_xy_mark_axis_value(
    idx: usize,
    field: &'static str,
    value: f64,
    scale: NumericScaleKind,
) -> Result<f64, ChartError> {
    let val = validate_mark_finite_f64(idx, field, value)?;
    match scale {
        NumericScaleKind::Linear => Ok(val),
        NumericScaleKind::Log10 => {
            if val <= 0.0 {
                return Err(ChartError::InvalidInput {
                    field: "marks",
                    message: format!(
                        "marks[{idx}].{field} must be > 0 for log10 scale (got {val})"
                    ),
                });
            }
            Ok(val)
        }
    }
}

/// Validates programmatic `XyChartMark` entries against the chart's X and Y numeric scales.
pub(crate) fn validate_xy_marks(
    marks: &[XyChartMark],
    x_scale: NumericScaleKind,
    y_scale: NumericScaleKind,
) -> Result<(), ChartError> {
    for (idx, mark) in marks.iter().enumerate() {
        match mark {
            XyChartMark::ReferenceLine(rl) => {
                let axis_scale = match rl.axis {
                    XyAxis::X => x_scale,
                    XyAxis::Y => y_scale,
                };
                validate_xy_mark_axis_value(idx, "value", rl.value, axis_scale)?;
                validate_mark_label_and_placement(idx, rl.label.as_deref(), rl.label_placement)?;
            }
            XyChartMark::Band(band) => {
                match band.span {
                    XyBandSpan::X { start, end } => {
                        validate_xy_mark_axis_value(idx, "span.start", start, x_scale)?;
                        validate_xy_mark_axis_value(idx, "span.end", end, x_scale)?;
                        validate_numeric_band_span(idx, start, end)?;
                    }
                    XyBandSpan::Y { start, end } => {
                        validate_xy_mark_axis_value(idx, "span.start", start, y_scale)?;
                        validate_xy_mark_axis_value(idx, "span.end", end, y_scale)?;
                        validate_numeric_band_span(idx, start, end)?;
                    }
                }
                validate_mark_label_and_placement(
                    idx,
                    band.label.as_deref(),
                    band.label_placement,
                )?;
                validate_band_opacity(idx, band.opacity)?;
            }
            XyChartMark::PointMarker(pm) => {
                validate_xy_mark_axis_value(idx, "x", pm.x, x_scale)?;
                validate_xy_mark_axis_value(idx, "y", pm.y, y_scale)?;
                validate_mark_label_and_placement(idx, pm.label.as_deref(), pm.label_placement)?;
            }
            XyChartMark::Callout(co) => {
                validate_xy_mark_axis_value(idx, "x", co.x, x_scale)?;
                validate_xy_mark_axis_value(idx, "y", co.y, y_scale)?;
                validate_multiline_chart_text("marks", &format!("marks[{idx}].text"), &co.text)?;
            }
        }
    }
    Ok(())
}

fn mark_axis_clip(limit_kind: AxisLimitKind, clip_state: &mut ChartClipState) {
    match limit_kind {
        AxisLimitKind::Explicit => *clip_state = ChartClipState::Clipped,
        AxisLimitKind::Auto => {}
    }
}

fn resolve_xy_anchor(
    x_scale: NumericScale,
    y_scale: NumericScale,
    raw_x: f64,
    raw_y: f64,
    limits: XyAxisLimitKinds,
    clip_state: &mut ChartClipState,
) -> Result<Option<(Pt, Pt)>, ChartError> {
    let (x_min, x_max) = x_scale.domain();
    let (y_min, y_max) = y_scale.domain();
    let x = normalize_f64_zero(raw_x);
    let y = normalize_f64_zero(raw_y);
    let x_out = x < x_min || x > x_max;
    let y_out = y < y_min || y > y_max;
    if x_out {
        mark_axis_clip(limits.x, clip_state);
    }
    if y_out {
        mark_axis_clip(limits.y, clip_state);
    }
    if x_out || y_out {
        return Ok(None);
    }
    Ok(Some((x_scale.map(x)?, y_scale.map(y)?)))
}

fn render_xy_overlay_marks(
    canvas: &mut PlotCanvas<'_>,
    x_scale: NumericScale,
    y_scale: NumericScale,
    marks: &[XyChartMark],
    limits: XyAxisLimitKinds,
    primary_label_boxes: &[LabeledRect],
    series_obstacles: &SeriesObstacles,
) -> Result<OverlayMarksOutcome, ChartError> {
    if marks.is_empty() {
        return Ok(OverlayMarksOutcome::default());
    }

    let plot_aabb = Aabb::from_rect(canvas.plot_box);
    let viewport_aabb = Aabb::from_viewport(canvas.resolved_viewport.viewport);
    let family_refs: Vec<&str> = canvas
        .theme
        .font_families
        .iter()
        .map(String::as_str)
        .collect();
    let env = CanvasMarkEnv {
        plot_aabb,
        viewport_aabb,
        family_refs: &family_refs,
        series_obstacles,
    };

    let mut bands = Vec::new();
    let mut ref_lines = Vec::new();
    let mut point_markers = Vec::new();
    let mut callouts = Vec::new();
    for (mark_index, mark) in marks.iter().enumerate() {
        match mark {
            XyChartMark::ReferenceLine(rl) => ref_lines.push((mark_index, rl)),
            XyChartMark::Band(band) => bands.push((mark_index, band)),
            XyChartMark::PointMarker(pm) => point_markers.push((mark_index, pm)),
            XyChartMark::Callout(co) => callouts.push((mark_index, co)),
        }
    }

    let (mut hard_obstacles, hard_ranges) = canvas.collect_hard_obstacles(
        primary_label_boxes.iter().map(|entry| entry.rect),
        ref_lines.len() + bands.len() + point_markers.len() + callouts.len(),
    );
    let mut outcome = OverlayMarksOutcome::default();

    // 1. Resolve & prepend `band` background fills behind series; record deferred boundary edges.
    let mut resolved_bands = Vec::with_capacity(bands.len());
    for (band_idx, &(mark_index, band)) in bands.iter().enumerate() {
        let (strip_orientation, scale, limit_kind, raw_start, raw_end) = match band.span {
            XyBandSpan::X { start, end } => (
                BandStripOrientation::VerticalStrip,
                x_scale,
                limits.x,
                start,
                end,
            ),
            XyBandSpan::Y { start, end } => (
                BandStripOrientation::HorizontalStrip,
                y_scale,
                limits.y,
                start,
                end,
            ),
        };
        let (d_min, d_max) = scale.domain();
        let s = normalize_f64_zero(raw_start);
        let e = normalize_f64_zero(raw_end);
        if e <= d_min || s >= d_max {
            mark_axis_clip(limit_kind, &mut outcome.clip_state);
            continue;
        }
        if s < d_min || e > d_max {
            mark_axis_clip(limit_kind, &mut outcome.clip_state);
        }
        let vis_start = s.clamp(d_min, d_max);
        let vis_end = e.clamp(d_min, d_max);
        resolved_bands.push(ResolvedBand {
            band_idx,
            mark_index,
            strip_orientation,
            start_pt: scale.map(vis_start)?,
            end_pt: scale.map(vis_end)?,
            emit_start: s >= d_min && s <= d_max,
            emit_end: e >= d_min && e <= d_max,
            base_color: resolve_band_color(band.color, canvas.theme),
            opacity: band.opacity.unwrap_or(DEFAULT_BAND_OPACITY),
            edge_style: band.edge_style,
            inline_label: inline_label(band.label.as_deref(), band.label_placement),
        });
    }
    let (pending_band_labels, pending_band_edges) =
        emit_resolved_bands_background(canvas, &resolved_bands, plot_aabb)?;

    // Capture insert index immediately after `[band_fills..., series_markers...]`.
    let ref_line_insert_idx = canvas.clipped_primitives.len();
    let mut active_obstacles: Option<SeriesObstacles> = None;

    // 2. `referenceLine` 4-slot inline labels + segment obstacles; defer clipped segments.
    let mut resolved_ref_lines = Vec::with_capacity(ref_lines.len());
    for &(mark_index, rl) in &ref_lines {
        let (span_orientation, scale, limit_kind) = match rl.axis {
            XyAxis::X => (AxisSpanOrientation::Vertical, x_scale, limits.x),
            XyAxis::Y => (AxisSpanOrientation::Horizontal, y_scale, limits.y),
        };
        let (d_min, d_max) = scale.domain();
        let val = normalize_f64_zero(rl.value);
        if val < d_min || val > d_max {
            mark_axis_clip(limit_kind, &mut outcome.clip_state);
            continue;
        }
        resolved_ref_lines.push(ResolvedReferenceLine {
            mark_index,
            span_orientation,
            axis_pos_pt: scale.map(val)?,
            color: resolve_reference_line_color(rl.color, canvas.theme),
            line_style: rl.line_style.unwrap_or(StrokeStyle::Dashed),
            inline_label: inline_label(rl.label.as_deref(), rl.label_placement),
        });
    }
    let pending_ref_lines = render_resolved_reference_lines(
        canvas,
        &resolved_ref_lines,
        env,
        &mut active_obstacles,
        &mut hard_obstacles,
        &mut outcome,
    )?;

    // 3. `band` inline labels.
    let band_own_labels = render_band_inline_labels(
        canvas,
        &pending_band_labels,
        bands.len(),
        env,
        active_obstacles.as_ref().unwrap_or(series_obstacles),
        &mut hard_obstacles,
        &mut outcome,
    )?;

    // 4. `pointMarker` clipped shapes + 8-slot inline labels.
    let mut resolved_point_markers = Vec::with_capacity(point_markers.len());
    for &(mark_index, pm) in &point_markers {
        let Some((anchor_x_pt, anchor_y_pt)) = resolve_xy_anchor(
            x_scale,
            y_scale,
            pm.x,
            pm.y,
            limits,
            &mut outcome.clip_state,
        )?
        else {
            continue;
        };
        resolved_point_markers.push(ResolvedPointMarker {
            mark_index,
            anchor_x_pt,
            anchor_y_pt,
            shape: pm.shape.unwrap_or(DEFAULT_POINT_MARKER_SHAPE),
            color: resolve_point_marker_color(pm.color, canvas.theme),
            inline_label: inline_label(pm.label.as_deref(), pm.label_placement),
        });
    }
    let _ = render_resolved_point_markers(
        canvas,
        &resolved_point_markers,
        env,
        &mut active_obstacles,
        &mut hard_obstacles,
        &mut outcome,
    )?;

    // 5. Deferred gap-broken stroke emission (reference lines first at higher index, then band edges).
    splice_reference_line_segments(
        canvas.clipped_primitives,
        ref_line_insert_idx,
        pending_ref_lines,
        plot_aabb,
        primary_label_boxes.iter().map(|entry| &entry.rect),
        &outcome.mark_label_boxes,
    )?;
    splice_band_edge_segments(
        canvas.clipped_primitives,
        &pending_band_edges,
        &band_own_labels,
        plot_aabb,
        primary_label_boxes.iter().map(|entry| &entry.rect),
        &outcome.mark_label_boxes,
    )?;

    // 6. `callout` unclipped leader -> dot -> card -> text.
    let mut resolved_callouts = Vec::with_capacity(callouts.len());
    for &(mark_index, co) in &callouts {
        let Some((anchor_x_pt, anchor_y_pt)) = resolve_xy_anchor(
            x_scale,
            y_scale,
            co.x,
            co.y,
            limits,
            &mut outcome.clip_state,
        )?
        else {
            continue;
        };
        resolved_callouts.push(ResolvedCallout {
            mark_index,
            anchor_x_pt,
            anchor_y_pt,
            text: &co.text,
            accent: resolve_callout_color(co.color, canvas.theme),
            style: co.style,
            leader_style: co.leader_style,
            pointer: co.pointer,
        });
    }
    render_resolved_callouts(
        canvas,
        &resolved_callouts,
        env,
        active_obstacles.as_ref().unwrap_or(series_obstacles),
        CalloutHardObstacles {
            obstacles: &mut hard_obstacles,
            ranges: hard_ranges,
        },
        &mut outcome,
    )?;

    Ok(outcome)
}

/// Renders XY overlay marks, propagates per-axis explicit-limit clipping, and runs unified
/// `CHART_LABEL_COLLISION` diagnostics onto `ctx`.
pub(crate) fn finalize_xy_overlay_marks_and_collisions(
    ctx: &mut XyPlotContext<'_>,
    marks: &[XyChartMark],
    limits: XyAxisLimitKinds,
    collision_prefix: &str,
    primary_label_boxes: &[LabeledRect],
    series_obstacles: &SeriesObstacles,
) -> Result<(), ChartError> {
    let x_scale = *ctx.x_scale;
    let y_scale = *ctx.y_scale;
    ctx.corner_legend_overlaps_series = ctx.legend_card_box.is_some_and(|card| {
        compute_series_overlap_score(Aabb::from_rect(card), series_obstacles) > 0.0
    });
    let mut canvas = PlotCanvas::from_xy(ctx);
    let marks_outcome = render_xy_overlay_marks(
        &mut canvas,
        x_scale,
        y_scale,
        marks,
        limits,
        primary_label_boxes,
        series_obstacles,
    )?;
    match marks_outcome.clip_state {
        ChartClipState::Clipped => *canvas.clip_state = ChartClipState::Clipped,
        ChartClipState::Unclipped => {}
    }
    if let Some(collision_diag) = detect_chart_label_collisions(
        &canvas,
        collision_prefix,
        primary_label_boxes
            .iter()
            .map(|entry| (entry.rect, entry.text.as_str())),
        None,
        &marks_outcome,
    ) {
        canvas.diagnostics.push(collision_diag);
    }
    Ok(())
}
