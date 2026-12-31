//! `pointMarker` overlay mark rendering (clipped shapes, clamped obstacles, and 8-slot labels).

use std::f64::consts::FRAC_1_SQRT_2;

use crate::charts::cartesian::CartesianPlotContext;
use crate::charts::marks::bar_label::{
    PrimaryLabelTable, RelocationEnv, try_relocate_bar_label_off_markers,
};
use crate::charts::marks::common::{
    CanvasMarkEnv, InlineLabelColor, InlineLabelRequest, MARK_LABEL_WEIGHT, MarkRenderEnv,
    PlotCanvas, inline_label, mark_label_gap_pt, place_scored_inline_label, resolve_mark_anchor,
    resolve_raw_label_candidates,
};
use crate::charts::marks::geom::{Aabb, Segment2D, SeriesObstacles};
use crate::charts::marks::{
    DEFAULT_POINT_MARKER_SHAPE, OverlayMarksOutcome, PointMarkerMark, resolve_point_marker_color,
};
use crate::charts::scene::{
    ChartError, ChartMarkerShape, ChartPrimitive, ChartStroke, ChartTextAnchor, ChartTextBaseline,
    marker_optical_half_extent, marker_primitive, pt_non_neg_from_f64, quote_collision_text,
};
use crate::charts::tag::{ChartGeometryAnchor, ChartPart, ChartTag, ChartTarget};
use crate::geometry::{Point, Pt};
use crate::spec::{Rgba, StrokeStyle};

pub(crate) const POINT_MARKER_RADIUS_REGULAR_PT: f64 = 3.5;
pub(crate) const POINT_MARKER_RADIUS_COMPACT_PT: f64 = 2.75;
pub(crate) const POINT_MARKER_HALO_STROKE_PT: f64 = 0.75;

pub(super) struct ResolvedPointMarker<'a> {
    pub(super) mark_index: usize,
    pub(super) anchor_x_pt: Pt,
    pub(super) anchor_y_pt: Pt,
    pub(super) shape: ChartMarkerShape,
    pub(super) color: Rgba,
    pub(super) inline_label: Option<&'a str>,
}

struct PendingPointMarkerLabel<'a> {
    mark_index: usize,
    text: &'a str,
    color: Rgba,
    ax: f64,
    ay: f64,
    label_offset: f64,
}

pub(crate) fn point_marker_label_candidates(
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

    resolve_raw_label_candidates("point_marker_label", raw)
}

pub(super) const fn point_marker_radius_f64(is_compact: bool) -> f64 {
    if is_compact {
        POINT_MARKER_RADIUS_COMPACT_PT
    } else {
        POINT_MARKER_RADIUS_REGULAR_PT
    }
}

pub(super) fn point_marker_obstacle_aabb(
    shape: ChartMarkerShape,
    anchor_x_pt: Pt,
    anchor_y_pt: Pt,
    radius_f64: f64,
    plot_aabb: Aabb,
) -> Option<Aabb> {
    let obstacle_r =
        marker_optical_half_extent(shape, radius_f64) + 0.5 * POINT_MARKER_HALO_STROKE_PT;
    let ax = f64::from(anchor_x_pt.get());
    let ay = f64::from(anchor_y_pt.get());
    let vis_l = (ax - obstacle_r).clamp(plot_aabb.left, plot_aabb.right);
    let vis_r = (ax + obstacle_r).clamp(plot_aabb.left, plot_aabb.right);
    let vis_t = (ay - obstacle_r).clamp(plot_aabb.top, plot_aabb.bottom);
    let vis_b = (ay + obstacle_r).clamp(plot_aabb.top, plot_aabb.bottom);
    (vis_r > vis_l && vis_b > vis_t).then(|| Aabb::from_ltrb(vis_l, vis_t, vis_r, vis_b))
}

/// Shared clipped marker shape emission, obstacle clamping, and 8-slot inline label placement.
pub(super) fn render_resolved_point_markers(
    canvas: &mut PlotCanvas<'_>,
    resolved: &[ResolvedPointMarker<'_>],
    env: CanvasMarkEnv<'_>,
    active_obstacles: &mut Option<SeriesObstacles>,
    hard_obstacles: &mut Vec<Aabb>,
    outcome: &mut OverlayMarksOutcome,
) -> Result<Vec<Aabb>, ChartError> {
    if resolved.is_empty() {
        return Ok(Vec::new());
    }

    let is_compact = canvas.resolved_viewport.is_compact;
    let radius_f64 = point_marker_radius_f64(is_compact);
    let radius_pt = pt_non_neg_from_f64("point_marker.radius", radius_f64)?;
    let halo_stroke = ChartStroke {
        color: canvas.theme.marker_halo_color,
        width: pt_non_neg_from_f64("point_marker.halo_width", POINT_MARKER_HALO_STROKE_PT)?,
        style: StrokeStyle::Solid,
    };
    let label_gap = mark_label_gap_pt(is_compact);

    let mut marker_aabbs = Vec::with_capacity(resolved.len());
    let mut pending_labels = Vec::new();

    for pm in resolved {
        let center = Point {
            x: pm.anchor_x_pt,
            y: pm.anchor_y_pt,
        };
        canvas.clipped_primitives.push(ChartPrimitive::tagged_one(
            ChartTag::target(
                ChartTarget::Mark {
                    mark_index: pm.mark_index,
                },
                ChartPart::Marker,
                Some(ChartGeometryAnchor::Center(center)),
            ),
            marker_primitive(pm.shape, center, radius_pt, pm.color, Some(halo_stroke))?,
        ));

        if let Some(aabb) = point_marker_obstacle_aabb(
            pm.shape,
            pm.anchor_x_pt,
            pm.anchor_y_pt,
            radius_f64,
            env.plot_aabb,
        ) {
            marker_aabbs.push(aabb);
        }

        if let Some(text) = pm.inline_label {
            let obstacle_r = marker_optical_half_extent(pm.shape, radius_f64)
                + 0.5 * POINT_MARKER_HALO_STROKE_PT;
            pending_labels.push(PendingPointMarkerLabel {
                mark_index: pm.mark_index,
                text,
                color: pm.color,
                ax: f64::from(pm.anchor_x_pt.get()),
                ay: f64::from(pm.anchor_y_pt.get()),
                label_offset: obstacle_r + label_gap,
            });
        }
    }

    if !marker_aabbs.is_empty() {
        active_obstacles
            .get_or_insert_with(|| env.series_obstacles.clone())
            .rects
            .extend(marker_aabbs.iter().copied());
    }

    let obstacles = active_obstacles.as_ref().unwrap_or(env.series_obstacles);
    for pending in &pending_labels {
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
                backdrop_field: "point_marker_label.backdrop",
                series_obstacles: obstacles,
            },
            hard_obstacles,
            outcome,
            |_| point_marker_label_candidates(pending.ax, pending.ay, pending.label_offset),
        )?;
    }

    Ok(marker_aabbs)
}

/// Resolves in-range categorical `pointMarker` anchors and their clamped optical obstacle AABBs
/// ahead of Step 4 so horizontal bar-label relocation off `referenceLine`s avoids `pointMarker`
/// shapes symmetrically with `callout` crown relocation.
pub(super) fn resolve_point_markers<'a>(
    ctx: &CartesianPlotContext<'_>,
    point_markers: &[(usize, &'a PointMarkerMark)],
    plot_aabb: Aabb,
    outcome: &mut OverlayMarksOutcome,
) -> Result<(Vec<ResolvedPointMarker<'a>>, Vec<Aabb>), ChartError> {
    if point_markers.is_empty() {
        return Ok((Vec::new(), Vec::new()));
    }

    let radius_f64 = point_marker_radius_f64(ctx.resolved_viewport.is_compact);
    let mut resolved = Vec::with_capacity(point_markers.len());
    let mut obstacle_aabbs = Vec::with_capacity(point_markers.len());
    for &(mark_index, pm) in point_markers {
        let Some((anchor_x_pt, anchor_y_pt)) =
            resolve_mark_anchor(ctx, "pointMarker", pm.category_index, pm.value, outcome)?
        else {
            continue;
        };
        let shape = pm.shape.unwrap_or(DEFAULT_POINT_MARKER_SHAPE);
        if let Some(aabb) =
            point_marker_obstacle_aabb(shape, anchor_x_pt, anchor_y_pt, radius_f64, plot_aabb)
        {
            obstacle_aabbs.push(aabb);
        }
        resolved.push(ResolvedPointMarker {
            mark_index,
            anchor_x_pt,
            anchor_y_pt,
            shape,
            color: resolve_point_marker_color(pm.color, ctx.theme),
            inline_label: inline_label(pm.label.as_deref(), pm.label_placement),
        });
    }
    Ok((resolved, obstacle_aabbs))
}

/// Read-only obstacle slices consumed by `protect_primary_labels_over_point_markers`.
#[derive(Clone, Copy)]
pub(super) struct PointMarkerProtectionObstacles<'a> {
    pub(super) point_marker_aabbs: &'a [Aabb],
    pub(super) marker_obstacles: &'a [Aabb],
    pub(super) line_overlay_segments: &'a [Segment2D],
}

/// Relocates primary bar labels overlapping pre-resolved `pointMarker` optical AABBs (inside the
/// host bar crown, else shifted outward past colliding markers) and records any unresolvable
/// `pointMarker` overlaps for unified `CHART_LABEL_COLLISION` auditing.
pub(super) fn protect_primary_labels_over_point_markers(
    ctx: &mut CartesianPlotContext<'_>,
    env: &MarkRenderEnv<'_>,
    obstacles: PointMarkerProtectionObstacles<'_>,
    primary_labels: &mut PrimaryLabelTable<'_>,
    hard_obstacles: &mut [Aabb],
    outcome: &mut OverlayMarksOutcome,
) -> Result<(), ChartError> {
    if primary_labels.is_empty() || obstacles.point_marker_aabbs.is_empty() {
        return Ok(());
    }

    for i in 0..primary_labels.len() {
        let Some(raw_rect) = primary_labels.rect(i) else {
            continue;
        };
        let cand = Aabb::from_rect(raw_rect);
        if !obstacles
            .point_marker_aabbs
            .iter()
            .any(|&m| cand.overlaps(m))
        {
            continue;
        }
        let reloc_env = RelocationEnv {
            resolved_vp: ctx.resolved_viewport,
            theme: ctx.theme,
            viewport_aabb: env.viewport_aabb,
            marker_obstacles: obstacles.marker_obstacles,
            line_overlay_segments: obstacles.line_overlay_segments,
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
                .primary_point_marker_overlaps
                .record(|| quote_collision_text(label_text));
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::charts::cartesian::{
        CartesianFrameSpec, ChartOrientation, render_cartesian_frame_with,
    };
    use crate::charts::scene::ChartViewport;
    use crate::charts::tests::{bundled_latin_fonts, pt, rgb, sample_theme};
    use crate::geometry::Pt;
    use crate::spec::{ChartMarkerShape, ValueDomainMode};
    use crate::text::TextShaper;

    #[test]
    fn polish_scenario_7_point_marker_obstacle_aabb_clamped_to_all_plot_edges() {
        let fonts = bundled_latin_fonts();
        let shaper = TextShaper::new(&fonts);
        let theme = sample_theme();
        let vp = ChartViewport::new(pt(420.0), pt(240.0)).unwrap();
        let expected_r =
            marker_optical_half_extent(ChartMarkerShape::Diamond, POINT_MARKER_RADIUS_REGULAR_PT)
                + 0.5 * POINT_MARKER_HALO_STROKE_PT;

        for orientation in [ChartOrientation::Vertical, ChartOrientation::Horizontal] {
            let frame_spec = CartesianFrameSpec {
                orientation,
                categories: vec!["C0".to_owned(), "C1".to_owned(), "C2".to_owned()],
                domain_values: vec![0.0, 100.0],
                extra_domain_values: Vec::new(),
                domain_mode: ValueDomainMode::AutoFit,
                explicit_lim: Some((0.0, 100.0)),
                band_padding: 0.2,
                axis_label: None,
                value_fmt: None,
                secondary_axis: None,
                forecast_start: None,
                forecast_tick_color: None,
                category_tick_step: None,
                legend_entries: Vec::new(),
                legend_loc: None,
                legend_ncol: None,
                top_pad: Pt::ZERO,
                bottom_pad: Pt::ZERO,
                right_pad: Pt::ZERO,
                left_pad: Pt::ZERO,
                chrome: crate::charts::CartesianChrome::default(),
            };
            let hi_pm = PointMarkerMark {
                category_index: 1,
                value: 100.0,
                shape: Some(ChartMarkerShape::Diamond),
                label: None,
                label_placement: None,
                color: Some(rgb(180, 40, 40)),
            };
            let lo_pm = PointMarkerMark {
                category_index: 1,
                value: 0.0,
                shape: Some(ChartMarkerShape::Diamond),
                label: None,
                label_placement: None,
                color: Some(rgb(180, 40, 40)),
            };
            let empty_obstacles = SeriesObstacles::default();
            render_cartesian_frame_with(&frame_spec, vp, &theme, &shaper, |ctx| {
                let family_refs: Vec<&str> =
                    ctx.theme.font_families.iter().map(String::as_str).collect();
                let plot_aabb = Aabb::from_rect(ctx.plot_box);
                let env = CanvasMarkEnv {
                    plot_aabb,
                    viewport_aabb: Aabb::from_ltrb(0.0, 0.0, 420.0, 240.0),
                    family_refs: &family_refs,
                    series_obstacles: &empty_obstacles,
                };
                let mut active: Option<SeriesObstacles> = None;
                let mut hard = Vec::new();
                let mut outcome = OverlayMarksOutcome::default();
                let (resolved, precomputed) = resolve_point_markers(
                    ctx,
                    &[(0, &hi_pm), (1, &lo_pm)],
                    plot_aabb,
                    &mut outcome,
                )?;
                let returned = render_resolved_point_markers(
                    &mut PlotCanvas::from_cartesian(ctx),
                    &resolved,
                    env,
                    &mut active,
                    &mut hard,
                    &mut outcome,
                )?;
                let rects = &active.expect("expected active obstacles").rects;
                assert_eq!(&precomputed, rects);
                assert_eq!(&returned, rects);
                assert_eq!(rects.len(), 2);
                match orientation {
                    ChartOrientation::Vertical => {
                        assert!((rects[0].top - plot_aabb.top).abs() < 1e-4);
                        assert!((rects[0].bottom - (plot_aabb.top + expected_r)).abs() < 1e-4);
                        assert!((rects[1].bottom - plot_aabb.bottom).abs() < 1e-4);
                        assert!((rects[1].top - (plot_aabb.bottom - expected_r)).abs() < 1e-4);
                    }
                    ChartOrientation::Horizontal => {
                        assert!((rects[0].right - plot_aabb.right).abs() < 1e-4);
                        assert!((rects[0].left - (plot_aabb.right - expected_r)).abs() < 1e-4);
                        assert!((rects[1].left - plot_aabb.left).abs() < 1e-4);
                        assert!((rects[1].right - (plot_aabb.left + expected_r)).abs() < 1e-4);
                    }
                }
                Ok(())
            })
            .unwrap();
        }
    }
}
