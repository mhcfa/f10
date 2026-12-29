//! Pass 4 `ChartScene -> tiny-skia` rasterizer with per-`NodeId` `PreShapedChartText` caching,
//! 5-tier chart override specificity lattice, left-to-right `WipeReveal`, and progressive
//! multi-primitive `StrokeReveal`.

use indexmap::IndexMap;
use tiny_skia::{FillRule, Path, PathBuilder, Stroke, Transform};

use crate::charts::tag::ChartGeometryAnchor;
use crate::charts::{
    ChartPart, ChartPrimitive, ChartScene, ChartStroke, ChartTag, ChartTarget, ChartText,
    PathCommand,
};
use crate::compiler::bind::BoundStrokeSide;
use crate::compiler::emit::common::stroke_dash_pattern;
use crate::compiler::emit::frame::{
    StrokeReveal, Transform2D, ValidatedChartOverrides, ValidatedTargetOverride, WipeBounds,
};
use crate::compiler::emit::raster::paint::{
    RenderTarget, build_transform_2d, circle_path, make_skia_stroke, resolve_anchor_point,
    rounded_rect_path, solid_paint, transform_bbox_corners,
};
use crate::compiler::emit::raster::stroke::{
    DashedPathCache, ParsedSubpath, append_revealed_subpath, late_fade_opacity, parse_path,
    project_point_onto_subpaths,
};
use crate::compiler::emit::raster::text::{GlyphOutlineCache, draw_shaped_glyph_run};
use crate::compiler::inspect::chart::{
    BboxAccum, PreShapedChartText, compute_primitives_bbox, container_targets_for,
    count_chart_texts, include_chart_text_fallback_bounds, preshape_chart_scene,
};
use crate::error::{EmitTarget, F10Error};
use crate::fonts::FontSet;
use crate::geometry::{Point, Pt, Rect};
use crate::id::NodeId;
use crate::spec::Rgba;

const STUB_EPS_PT: f64 = 1e-6;

#[derive(Clone, Copy)]
pub(super) struct ChartOrigin {
    pub(super) node_id: NodeId,
    pub(super) ox: f64,
    pub(super) oy: f64,
}

/// Borrowed paint context for rendering a single `ChartScene` into a `RenderTarget`.
pub(super) struct ChartRasterContext<'a> {
    pub fonts: &'a FontSet,
    pub glyph_cache: &'a mut GlyphOutlineCache,
    pub chart_texts: &'a mut IndexMap<NodeId, Vec<Option<PreShapedChartText>>>,
    pub dashed_paths: &'a mut DashedPathCache,
    pub overrides: Option<&'a ValidatedChartOverrides>,
}

/// Pre-collected multi-primitive stroke chain keyed by `(ChartTarget, ChartPart)`.
struct ChartStrokeChain {
    reveal: StrokeReveal,
    subpaths: Vec<ParsedSubpath>,
    subpath_starts: Vec<f64>,
    prim_subpath_ranges: Vec<(usize, usize)>,
    total_len: f64,
    prim_cursor: usize,
}

struct ChartDrawState<'a> {
    fonts: &'a FontSet,
    glyph_cache: &'a mut GlyphOutlineCache,
    dashed_paths: &'a mut DashedPathCache,
    pre_shaped: &'a [Option<PreShapedChartText>],
    text_cursor: usize,
    origin: ChartOrigin,
    plot_box: Rect,
    overrides: Option<&'a ValidatedChartOverrides>,
    stroke_chains: IndexMap<(ChartTarget, ChartPart), ChartStrokeChain>,
}

/// Ensures `chart_texts` has pre-shaped entries cached for `node_id`.
pub(super) fn ensure_chart_preshaped(
    chart_texts: &mut IndexMap<NodeId, Vec<Option<PreShapedChartText>>>,
    node_id: NodeId,
    scene: &ChartScene,
    fonts: &FontSet,
) {
    if !chart_texts.contains_key(&node_id) {
        let preshaped = preshape_chart_scene(scene, fonts);
        chart_texts.insert(node_id, preshaped);
    }
}

/// Paints a laid-out `ChartScene` translated to page-local `(origin_x, origin_y)`, lazily
/// caching pre-shaped `ChartText` leaves per `NodeId` on `ctx.chart_texts`.
pub(super) fn paint_chart_scene(
    target: &mut RenderTarget<'_>,
    ctx: &mut ChartRasterContext<'_>,
    node_id: NodeId,
    origin_x: f32,
    origin_y: f32,
    scene: &ChartScene,
) -> Result<(), F10Error> {
    if !origin_x.is_finite() || !origin_y.is_finite() {
        return Err(F10Error::RasterEmitFailed {
            reason: format!("non-finite chart origin ({origin_x}, {origin_y}) for node {node_id}"),
        });
    }
    if !scene.viewport.width().get().is_finite() || !scene.viewport.height().get().is_finite() {
        return Err(F10Error::RasterEmitFailed {
            reason: format!("non-finite chart viewport for node {node_id}"),
        });
    }
    if scene.primitives.is_empty() {
        return Ok(());
    }

    ensure_chart_preshaped(ctx.chart_texts, node_id, scene, ctx.fonts);

    let pre_shaped = ctx
        .chart_texts
        .get(&node_id)
        .map(Vec::as_slice)
        .unwrap_or(&[]);
    let origin = ChartOrigin {
        node_id,
        ox: f64::from(origin_x),
        oy: f64::from(origin_y),
    };
    let active_overrides = ctx.overrides.filter(|ov| ov.has_active);
    let stroke_chains = match active_overrides {
        Some(ov) => precollect_stroke_chains(origin, &scene.primitives, ov)?,
        None => IndexMap::new(),
    };

    let mut state = ChartDrawState {
        fonts: ctx.fonts,
        glyph_cache: ctx.glyph_cache,
        dashed_paths: ctx.dashed_paths,
        pre_shaped,
        text_cursor: 0,
        origin,
        plot_box: scene.plot_box,
        overrides: active_overrides,
        stroke_chains,
    };

    paint_primitives(target, &mut state, &scene.primitives, None)
}

fn count_stroke_prims(primitives: &[ChartPrimitive]) -> usize {
    let mut count = 0_usize;
    for primitive in primitives {
        match primitive {
            ChartPrimitive::Line { .. } => count += 1,
            ChartPrimitive::Path {
                stroke: Some(_), ..
            } => count += 1,
            ChartPrimitive::ClipRect { children, .. } | ChartPrimitive::Tagged { children, .. } => {
                count += count_stroke_prims(children);
            }
            ChartPrimitive::Rect { .. }
            | ChartPrimitive::Path { stroke: None, .. }
            | ChartPrimitive::Polygon { .. }
            | ChartPrimitive::Circle { .. }
            | ChartPrimitive::Text(_) => {}
        }
    }
    count
}

fn collect_subtree_chain_prim_counts(
    primitives: &[ChartPrimitive],
    active_key: Option<&(ChartTarget, ChartPart)>,
    stroke_chains: &IndexMap<(ChartTarget, ChartPart), ChartStrokeChain>,
    counts: &mut IndexMap<(ChartTarget, ChartPart), usize>,
) {
    if stroke_chains.is_empty() {
        return;
    }
    if let Some(key) = active_key {
        let n = count_stroke_prims(primitives);
        if n > 0 {
            *counts.entry(key.clone()).or_insert(0) += n;
        }
        return;
    }
    for prim in primitives {
        match prim {
            ChartPrimitive::ClipRect { children, .. } => {
                collect_subtree_chain_prim_counts(children, None, stroke_chains, counts);
            }
            ChartPrimitive::Tagged { tag, children } => {
                if let ChartTag::Target { target, part, .. } = tag
                    && matches!(
                        part,
                        ChartPart::Stroke | ChartPart::Connector | ChartPart::Leader
                    )
                {
                    let key = (target.clone(), *part);
                    if stroke_chains.contains_key(&key) {
                        let n = count_stroke_prims(children);
                        if n > 0 {
                            *counts.entry(key).or_insert(0) += n;
                        }
                        continue;
                    }
                }
                collect_subtree_chain_prim_counts(children, None, stroke_chains, counts);
            }
            ChartPrimitive::Rect { .. }
            | ChartPrimitive::Line { .. }
            | ChartPrimitive::Path { .. }
            | ChartPrimitive::Polygon { .. }
            | ChartPrimitive::Circle { .. }
            | ChartPrimitive::Text(_) => {}
        }
    }
}

// ============================================================================
// 5-tier chart specificity lattice & multi-primitive stroke chain pre-collector
// ============================================================================

#[derive(Default)]
pub(super) struct ResolvedChartTagOverride {
    pub(super) opacity: f32,
    pub(super) transforms: Vec<Transform2D>,
    pub(super) target_wipe_progress: Option<f32>,
    pub(super) plot_box_wipe_progress: Option<f32>,
    pub(super) stroke_reveal: Option<StrokeReveal>,
    pub(super) has_singular_transform: bool,
}

impl ResolvedChartTagOverride {
    fn is_resting_identity(&self) -> bool {
        self.opacity == 1.0
            && self.transforms.is_empty()
            && self.target_wipe_progress.is_none()
            && self.plot_box_wipe_progress.is_none()
            && self.stroke_reveal.is_none_or(|sr| sr.is_resting_identity())
            && !self.has_singular_transform
    }

    pub(super) fn has_zero_wipe(&self) -> bool {
        self.target_wipe_progress.is_some_and(|p| p <= 0.0)
            || self.plot_box_wipe_progress.is_some_and(|p| p <= 0.0)
    }

    fn apply_tier(&mut self, ov: &ValidatedTargetOverride) {
        if let Some(op) = ov.opacity {
            self.opacity = op;
        }
        if let Some(tr) = ov.transform {
            if tr.is_singular() {
                self.has_singular_transform = true;
            } else if !tr.is_identity() {
                self.transforms.push(tr);
            }
        }
        if let Some(w) = ov.wipe
            && w.progress < 1.0
        {
            let slot = match w.bounds {
                WipeBounds::Target => &mut self.target_wipe_progress,
                WipeBounds::PlotBox => &mut self.plot_box_wipe_progress,
            };
            *slot = Some(match *slot {
                Some(existing) => existing.min(w.progress),
                None => w.progress,
            });
        }
        if let Some(sr) = ov.stroke_reveal {
            self.stroke_reveal = Some(sr);
        }
    }
}

pub(super) fn resolve_chart_tag_override(
    ov: &ValidatedChartOverrides,
    tag: &ChartTag,
) -> ResolvedChartTagOverride {
    let mut resolved = ResolvedChartTagOverride {
        opacity: 1.0,
        ..ResolvedChartTagOverride::default()
    };

    // Tier 1: ChartRole
    if let Some(role_ov) = ov.role_override(tag.role()) {
        resolved.apply_tier(role_ov);
    }

    if let ChartTag::Target { target, part, .. } = tag {
        let containers = container_targets_for(target, &ov.sankey_node_stage);

        // Tier 2: Container ChartTarget with part: None
        for c in &containers {
            if let Some(c_ov) = ov.target_overrides.get(&(c.clone(), None)) {
                resolved.apply_tier(c_ov);
            }
        }
        // Tier 3: Container ChartTarget with part: Some(part)
        for c in &containers {
            if let Some(c_ov) = ov.target_overrides.get(&(c.clone(), Some(*part))) {
                resolved.apply_tier(c_ov);
            }
        }
        // Tier 4: Exact ChartTarget with part: None
        if let Some(t_ov) = ov.target_overrides.get(&(target.clone(), None)) {
            resolved.apply_tier(t_ov);
        }
        // Tier 5: Exact ChartTarget with part: Some(part)
        if let Some(tp_ov) = ov.target_overrides.get(&(target.clone(), Some(*part))) {
            resolved.apply_tier(tp_ov);
        }
    }

    resolved
}

/// Resolves the governing `StrokeReveal` for `(target, part)` (used for `Arrowhead` and `Marker`
/// querying their paired `ChartPart::Stroke`).
pub(super) fn resolve_paired_stroke_reveal(
    ov: &ValidatedChartOverrides,
    target: &ChartTarget,
) -> Option<StrokeReveal> {
    let synthetic = ChartTag::target(target.clone(), ChartPart::Stroke, None);
    resolve_chart_tag_override(ov, &synthetic)
        .stroke_reveal
        .filter(|sr| !sr.is_resting_identity())
}

fn precollect_stroke_chains(
    origin: ChartOrigin,
    primitives: &[ChartPrimitive],
    ov: &ValidatedChartOverrides,
) -> Result<IndexMap<(ChartTarget, ChartPart), ChartStrokeChain>, F10Error> {
    let has_any_stroke_reveal = ov
        .target_overrides
        .values()
        .any(|t| t.stroke_reveal.is_some_and(|sr| !sr.is_resting_identity()));
    if !has_any_stroke_reveal {
        return Ok(IndexMap::new());
    }

    let mut chains: IndexMap<(ChartTarget, ChartPart), ChartStrokeChain> = IndexMap::new();
    collect_stroke_chain_prims(origin, primitives, ov, &mut chains)?;

    for chain in chains.values_mut() {
        let mut acc = 0.0_f64;
        chain.subpath_starts.clear();
        for sp in &chain.subpaths {
            chain.subpath_starts.push(acc);
            acc += sp.total_len;
        }
        chain.total_len = acc;
    }

    Ok(chains)
}

fn collect_stroke_chain_prims(
    origin: ChartOrigin,
    primitives: &[ChartPrimitive],
    ov: &ValidatedChartOverrides,
    chains: &mut IndexMap<(ChartTarget, ChartPart), ChartStrokeChain>,
) -> Result<(), F10Error> {
    for prim in primitives {
        match prim {
            ChartPrimitive::ClipRect { children, .. } => {
                collect_stroke_chain_prims(origin, children, ov, chains)?;
            }
            ChartPrimitive::Tagged { tag, children } => {
                if let ChartTag::Target { target, part, .. } = tag
                    && matches!(
                        part,
                        ChartPart::Stroke | ChartPart::Connector | ChartPart::Leader
                    )
                {
                    let resolved = resolve_chart_tag_override(ov, tag);
                    if let Some(sr) = resolved
                        .stroke_reveal
                        .filter(|sr| !sr.is_resting_identity())
                    {
                        let key = (target.clone(), *part);
                        let chain = chains.entry(key).or_insert_with(|| ChartStrokeChain {
                            reveal: sr,
                            subpaths: Vec::new(),
                            subpath_starts: Vec::new(),
                            prim_subpath_ranges: Vec::new(),
                            total_len: 0.0,
                            prim_cursor: 0,
                        });
                        append_chain_primitives(origin, children, chain)?;
                        continue;
                    }
                }
                collect_stroke_chain_prims(origin, children, ov, chains)?;
            }
            ChartPrimitive::Rect { .. }
            | ChartPrimitive::Line { .. }
            | ChartPrimitive::Path { .. }
            | ChartPrimitive::Polygon { .. }
            | ChartPrimitive::Circle { .. }
            | ChartPrimitive::Text(_) => {}
        }
    }
    Ok(())
}

fn append_chain_primitives(
    origin: ChartOrigin,
    primitives: &[ChartPrimitive],
    chain: &mut ChartStrokeChain,
) -> Result<(), F10Error> {
    for prim in primitives {
        match prim {
            ChartPrimitive::Line { start, end, .. } => {
                let start_idx = chain.subpaths.len();
                let label = format!("chart line (node {})", origin.node_id);
                let (x1, y1) = translate_point(origin, *start, &label)?;
                let (x2, y2) = translate_point(origin, *end, &label)?;
                if x1 != x2 || y1 != y2 {
                    let mut pb = PathBuilder::new();
                    pb.move_to(x1, y1);
                    pb.line_to(x2, y2);
                    if let Some(path) = pb.finish() {
                        chain.subpaths.extend(parse_path(&path).subpaths);
                    }
                }
                chain
                    .prim_subpath_ranges
                    .push((start_idx, chain.subpaths.len()));
            }
            ChartPrimitive::Path {
                commands,
                stroke: Some(_),
                ..
            } => {
                let start_idx = chain.subpaths.len();
                if let Some(path) = build_chart_path(origin, commands)? {
                    chain.subpaths.extend(parse_path(&path).subpaths);
                }
                chain
                    .prim_subpath_ranges
                    .push((start_idx, chain.subpaths.len()));
            }
            ChartPrimitive::ClipRect { children, .. } | ChartPrimitive::Tagged { children, .. } => {
                append_chain_primitives(origin, children, chain)?;
            }
            ChartPrimitive::Rect { .. }
            | ChartPrimitive::Path { stroke: None, .. }
            | ChartPrimitive::Polygon { .. }
            | ChartPrimitive::Circle { .. }
            | ChartPrimitive::Text(_) => {}
        }
    }
    Ok(())
}

// ============================================================================
// Active tagged primitive traversal
// ============================================================================

fn paint_primitives(
    target: &mut RenderTarget<'_>,
    state: &mut ChartDrawState<'_>,
    primitives: &[ChartPrimitive],
    active_stroke_chain: Option<&(ChartTarget, ChartPart)>,
) -> Result<(), F10Error> {
    let origin = state.origin;
    for primitive in primitives {
        match primitive {
            ChartPrimitive::Rect {
                rect,
                radius,
                fill,
                stroke,
            } => {
                paint_chart_rect(target, origin, *rect, *radius, *fill, *stroke)?;
            }
            ChartPrimitive::Line { start, end, stroke } => {
                if let Some(key) = active_stroke_chain {
                    paint_chart_line_revealed(target, state, key, *stroke)?;
                } else {
                    paint_chart_line(target, origin, *start, *end, *stroke)?;
                }
            }
            ChartPrimitive::Path {
                commands,
                fill,
                stroke,
            } => {
                if let Some(key) = active_stroke_chain
                    && let Some(st) = *stroke
                {
                    if let Some(fill_rgba) = *fill
                        && let Some(path) = build_chart_path(origin, commands)?
                    {
                        let paint = solid_paint(fill_rgba);
                        target.fill_path_in_page(&path, &paint, FillRule::Winding);
                    }
                    paint_chart_path_revealed(target, state, key, st)?;
                } else {
                    paint_chart_path(target, origin, commands, *fill, *stroke)?;
                }
            }
            ChartPrimitive::Polygon {
                points,
                fill,
                stroke,
            } => {
                paint_chart_polygon(target, origin, points, *fill, *stroke)?;
            }
            ChartPrimitive::Circle {
                center,
                radius,
                fill,
                stroke,
            } => {
                paint_chart_circle(target, origin, *center, *radius, *fill, *stroke)?;
            }
            ChartPrimitive::ClipRect { rect, children } => {
                paint_chart_clip_rect(target, state, *rect, children, active_stroke_chain)?;
            }
            ChartPrimitive::Text(chart_text) => {
                let slot_idx = state.text_cursor;
                state.text_cursor += 1;
                let pre = state.pre_shaped.get(slot_idx).and_then(Option::as_ref);
                paint_chart_text(
                    target,
                    state.fonts,
                    state.glyph_cache,
                    origin,
                    chart_text,
                    pre,
                )?;
            }
            ChartPrimitive::Tagged { tag, children } => {
                if state.overrides.is_none() {
                    paint_primitives(target, state, children, active_stroke_chain)?;
                } else {
                    paint_chart_tagged(target, state, tag, children)?;
                }
            }
        }
    }
    Ok(())
}

fn paint_chart_tagged(
    target: &mut RenderTarget<'_>,
    state: &mut ChartDrawState<'_>,
    tag: &ChartTag,
    children: &[ChartPrimitive],
) -> Result<(), F10Error> {
    let Some(ov) = state.overrides else {
        return paint_primitives(target, state, children, None);
    };

    let mut resolved = resolve_chart_tag_override(ov, tag);
    let mut active_chain: Option<(ChartTarget, ChartPart)> = None;

    if let ChartTag::Target {
        target: chart_target,
        part,
        anchor,
    } = tag
    {
        match part {
            ChartPart::Stroke | ChartPart::Connector | ChartPart::Leader => {
                let key = (chart_target.clone(), *part);
                if state.stroke_chains.contains_key(&key) {
                    active_chain = Some(key);
                }
            }
            ChartPart::Arrowhead => {
                if let Some(sr) = resolve_paired_stroke_reveal(ov, chart_target) {
                    resolved.opacity *= late_fade_opacity(sr.progress);
                }
            }
            ChartPart::Marker => {
                if let Some(sr) = resolve_paired_stroke_reveal(ov, chart_target) {
                    let visible =
                        evaluate_marker_along_stroke(state, chart_target, *anchor, sr.progress);
                    if !visible {
                        resolved.opacity = 0.0;
                    }
                }
            }
            ChartPart::Shape | ChartPart::Label | ChartPart::Backdrop => {}
        }
    }

    if resolved.is_resting_identity() && active_chain.is_none() {
        return paint_primitives(target, state, children, None);
    }

    let expected_text_cursor = state.text_cursor + count_chart_texts(children);
    let mut expected_prim_cursors: IndexMap<(ChartTarget, ChartPart), usize> = IndexMap::new();
    if !state.stroke_chains.is_empty() {
        let mut counts = IndexMap::new();
        collect_subtree_chain_prim_counts(
            children,
            active_chain.as_ref(),
            &state.stroke_chains,
            &mut counts,
        );
        for (key, delta) in counts {
            if let Some(chain) = state.stroke_chains.get(&key) {
                expected_prim_cursors.insert(key, chain.prim_cursor + delta);
            }
        }
    }

    if resolved.opacity <= 0.0 || resolved.has_singular_transform || resolved.has_zero_wipe() {
        state.text_cursor = expected_text_cursor;
        for (key, expected) in expected_prim_cursors {
            if let Some(chain) = state.stroke_chains.get_mut(&key) {
                chain.prim_cursor = expected;
            }
        }
        return Ok(());
    }

    let ox = state.origin.ox as f32;
    let oy = state.origin.oy as f32;
    let needs_bbox = resolved.opacity < 1.0
        || !resolved.transforms.is_empty()
        || resolved.target_wipe_progress.is_some()
        || resolved.plot_box_wipe_progress.is_some();
    let subtree_bbox = if needs_bbox {
        let mut cursor = state.text_cursor;
        compute_primitives_bbox(ox, oy, children, state.pre_shaped, &mut cursor)
    } else {
        None
    };

    let chart_anchor = match tag {
        ChartTag::Chrome(_) => None,
        ChartTag::Target { anchor, .. } => anchor.map(|a| (a, ox, oy)),
    };

    let draw_inner =
        |t: &mut RenderTarget<'_>, st: &mut ChartDrawState<'_>| -> Result<(), F10Error> {
            paint_primitives(t, st, children, active_chain.as_ref())
        };

    let apply_opacity =
        |t: &mut RenderTarget<'_>, st: &mut ChartDrawState<'_>| -> Result<(), F10Error> {
            if resolved.opacity < 1.0 {
                let Some(bbox) = subtree_bbox else {
                    return Ok(());
                };
                t.with_opacity_layer(resolved.opacity, bbox, |lt| draw_inner(lt, st))
            } else {
                draw_inner(t, st)
            }
        };

    let apply_wipe = |t: &mut RenderTarget<'_>,
                      st: &mut ChartDrawState<'_>|
     -> Result<(), F10Error> {
        if resolved.target_wipe_progress.is_none() && resolved.plot_box_wipe_progress.is_none() {
            return apply_opacity(t, st);
        }
        let Some([sub_min_x, sub_min_y, sub_max_x, sub_max_y]) = subtree_bbox else {
            return Ok(());
        };
        let sub_w = sub_max_x - sub_min_x;
        let sub_h = sub_max_y - sub_min_y;
        if !sub_w.is_finite() || !sub_h.is_finite() || sub_w <= 0.0 || sub_h <= 0.0 {
            return Ok(());
        }

        let (clip_x0, clip_w) = match (
            resolved.target_wipe_progress,
            resolved.plot_box_wipe_progress,
        ) {
            (Some(tp), None) => {
                if tp <= 0.0 {
                    return Ok(());
                }
                (sub_min_x, sub_w * tp.clamp(0.0, 1.0))
            }
            (target_opt, Some(pp)) => {
                if pp <= 0.0 {
                    return Ok(());
                }
                let plot_w = st.plot_box.width().get();
                if !plot_w.is_finite() || plot_w <= 0.0 {
                    return Ok(());
                }
                let plot_x0_f64 = st.origin.ox + f64::from(st.plot_box.x().get());
                let plot_x0 = plot_x0_f64 as f32;
                let plot_x1 =
                    (plot_x0_f64 + f64::from(plot_w) * f64::from(pp.clamp(0.0, 1.0))) as f32;
                if !plot_x0.is_finite() || !plot_x1.is_finite() {
                    return Ok(());
                }
                let target_x1 = match target_opt {
                    Some(tp) => {
                        if tp <= 0.0 {
                            return Ok(());
                        }
                        sub_min_x + sub_w * tp.clamp(0.0, 1.0)
                    }
                    None => sub_max_x,
                };
                let clip_x0 = sub_min_x.max(plot_x0);
                let clip_x1 = target_x1.min(plot_x1);
                (clip_x0, clip_x1 - clip_x0)
            }
            (None, None) => return apply_opacity(t, st),
        };
        if !clip_w.is_finite() || clip_w <= 0.0 {
            return Ok(());
        }
        let Some(path) = rounded_rect_path(clip_x0, sub_min_y, clip_w, sub_h, 0.0) else {
            return Ok(());
        };
        let page_ts = t.page_transform();
        t.with_clip_path(&path, FillRule::Winding, page_ts, |wt| {
            apply_opacity(wt, st)
        })
    };

    let result = if resolved.transforms.is_empty() {
        apply_wipe(target, state)
    } else {
        let bbox = subtree_bbox.unwrap_or([ox, oy, ox, oy]);
        let (composed, unsnap) = compose_chart_transforms(&resolved.transforms, bbox, chart_anchor);
        target.with_page_transform(composed, unsnap, |tt| apply_wipe(tt, state))
    };
    result?;

    // Unconditionally restore expected cursors after `Ok(())` so early culls inside
    // `with_opacity_layer`, `apply_wipe`, or `subtree_bbox == None` can never drift subsequent
    // `ChartPrimitive::Text` slots or stroke-chain primitives.
    state.text_cursor = expected_text_cursor;
    for (key, expected) in expected_prim_cursors {
        if let Some(chain) = state.stroke_chains.get_mut(&key) {
            chain.prim_cursor = expected;
        }
    }
    Ok(())
}

fn evaluate_marker_along_stroke(
    state: &ChartDrawState<'_>,
    target: &ChartTarget,
    anchor: Option<ChartGeometryAnchor>,
    progress: f32,
) -> bool {
    if progress <= 0.0 {
        return false;
    }
    if progress >= 1.0 {
        return true;
    }
    let Some(chain) = state
        .stroke_chains
        .get(&(target.clone(), ChartPart::Stroke))
    else {
        return true;
    };
    let Some(ChartGeometryAnchor::Center(center)) = anchor else {
        return progress >= 1.0;
    };
    let m_pt = (
        state.origin.ox + f64::from(center.x.get()),
        state.origin.oy + f64::from(center.y.get()),
    );
    let Some((sp_idx, s_on_sp)) = project_point_onto_subpaths(m_pt, &chain.subpaths) else {
        return false;
    };
    let s_m = chain.subpath_starts.get(sp_idx).copied().unwrap_or(0.0) + s_on_sp;
    let d = f64::from(progress) * chain.total_len;
    d + 1e-4 >= s_m
}

fn paint_chart_line_revealed(
    target: &mut RenderTarget<'_>,
    state: &mut ChartDrawState<'_>,
    key: &(ChartTarget, ChartPart),
    stroke: ChartStroke,
) -> Result<(), F10Error> {
    paint_chart_chain_entry_revealed(target, state, key, stroke)
}

fn paint_chart_path_revealed(
    target: &mut RenderTarget<'_>,
    state: &mut ChartDrawState<'_>,
    key: &(ChartTarget, ChartPart),
    stroke: ChartStroke,
) -> Result<(), F10Error> {
    paint_chart_chain_entry_revealed(target, state, key, stroke)
}

fn paint_chart_chain_entry_revealed(
    target: &mut RenderTarget<'_>,
    state: &mut ChartDrawState<'_>,
    key: &(ChartTarget, ChartPart),
    stroke: ChartStroke,
) -> Result<(), F10Error> {
    let Some(chain) = state.stroke_chains.get_mut(key) else {
        return Ok(());
    };
    let prim_idx = chain.prim_cursor;
    chain.prim_cursor += 1;
    let Some(&(sp_start, sp_end)) = chain.prim_subpath_ranges.get(prim_idx) else {
        return Ok(());
    };
    if sp_start >= sp_end || chain.reveal.progress <= 0.0 {
        return Ok(());
    }

    let (skia_stroke, stroke_color) = make_chart_stroke(stroke)?;
    let paint = solid_paint(stroke_color);

    if chain.reveal.progress >= 1.0 {
        let mut pb = PathBuilder::new();
        for sp in &chain.subpaths[sp_start..sp_end] {
            if let Some(full) = sp.to_skia_path() {
                pb.push_path(&full);
            }
        }
        if let Some(path) = pb.finish() {
            target.stroke_path_in_page(&path, &paint, &skia_stroke);
        }
        return Ok(());
    }

    let pattern = stroke_dash_pattern(stroke.style, stroke.width.get(), EmitTarget::Raster)?;
    let dash = pattern.as_ref().map(|pat| (pat.as_slice(), 0.0_f32));
    let page_ts = target.page_transform();
    let mut pb = PathBuilder::new();

    let total_budget = f64::from(chain.reveal.progress) * chain.total_len;
    for sp_idx in sp_start..sp_end {
        let sp = &chain.subpaths[sp_idx];
        let start_s = chain.subpath_starts[sp_idx];
        let local_d = (total_budget - start_s).clamp(0.0, sp.total_len);
        if local_d > STUB_EPS_PT {
            append_revealed_subpath(sp, local_d, dash, &page_ts, state.dashed_paths, &mut pb);
        }
    }

    if let Some(truncated) = pb.finish() {
        let mut solid_stroke = skia_stroke;
        solid_stroke.dash = None;
        target.stroke_path_in_page(&truncated, &paint, &solid_stroke);
    }
    Ok(())
}

// ============================================================================
// Resting primitive painters
// ============================================================================

pub(super) fn paint_chart_rect(
    target: &mut RenderTarget<'_>,
    origin: ChartOrigin,
    rect: Rect,
    radius: Pt,
    fill: Option<Rgba>,
    stroke: Option<ChartStroke>,
) -> Result<(), F10Error> {
    let x = (origin.ox + f64::from(rect.x().get())) as f32;
    let y = (origin.oy + f64::from(rect.y().get())) as f32;
    let w = rect.width().get();
    let h = rect.height().get();
    let r = radius.get();
    if !x.is_finite() || !y.is_finite() || !w.is_finite() || !h.is_finite() || !r.is_finite() {
        return Err(F10Error::RasterEmitFailed {
            reason: format!(
                "chart rect ({x}, {y}, {w} x {h}) for node {} overflows coordinate space",
                origin.node_id
            ),
        });
    }
    if w <= 0.0 || h <= 0.0 || (fill.is_none() && stroke.is_none()) {
        return Ok(());
    }

    let skia_stroke = make_optional_chart_stroke(stroke)?;
    let Some(path) = rounded_rect_path(x, y, w, h, r) else {
        return Err(F10Error::RasterEmitFailed {
            reason: format!(
                "failed to build chart rect path ({x}, {y}, {w} x {h}) for node {}",
                origin.node_id
            ),
        });
    };
    draw_filled_and_stroked_path(target, &path, fill, skia_stroke);
    Ok(())
}

pub(super) fn paint_chart_line(
    target: &mut RenderTarget<'_>,
    origin: ChartOrigin,
    start: Point,
    end: Point,
    stroke: ChartStroke,
) -> Result<(), F10Error> {
    let label = format!("chart line (node {})", origin.node_id);
    let (x1, y1) = translate_point(origin, start, &label)?;
    let (x2, y2) = translate_point(origin, end, &label)?;
    let (skia_stroke, stroke_color) = make_chart_stroke(stroke)?;
    if x1 == x2 && y1 == y2 {
        return Ok(());
    }
    let mut pb = PathBuilder::new();
    pb.move_to(x1, y1);
    pb.line_to(x2, y2);
    let Some(path) = pb.finish() else {
        return Err(F10Error::RasterEmitFailed {
            reason: format!(
                "failed to build chart line path for node {}",
                origin.node_id
            ),
        });
    };
    let paint = solid_paint(stroke_color);
    target.stroke_path_in_page(&path, &paint, &skia_stroke);
    Ok(())
}

pub(super) fn build_chart_path(
    origin: ChartOrigin,
    commands: &[PathCommand],
) -> Result<Option<Path>, F10Error> {
    if commands.is_empty() {
        return Ok(None);
    }
    let label = format!("chart path (node {})", origin.node_id);
    let mut pb = PathBuilder::new();
    for cmd in commands {
        match *cmd {
            PathCommand::MoveTo(pt) => {
                let (x, y) = translate_point(origin, pt, &label)?;
                pb.move_to(x, y);
            }
            PathCommand::LineTo(pt) => {
                let (x, y) = translate_point(origin, pt, &label)?;
                pb.line_to(x, y);
            }
            PathCommand::CubicTo { ctrl1, ctrl2, to } => {
                let (c1x, c1y) = translate_point(origin, ctrl1, &label)?;
                let (c2x, c2y) = translate_point(origin, ctrl2, &label)?;
                let (tx, ty) = translate_point(origin, to, &label)?;
                pb.cubic_to(c1x, c1y, c2x, c2y, tx, ty);
            }
            PathCommand::Close => {
                pb.close();
            }
        }
    }
    Ok(pb.finish())
}

pub(super) fn paint_chart_path(
    target: &mut RenderTarget<'_>,
    origin: ChartOrigin,
    commands: &[PathCommand],
    fill: Option<Rgba>,
    stroke: Option<ChartStroke>,
) -> Result<(), F10Error> {
    if commands.is_empty() || (fill.is_none() && stroke.is_none()) {
        return Ok(());
    }

    let skia_stroke = make_optional_chart_stroke(stroke)?;
    let Some(path) = build_chart_path(origin, commands)? else {
        return Ok(());
    };
    draw_filled_and_stroked_path(target, &path, fill, skia_stroke);
    Ok(())
}

pub(super) fn paint_chart_polygon(
    target: &mut RenderTarget<'_>,
    origin: ChartOrigin,
    points: &[Point],
    fill: Option<Rgba>,
    stroke: Option<ChartStroke>,
) -> Result<(), F10Error> {
    if points.is_empty() || (fill.is_none() && stroke.is_none()) {
        return Ok(());
    }

    let label = format!("chart polygon (node {})", origin.node_id);
    let skia_stroke = make_optional_chart_stroke(stroke)?;
    let mut pb = PathBuilder::new();
    for (idx, &pt) in points.iter().enumerate() {
        let (x, y) = translate_point(origin, pt, &label)?;
        if idx == 0 {
            pb.move_to(x, y);
        } else {
            pb.line_to(x, y);
        }
    }
    if points.len() < 3 {
        return Ok(());
    }
    pb.close();
    let Some(path) = pb.finish() else {
        return Ok(());
    };
    draw_filled_and_stroked_path(target, &path, fill, skia_stroke);
    Ok(())
}

pub(super) fn paint_chart_circle(
    target: &mut RenderTarget<'_>,
    origin: ChartOrigin,
    center: Point,
    radius: Pt,
    fill: Option<Rgba>,
    stroke: Option<ChartStroke>,
) -> Result<(), F10Error> {
    let label = format!("chart circle (node {})", origin.node_id);
    let (cx, cy) = translate_point(origin, center, &label)?;
    let r = radius.get();
    if !r.is_finite() || r < 0.0 {
        return Err(F10Error::RasterEmitFailed {
            reason: format!(
                "invalid chart circle radius ({r}) for node {}",
                origin.node_id
            ),
        });
    }
    if r == 0.0 || (fill.is_none() && stroke.is_none()) {
        return Ok(());
    }

    let skia_stroke = make_optional_chart_stroke(stroke)?;
    let Some(path) = circle_path(cx, cy, r) else {
        return Err(F10Error::RasterEmitFailed {
            reason: format!(
                "failed to build chart circle path ({cx}, {cy}, r={r}) for node {}",
                origin.node_id
            ),
        });
    };
    draw_filled_and_stroked_path(target, &path, fill, skia_stroke);
    Ok(())
}

fn paint_chart_clip_rect(
    target: &mut RenderTarget<'_>,
    state: &mut ChartDrawState<'_>,
    rect: Rect,
    children: &[ChartPrimitive],
    active_stroke_chain: Option<&(ChartTarget, ChartPart)>,
) -> Result<(), F10Error> {
    let origin = state.origin;
    let x = (origin.ox + f64::from(rect.x().get())) as f32;
    let y = (origin.oy + f64::from(rect.y().get())) as f32;
    let w = rect.width().get();
    let h = rect.height().get();
    if !x.is_finite() || !y.is_finite() || !w.is_finite() || !h.is_finite() {
        return Err(F10Error::RasterEmitFailed {
            reason: format!(
                "chart clip rect ({x}, {y}, {w} x {h}) for node {} overflows coordinate space",
                origin.node_id
            ),
        });
    }
    if w <= 0.0 || h <= 0.0 {
        state.text_cursor += count_chart_texts(children);
        if !state.stroke_chains.is_empty() {
            let mut counts = IndexMap::new();
            collect_subtree_chain_prim_counts(
                children,
                active_stroke_chain,
                &state.stroke_chains,
                &mut counts,
            );
            for (key, delta) in counts {
                if let Some(chain) = state.stroke_chains.get_mut(&key) {
                    chain.prim_cursor += delta;
                }
            }
        }
        return Ok(());
    }
    let Some(clip_path) = rounded_rect_path(x, y, w, h, 0.0) else {
        return Err(F10Error::RasterEmitFailed {
            reason: format!(
                "failed to build chart clip rect path ({x}, {y}, {w} x {h}) for node {}",
                origin.node_id
            ),
        });
    };
    let page_ts = target.page_transform();
    target.with_clip_path(&clip_path, FillRule::Winding, page_ts, |t| {
        paint_primitives(t, state, children, active_stroke_chain)
    })
}

pub(super) fn paint_chart_text(
    target: &mut RenderTarget<'_>,
    fonts: &FontSet,
    glyph_cache: &mut GlyphOutlineCache,
    origin: ChartOrigin,
    chart_text: &ChartText,
    pre_shaped: Option<&PreShapedChartText>,
) -> Result<(), F10Error> {
    let label = format!("chart text (node {})", origin.node_id);
    let _ = translate_point(origin, chart_text.position, &label)?;
    let Some(pre) = pre_shaped else {
        return Ok(());
    };

    let start_x_f64 = origin.ox + pre.start_x_offset;
    let baseline_y_f64 = origin.oy + pre.local_baseline_y;

    for line in &pre.shaped.lines {
        for glyph_run in &line.glyph_runs {
            if glyph_run.glyphs.is_empty() || !glyph_run.font_size.is_positive() {
                continue;
            }
            let run_x = (start_x_f64 + f64::from(glyph_run.x.get())) as f32;
            let run_y = (baseline_y_f64 + f64::from(glyph_run.baseline_y.get())
                - pre.first_baseline) as f32;
            if !run_x.is_finite() || !run_y.is_finite() {
                return Err(F10Error::RasterEmitFailed {
                    reason: format!("{label} origin ({run_x}, {run_y}) overflows coordinate space"),
                });
            }
            let _ = draw_shaped_glyph_run(
                target,
                fonts,
                glyph_cache,
                glyph_run,
                run_x,
                run_y,
                chart_text.color,
            )?;
        }
    }

    Ok(())
}

pub(super) fn draw_filled_and_stroked_path(
    target: &mut RenderTarget<'_>,
    path: &Path,
    fill: Option<Rgba>,
    stroke: Option<(Stroke, Rgba)>,
) {
    if let Some(fill_rgba) = fill {
        let paint = solid_paint(fill_rgba);
        target.fill_path_in_page(path, &paint, FillRule::Winding);
    }
    if let Some((skia_stroke, stroke_rgba)) = stroke {
        let paint = solid_paint(stroke_rgba);
        target.stroke_path_in_page(path, &paint, &skia_stroke);
    }
}

pub(super) fn make_chart_stroke(stroke: ChartStroke) -> Result<(Stroke, Rgba), F10Error> {
    let skia_stroke = make_skia_stroke(BoundStrokeSide {
        weight: stroke.width,
        color: stroke.color,
        style: stroke.style,
    })?;
    Ok((skia_stroke, stroke.color))
}

pub(super) fn make_optional_chart_stroke(
    stroke: Option<ChartStroke>,
) -> Result<Option<(Stroke, Rgba)>, F10Error> {
    match stroke {
        Some(s) => Ok(Some(make_chart_stroke(s)?)),
        None => Ok(None),
    }
}

fn translate_point(origin: ChartOrigin, point: Point, label: &str) -> Result<(f32, f32), F10Error> {
    let x = (origin.ox + f64::from(point.x.get())) as f32;
    let y = (origin.oy + f64::from(point.y.get())) as f32;
    if !x.is_finite() || !y.is_finite() {
        return Err(F10Error::RasterEmitFailed {
            reason: format!("{label} coordinate ({x}, {y}) overflows coordinate space"),
        });
    }
    Ok((x, y))
}

// ============================================================================
// Tight bounds & chart-tier transform composition
// ============================================================================

/// Composes ordered chart-tier `Transform2D` overrides around their resolved resting-bbox anchors.
fn compose_chart_transforms(
    transforms: &[Transform2D],
    bbox: [f32; 4],
    chart_anchor: Option<(ChartGeometryAnchor, f32, f32)>,
) -> (Transform, bool) {
    let mut composed = Transform::identity();
    let mut unsnap = false;
    for &tr in transforms {
        let anchor_pt = resolve_anchor_point(tr.anchor, bbox, chart_anchor);
        if let Some(local) = build_transform_2d(tr, anchor_pt) {
            composed = composed.pre_concat(local);
            if tr.unsnaps_baseline_y() {
                unsnap = true;
            }
        }
    }
    (composed, unsnap)
}

/// Expands conservative page-space bounds `[min_x, min_y, max_x, max_y]` to cover a `ChartScene`
/// (including composed chart-tier transforms on `ChartPrimitive::Tagged` subtrees) when computing
/// tight offscreen layer bounds for `box(opacity < 1.0, clip: false)`.
pub(super) fn include_chart_bounds(
    origin_x: f32,
    origin_y: f32,
    scene: &ChartScene,
    overrides: Option<&ValidatedChartOverrides>,
    include_rect: &mut impl FnMut(f32, f32, f32, f32),
) {
    include_rect(
        origin_x,
        origin_y,
        scene.viewport.width().get(),
        scene.viewport.height().get(),
    );
    let active_ov = overrides.filter(|ov| ov.has_active);
    include_chart_primitives_bounds(
        origin_x,
        origin_y,
        &scene.primitives,
        active_ov,
        Transform::identity(),
        include_rect,
    );
}

fn emit_transformed_rect(
    ts: Transform,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    include_rect: &mut dyn FnMut(f32, f32, f32, f32),
) {
    if ts.is_identity() {
        include_rect(x, y, w, h);
        return;
    }
    let x2 = x + w.max(0.0);
    let y2 = y + h.max(0.0);
    if let Some([tx0, ty0, tx1, ty1]) = transform_bbox_corners(ts, [x, y, x2, y2]) {
        include_rect(tx0, ty0, tx1 - tx0, ty1 - ty0);
    }
}

fn include_chart_primitives_bounds(
    ox: f32,
    oy: f32,
    primitives: &[ChartPrimitive],
    overrides: Option<&ValidatedChartOverrides>,
    parent_ts: Transform,
    include_rect: &mut dyn FnMut(f32, f32, f32, f32),
) {
    for primitive in primitives {
        match primitive {
            ChartPrimitive::Rect { rect, stroke, .. } => {
                let pad = stroke.map_or(0.0, |s| s.width.get() * 0.5);
                emit_transformed_rect(
                    parent_ts,
                    ox + rect.x().get() - pad,
                    oy + rect.y().get() - pad,
                    rect.width().get() + pad * 2.0,
                    rect.height().get() + pad * 2.0,
                    include_rect,
                );
            }
            ChartPrimitive::Line { start, end, stroke } => {
                let pad = stroke.width.get() * 0.5;
                let x0 = ox + start.x.get().min(end.x.get()) - pad;
                let y0 = oy + start.y.get().min(end.y.get()) - pad;
                let x1 = ox + start.x.get().max(end.x.get()) + pad;
                let y1 = oy + start.y.get().max(end.y.get()) + pad;
                emit_transformed_rect(parent_ts, x0, y0, x1 - x0, y1 - y0, include_rect);
            }
            ChartPrimitive::Path {
                commands, stroke, ..
            } => {
                let pad = stroke.map_or(0.0, |s| s.width.get() * 0.5);
                for cmd in commands {
                    match *cmd {
                        PathCommand::MoveTo(pt) | PathCommand::LineTo(pt) => {
                            emit_transformed_rect(
                                parent_ts,
                                ox + pt.x.get() - pad,
                                oy + pt.y.get() - pad,
                                pad * 2.0,
                                pad * 2.0,
                                include_rect,
                            );
                        }
                        PathCommand::CubicTo { ctrl1, ctrl2, to } => {
                            for pt in [ctrl1, ctrl2, to] {
                                emit_transformed_rect(
                                    parent_ts,
                                    ox + pt.x.get() - pad,
                                    oy + pt.y.get() - pad,
                                    pad * 2.0,
                                    pad * 2.0,
                                    include_rect,
                                );
                            }
                        }
                        PathCommand::Close => {}
                    }
                }
            }
            ChartPrimitive::Polygon { points, stroke, .. } => {
                let pad = stroke.map_or(0.0, |s| s.width.get() * 0.5);
                for pt in points {
                    emit_transformed_rect(
                        parent_ts,
                        ox + pt.x.get() - pad,
                        oy + pt.y.get() - pad,
                        pad * 2.0,
                        pad * 2.0,
                        include_rect,
                    );
                }
            }
            ChartPrimitive::Circle {
                center,
                radius,
                stroke,
                ..
            } => {
                let r = radius.get() + stroke.map_or(0.0, |s| s.width.get() * 0.5);
                emit_transformed_rect(
                    parent_ts,
                    ox + center.x.get() - r,
                    oy + center.y.get() - r,
                    r * 2.0,
                    r * 2.0,
                    include_rect,
                );
            }
            ChartPrimitive::ClipRect { rect, children } => {
                emit_transformed_rect(
                    parent_ts,
                    ox + rect.x().get(),
                    oy + rect.y().get(),
                    rect.width().get(),
                    rect.height().get(),
                    include_rect,
                );
                if overrides.is_some() {
                    include_chart_primitives_bounds(
                        ox,
                        oy,
                        children,
                        overrides,
                        parent_ts,
                        include_rect,
                    );
                }
            }
            ChartPrimitive::Text(chart_text) => {
                include_chart_text_fallback_bounds(ox, oy, chart_text, &mut |x, y, w, h| {
                    emit_transformed_rect(parent_ts, x, y, w, h, include_rect);
                });
            }
            ChartPrimitive::Tagged { tag, children } => {
                let next_ts = if let Some(ov) = overrides {
                    let resolved = resolve_chart_tag_override(ov, tag);
                    if resolved.opacity <= 0.0
                        || resolved.has_singular_transform
                        || resolved.has_zero_wipe()
                    {
                        continue;
                    }
                    if resolved.transforms.is_empty() {
                        parent_ts
                    } else {
                        let mut sub = BboxAccum::new();
                        include_chart_primitives_bounds(
                            ox,
                            oy,
                            children,
                            None,
                            Transform::identity(),
                            &mut |x, y, w, h| sub.include_rect(x, y, w, h),
                        );
                        let bbox = sub.finish().unwrap_or([ox, oy, ox, oy]);
                        let chart_anchor = match tag {
                            ChartTag::Chrome(_) => None,
                            ChartTag::Target { anchor, .. } => anchor.map(|a| (a, ox, oy)),
                        };
                        let (local, _) =
                            compose_chart_transforms(&resolved.transforms, bbox, chart_anchor);
                        parent_ts.pre_concat(local)
                    }
                } else {
                    parent_ts
                };
                include_chart_primitives_bounds(ox, oy, children, overrides, next_ts, include_rect);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use tiny_skia::{Color, Pixmap};

    use super::*;
    use crate::charts::{ChartClipState, ChartCompactMode, ChartViewport};
    use crate::compiler::emit::raster::paint::MaskPool;
    use crate::spec::StrokeStyle;

    fn pt(v: f32) -> Pt {
        Pt::new("test", v).unwrap()
    }

    fn point(x: f32, y: f32) -> Point {
        Point { x: pt(x), y: pt(y) }
    }

    fn make_scene(primitives: Vec<ChartPrimitive>) -> ChartScene {
        let w = pt(120.0);
        let h = pt(100.0);
        ChartScene {
            viewport: ChartViewport::new(w, h).unwrap(),
            plot_box: Rect::new(Pt::ZERO, Pt::ZERO, w, h).unwrap(),
            font_families: Vec::new(),
            primitives,
            zero_baseline: None,
            compact_mode: ChartCompactMode::Regular,
            clip_state: ChartClipState::Unclipped,
            domains: None,
            category_ticks: None,
            legend: None,
            value_labels: None,
            segment_labels: None,
            end_labels: None,
            stacked_area: None,
            polar: None,
            sankey: None,
            treemap: None,
        }
    }

    fn count_red_pixels(pixmap: &Pixmap, y0: u32, y1: u32) -> usize {
        let mut count = 0_usize;
        let data = pixmap.data();
        let w = pixmap.width();
        for y in y0..y1 {
            for x in 0..w {
                let off = ((y * w + x) * 4) as usize;
                let r = data[off];
                let g = data[off + 1];
                let b = data[off + 2];
                if r > 180 && g < 160 && b < 160 && r > g + 40 {
                    count += 1;
                }
            }
        }
        count
    }

    #[test]
    fn zero_area_clip_rect_and_offcanvas_opacity_cull_preserve_stroke_chain_prim_cursor() {
        let stroke = ChartStroke {
            color: Rgba {
                r: 220,
                g: 38,
                b: 38,
                a: 255,
            },
            width: pt(4.0),
            style: StrokeStyle::Solid,
        };
        let series_tag = ChartTag::target(
            ChartTarget::Series { series_index: 0 },
            ChartPart::Stroke,
            None,
        );

        // Case A: zero-area ClipRect wraps a nested Tagged Stroke primitive (prim 0 at y=20),
        // followed by a visible Tagged Stroke primitive (prim 1 at y=60).
        let clip_scene = make_scene(vec![
            ChartPrimitive::ClipRect {
                rect: Rect::new(Pt::ZERO, Pt::ZERO, Pt::ZERO, Pt::ZERO).unwrap(),
                children: vec![ChartPrimitive::Tagged {
                    tag: series_tag.clone(),
                    children: vec![ChartPrimitive::Line {
                        start: point(10.0, 20.0),
                        end: point(50.0, 20.0),
                        stroke,
                    }],
                }],
            },
            ChartPrimitive::Tagged {
                tag: series_tag.clone(),
                children: vec![ChartPrimitive::Line {
                    start: point(10.0, 60.0),
                    end: point(90.0, 60.0),
                    stroke,
                }],
            },
        ]);

        let mut target_overrides = IndexMap::new();
        target_overrides.insert(
            (ChartTarget::Series { series_index: 0 }, None),
            ValidatedTargetOverride {
                opacity: Some(0.5),
                transform: None,
                wipe: None,
                stroke_reveal: Some(StrokeReveal {
                    progress: 0.75,
                    fill_mode: None,
                    order: None,
                }),
            },
        );
        let chart_ov = ValidatedChartOverrides {
            role_overrides: [None, None, None],
            target_overrides,
            sankey_node_stage: IndexMap::new(),
            has_active: true,
        };

        let fonts = FontSet::new();
        let mut glyph_cache = GlyphOutlineCache::new();
        let mut chart_texts = IndexMap::new();
        let mut dashed_paths = DashedPathCache::new();
        let mut mask_pool = MaskPool::new();

        let mut pixmap = Pixmap::new(120, 100).unwrap();
        pixmap.fill(Color::WHITE);
        {
            let mut rt = RenderTarget::new(&mut pixmap, &mut mask_pool, 1.0, 0.0, 0.0);
            let mut ctx = ChartRasterContext {
                fonts: &fonts,
                glyph_cache: &mut glyph_cache,
                chart_texts: &mut chart_texts,
                dashed_paths: &mut dashed_paths,
                overrides: Some(&chart_ov),
            };
            paint_chart_scene(&mut rt, &mut ctx, NodeId::new(1), 0.0, 0.0, &clip_scene).unwrap();
            rt.finish();
        }
        assert_eq!(
            count_red_pixels(&pixmap, 10, 30),
            0,
            "zero-area ClipRect primitive at y=20 must stay clipped and not leak onto subsequent primitive"
        );
        assert!(
            count_red_pixels(&pixmap, 50, 70) >= 80,
            "visible second StrokeChain primitive at y=60 must render its own subpath after zero-area ClipRect skip"
        );

        // Case B: first Tagged Stroke group is off-canvas (culled inside `with_opacity_layer`),
        // followed by a visible Tagged Stroke group at y=60 sharing the same StrokeChain.
        let offcanvas_scene = make_scene(vec![
            ChartPrimitive::Tagged {
                tag: series_tag.clone(),
                children: vec![ChartPrimitive::Line {
                    start: point(-5000.0, 20.0),
                    end: point(-4960.0, 20.0),
                    stroke,
                }],
            },
            ChartPrimitive::Tagged {
                tag: series_tag,
                children: vec![ChartPrimitive::Line {
                    start: point(10.0, 60.0),
                    end: point(90.0, 60.0),
                    stroke,
                }],
            },
        ]);

        let mut pixmap2 = Pixmap::new(120, 100).unwrap();
        pixmap2.fill(Color::WHITE);
        {
            let mut rt = RenderTarget::new(&mut pixmap2, &mut mask_pool, 1.0, 0.0, 0.0);
            let mut ctx = ChartRasterContext {
                fonts: &fonts,
                glyph_cache: &mut glyph_cache,
                chart_texts: &mut chart_texts,
                dashed_paths: &mut dashed_paths,
                overrides: Some(&chart_ov),
            };
            paint_chart_scene(
                &mut rt,
                &mut ctx,
                NodeId::new(2),
                0.0,
                0.0,
                &offcanvas_scene,
            )
            .unwrap();
            rt.finish();
        }
        assert!(
            count_red_pixels(&pixmap2, 50, 70) >= 80,
            "visible second StrokeChain primitive at y=60 must render after off-canvas opacity cull of prim 0"
        );
    }
}
