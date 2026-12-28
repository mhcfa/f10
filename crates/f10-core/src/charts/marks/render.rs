//! Overlay mark placement orchestrator (z-order and deferred `growthArrow`, primary-label
//! backdrop, `referenceLine`/`categoryLine`, and `band` edge emission).

use crate::charts::cartesian::CartesianPlotContext;
use crate::charts::marks::band::{
    render_band_inline_labels, render_bands_background, splice_band_edge_segments,
};
use crate::charts::marks::bar_label::{PrimaryLabelEntry, PrimaryLabelTable};
use crate::charts::marks::callout::{
    CalloutHardObstacles, CategoricalCalloutContext, render_callouts,
};
use crate::charts::marks::common::{MarkRenderEnv, PlotCanvas, collect_hard_obstacles_with_ranges};
use crate::charts::marks::geom::{Aabb, SeriesObstacles};
use crate::charts::marks::growth_arrow::{render_growth_arrows, splice_growth_arrows};
use crate::charts::marks::line_overlay::{LineOverlayRenderOutput, render_line_overlays};
use crate::charts::marks::point_marker::{
    PointMarkerProtectionObstacles, protect_primary_labels_over_point_markers,
    render_resolved_point_markers, resolve_point_markers,
};
use crate::charts::marks::reference_line::{
    AxisLineMark, ReferenceLineRelocationCtx, render_reference_lines,
    splice_reference_line_segments,
};
use crate::charts::marks::{AxisLimitKind, ChartMark, OverlayMarksOutcome, PrimaryOverlayContext};
use crate::charts::scene::{ChartError, ChartPrimitive};

/// Renders all overlay marks (`band` background fills behind series, `lineOverlay` polylines/
/// markers/value labels, `referenceLine`/`categoryLine`, `band` inline labels, `pointMarker`,
/// `growthArrow` placement, `callout`, then deferred gap-broken `growthArrow` brackets/pills,
/// primary-label backdrops, gap-broken `referenceLine`/`categoryLine` segments, and `band`
/// boundary edges) into `ctx`.
pub(super) fn render_overlay_marks(
    ctx: &mut CartesianPlotContext<'_>,
    marks: &[ChartMark],
    primary_limit_kind: AxisLimitKind,
    primary_labels: &mut [PrimaryLabelEntry],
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
    let mut line_marks = Vec::new();
    let mut point_markers = Vec::new();
    let mut growth_arrows = Vec::new();
    let mut callouts = Vec::new();
    for (mark_index, mark) in marks.iter().enumerate() {
        match mark {
            ChartMark::ReferenceLine(rl) => {
                line_marks.push((mark_index, AxisLineMark::Reference(rl)));
            }
            ChartMark::CategoryLine(cl) => {
                line_marks.push((mark_index, AxisLineMark::Category(cl)));
            }
            ChartMark::Band(band) => bands.push((mark_index, band)),
            ChartMark::PointMarker(pm) => point_markers.push((mark_index, pm)),
            ChartMark::GrowthArrow(ga) => growth_arrows.push((mark_index, ga)),
            ChartMark::Callout(co) => callouts.push((mark_index, co)),
            ChartMark::LineOverlay(lo) => line_overlays.push((mark_index, lo)),
        }
    }

    let line_overlay_label_cap: usize = line_overlays
        .iter()
        .filter(|(_, lo)| lo.show_values)
        .map(|(_, lo)| lo.values.iter().filter(|v| v.is_some()).count())
        .sum();

    // Shared hard obstacles across lineOverlay value labels, referenceLine/categoryLine, band,
    // pointMarker, growthArrow, and callout placement: extended incrementally with placed labels,
    // pills, and callout cards.
    let (mut hard_obstacles, hard_ranges) = collect_hard_obstacles_with_ranges(
        ctx,
        primary_labels,
        line_overlay_label_cap
            + line_marks.len()
            + bands.len()
            + point_markers.len()
            + growth_arrows.len()
            + callouts.len(),
    );
    let primary_obs_start = hard_obstacles.len() - primary_labels.len();

    let mut outcome = OverlayMarksOutcome::default();
    let env = MarkRenderEnv {
        plot_aabb,
        viewport_aabb,
        family_refs: &family_refs,
        primary_limit_kind,
        series_obstacles,
        overlay_ctx,
    };

    let mut primary_labels = PrimaryLabelTable::new(
        primary_labels,
        overlay_ctx.bar_label_hosts,
        primary_obs_start,
    );

    // 1. Prepend `band` fills strictly behind preset series and record deferred boundary edges.
    let mut series_clipped_end = ctx.clipped_primitives.len();
    let before_bands = ctx.clipped_primitives.len();
    let (pending_band_labels, pending_band_edges) =
        render_bands_background(ctx, &bands, &env, &mut outcome)?;
    series_clipped_end += ctx.clipped_primitives.len().saturating_sub(before_bands);
    let mut active_obstacles: Option<SeriesObstacles> = None;

    // 3. `lineOverlay` clipped polylines, clipped haloed markers (registering obstacles), capture
    //    `ref_line_insert_idx` right after `lineOverlay` markers, relocate/protect primary labels,
    //    then emit optional `showValues` unclipped labels.
    let LineOverlayRenderOutput {
        ref_line_insert_idx,
        marker_aabbs: line_overlay_markers,
        segments: line_overlay_segments,
    } = render_line_overlays(
        ctx,
        &line_overlays,
        &env,
        &mut primary_labels,
        &mut active_obstacles,
        &mut hard_obstacles,
        &mut outcome,
    )?;

    // Pre-resolve in-range `pointMarker` anchors & clamped optical AABBs before Step 4 so
    // horizontal bar-label relocation off vertical `referenceLine`s avoids `pointMarker` shapes
    // symmetrically with `callout` crown relocation (clipped shape emission and inline-label
    // placement stay in Step 6 to preserve z-order and `active_obstacles` staging).
    let (resolved_point_markers, point_marker_aabbs) =
        resolve_point_markers(ctx, &point_markers, env.plot_aabb, &mut outcome)?;
    let mut marker_obstacles = Vec::with_capacity(
        overlay_ctx.series_marker_rects.len()
            + line_overlay_markers.len()
            + point_marker_aabbs.len()
            + growth_arrows.len(),
    );
    marker_obstacles.extend_from_slice(overlay_ctx.series_marker_rects);
    marker_obstacles.extend(line_overlay_markers);
    let point_marker_obs_start = marker_obstacles.len();
    marker_obstacles.extend(point_marker_aabbs);
    let pre_arrow_marker_len = marker_obstacles.len();

    // Relocate primary bar labels off pre-resolved `pointMarker` shapes before Step 4/5/6 inline
    // labels score against `hard_obstacles`, and audit any unresolvable overlaps.
    let pre_resolved_point_markers = marker_obstacles
        .get(point_marker_obs_start..pre_arrow_marker_len)
        .unwrap_or(&[]);
    protect_primary_labels_over_point_markers(
        ctx,
        &env,
        PointMarkerProtectionObstacles {
            point_marker_aabbs: pre_resolved_point_markers,
            marker_obstacles: &marker_obstacles,
            line_overlay_segments: &line_overlay_segments,
        },
        &mut primary_labels,
        &mut hard_obstacles,
        &mut outcome,
    )?;

    // 4. Collect in-range `referenceLine` and `categoryLine` specs in `marks` declaration order,
    //    relocate crossing horizontal bar value labels inside their host bars off vertical
    //    `referenceLine`s when fewer crossings result, place inline labels, and append each full
    //    plot-span segment into `active_obstacles` right after scoring its own inline label.
    let pending_ref_lines = render_reference_lines(
        ctx,
        &line_marks,
        &env,
        ReferenceLineRelocationCtx {
            primary_labels: &mut primary_labels,
            marker_obstacles: &marker_obstacles,
        },
        &mut active_obstacles,
        &mut hard_obstacles,
        &mut outcome,
    )?;

    // 5. `band` inline labels (unclipped; band geometry stays excluded from `series_obstacles`,
    //    while prior `lineOverlay`, `referenceLine`, and `categoryLine` geometry are avoided).
    let band_own_labels = render_band_inline_labels(
        &mut PlotCanvas::from_cartesian(ctx),
        &pending_band_labels,
        bands.len(),
        env.as_canvas_env(),
        active_obstacles.as_ref().unwrap_or(env.series_obstacles),
        &mut hard_obstacles,
        &mut outcome,
    )?;

    // 6. `pointMarker` clipped shapes (clamped in-range AABBs added to `active_obstacles`)
    //    followed by `pointMarker` inline labels.
    let _ = render_resolved_point_markers(
        &mut PlotCanvas::from_cartesian(ctx),
        &resolved_point_markers,
        env.as_canvas_env(),
        &mut active_obstacles,
        &mut hard_obstacles,
        &mut outcome,
    )?;

    // 7. `growthArrow` placement (pills pushed to `outcome.mark_label_boxes` & `hard_obstacles`,
    //    bracket segments & arrowheads pushed to `active_obstacles`); primitive emission is
    //    deferred to Step 9 so bracket arms break around finalized post-callout bar labels.
    let pending_growth_arrows = render_growth_arrows(
        ctx,
        &growth_arrows,
        &env,
        primary_labels.entries,
        &mut active_obstacles,
        &mut hard_obstacles,
        &mut outcome,
    )?;
    marker_obstacles.extend_from_slice(&pending_growth_arrows.arrowhead_aabbs);
    let callout_obs_start = hard_obstacles.len();

    // 8. `callout` unclipped leaders + anchor dots + cards + text avoiding `lineOverlay`
    //    polylines/markers/labels, `referenceLine`/`categoryLine` segments, `pointMarker` shapes,
    //    `growthArrow` brackets/arrowheads/pills, and prior inline mark labels (with 3-stage
    //    bar-label routing and post-hoc Pass 3 collision audit against finalized `hard_obstacles`).
    render_callouts(
        ctx,
        &callouts,
        &env,
        CategoricalCalloutContext {
            primary_labels: &mut primary_labels,
            marker_obstacles: &marker_obstacles,
            line_overlay_segments: &line_overlay_segments,
        },
        active_obstacles.as_ref().unwrap_or(env.series_obstacles),
        CalloutHardObstacles {
            obstacles: &mut hard_obstacles,
            ranges: hard_ranges,
        },
        &mut outcome,
    )?;

    // 9. Deferred emission once all primary-label relocations (`lineOverlay`, `referenceLine`, and
    //    `callout`), inline mark label boxes, and `growthArrow` pills are finalized:
    //    (a) splice gap-broken `growthArrow` primitives into `ctx.unclipped_primitives` strictly
    //        before `callout` primitives (breaking against finalized pre-callout `hard_obstacles`
    //        and pre-arrow point-like `marker_obstacles`),
    //    (b) prepend primary-label backdrop pills at `0..0` of `ctx.unclipped_primitives`,
    //    (c) splice `referenceLine` and `categoryLine` segments at `ref_line_insert_idx` first
    //        (higher index), then
    //    (d) splice `band` boundary edges in reverse `insert_idx` order preserving exact
    //        `[fill_0, edges_0..., fill_1, edges_1..., series...]` z-order behind series.
    let growth_arrow_hard = hard_obstacles
        .get(..callout_obs_start)
        .unwrap_or(&hard_obstacles);
    let growth_arrow_markers = marker_obstacles
        .get(..pre_arrow_marker_len)
        .unwrap_or(&marker_obstacles);
    splice_growth_arrows(
        ctx,
        pending_growth_arrows,
        growth_arrow_hard,
        growth_arrow_markers,
    )?;

    let mut queued_backdrops: Vec<ChartPrimitive> = Vec::new();
    primary_labels.emit_backdrops(&mut queued_backdrops, ctx.theme.callout_fill)?;
    if !queued_backdrops.is_empty() {
        ctx.unclipped_primitives.splice(0..0, queued_backdrops);
    }
    splice_reference_line_segments(
        &mut ctx.clipped_primitives,
        ref_line_insert_idx,
        pending_ref_lines,
        env.plot_aabb,
        primary_labels.entries.iter().map(|entry| &entry.rect),
        &outcome.mark_label_boxes,
    )?;
    let before_band_edges = ctx.clipped_primitives.len();
    splice_band_edge_segments(
        &mut ctx.clipped_primitives,
        &pending_band_edges,
        &band_own_labels,
        env.plot_aabb,
        primary_labels.entries.iter().map(|entry| &entry.rect),
        &outcome.mark_label_boxes,
    )?;
    series_clipped_end += ctx
        .clipped_primitives
        .len()
        .saturating_sub(before_band_edges);
    ctx.series_clipped_end = Some(series_clipped_end);

    Ok(outcome)
}
