//! `pointMarker` overlay mark rendering (clipped shapes, clamped obstacles, and 8-slot labels).

use std::f64::consts::FRAC_1_SQRT_2;

use crate::charts::cartesian::CartesianPlotContext;
use crate::charts::marks::common::{
    CanvasMarkEnv, InlineLabelColor, InlineLabelRequest, PlotCanvas, inline_label,
    mark_label_gap_pt, place_scored_inline_label, resolve_mark_anchor,
};
use crate::charts::marks::geom::{Aabb, SeriesObstacles};
use crate::charts::marks::{
    DEFAULT_POINT_MARKER_SHAPE, OverlayMarksOutcome, PointMarkerMark, resolve_point_marker_color,
};
use crate::charts::scene::{
    ChartError, ChartMarkerShape, ChartStroke, ChartTextAnchor, ChartTextBaseline,
    marker_optical_half_extent, marker_primitive, point_from_f64, pt_non_neg_from_f64,
};
use crate::geometry::{Point, Pt};
use crate::spec::{Rgba, StrokeStyle};

pub(crate) const POINT_MARKER_RADIUS_REGULAR_PT: f64 = 3.5;
pub(crate) const POINT_MARKER_RADIUS_COMPACT_PT: f64 = 2.75;
pub(crate) const POINT_MARKER_HALO_STROKE_PT: f64 = 0.75;

pub(super) struct ResolvedPointMarker<'a> {
    pub(super) anchor_x_pt: Pt,
    pub(super) anchor_y_pt: Pt,
    pub(super) shape: ChartMarkerShape,
    pub(super) color: Rgba,
    pub(super) inline_label: Option<&'a str>,
}

struct PendingPointMarkerLabel<'a> {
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

    Ok([
        (
            point_from_f64("point_marker_label", raw[0].0, raw[0].1)?,
            raw[0].2,
            raw[0].3,
        ),
        (
            point_from_f64("point_marker_label", raw[1].0, raw[1].1)?,
            raw[1].2,
            raw[1].3,
        ),
        (
            point_from_f64("point_marker_label", raw[2].0, raw[2].1)?,
            raw[2].2,
            raw[2].3,
        ),
        (
            point_from_f64("point_marker_label", raw[3].0, raw[3].1)?,
            raw[3].2,
            raw[3].3,
        ),
        (
            point_from_f64("point_marker_label", raw[4].0, raw[4].1)?,
            raw[4].2,
            raw[4].3,
        ),
        (
            point_from_f64("point_marker_label", raw[5].0, raw[5].1)?,
            raw[5].2,
            raw[5].3,
        ),
        (
            point_from_f64("point_marker_label", raw[6].0, raw[6].1)?,
            raw[6].2,
            raw[6].3,
        ),
        (
            point_from_f64("point_marker_label", raw[7].0, raw[7].1)?,
            raw[7].2,
            raw[7].3,
        ),
    ])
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
        canvas.clipped_primitives.push(marker_primitive(
            pm.shape,
            Point {
                x: pm.anchor_x_pt,
                y: pm.anchor_y_pt,
            },
            radius_pt,
            pm.color,
            Some(halo_stroke),
        )?);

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
                text: pending.text,
                color: InlineLabelColor::Fixed(pending.color),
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
    point_markers: &[&'a PointMarkerMark],
    plot_aabb: Aabb,
    outcome: &mut OverlayMarksOutcome,
) -> Result<(Vec<ResolvedPointMarker<'a>>, Vec<Aabb>), ChartError> {
    if point_markers.is_empty() {
        return Ok((Vec::new(), Vec::new()));
    }

    let radius_f64 = point_marker_radius_f64(ctx.resolved_viewport.is_compact);
    let mut resolved = Vec::with_capacity(point_markers.len());
    let mut obstacle_aabbs = Vec::with_capacity(point_markers.len());
    for &pm in point_markers {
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
            anchor_x_pt,
            anchor_y_pt,
            shape,
            color: resolve_point_marker_color(pm.color, ctx.theme),
            inline_label: inline_label(pm.label.as_deref(), pm.label_placement),
        });
    }
    Ok((resolved, obstacle_aabbs))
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
                legend_entries: Vec::new(),
                legend_loc: None,
                legend_ncol: None,
                top_pad: Pt::ZERO,
                bottom_pad: Pt::ZERO,
                right_pad: Pt::ZERO,
                left_pad: Pt::ZERO,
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
                let (resolved, precomputed) =
                    resolve_point_markers(ctx, &[&hi_pm, &lo_pm], plot_aabb, &mut outcome)?;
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
