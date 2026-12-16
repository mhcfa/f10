//! `lineOverlay` mark styling, secondary-axis extraction, clipped polyline/marker emission,
//! and optional 8-slot scored value labels.

use std::f64::consts::FRAC_1_SQRT_2;

use crate::charts::bars::VerticalLabelPlacement;
use crate::charts::cartesian::{CartesianPlotContext, ChartOrientation, SecondaryValueAxisSpec};
use crate::charts::marks::bar_label::{
    BarLabelHost, BarLabelPlacement, PrimaryLabelPlacementState, PrimaryLabelTable, RelocatedLabel,
    RelocationCandidate, RelocationEnv, try_relocate_bar_label_crown,
    validate_relocation_candidate,
};
use crate::charts::marks::common::{
    InlineLabelColor, InlineLabelRequest, MarkRenderEnv, PlotCanvas, mark_label_gap_pt,
    place_scored_inline_label,
};
use crate::charts::marks::geom::{
    Aabb, Segment2D, SeriesObstacles, segment_interior_overlap_length,
};
use crate::charts::marks::scoring::expand_label_backdrop;
use crate::charts::marks::{
    AxisLimitKind, ChartMark, LineOverlayAxis, LineOverlayMark, OverlayMarksOutcome,
    validate_mark_finite_f64,
};
use crate::charts::multi_scenario_lines::category_center;
use crate::charts::multi_scenario_lines::series::{
    MARKER_HALO_STROKE_PT, SparseLineSeriesView, clamped_sparse_marker_aabb, emit_sparse_markers,
    emit_sparse_polyline, line_marker_radius_pt, line_stroke_width_pt, marker_obstacle_extent,
};
use crate::charts::scales::{LinearScale, normalize_f64_zero};
use crate::charts::scene::{
    ChartClipState, ChartError, ChartMarkerShape, ChartPrimitive, ChartStroke, ChartTextAnchor,
    ChartTextBaseline, chart_text_aabb, point_from_f64, pt_from_f64, pt_non_neg_from_f64,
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

/// Resolves the value scale for a `lineOverlay` mark (`Primary` vs. `Secondary`).
fn resolve_line_overlay_scale<'a>(
    lo: &LineOverlayMark,
    primary_scale: &'a LinearScale,
    secondary_scale: Option<&'a LinearScale>,
) -> Result<&'a LinearScale, ChartError> {
    match &lo.axis {
        LineOverlayAxis::Primary => Ok(primary_scale),
        LineOverlayAxis::Secondary { .. } => {
            secondary_scale.ok_or_else(|| ChartError::InvalidInput {
                field: "secondary_value_scale",
                message:
                    "secondary lineOverlay requires secondary_value_scale on CartesianPlotContext"
                        .to_owned(),
            })
        }
    }
}

/// Appends `plot_aabb`-clamped optical `lineOverlay` marker AABBs without mutating clip state.
pub(super) fn collect_line_overlay_fixed_marker_obstacles(
    ctx: &CartesianPlotContext<'_>,
    lo: &LineOverlayMark,
    overlay_idx: usize,
    marker_radius_f64: f64,
    plot_aabb: Aabb,
    out: &mut Vec<Aabb>,
) -> Result<(), ChartError> {
    match ctx.orientation {
        ChartOrientation::Vertical => {}
        ChartOrientation::Horizontal => {
            return Err(ChartError::InvalidInput {
                field: "marks",
                message: "lineOverlay marks are only supported on vertical charts".to_owned(),
            });
        }
    }
    let style = resolve_line_overlay_style(lo, overlay_idx, ctx.theme);
    let Some(shape) = style.marker else {
        return Ok(());
    };
    let scale = resolve_line_overlay_scale(lo, ctx.value_scale, ctx.secondary_value_scale)?;
    let (d_min, d_max) = scale.domain();
    for (idx, opt_val) in lo.values.iter().enumerate() {
        let Some(raw_val) = opt_val else {
            continue;
        };
        let val = normalize_f64_zero(*raw_val);
        if val < d_min || val > d_max {
            continue;
        }
        let cx = category_center(ctx, idx)?;
        let cy = scale.map(val)?;
        if let Some(aabb) = clamped_sparse_marker_aabb(shape, cx, cy, marker_radius_f64, plot_aabb)
        {
            out.push(aabb);
        }
    }
    Ok(())
}

/// Returns `true` when `marks` contains at least one `secondary` `lineOverlay` mark.
pub(crate) fn has_secondary_line_overlay(marks: &[ChartMark]) -> bool {
    marks.iter().any(|mark| match mark {
        ChartMark::LineOverlay(lo) => match lo.axis {
            LineOverlayAxis::Primary => false,
            LineOverlayAxis::Secondary { .. } => true,
        },
        ChartMark::ReferenceLine(_)
        | ChartMark::CategoryLine(_)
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
            | ChartMark::CategoryLine(_)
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

/// Geometry and splice index returned by `render_line_overlays` for downstream marks.
pub(super) struct LineOverlayRenderOutput {
    pub(super) ref_line_insert_idx: usize,
    pub(super) marker_aabbs: Vec<Aabb>,
    pub(super) segments: Vec<Segment2D>,
}

fn try_relocate_vertical_bar_label(
    host: BarLabelHost,
    raw_rect: Rect,
    self_obs_idx: usize,
    env: RelocationEnv<'_>,
) -> Result<Option<(RelocatedLabel, PrimaryLabelPlacementState)>, ChartError> {
    // Candidate A: inside bar crown (when the host bar/outermost segment drew).
    if let Some(relocated) = try_relocate_bar_label_crown(host, self_obs_idx, env)? {
        return Ok(Some((
            relocated,
            PrimaryLabelPlacementState::RelocatedCrown,
        )));
    }

    let (placement, x) = match host.placement {
        BarLabelPlacement::Vertical { placement, x } => (placement, x),
        BarLabelPlacement::Horizontal { .. } => return Ok(None),
    };

    // Candidate B: iterative outward shift past all colliding marker(s).
    let is_compact = env.resolved_vp.is_compact;
    let cap_h = f64::from(host.metrics.cap_height.get());
    let asc = f64::from(host.metrics.ascent.get()).max(cap_h);
    let desc = f64::from(host.metrics.descent.get());
    let shift_gap = mark_label_gap_pt(is_compact);
    let mut cur_rect = raw_rect;
    let mut cur_aabb = Aabb::from_rect(cur_rect);
    let mut cur_placement: Option<(Point, ChartTextBaseline)> = None;
    for _ in 0..env.marker_obstacles.len() {
        let mut min_top = f64::INFINITY;
        let mut max_bottom = f64::NEG_INFINITY;
        let mut hit_any = false;
        for &m in env.marker_obstacles {
            if cur_aabb.overlaps(m) {
                hit_any = true;
                min_top = min_top.min(m.top);
                max_bottom = max_bottom.max(m.bottom);
            }
        }
        if !hit_any {
            break;
        }
        let (y_f64, baseline) = match placement {
            VerticalLabelPlacement::Above => {
                (min_top - shift_gap - desc, ChartTextBaseline::Alphabetic)
            }
            VerticalLabelPlacement::Below => (
                max_bottom + shift_gap + (asc - cap_h),
                ChartTextBaseline::Hanging,
            ),
        };
        let pos = Point {
            x,
            y: pt_from_f64("value_label.y", y_f64)?,
        };
        cur_rect = chart_text_aabb(pos, ChartTextAnchor::Middle, baseline, host.metrics)?;
        cur_aabb = Aabb::from_rect(cur_rect);
        cur_placement = Some((pos, baseline));
    }
    if let Some((pos, baseline)) = cur_placement {
        return Ok(validate_relocation_candidate(
            RelocationCandidate {
                position: pos,
                anchor: ChartTextAnchor::Middle,
                baseline,
                base_color: host.color,
                host_color: host.color,
                cand_rect: cur_rect,
            },
            self_obs_idx,
            host.own_rects,
            env,
        )?
        .map(|relocated| (relocated, PrimaryLabelPlacementState::RelocatedOutward)));
    }

    Ok(None)
}

/// Checks preset primary labels strictly against `lineOverlay` polylines and optical markers:
/// relocates vertical bar labels off overlapping markers (inside bar crown, else outward shift),
/// counts unresolvable marker overlaps without backing, and records deferred `calloutFill`
/// backdrops (with contrast re-gating and `hard_obstacles` upgrade, without double-expanding
/// already-backed early-ending `multiScenarioLines` labels) for segment-only intersections.
fn protect_primary_labels_over_overlays(
    ctx: &mut CartesianPlotContext<'_>,
    env: &MarkRenderEnv<'_>,
    primary_labels: &mut PrimaryLabelTable<'_>,
    overlay_obstacles: &SeriesObstacles,
    hard_obstacles: &mut [Aabb],
    outcome: &mut OverlayMarksOutcome,
) -> Result<(), ChartError> {
    if primary_labels.boxes.is_empty()
        || (overlay_obstacles.segments.is_empty() && overlay_obstacles.rects.is_empty())
    {
        return Ok(());
    }

    let is_compact = ctx.resolved_viewport.is_compact;
    let hits_marker: Vec<bool> = primary_labels
        .boxes
        .iter()
        .map(|&raw_rect| {
            let cand = Aabb::from_rect(raw_rect);
            overlay_obstacles.rects.iter().any(|&m| cand.overlaps(m))
        })
        .collect();

    // Pass 1: expand non-marker segment-only backdrops first so `hard_obstacles` is finalized
    // before marker-hit relocation checks candidates against later (`j > i`) labels.
    for i in 0..primary_labels.boxes.len() {
        if hits_marker.get(i).copied().unwrap_or(false) {
            continue;
        }
        let Some(&raw_rect) = primary_labels.boxes.get(i) else {
            continue;
        };
        let cand = Aabb::from_rect(raw_rect);
        let hits_segment = overlay_obstacles
            .segments
            .iter()
            .any(|&seg| segment_interior_overlap_length(seg, cand) > 0.0);
        if !hits_segment {
            continue;
        }

        let text_prim_idx = primary_labels.slots.get(i).and_then(|s| s.text_prim_idx);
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
            let mut expanded = expand_label_backdrop(cand, is_compact);
            if let Some(slot) = primary_labels.slots.get(i)
                && slot.host.is_none()
                && slot.own_rects.start < slot.own_rects.end
                && let Some(host_rects) = env
                    .series_obstacles
                    .rects
                    .get(slot.own_rects.start..slot.own_rects.end)
                && let Some((min_l, max_r)) =
                    host_rects.iter().fold(None, |acc: Option<(f64, f64)>, r| {
                        Some(match acc {
                            None => (r.left, r.right),
                            Some((l, rr)) => (l.min(r.left), rr.max(r.right)),
                        })
                    })
            {
                expanded.left = expanded.left.max(min_l).min(cand.left);
                expanded.right = expanded.right.min(max_r).max(cand.right);
            }
            let pill_rect = expanded.to_rect("primary_label.backdrop")?;
            primary_labels.set_segment_backdrop(i, pill_rect, hard_obstacles);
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

    // Pass 2: relocate marker-hit vertical bar labels in declaration order, keeping raw text
    // bounds in `primary_labels.boxes[i]` (symmetric with Pass 1) and expanded bounds in
    // `hard_obstacles[primary_labels.obs_idx(i)]`.
    for i in 0..primary_labels.boxes.len() {
        if !hits_marker.get(i).copied().unwrap_or(false) {
            continue;
        }
        let Some(&raw_rect) = primary_labels.boxes.get(i) else {
            continue;
        };
        let reloc_env = RelocationEnv {
            resolved_vp: ctx.resolved_viewport,
            theme: ctx.theme,
            viewport_aabb: env.viewport_aabb,
            marker_obstacles: &overlay_obstacles.rects,
            line_overlay_segments: &overlay_obstacles.segments,
            hard_obstacles,
            series_bar_rects: &env.series_obstacles.rects,
        };
        let relocated = match primary_labels
            .slots
            .get(i)
            .and_then(|slot| slot.host.zip(slot.text_prim_idx))
        {
            Some((host, _)) => try_relocate_vertical_bar_label(
                host,
                raw_rect,
                primary_labels.obs_idx(i),
                reloc_env,
            )?,
            None => None,
        };
        if let Some((relocated, state)) = relocated {
            primary_labels.apply_relocation(
                i,
                relocated,
                state,
                &mut ctx.unclipped_primitives,
                hard_obstacles,
            );
        } else {
            outcome.primary_overlay_marker_overlap_count += 1;
        }
    }

    Ok(())
}

/// Step 3 of overlay z-order: emit all clipped `lineOverlay` polylines (declaration order), then
/// all clipped haloed markers (declaration order), protect preset primary labels against
/// `lineOverlay`-only geometry, augment `active_obstacles`, and return the splice index right
/// after `lineOverlay` markers alongside overlay marker AABBs and polyline segments before
/// emitting optional unclipped `showValues` labels (`[N, S, NE, NW, SE, SW, E, W]`, `tnum: true`,
/// surface-aware contrast-gated tinting).
pub(super) fn render_line_overlays(
    ctx: &mut CartesianPlotContext<'_>,
    line_overlays: &[&LineOverlayMark],
    env: &MarkRenderEnv<'_>,
    primary_labels: &mut PrimaryLabelTable<'_>,
    active_obstacles: &mut Option<SeriesObstacles>,
    hard_obstacles: &mut Vec<Aabb>,
    outcome: &mut OverlayMarksOutcome,
) -> Result<LineOverlayRenderOutput, ChartError> {
    if line_overlays.is_empty() {
        return Ok(LineOverlayRenderOutput {
            ref_line_insert_idx: ctx.clipped_primitives.len(),
            marker_aabbs: Vec::new(),
            segments: Vec::new(),
        });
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
        let scale = resolve_line_overlay_scale(lo, primary_scale, secondary_scale)?;
        let (axis_limit_kind, value_fmt) = match &lo.axis {
            LineOverlayAxis::Primary => (env.primary_limit_kind, primary_value_fmt),
            LineOverlayAxis::Secondary {
                value_fmt, y_lim, ..
            } => (AxisLimitKind::from_explicit(*y_lim), value_fmt.as_ref()),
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
        env,
        primary_labels,
        &overlay_obstacles,
        hard_obstacles,
        outcome,
    )?;

    let marker_aabbs = overlay_obstacles.rects;
    let segments = overlay_obstacles.segments;
    if !segments.is_empty() || !marker_aabbs.is_empty() {
        let merged = active_obstacles.get_or_insert_with(|| env.series_obstacles.clone());
        merged.segments.extend(segments.iter().copied());
        merged.rects.extend(marker_aabbs.iter().copied());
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
                &mut PlotCanvas::from_cartesian(ctx),
                env.as_canvas_env(),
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

    Ok(LineOverlayRenderOutput {
        ref_line_insert_idx,
        marker_aabbs,
        segments,
    })
}
