//! `lineOverlay` mark styling, secondary-axis extraction, clipped polyline/marker emission,
//! and optional 8-slot scored value labels.

use std::f64::consts::FRAC_1_SQRT_2;

use crate::charts::cartesian::{CartesianPlotContext, ChartOrientation, SecondaryValueAxisSpec};
use crate::charts::marks::common::{
    InlineLabelColor, InlineLabelRequest, MarkRenderEnv, mark_label_gap_pt,
    place_scored_inline_label,
};
use crate::charts::marks::geom::{Aabb, SeriesObstacles, segment_interior_overlap_length};
use crate::charts::marks::scoring::{emit_label_backdrop, expand_label_backdrop};
use crate::charts::marks::{
    AxisLimitKind, ChartMark, LineOverlayAxis, LineOverlayMark, OverlayMarksOutcome,
    validate_mark_finite_f64,
};
use crate::charts::multi_scenario_lines::category_center;
use crate::charts::multi_scenario_lines::series::{
    MARKER_HALO_STROKE_PT, SparseLineSeriesView, emit_sparse_markers, emit_sparse_polyline,
    line_marker_radius_pt, line_stroke_width_pt, marker_obstacle_extent,
};
use crate::charts::scales::normalize_f64_zero;
use crate::charts::scene::{
    ChartClipState, ChartError, ChartMarkerShape, ChartPrimitive, ChartStroke, ChartTextAnchor,
    ChartTextBaseline, point_from_f64, pt_non_neg_from_f64,
};
use crate::charts::theme::{ChartTheme, resolve_legible_label_color};
use crate::format::format_number;
use crate::geometry::{Point, Rect};
use crate::spec::{Rgba, StrokeStyle, ValueDomainMode};

/// Resolved stroke and marker styling shared across secondary-axis tinting, legend entries,
/// and `lineOverlay` primitive emission.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct ResolvedLineOverlayStyle {
    pub(super) color: Rgba,
    pub(super) line_style: StrokeStyle,
    pub(super) marker: Option<ChartMarkerShape>,
}

/// Resolves the overlay color, defaulting to `theme.reference_line_color`.
pub(super) fn resolve_line_overlay_color(color: Option<Rgba>, theme: &ChartTheme) -> Rgba {
    color.unwrap_or(theme.reference_line_color)
}

/// Resolves `(color, line_style, marker)` for a `lineOverlay` mark at 0-based `overlay_idx`.
pub(super) fn resolve_line_overlay_style(
    mark: &LineOverlayMark,
    overlay_idx: usize,
    theme: &ChartTheme,
) -> ResolvedLineOverlayStyle {
    ResolvedLineOverlayStyle {
        color: resolve_line_overlay_color(mark.color, theme),
        line_style: mark.line_style.unwrap_or(StrokeStyle::Solid),
        marker: mark.marker.resolve(overlay_idx),
    }
}

/// Returns `true` when `marks` contains at least one `secondary` `lineOverlay` mark.
pub(crate) fn has_secondary_line_overlay(marks: &[ChartMark]) -> bool {
    marks.iter().any(|mark| match mark {
        ChartMark::LineOverlay(lo) => match lo.axis {
            LineOverlayAxis::Primary => false,
            LineOverlayAxis::Secondary { .. } => true,
        },
        ChartMark::ReferenceLine(_)
        | ChartMark::Band(_)
        | ChartMark::PointMarker(_)
        | ChartMark::Callout(_)
        | ChartMark::GrowthArrow(_) => false,
    })
}

/// Extracts the single optional `SecondaryValueAxisSpec` from `marks` for vertical Cartesian frames.
///
/// Rejects multiple secondary overlays, non-finite values, or all-null secondary `values`.
pub fn extract_secondary_axis_spec(
    marks: &[ChartMark],
    theme: &ChartTheme,
) -> Result<Option<SecondaryValueAxisSpec>, ChartError> {
    let mut extracted: Option<SecondaryValueAxisSpec> = None;
    for (idx, mark) in marks.iter().enumerate() {
        let lo = match mark {
            ChartMark::LineOverlay(lo) => lo,
            ChartMark::ReferenceLine(_)
            | ChartMark::Band(_)
            | ChartMark::PointMarker(_)
            | ChartMark::Callout(_)
            | ChartMark::GrowthArrow(_) => continue,
        };
        let (axis_label, value_fmt, y_lim, domain_mode) = match &lo.axis {
            LineOverlayAxis::Primary => continue,
            LineOverlayAxis::Secondary {
                axis_label,
                value_fmt,
                y_lim,
                domain_mode,
            } => (axis_label, value_fmt, *y_lim, *domain_mode),
        };
        if extracted.is_some() {
            return Err(ChartError::InvalidInput {
                field: "marks",
                message: format!(
                    "marks[{idx}].axis at most one secondary lineOverlay is allowed per chart"
                ),
            });
        }
        let mut domain_values = Vec::new();
        for (v_idx, opt_val) in lo.values.iter().enumerate() {
            if let Some(raw) = opt_val {
                domain_values.push(validate_mark_finite_f64(
                    idx,
                    &format!("values[{v_idx}]"),
                    *raw,
                )?);
            }
        }
        if domain_values.is_empty() {
            return Err(ChartError::InvalidInput {
                field: "marks",
                message: format!("marks[{idx}].values must contain at least one non-null value"),
            });
        }
        let explicit_lim = match y_lim {
            Some((lo_lim, hi_lim)) => Some((
                validate_mark_finite_f64(idx, "axis.y_lim.min", lo_lim)?,
                validate_mark_finite_f64(idx, "axis.y_lim.max", hi_lim)?,
            )),
            None => None,
        };
        extracted = Some(SecondaryValueAxisSpec {
            domain_values,
            domain_mode: domain_mode.unwrap_or(ValueDomainMode::AutoFit),
            explicit_lim,
            axis_label: axis_label.clone(),
            value_fmt: value_fmt.clone(),
            color: resolve_line_overlay_color(lo.color, theme),
        });
    }
    Ok(extracted)
}

fn line_overlay_label_candidates(
    ax: f64,
    ay: f64,
    offset: f64,
) -> Result<[(Point, ChartTextAnchor, ChartTextBaseline); 8], ChartError> {
    let diag = offset * FRAC_1_SQRT_2;
    let raw = [
        // N
        (
            ax,
            ay - offset,
            ChartTextAnchor::Middle,
            ChartTextBaseline::Alphabetic,
        ),
        // S
        (
            ax,
            ay + offset,
            ChartTextAnchor::Middle,
            ChartTextBaseline::Hanging,
        ),
        // NE
        (
            ax + diag,
            ay - diag,
            ChartTextAnchor::Start,
            ChartTextBaseline::Alphabetic,
        ),
        // NW
        (
            ax - diag,
            ay - diag,
            ChartTextAnchor::End,
            ChartTextBaseline::Alphabetic,
        ),
        // SE
        (
            ax + diag,
            ay + diag,
            ChartTextAnchor::Start,
            ChartTextBaseline::Hanging,
        ),
        // SW
        (
            ax - diag,
            ay + diag,
            ChartTextAnchor::End,
            ChartTextBaseline::Hanging,
        ),
        // E
        (
            ax + offset,
            ay,
            ChartTextAnchor::Start,
            ChartTextBaseline::CapCenter,
        ),
        // W
        (
            ax - offset,
            ay,
            ChartTextAnchor::End,
            ChartTextBaseline::CapCenter,
        ),
    ];

    Ok([
        (
            point_from_f64("line_overlay_label", raw[0].0, raw[0].1)?,
            raw[0].2,
            raw[0].3,
        ),
        (
            point_from_f64("line_overlay_label", raw[1].0, raw[1].1)?,
            raw[1].2,
            raw[1].3,
        ),
        (
            point_from_f64("line_overlay_label", raw[2].0, raw[2].1)?,
            raw[2].2,
            raw[2].3,
        ),
        (
            point_from_f64("line_overlay_label", raw[3].0, raw[3].1)?,
            raw[3].2,
            raw[3].3,
        ),
        (
            point_from_f64("line_overlay_label", raw[4].0, raw[4].1)?,
            raw[4].2,
            raw[4].3,
        ),
        (
            point_from_f64("line_overlay_label", raw[5].0, raw[5].1)?,
            raw[5].2,
            raw[5].3,
        ),
        (
            point_from_f64("line_overlay_label", raw[6].0, raw[6].1)?,
            raw[6].2,
            raw[6].3,
        ),
        (
            point_from_f64("line_overlay_label", raw[7].0, raw[7].1)?,
            raw[7].2,
            raw[7].3,
        ),
    ])
}

/// Anchor-to-label offset (`marker_or_stroke_offset + mark_label_gap_pt`) shared by
/// `lineOverlay` `showValues` label placement and `growthArrow` deficit pad reservation.
pub(super) fn line_overlay_label_offset_pt(
    marker: Option<ChartMarkerShape>,
    is_compact: bool,
) -> f64 {
    let label_gap = mark_label_gap_pt(is_compact);
    match marker {
        Some(shape) => marker_obstacle_extent(shape, line_marker_radius_pt(is_compact)) + label_gap,
        None => 0.5 * line_stroke_width_pt(is_compact) + label_gap,
    }
}

/// Checks preset primary labels strictly against `lineOverlay` polylines and optical markers:
/// counts marker overlaps without backing, and prepends `calloutFill` backdrops (with contrast
/// re-gating and `hard_obstacles` upgrade, without double-expanding already-backed early-ending
/// `multiScenarioLines` labels) for segment-only intersections.
fn protect_primary_labels_over_overlays(
    ctx: &mut CartesianPlotContext<'_>,
    primary_label_boxes: &[Rect],
    primary_obs_start: usize,
    overlay_obstacles: &SeriesObstacles,
    hard_obstacles: &mut [Aabb],
    outcome: &mut OverlayMarksOutcome,
) -> Result<(), ChartError> {
    if primary_label_boxes.is_empty()
        || (overlay_obstacles.segments.is_empty() && overlay_obstacles.rects.is_empty())
    {
        return Ok(());
    }

    let is_compact = ctx.resolved_viewport.is_compact;
    let initial_unclipped_len = ctx.unclipped_primitives.len();
    let primary_text_indices: Vec<usize> = ctx.unclipped_primitives[..initial_unclipped_len]
        .iter()
        .enumerate()
        .filter_map(|(idx, prim)| matches!(prim, ChartPrimitive::Text(_)).then_some(idx))
        .collect();

    let mut queued_backdrops: Vec<ChartPrimitive> = Vec::new();
    for (i, &raw_rect) in primary_label_boxes.iter().enumerate() {
        let cand = Aabb::from_rect(raw_rect);
        let hits_marker = overlay_obstacles.rects.iter().any(|&m| cand.overlaps(m));
        if hits_marker {
            outcome.primary_overlay_marker_overlap_count += 1;
            continue;
        }
        let hits_segment = overlay_obstacles
            .segments
            .iter()
            .any(|&seg| segment_interior_overlap_length(seg, cand) > 0.0);
        if !hits_segment {
            continue;
        }

        let text_prim_idx = primary_text_indices.get(i).copied();
        let already_backed = text_prim_idx.is_some_and(|t_idx| {
            t_idx > 0
                && matches!(
                    ctx.unclipped_primitives.get(t_idx - 1),
                    Some(ChartPrimitive::Rect {
                        rect,
                        fill: Some(_),
                        stroke: None,
                        ..
                    }) if *rect == raw_rect
                )
        });
        if !already_backed {
            let expanded = expand_label_backdrop(cand, is_compact);
            let pill_rect = expanded.to_rect("primary_label.backdrop")?;
            emit_label_backdrop(&mut queued_backdrops, pill_rect, ctx.theme.callout_fill)?;
            if let Some(obs_slot) = hard_obstacles.get_mut(primary_obs_start + i) {
                *obs_slot = Aabb::from_rect(pill_rect);
            }
        }
        if let Some(t_idx) = text_prim_idx
            && let Some(ChartPrimitive::Text(text)) = ctx.unclipped_primitives.get_mut(t_idx)
        {
            text.color = resolve_legible_label_color(
                text.color,
                ctx.theme.callout_fill,
                ctx.theme.label_color,
            );
        }
    }

    if !queued_backdrops.is_empty() {
        ctx.unclipped_primitives.splice(0..0, queued_backdrops);
    }
    Ok(())
}

/// Step 3 of overlay z-order: emit all clipped `lineOverlay` polylines (declaration order), then
/// all clipped haloed markers (declaration order), protect preset primary labels against
/// `lineOverlay`-only geometry, augment `active_obstacles`, and return the index in
/// `ctx.clipped_primitives` right after `lineOverlay` markers before emitting optional unclipped
/// `showValues` labels (`[N, S, NE, NW, SE, SW, E, W]`, `tnum: true`, surface-aware contrast-gated
/// tinting).
pub(super) fn render_line_overlays(
    ctx: &mut CartesianPlotContext<'_>,
    line_overlays: &[&LineOverlayMark],
    primary_limit_kind: AxisLimitKind,
    env: &MarkRenderEnv<'_>,
    active_obstacles: &mut Option<SeriesObstacles>,
    hard_obstacles: &mut Vec<Aabb>,
    outcome: &mut OverlayMarksOutcome,
) -> Result<usize, ChartError> {
    if line_overlays.is_empty() {
        return Ok(ctx.clipped_primitives.len());
    }
    match ctx.orientation {
        ChartOrientation::Vertical => {}
        ChartOrientation::Horizontal => {
            return Err(ChartError::InvalidInput {
                field: "marks",
                message: "lineOverlay marks are only supported on vertical charts".to_owned(),
            });
        }
    }

    let is_compact = ctx.resolved_viewport.is_compact;
    let line_stroke_w = line_stroke_width_pt(is_compact);
    let line_width_pt = pt_non_neg_from_f64("line.width", line_stroke_w)?;
    let marker_radius_f64 = line_marker_radius_pt(is_compact);
    let marker_radius_pt = pt_non_neg_from_f64("marker.radius", marker_radius_f64)?;
    let marker_halo_stroke = ChartStroke {
        color: ctx.theme.marker_halo_color,
        width: pt_non_neg_from_f64("marker.halo_width", MARKER_HALO_STROKE_PT)?,
        style: StrokeStyle::Solid,
    };

    let primary_scale = ctx.value_scale;
    let secondary_scale = ctx.secondary_value_scale;
    let primary_value_fmt = ctx.value_fmt;

    let mut prepared = Vec::with_capacity(line_overlays.len());
    for (overlay_idx, &lo) in line_overlays.iter().enumerate() {
        let style = resolve_line_overlay_style(lo, overlay_idx, ctx.theme);
        let (scale, axis_limit_kind, value_fmt) = match &lo.axis {
            LineOverlayAxis::Primary => (primary_scale, primary_limit_kind, primary_value_fmt),
            LineOverlayAxis::Secondary {
                value_fmt, y_lim, ..
            } => {
                let sec_scale = secondary_scale.ok_or_else(|| ChartError::InvalidInput {
                    field: "secondary_value_scale",
                    message:
                        "secondary lineOverlay requires secondary_value_scale on CartesianPlotContext"
                            .to_owned(),
                })?;
                (
                    sec_scale,
                    AxisLimitKind::from_explicit(*y_lim),
                    value_fmt.as_ref(),
                )
            }
        };
        prepared.push((lo, style, scale, axis_limit_kind, value_fmt));
    }

    let mut overlay_obstacles = SeriesObstacles::default();

    // 3a. All clipped polylines in declaration order.
    for &(lo, style, scale, axis_limit_kind, _) in &prepared {
        let view = SparseLineSeriesView {
            values: &lo.values,
            color: style.color,
            line_style: style.line_style,
            marker: style.marker,
        };
        match emit_sparse_polyline(
            ctx,
            view,
            scale,
            axis_limit_kind,
            line_width_pt,
            &mut overlay_obstacles,
        )? {
            ChartClipState::Clipped => match lo.axis {
                LineOverlayAxis::Primary => outcome.clip_state = ChartClipState::Clipped,
                LineOverlayAxis::Secondary { .. } => {
                    outcome.secondary_clip_state = ChartClipState::Clipped;
                }
            },
            ChartClipState::Unclipped => {}
        }
    }

    // 3b. All clipped haloed markers in declaration order.
    for &(lo, style, scale, _, _) in &prepared {
        let view = SparseLineSeriesView {
            values: &lo.values,
            color: style.color,
            line_style: style.line_style,
            marker: style.marker,
        };
        emit_sparse_markers(
            ctx,
            view,
            scale,
            marker_radius_f64,
            marker_radius_pt,
            marker_halo_stroke,
            &mut overlay_obstacles,
        )?;
    }

    // Capture deferred `referenceLine` splice index strictly after `lineOverlay` markers.
    let ref_line_insert_idx = ctx.clipped_primitives.len();

    protect_primary_labels_over_overlays(
        ctx,
        env.primary_label_boxes,
        env.primary_obs_start,
        &overlay_obstacles,
        hard_obstacles,
        outcome,
    )?;

    if !overlay_obstacles.segments.is_empty() || !overlay_obstacles.rects.is_empty() {
        let merged = active_obstacles.get_or_insert_with(|| env.series_obstacles.clone());
        merged.segments.extend(overlay_obstacles.segments);
        merged.rects.extend(overlay_obstacles.rects);
    }

    // 3c. Optional unclipped `showValues` labels in declaration & category order.
    let obstacles = active_obstacles.as_ref().unwrap_or(env.series_obstacles);
    for &(lo, style, scale, _, value_fmt) in &prepared {
        if !lo.show_values {
            continue;
        }
        let (d_min, d_max) = scale.domain();
        let offset = line_overlay_label_offset_pt(style.marker, is_compact);
        for (cat_idx, opt_val) in lo.values.iter().enumerate() {
            let Some(raw_val) = opt_val else {
                continue;
            };
            let val = normalize_f64_zero(*raw_val);
            if val < d_min || val > d_max {
                continue;
            }
            let formatted = format_number(val, value_fmt)?;
            let ax = f64::from(category_center(ctx, cat_idx)?.get());
            let ay = f64::from(scale.map(val)?.get());
            place_scored_inline_label(
                ctx,
                env,
                InlineLabelRequest {
                    text: &formatted,
                    color: InlineLabelColor::SurfaceContrastGated(style.color),
                    tnum: true,
                    backdrop_field: "line_overlay_label.backdrop",
                    series_obstacles: obstacles,
                },
                hard_obstacles,
                outcome,
                |_| line_overlay_label_candidates(ax, ay, offset),
            )?;
        }
    }

    Ok(ref_line_insert_idx)
}
