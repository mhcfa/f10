//! Overlay mark placement orchestrator (z-order and deferred `referenceLine` / `band` edge gap breaking).

use crate::charts::cartesian::CartesianPlotContext;
use crate::charts::marks::band::{
    emit_band_edge_segments, render_band_inline_labels, render_bands_background,
};
use crate::charts::marks::callout::render_callouts;
use crate::charts::marks::common::{MarkRenderEnv, collect_hard_obstacles};
use crate::charts::marks::geom::{Aabb, SeriesObstacles};
use crate::charts::marks::growth_arrow::{GrowthArrowRenderInputs, render_growth_arrows};
use crate::charts::marks::line_overlay::render_line_overlays;
use crate::charts::marks::point_marker::render_point_markers;
use crate::charts::marks::reference_line::{emit_reference_line_segments, render_reference_lines};
use crate::charts::marks::{AxisLimitKind, ChartMark, OverlayMarksOutcome, PrimaryOverlayContext};
use crate::charts::scene::ChartError;
use crate::geometry::Rect;

/// Renders all overlay marks (`band` background fills behind series, `lineOverlay` polylines/
/// markers/value labels, `referenceLine`, `band` inline labels, `pointMarker`, `growthArrow`,
/// deferred gap-broken `referenceLine` segments and `band` boundary edges, then `callout`) into
/// `ctx`.
pub(super) fn render_overlay_marks(
    ctx: &mut CartesianPlotContext<'_>,
    marks: &[ChartMark],
    primary_limit_kind: AxisLimitKind,
    primary_label_boxes: &mut [Rect],
    series_obstacles: &SeriesObstacles,
    overlay_ctx: PrimaryOverlayContext<'_>,
) -> Result<OverlayMarksOutcome, ChartError> {
    if marks.is_empty() {
        return Ok(OverlayMarksOutcome::default());
    }

    let plot_aabb = Aabb::from_rect(ctx.plot_box);
    let viewport_aabb = Aabb::from_viewport(ctx.resolved_viewport.viewport);
    let family_refs: Vec<&str> = ctx.theme.font_families.iter().map(String::as_str).collect();

    let mut bands = Vec::new();
    let mut line_overlays = Vec::new();
    let mut ref_lines = Vec::new();
    let mut point_markers = Vec::new();
    let mut growth_arrows = Vec::new();
    let mut callouts = Vec::new();
    for mark in marks {
        match mark {
            ChartMark::ReferenceLine(rl) => ref_lines.push(rl),
            ChartMark::Band(band) => bands.push(band),
            ChartMark::PointMarker(pm) => point_markers.push(pm),
            ChartMark::GrowthArrow(ga) => growth_arrows.push(ga),
            ChartMark::Callout(co) => callouts.push(co),
            ChartMark::LineOverlay(lo) => line_overlays.push(lo),
        }
    }

    let line_overlay_label_cap: usize = line_overlays
        .iter()
        .filter(|lo| lo.show_values)
        .map(|lo| lo.values.iter().filter(|v| v.is_some()).count())
        .sum();

    // Shared hard obstacles across lineOverlay value labels, referenceLine, band, pointMarker,
    // growthArrow, and callout placement: extended incrementally with placed labels, pills, and
    // callout cards.
    let mut hard_obstacles = collect_hard_obstacles(
        ctx,
        primary_label_boxes,
        line_overlay_label_cap
            + ref_lines.len()
            + bands.len()
            + point_markers.len()
            + growth_arrows.len()
            + callouts.len(),
    );
    let primary_obs_start = hard_obstacles.len() - primary_label_boxes.len();

    let mut outcome = OverlayMarksOutcome::default();
    let env = MarkRenderEnv {
        plot_aabb,
        viewport_aabb,
        family_refs: &family_refs,
        primary_limit_kind,
        primary_obs_start,
        series_obstacles,
        overlay_ctx,
    };

    // 1. Prepend `band` fills strictly behind preset series and record deferred boundary edges.
    let (pending_band_labels, pending_band_edges) =
        render_bands_background(ctx, &bands, &env, &mut outcome)?;
    let mut active_obstacles: Option<SeriesObstacles> = None;

    // 3. `lineOverlay` clipped polylines, clipped haloed markers (registering obstacles), capture
    //    `ref_line_insert_idx` right after `lineOverlay` markers, relocate/protect primary labels,
    //    then emit optional `showValues` unclipped labels.
    let (ref_line_insert_idx, line_overlay_markers) = render_line_overlays(
        ctx,
        &line_overlays,
        &env,
        primary_label_boxes,
        &mut active_obstacles,
        &mut hard_obstacles,
        &mut outcome,
    )?;

    // 4. Collect in-range `referenceLine` specs, place their inline labels, and append each full
    //    plot-span segment into `active_obstacles` right after scoring its own inline label.
    let pending_ref_lines = render_reference_lines(
        ctx,
        &ref_lines,
        &env,
        &mut active_obstacles,
        &mut hard_obstacles,
        &mut outcome,
    )?;

    // 5. `band` inline labels (unclipped; band geometry stays excluded from `series_obstacles`,
    //    while prior `lineOverlay` and `referenceLine` geometry are avoided).
    let band_own_labels = render_band_inline_labels(
        ctx,
        &pending_band_labels,
        bands.len(),
        &env,
        active_obstacles.as_ref().unwrap_or(env.series_obstacles),
        &mut hard_obstacles,
        &mut outcome,
    )?;

    // 6. `pointMarker` clipped shapes (clamped in-range AABBs added to `active_obstacles`)
    //    followed by `pointMarker` inline labels.
    let point_marker_aabbs = render_point_markers(
        ctx,
        &point_markers,
        &env,
        &mut active_obstacles,
        &mut hard_obstacles,
        &mut outcome,
    )?;

    let mut marker_obstacles = Vec::with_capacity(
        overlay_ctx.series_marker_rects.len()
            + line_overlay_markers.len()
            + point_marker_aabbs.len(),
    );
    marker_obstacles.extend_from_slice(overlay_ctx.series_marker_rects);
    marker_obstacles.extend(line_overlay_markers);
    marker_obstacles.extend(point_marker_aabbs);

    // 7. `growthArrow` unclipped stepped brackets, triangular arrowheads, and bordered pill labels
    //    (pills pushed to `outcome.mark_label_boxes` & `hard_obstacles`; bracket segments break
    //    around hard obstacles minus self plus point-like marker AABBs, never bar rects).
    render_growth_arrows(
        ctx,
        &growth_arrows,
        &env,
        GrowthArrowRenderInputs {
            primary_label_boxes,
            marker_obstacles: &marker_obstacles,
        },
        &mut active_obstacles,
        &mut hard_obstacles,
        &mut outcome,
    )?;

    // 8. Deferred gap-broken stroke emission once all `lineOverlay` value labels, inline mark
    //    label boxes, and `growthArrow` pills are finalized:
    //    (a) splice `referenceLine` segments at `ref_line_insert_idx` first (higher index), then
    //    (b) splice `band` boundary edges in reverse `insert_idx` order preserving exact
    //        `[fill_0, edges_0..., fill_1, edges_1..., series...]` z-order behind series.
    if !pending_ref_lines.is_empty() {
        let mut ref_line_prims = Vec::with_capacity(pending_ref_lines.len());
        for pending in pending_ref_lines {
            let other_mark_labels = outcome
                .mark_label_boxes
                .iter()
                .enumerate()
                .filter_map(|(idx, rect)| (pending.own_label_idx != Some(idx)).then_some(rect));
            emit_reference_line_segments(
                &mut ref_line_prims,
                ctx.orientation,
                env.plot_aabb,
                pending.axis_pos_pt,
                pending.stroke,
                primary_label_boxes.iter().chain(other_mark_labels),
            )?;
        }
        ctx.clipped_primitives
            .splice(ref_line_insert_idx..ref_line_insert_idx, ref_line_prims);
    }
    if !pending_band_edges.is_empty() {
        let mut edge_prims = Vec::new();
        for edge in pending_band_edges.iter().rev() {
            edge_prims.clear();
            let own_idx = band_own_labels.get(edge.band_idx).copied().flatten();
            let other_mark_labels = outcome
                .mark_label_boxes
                .iter()
                .enumerate()
                .filter_map(|(idx, rect)| (own_idx != Some(idx)).then_some(rect));
            emit_band_edge_segments(
                &mut edge_prims,
                edge,
                env.plot_aabb,
                primary_label_boxes.iter().chain(other_mark_labels),
            )?;
            if !edge_prims.is_empty() {
                ctx.clipped_primitives
                    .splice(edge.insert_idx..edge.insert_idx, edge_prims.drain(..));
            }
        }
    }

    // 9. `callout` unclipped leaders + anchor dots + cards + text avoiding `lineOverlay`
    //    polylines/markers/labels, `referenceLine` segments, `pointMarker` shapes, `growthArrow`
    //    brackets/arrowheads/pills, and prior inline mark labels.
    render_callouts(
        ctx,
        &callouts,
        &env,
        active_obstacles.as_ref().unwrap_or(env.series_obstacles),
        &mut hard_obstacles,
        &mut outcome,
    )?;

    Ok(outcome)
}
