//! `lineOverlay` mark styling, secondary-axis extraction, clipped polyline/marker emission,
//! and optional 8-slot scored value labels.

use std::f64::consts::FRAC_1_SQRT_2;

use crate::charts::cartesian::{CartesianPlotContext, ChartOrientation, SecondaryValueAxisSpec};
use crate::charts::marks::bar_label::{
    LabelBackdrop, PrimaryLabelTable, RelocationEnv, try_relocate_bar_label_off_markers,
};
use crate::charts::marks::common::{
    InlineLabelColor, InlineLabelRequest, MarkRenderEnv, PlotCanvas, mark_label_gap_pt,
    place_scored_inline_label, resolve_raw_label_candidates,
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
    EMPHASIS_PAINT_TIERS, MARKER_HALO_STROKE_PT, SparseLineSeriesView, clamped_sparse_marker_aabb,
    emit_sparse_markers, emit_sparse_polyline, emphasis_color, emphasis_label_fallback_color,
    emphasis_label_weight, emphasis_marker_radius_pt, marker_obstacle_extent,
    should_draw_series_marker, sparse_non_null_bounds,
};
use crate::charts::scales::{LinearScale, normalize_f64_zero};
use crate::charts::scene::{
    ChartClipState, ChartError, ChartMarkerShape, ChartNumericText, ChartStroke, ChartTextAnchor,
    ChartTextBaseline, ResolvedChartLabelText, pt_non_neg_from_f64, quote_collision_text,
};
use crate::charts::tag::ChartTarget;
use crate::charts::theme::{ChartTheme, ResolvedChartViewport, resolve_legible_label_color};
use crate::format::NumericSignMode;
use crate::geometry::Point;
use crate::spec::{
    LineGapMode, MarkerPlacement, Rgba, SeriesEmphasis, StrokeStyle, ValueDomainMode,
};

/// Resolved stroke, emphasis, and marker styling shared across legend entries and `lineOverlay`
/// primitive emission (secondary-axis tick tinting uses unmuted `resolve_line_overlay_color`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct ResolvedLineOverlayStyle {
    pub(super) color: Rgba,
    pub(super) line_style: StrokeStyle,
    pub(super) marker: Option<ChartMarkerShape>,
    pub(super) emphasis: SeriesEmphasis,
    pub(super) marker_placement: MarkerPlacement,
}

/// Resolves the unmuted overlay color, defaulting to `theme.reference_line_color`.
pub(super) fn resolve_line_overlay_color(color: Option<Rgba>, theme: &ChartTheme) -> Rgba {
    color.unwrap_or(theme.reference_line_color)
}

/// Resolves `(color, line_style, marker, emphasis, marker_placement)` for a `lineOverlay` mark
/// at 0-based `overlay_idx`.
pub(super) fn resolve_line_overlay_style(
    mark: &LineOverlayMark,
    overlay_idx: usize,
    theme: &ChartTheme,
) -> ResolvedLineOverlayStyle {
    let base_color = resolve_line_overlay_color(mark.color, theme);
    ResolvedLineOverlayStyle {
        color: emphasis_color(base_color, mark.emphasis),
        line_style: mark.line_style.unwrap_or(StrokeStyle::Solid),
        marker: mark.marker.resolve(overlay_idx),
        emphasis: mark.emphasis,
        marker_placement: mark.marker_placement.unwrap_or(MarkerPlacement::All),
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

/// Appends `plot_aabb`-clamped optical `lineOverlay` marker AABBs from explicit scales without
/// mutating clip state (shared by Pass 3 obstacle collection and inside-bar fallback probing).
pub(super) fn collect_line_overlay_fixed_marker_obstacles_from_scales(
    scales: crate::charts::marks::FixedMarkObstacleScales<'_>,
    lo: &LineOverlayMark,
    overlay_idx: usize,
    out: &mut Vec<Aabb>,
) -> Result<(), ChartError> {
    match scales.orientation {
        ChartOrientation::Vertical => {}
        ChartOrientation::Horizontal => {
            return Err(ChartError::InvalidInput {
                field: "marks",
                message: "lineOverlay marks are only supported on vertical charts".to_owned(),
            });
        }
    }
    let style = resolve_line_overlay_style(lo, overlay_idx, scales.theme);
    let Some(shape) = style.marker else {
        return Ok(());
    };
    let Some((first_idx, last_idx)) = sparse_non_null_bounds(&lo.values) else {
        return Ok(());
    };
    let marker_radius_f64 = emphasis_marker_radius_pt(style.emphasis, scales.is_compact);
    let scale = resolve_line_overlay_scale(lo, scales.primary_scale, scales.secondary_scale)?;
    let (d_min, d_max) = scale.domain();
    for (idx, opt_val) in lo.values.iter().enumerate() {
        let Some(raw_val) = opt_val else {
            continue;
        };
        if !should_draw_series_marker(idx, first_idx, last_idx, style.marker_placement) {
            continue;
        }
        let val = normalize_f64_zero(*raw_val);
        if val < d_min || val > d_max {
            continue;
        }
        let cx = scales
            .category_scale
            .center(idx)
            .ok_or_else(|| ChartError::InvalidInput {
                field: "categories",
                message: format!("category index {idx} out of band scale bounds"),
            })?;
        let cy = scale.map(val)?;
        if let Some(aabb) =
            clamped_sparse_marker_aabb(shape, cx, cy, marker_radius_f64, scales.plot_aabb)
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

    resolve_raw_label_candidates("line_overlay_label", raw)
}

/// Anchor-to-label offset (`marker_or_stroke_offset + mark_label_gap_pt`) shared by
/// `lineOverlay` `showValues` label placement and `growthArrow` deficit pad reservation.
pub(super) fn line_overlay_label_offset_pt(
    marker: Option<ChartMarkerShape>,
    emphasis: SeriesEmphasis,
    resolved_vp: ResolvedChartViewport,
) -> f64 {
    let label_gap = mark_label_gap_pt(resolved_vp.is_compact);
    let half_stroke = 0.5 * f64::from(resolved_vp.line_widths.for_emphasis(emphasis).get());
    let anchor_extent = match marker {
        Some(shape) => marker_obstacle_extent(
            shape,
            emphasis_marker_radius_pt(emphasis, resolved_vp.is_compact),
        )
        .max(half_stroke),
        None => half_stroke,
    };
    anchor_extent + label_gap
}

/// Geometry and splice index returned by `render_line_overlays` for downstream marks.
pub(super) struct LineOverlayRenderOutput {
    pub(super) ref_line_insert_idx: usize,
    pub(super) marker_aabbs: Vec<Aabb>,
    pub(super) segments: Vec<Segment2D>,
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
    if primary_labels.is_empty()
        || (overlay_obstacles.segments.is_empty() && overlay_obstacles.rects.is_empty())
    {
        return Ok(());
    }

    let is_compact = ctx.resolved_viewport.is_compact;
    let hits_marker: Vec<bool> = primary_labels
        .entries
        .iter()
        .map(|entry| {
            let cand = Aabb::from_rect(entry.rect);
            overlay_obstacles.rects.iter().any(|&m| cand.overlaps(m))
        })
        .collect();

    // Pass 1: expand non-marker segment-only backdrops first so `hard_obstacles` is finalized
    // before marker-hit relocation checks candidates against later (`j > i`) labels.
    for i in 0..primary_labels.len() {
        if hits_marker.get(i).copied().unwrap_or(false) {
            continue;
        }
        let Some(raw_rect) = primary_labels.rect(i) else {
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

        let text_prim_idx = primary_labels.text_prim_idx(i);
        let already_backed = match primary_labels.backdrop(i) {
            LabelBackdrop::None => false,
            LabelBackdrop::PreEmitted => true,
        };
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
            && let Some(prim) = ctx.unclipped_primitives.get_mut(t_idx)
        {
            let backdrop_fill = ctx.theme.callout_fill;
            let fallback_color = ctx.theme.label_color;
            prim.for_each_text_mut(&mut |text| {
                text.color = resolve_legible_label_color(text.color, backdrop_fill, fallback_color);
            });
        }
    }

    // Pass 2: relocate marker-hit vertical bar labels in declaration order, keeping raw text
    // bounds in `primary_labels.entries[i].rect` (symmetric with Pass 1) and expanded bounds in
    // `hard_obstacles[primary_labels.obs_idx(i)]`.
    for i in 0..primary_labels.len() {
        if !hits_marker.get(i).copied().unwrap_or(false) {
            continue;
        }
        let Some(raw_rect) = primary_labels.rect(i) else {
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
            .and_then(|slot| slot.host.zip(primary_labels.text_prim_idx(i)))
        {
            Some((host, _)) => try_relocate_bar_label_off_markers(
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
            let label_text = primary_labels.text(i).unwrap_or("");
            outcome
                .primary_overlay_marker_overlaps
                .record(|| quote_collision_text(label_text));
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
    line_overlays: &[(usize, &LineOverlayMark)],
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
    let marker_halo_stroke = ChartStroke {
        color: ctx.theme.marker_halo_color,
        width: pt_non_neg_from_f64("marker.halo_width", MARKER_HALO_STROKE_PT)?,
        style: StrokeStyle::Solid,
    };

    let primary_scale = ctx.value_scale;
    let secondary_scale = ctx.secondary_value_scale;
    let primary_value_fmt = ctx.value_fmt;

    let mut prepared = Vec::with_capacity(line_overlays.len());
    for (overlay_idx, &(mark_index, lo)) in line_overlays.iter().enumerate() {
        let style = resolve_line_overlay_style(lo, overlay_idx, ctx.theme);
        let scale = resolve_line_overlay_scale(lo, primary_scale, secondary_scale)?;
        let (axis_limit_kind, value_fmt) = match &lo.axis {
            LineOverlayAxis::Primary => (env.primary_limit_kind, primary_value_fmt),
            LineOverlayAxis::Secondary {
                value_fmt, y_lim, ..
            } => (AxisLimitKind::from_explicit(*y_lim), value_fmt.as_ref()),
        };
        prepared.push((mark_index, lo, style, scale, axis_limit_kind, value_fmt));
    }

    let mut overlay_obstacles = SeriesObstacles::default();

    // 3a-3b. Emit clipped polylines then clipped haloed markers per emphasis tier
    //        (`Muted` -> `Secondary` -> `Primary`) in authored declaration order within each tier.
    for tier in EMPHASIS_PAINT_TIERS {
        let line_width_pt = ctx.resolved_viewport.line_widths.for_emphasis(tier);
        let marker_radius_f64 = emphasis_marker_radius_pt(tier, is_compact);
        let marker_radius_pt = pt_non_neg_from_f64("marker.radius", marker_radius_f64)?;

        for &(mark_index, lo, style, scale, axis_limit_kind, _) in
            prepared.iter().filter(|entry| entry.2.emphasis == tier)
        {
            let target = ChartTarget::Mark { mark_index };
            let view = SparseLineSeriesView {
                values: &lo.values,
                color: style.color,
                line_style: style.line_style,
                marker: style.marker,
                marker_placement: style.marker_placement,
                interpolation: lo.interpolation,
                target: &target,
            };
            match emit_sparse_polyline(
                ctx,
                view,
                LineGapMode::Break,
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

        for &(mark_index, lo, style, scale, _, _) in
            prepared.iter().filter(|entry| entry.2.emphasis == tier)
        {
            let target = ChartTarget::Mark { mark_index };
            let view = SparseLineSeriesView {
                values: &lo.values,
                color: style.color,
                line_style: style.line_style,
                marker: style.marker,
                marker_placement: style.marker_placement,
                interpolation: lo.interpolation,
                target: &target,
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

    // 3c. Optional unclipped `showValues` labels in authored declaration & category order.
    let obstacles = active_obstacles.as_ref().unwrap_or(env.series_obstacles);
    for &(mark_index, lo, style, scale, _, value_fmt) in &prepared {
        if !lo.show_values {
            continue;
        }
        let Some((first_idx, last_idx)) = sparse_non_null_bounds(&lo.values) else {
            continue;
        };
        let (d_min, d_max) = scale.domain();
        let weight = emphasis_label_weight(style.emphasis);
        let fallback = emphasis_label_fallback_color(style.emphasis, ctx.theme);
        for (cat_idx, opt_val) in lo.values.iter().enumerate() {
            let Some(raw_val) = opt_val else {
                continue;
            };
            let val = normalize_f64_zero(*raw_val);
            if val < d_min || val > d_max {
                continue;
            }
            let point_marker = style.marker.filter(|_| {
                should_draw_series_marker(cat_idx, first_idx, last_idx, style.marker_placement)
            });
            let offset =
                line_overlay_label_offset_pt(point_marker, style.emphasis, ctx.resolved_viewport);
            let resolved = ResolvedChartLabelText::from_numeric(ChartNumericText::bare(
                val,
                value_fmt.cloned(),
                NumericSignMode::Standard,
            )?)?;
            let ax = f64::from(category_center(ctx, cat_idx)?.get());
            let ay = f64::from(scale.map(val)?.get());
            place_scored_inline_label(
                &mut PlotCanvas::from_cartesian(ctx),
                env.as_canvas_env(),
                InlineLabelRequest {
                    mark_index,
                    text: &resolved.text,
                    #[cfg(any(feature = "raster", test))]
                    numeric: resolved.numeric,
                    color: InlineLabelColor::SurfaceContrastGated {
                        base_color: style.color,
                        fallback,
                    },
                    weight,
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
