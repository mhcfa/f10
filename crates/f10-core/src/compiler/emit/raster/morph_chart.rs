//! Semantic chart morphing compositor (`MorphActorMode::Chart`):
//! unified cross-preset semantic key matching across all 18 chart presets and 11 overlay mark
//! kinds, 5-tier `ValidatedChartOverrides` integration with visibility-first partial-override
//! gating, two-layer `/ 256` fixed-point Chrome cross-fade with same-node direct fast path,
//! deterministic 10-tier semantic z-order, `ClipRect` (`plot_box`) continuity, exact Tier 1
//! geometric morphers (`Rect`, `Circle`, `Line`, `Polygon`, `Path`), cached `PreShapedChartText`
//! label gliding/cross-fading, cross-kind centroid cross-fade fallback, and `revealChart`-aligned
//! per-primitive anchor enter/exit animations.

use std::sync::Arc;

use indexmap::{IndexMap, IndexSet};
use tiny_skia::{
    BlendMode, FillRule, FilterQuality, Path, PathBuilder, Pixmap, PixmapPaint, Transform,
};

use crate::charts::marks::{ChartMark, XyChartMark, label_backdrop_pad_x_pt};
use crate::charts::tag::{ChartChromeKind, ChartGeometryAnchor, ChartMarkKind};
use crate::charts::{
    ChartCompactMode, ChartPart, ChartPrimitive, ChartRenderSpec, ChartScene, ChartStroke,
    ChartTag, ChartTarget, ChartText, ChartTextAnchor, FootballFieldMode, PathCommand,
};
use crate::compiler::bind::BoundChart;
use crate::compiler::emit::common::clamp_radius;
use crate::compiler::emit::frame::{Transform2D, ValidatedChartOverrides};
use crate::compiler::emit::raster::chart::{
    ChartOrigin, ResolvedChartTagOverride, build_chart_path, ensure_chart_preshaped,
    include_chart_bounds, make_chart_stroke, paint_chart_circle, paint_chart_line,
    paint_chart_path, paint_chart_polygon, paint_chart_rect, paint_chart_text,
    resolve_chart_tag_override, resolve_paired_stroke_reveal,
};
#[cfg(test)]
use crate::compiler::emit::raster::contour::signed_area;
use crate::compiler::emit::raster::contour::{
    CONTOUR_SAMPLE_COUNT, align_closed_winding, best_cyclic_shift,
    build_morphed_closed_contour_path, push_interpolated_closed_loop, resample_closed_polygon,
    sample_closed_chart_contour,
};
use crate::compiler::emit::raster::morph::{
    TRANSPARENT_RGBA, allocate_tight_actor_rect, blend_pixmaps_premultiplied_in_place,
    is_bbox_contained_in_rounded_rect, is_stroke_weight_drawable, lerp_f64,
    lerp_premul_rgba_weighted, lerp_rect_edges_f64, scale_pixmap_by_weight_u32,
    scale_pixmap_premultiplied, union_bbox,
};
use crate::compiler::emit::raster::morph_chart_split::{
    SplitDirection, SplitGeometryPlan, SplitMergePlan, SplitRenderCtx, TrackedLabelCtx,
    paint_tracked_child_group, paint_tracked_parent_group, plan_chart_split_merge,
    render_split_merge_group, render_split_treemap_card, single_rect_prim,
};
use crate::compiler::emit::raster::paint::{
    RenderTarget, circle_path, rounded_rect_path, solid_paint, transform_bbox_corners,
};
use crate::compiler::emit::raster::stroke::{
    late_fade_opacity, parse_path, resample_subpath_uniform,
};
use crate::compiler::emit::raster::text::{GlyphOutlineCache, draw_shaped_glyph_run};
use crate::compiler::emit::raster::{ShapedChartLabel, TickTextCache, TickTextRequest};
use crate::compiler::inspect::chart::{
    BboxAccum, PreShapedChartText, count_chart_texts, include_chart_text_fallback_bounds,
};
use crate::error::F10Error;
use crate::fonts::FontSet;
use crate::geometry::Pt;
use crate::id::NodeId;
use crate::spec::{BarStyle, Rgba, SeriesEmphasis};
use crate::text::{OwnedTextShaper, ShapedParagraph};

const MAX_DIRECT_POLYGON_VERTS: usize = 128;
const SEAM_EXIT_END: f64 = 0.08;
const SEAM_ENTER_START: f64 = 0.92;
const SEAM_TRACKED_EXIT_END: f64 = 0.14;
const SEAM_TRACKED_ENTER_START: f64 = 0.86;
pub(super) const ANNOTATION_EXIT_END: f64 = 0.30;
pub(super) const ANNOTATION_ENTER_START: f64 = 0.70;
const SEAM_EDGE_MATCH_EPS_PT: f64 = 1.0;

/// Unmatched entering/exiting choreography mode for a `ChartGroup`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum UnmatchedGroupMode {
    /// Full `[0, 1]` enter/exit with `revealChart`-aligned geometry anchor scaling.
    FullAnchored,
    /// Tight early-exit (`0..0.08`) / late-enter (`0.92..1.0`) pure fade in place without
    /// baseline/center distortion (untracked stacked-bar seam dividers and stack total labels).
    SeamFade,
    /// Early-exit (`0..0.30`) / late-enter (`0.70..1.0`) pure fade in place without distortion
    /// (label leaders, bridge connectors, data-pinned marks, and donut center annotations).
    AnnotationFade,
}

#[derive(Debug, Clone, Copy)]
pub(super) struct MatchedSegmentRectPair {
    pub(super) cat_a: Option<usize>,
    pub(super) cat_b: Option<usize>,
    pub(super) paint_order_a: usize,
    pub(super) paint_order_b: usize,
    /// Page-space `[x0, y0, x1, y1]` on chart A.
    pub(super) edges_a: [f64; 4],
    /// Page-space `[x0, y0, x1, y1]` on chart B.
    pub(super) edges_b: [f64; 4],
}

#[derive(Debug, Clone, Copy)]
struct TrackedSeamLine {
    x0: f64,
    y0: f64,
    x1: f64,
    y1: f64,
    stroke: ChartStroke,
}

fn single_group_rect_edges(group: &ChartGroup<'_>) -> Option<[f64; 4]> {
    if group.geoms.len() != 1 {
        return None;
    }
    let g = group.geoms.first()?;
    let ChartPrimitive::Rect { rect, .. } = g.prim else {
        return None;
    };
    let x0 = g.origin.ox + f64::from(rect.x().get());
    let y0 = g.origin.oy + f64::from(rect.y().get());
    let x1 = x0 + f64::from(rect.width().get());
    let y1 = y0 + f64::from(rect.height().get());
    (x0.is_finite() && y0.is_finite() && x1.is_finite() && y1.is_finite())
        .then_some([x0, y0, x1, y1])
}

fn resolve_tracked_seam_alpha(is_entering: bool, p_color: f64) -> f64 {
    if is_entering {
        ((p_color - SEAM_TRACKED_ENTER_START) / (1.0 - SEAM_TRACKED_ENTER_START)).clamp(0.0, 1.0)
    } else {
        (1.0 - p_color / SEAM_TRACKED_EXIT_END).clamp(0.0, 1.0)
    }
}

fn track_stack_separator_line(
    category_index: usize,
    is_entering: bool,
    p_geom: f64,
    g: &ExtractedGeomPrim<'_>,
    matched_segments: &[MatchedSegmentRectPair],
) -> Option<TrackedSeamLine> {
    let ChartPrimitive::Line { start, end, stroke } = g.prim else {
        return None;
    };
    let ax = g.origin.ox + f64::from(start.x.get());
    let ay = g.origin.oy + f64::from(start.y.get());
    let bx = g.origin.ox + f64::from(end.x.get());
    let by = g.origin.oy + f64::from(end.y.get());
    if !ax.is_finite() || !ay.is_finite() || !bx.is_finite() || !by.is_finite() {
        return None;
    }

    let is_horiz = (by - ay).abs() <= 0.5 && (bx - ax).abs() > 0.5;
    let is_vert = (bx - ax).abs() <= 0.5 && (by - ay).abs() > 0.5;
    if !is_horiz && !is_vert {
        return None;
    }

    let mut best: Option<(usize, &MatchedSegmentRectPair, usize)> = None;
    for seg in matched_segments {
        let (cat, host, order) = if is_entering {
            (seg.cat_b, seg.edges_b, seg.paint_order_b)
        } else {
            (seg.cat_a, seg.edges_a, seg.paint_order_a)
        };
        if cat != Some(category_index) {
            continue;
        }
        let edge_idx = if is_horiz {
            let sep_y = 0.5 * (ay + by);
            let sep_x0 = ax.min(bx);
            let sep_x1 = ax.max(bx);
            if (host[0] - sep_x0).abs() > SEAM_EDGE_MATCH_EPS_PT
                || (host[2] - sep_x1).abs() > SEAM_EDGE_MATCH_EPS_PT
            {
                continue;
            }
            if (host[3] - sep_y).abs() <= SEAM_EDGE_MATCH_EPS_PT {
                3
            } else if (host[1] - sep_y).abs() <= SEAM_EDGE_MATCH_EPS_PT {
                1
            } else {
                continue;
            }
        } else {
            let sep_x = 0.5 * (ax + bx);
            let sep_y0 = ay.min(by);
            let sep_y1 = ay.max(by);
            if (host[1] - sep_y0).abs() > SEAM_EDGE_MATCH_EPS_PT
                || (host[3] - sep_y1).abs() > SEAM_EDGE_MATCH_EPS_PT
            {
                continue;
            }
            if (host[2] - sep_x).abs() <= SEAM_EDGE_MATCH_EPS_PT {
                2
            } else if (host[0] - sep_x).abs() <= SEAM_EDGE_MATCH_EPS_PT {
                0
            } else {
                continue;
            }
        };

        if best.is_none_or(|(best_order, _, _)| order > best_order) {
            best = Some((order, seg, edge_idx));
        }
    }

    let (_, seg, edge_idx) = best?;
    let host = if is_entering {
        seg.edges_b
    } else {
        seg.edges_a
    };
    let cur = [
        lerp_f64(seg.edges_a[0], seg.edges_b[0], p_geom),
        lerp_f64(seg.edges_a[1], seg.edges_b[1], p_geom),
        lerp_f64(seg.edges_a[2], seg.edges_b[2], p_geom),
        lerp_f64(seg.edges_a[3], seg.edges_b[3], p_geom),
    ];

    if is_horiz {
        let sep_y = 0.5 * (ay + by);
        let sep_x0 = ax.min(bx);
        let sep_x1 = ax.max(bx);
        let x0 = cur[0] + (sep_x0 - host[0]);
        let x1 = cur[2] + (sep_x1 - host[2]);
        let y = cur[edge_idx] + (sep_y - host[edge_idx]);
        if !x0.is_finite() || !x1.is_finite() || !y.is_finite() {
            return None;
        }
        Some(TrackedSeamLine {
            x0,
            y0: y,
            x1,
            y1: y,
            stroke: *stroke,
        })
    } else {
        let sep_x = 0.5 * (ax + bx);
        let sep_y0 = ay.min(by);
        let sep_y1 = ay.max(by);
        let y0 = cur[1] + (sep_y0 - host[1]);
        let y1 = cur[3] + (sep_y1 - host[3]);
        let x = cur[edge_idx] + (sep_x - host[edge_idx]);
        if !x.is_finite() || !y0.is_finite() || !y1.is_finite() {
            return None;
        }
        Some(TrackedSeamLine {
            x0: x,
            y0,
            x1: x,
            y1,
            stroke: *stroke,
        })
    }
}

fn paint_tracked_stack_separators(
    target: &mut RenderTarget<'_>,
    group: &ChartGroup<'_>,
    is_entering: bool,
    p_geom: f64,
    p_color: f64,
    matched_segments: &[MatchedSegmentRectPair],
) -> Result<bool, F10Error> {
    let ChartTarget::StackCategory { category_index } = group.target else {
        return Ok(false);
    };
    if group.norm_part != NormalizedChartPart::Stroke
        || group.geoms.is_empty()
        || !group.label_blocks.is_empty()
        || matched_segments.is_empty()
    {
        return Ok(false);
    }

    let mut tracked_lines: Vec<TrackedSeamLine> = Vec::with_capacity(group.geoms.len());
    for g in &group.geoms {
        let Some(line) =
            track_stack_separator_line(category_index, is_entering, p_geom, g, matched_segments)
        else {
            return Ok(false);
        };
        tracked_lines.push(line);
    }

    let u_alpha = resolve_tracked_seam_alpha(is_entering, p_color);
    let eff_op = group.opacity * u_alpha;
    if !eff_op.is_finite() || eff_op <= 0.0 {
        return Ok(true);
    }

    let mut acc = BboxAccum::new();
    for line in &tracked_lines {
        let pad = f64::from(line.stroke.width.get()) * 0.5 + 1.0;
        let x0 = line.x0.min(line.x1) - pad;
        let y0 = line.y0.min(line.y1) - pad;
        let x1 = line.x0.max(line.x1) + pad;
        let y1 = line.y0.max(line.y1) + pad;
        acc.include_bbox([x0 as f32, y0 as f32, x1 as f32, y1 as f32]);
    }
    let Some(group_bbox) = acc.finish() else {
        return Ok(true);
    };

    let Some(first_geom) = group.geoms.first() else {
        return Ok(false);
    };
    let zero_origin = ChartOrigin {
        node_id: first_geom.origin.node_id,
        ox: 0.0,
        oy: 0.0,
    };

    with_optional_clip_rect(target, group.clip_rect, |ct| {
        let draw_lines = |lt: &mut RenderTarget<'_>| -> Result<(), F10Error> {
            for line in &tracked_lines {
                let start = crate::geometry::Point {
                    x: Pt::new("seam.x0", line.x0 as f32)?,
                    y: Pt::new("seam.y0", line.y0 as f32)?,
                };
                let end = crate::geometry::Point {
                    x: Pt::new("seam.x1", line.x1 as f32)?,
                    y: Pt::new("seam.y1", line.y1 as f32)?,
                };
                paint_chart_line(lt, zero_origin, start, end, line.stroke)?;
            }
            Ok(())
        };

        if eff_op < 1.0 {
            ct.with_opacity_layer(eff_op.clamp(0.0, 1.0) as f32, group_bbox, draw_lines)
        } else {
            draw_lines(ct)
        }
    })?;

    Ok(true)
}

#[derive(Debug, Clone, Copy)]
struct UnmatchedFadeFactors {
    u_geom: f64,
    u_alpha: f64,
    apply_anchor: bool,
}

fn unmatched_group_mode(
    spec: &ChartRenderSpec,
    target: &ChartTarget,
    norm_part: NormalizedChartPart,
) -> UnmatchedGroupMode {
    match norm_part {
        NormalizedChartPart::Leader | NormalizedChartPart::Connector => {
            UnmatchedGroupMode::AnnotationFade
        }
        NormalizedChartPart::PrimaryBody
        | NormalizedChartPart::LollipopStem
        | NormalizedChartPart::Stroke
        | NormalizedChartPart::Marker
        | NormalizedChartPart::Arrowhead
        | NormalizedChartPart::Label
        | NormalizedChartPart::Backdrop => match target {
            ChartTarget::StackCategory { .. } => UnmatchedGroupMode::SeamFade,
            ChartTarget::DonutCenter {} => UnmatchedGroupMode::AnnotationFade,
            ChartTarget::Mark { mark_index } => match mark_kind_and_emphasis(spec, *mark_index) {
                Some((
                    ChartMarkKind::Callout
                    | ChartMarkKind::GrowthArrow
                    | ChartMarkKind::PointMarker,
                    _,
                )) => UnmatchedGroupMode::AnnotationFade,
                Some((
                    ChartMarkKind::ReferenceLine
                    | ChartMarkKind::CategoryLine
                    | ChartMarkKind::Band
                    | ChartMarkKind::LineOverlay,
                    _,
                ))
                | None => UnmatchedGroupMode::FullAnchored,
            },
            ChartTarget::Bar { .. }
            | ChartTarget::GroupedBar { .. }
            | ChartTarget::StackedSegment { .. }
            | ChartTarget::BridgeStep { .. }
            | ChartTarget::Series { .. }
            | ChartTarget::Range { .. }
            | ChartTarget::XyPoint { .. }
            | ChartTarget::Slice { .. }
            | ChartTarget::Tile { .. }
            | ChartTarget::TreemapGroup { .. }
            | ChartTarget::SankeyStage { .. }
            | ChartTarget::SankeyNode { .. }
            | ChartTarget::SankeyLink { .. } => UnmatchedGroupMode::FullAnchored,
        },
    }
}

fn resolve_unmatched_fade(
    mode: UnmatchedGroupMode,
    is_entering: bool,
    p_geom: f64,
    p_color: f64,
) -> UnmatchedFadeFactors {
    match mode {
        UnmatchedGroupMode::FullAnchored => {
            if is_entering {
                UnmatchedFadeFactors {
                    u_geom: p_geom,
                    u_alpha: p_color,
                    apply_anchor: true,
                }
            } else {
                UnmatchedFadeFactors {
                    u_geom: 1.0 - p_geom,
                    u_alpha: 1.0 - p_color,
                    apply_anchor: true,
                }
            }
        }
        UnmatchedGroupMode::SeamFade => {
            let u_alpha = if is_entering {
                ((p_color - SEAM_ENTER_START) / (1.0 - SEAM_ENTER_START)).clamp(0.0, 1.0)
            } else {
                (1.0 - p_color / SEAM_EXIT_END).clamp(0.0, 1.0)
            };
            UnmatchedFadeFactors {
                u_geom: 1.0,
                u_alpha,
                apply_anchor: false,
            }
        }
        UnmatchedGroupMode::AnnotationFade => {
            let u_alpha = if is_entering {
                ((p_color - ANNOTATION_ENTER_START) / (1.0 - ANNOTATION_ENTER_START))
                    .clamp(0.0, 1.0)
            } else {
                (1.0 - p_color / ANNOTATION_EXIT_END).clamp(0.0, 1.0)
            };
            UnmatchedFadeFactors {
                u_geom: 1.0,
                u_alpha,
                apply_anchor: false,
            }
        }
    }
}

/// Borrowed execution arguments passed from `morph::schedule_actors_in_subtree`.
pub(super) struct ChartMorphArgs<'a> {
    pub fonts: &'a FontSet,
    pub glyph_cache: &'a mut GlyphOutlineCache,
    pub chart_texts: &'a mut IndexMap<NodeId, Vec<Option<PreShapedChartText>>>,
    pub tick_shaper: &'a mut Option<OwnedTextShaper>,
    pub tick_texts: &'a mut TickTextCache,
    pub base_scale: f32,
    pub from_node: NodeId,
    pub to_node: NodeId,
    pub chart_a: &'a BoundChart,
    pub chart_b: &'a BoundChart,
    pub scene_a: &'a ChartScene,
    pub scene_b: &'a ChartScene,
    pub origin_a: (f64, f64),
    pub origin_b: (f64, f64),
    pub eff_op_a: f32,
    pub eff_op_b: f32,
    pub resting_snap_baseline_y: bool,
    pub ov_a: Option<&'a ValidatedChartOverrides>,
    pub ov_b: Option<&'a ValidatedChartOverrides>,
    pub progress: f32,
}

// ============================================================================
// Visibility-first partial-override eligibility gate
// ============================================================================

/// Returns `true` when `children` contains any primitive that still paints visibly at
/// `stroke_reveal.progress <= 0.0` (matching `chart.rs`, where a filled+stroked `Path` still
/// paints its fill even when its stroke is hidden).
fn subtree_has_non_stroke_reveal_paint(primitives: &[ChartPrimitive]) -> bool {
    for prim in primitives {
        match prim {
            ChartPrimitive::Rect { fill, stroke, .. }
            | ChartPrimitive::Polygon { fill, stroke, .. }
            | ChartPrimitive::Circle { fill, stroke, .. } => {
                if fill.is_some() || stroke.is_some() {
                    return true;
                }
            }
            ChartPrimitive::Path { fill, .. } => {
                if fill.is_some() {
                    return true;
                }
            }
            ChartPrimitive::Text(t) => {
                if !t.content.is_empty() && t.size.is_positive() {
                    return true;
                }
            }
            ChartPrimitive::Line { .. } => {}
            ChartPrimitive::ClipRect { rect, children } => {
                let w = rect.width().get();
                let h = rect.height().get();
                if w.is_finite()
                    && h.is_finite()
                    && w > 0.0
                    && h > 0.0
                    && subtree_has_non_stroke_reveal_paint(children)
                {
                    return true;
                }
            }
            ChartPrimitive::Tagged { children, .. } => {
                if subtree_has_non_stroke_reveal_paint(children) {
                    return true;
                }
            }
        }
    }
    false
}

/// Evaluates whether `tag` is completely hidden by `StrokeReveal` (including paired
/// `Arrowhead`/`Marker` gating matching `chart.rs`).
fn is_hidden_by_stroke_reveal(
    ov: &ValidatedChartOverrides,
    tag: &ChartTag,
    resolved: &ResolvedChartTagOverride,
    children: &[ChartPrimitive],
) -> bool {
    let ChartTag::Target { target, part, .. } = tag else {
        return false;
    };
    match part {
        ChartPart::Stroke | ChartPart::Connector | ChartPart::Leader => {
            resolved.stroke_reveal.is_some_and(|sr| sr.progress <= 0.0)
                && !subtree_has_non_stroke_reveal_paint(children)
        }
        ChartPart::Arrowhead => resolve_paired_stroke_reveal(ov, target)
            .is_some_and(|sr| late_fade_opacity(sr.progress) <= 0.0),
        ChartPart::Marker => {
            resolve_paired_stroke_reveal(ov, target).is_some_and(|sr| sr.progress <= 0.0)
        }
        ChartPart::Shape | ChartPart::Label | ChartPart::Backdrop => false,
    }
}

fn is_tag_hidden(
    ov: &ValidatedChartOverrides,
    tag: &ChartTag,
    resolved: &ResolvedChartTagOverride,
    children: &[ChartPrimitive],
) -> bool {
    children.is_empty()
        || resolved.opacity <= 0.0
        || resolved.has_singular_transform
        || resolved.has_zero_wipe()
        || is_hidden_by_stroke_reveal(ov, tag, resolved, children)
}

/// Returns `true` when `scene` has any visible (non-hidden) `Tagged` subtree carrying a partial
/// wipe (`0 < wipe < 1`), partial stroke reveal (`0 < progress < 1`, or `0.85 < progress < 1` on
/// paired `Arrowhead`), or non-unit non-singular sub-target `Transform2D` scale.
///
/// Hidden beat-0 tags (`opacity <= 0`, singular transform, zero wipe, or zero stroke reveal)
/// are skipped BEFORE partiality checks so beat-0 reveal states route cleanly to
/// `MorphActorMode::Chart`.
pub(super) fn chart_has_partial_visible_override(
    scene: &ChartScene,
    ov: &ValidatedChartOverrides,
) -> bool {
    if !ov.has_active {
        return false;
    }
    walk_partial_visible_override(&scene.primitives, ov)
}

fn walk_partial_visible_override(
    primitives: &[ChartPrimitive],
    ov: &ValidatedChartOverrides,
) -> bool {
    for prim in primitives {
        match prim {
            ChartPrimitive::ClipRect { rect, children } => {
                let w = rect.width().get();
                let h = rect.height().get();
                if !w.is_finite() || !h.is_finite() || w <= 0.0 || h <= 0.0 {
                    continue;
                }
                if walk_partial_visible_override(children, ov) {
                    return true;
                }
            }
            ChartPrimitive::Tagged { tag, children } => {
                let resolved = resolve_chart_tag_override(ov, tag);
                if is_tag_hidden(ov, tag, &resolved, children) {
                    continue;
                }

                if resolved
                    .target_wipe_progress
                    .is_some_and(|w| w > 0.0 && w < 1.0)
                    || resolved
                        .plot_box_wipe_progress
                        .is_some_and(|w| w > 0.0 && w < 1.0)
                {
                    return true;
                }

                if resolved
                    .transforms
                    .iter()
                    .any(|tr| tr.scale_x != 1.0 || tr.scale_y != 1.0)
                {
                    return true;
                }

                if let ChartTag::Target { target, part, .. } = tag {
                    match part {
                        ChartPart::Stroke | ChartPart::Connector | ChartPart::Leader => {
                            if resolved.stroke_reveal.is_some_and(|sr| sr.progress < 1.0) {
                                return true;
                            }
                        }
                        ChartPart::Arrowhead => {
                            if resolve_paired_stroke_reveal(ov, target)
                                .is_some_and(|sr| sr.progress > 0.85 && sr.progress < 1.0)
                            {
                                return true;
                            }
                        }
                        ChartPart::Marker => {
                            if resolve_paired_stroke_reveal(ov, target)
                                .is_some_and(|sr| sr.progress > 0.0 && sr.progress < 1.0)
                            {
                                return true;
                            }
                        }
                        ChartPart::Shape | ChartPart::Label | ChartPart::Backdrop => {}
                    }
                }

                if walk_partial_visible_override(children, ov) {
                    return true;
                }
            }
            ChartPrimitive::Rect { .. }
            | ChartPrimitive::Line { .. }
            | ChartPrimitive::Path { .. }
            | ChartPrimitive::Polygon { .. }
            | ChartPrimitive::Circle { .. }
            | ChartPrimitive::Text(_) => {}
        }
    }
    false
}

// ============================================================================
// Unified semantic keys, duplicate-key safeguard, normalized parts, and z-order
// ============================================================================

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(super) enum SemanticChartKey {
    ExactTarget(ChartTarget),
    SingleItem(String),
    SeriesItem(String, String),
    StackCategory(String),
    Series(String),
    DonutCenter,
    TreemapGroup(String),
    SankeyNode(String),
    SankeyLink(String, String),
    Mark {
        kind: ChartMarkKind,
        label: Option<String>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum NormalizedChartPart {
    PrimaryBody,
    LollipopStem,
    Stroke,
    Connector,
    Marker,
    Arrowhead,
    Leader,
    Label,
    Backdrop,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum ZOrderTier {
    BandPrimaryBody,
    BandStroke,
    DataBackdropBody,
    LollipopStem,
    DataPrimaryBody,
    StackCategoryStroke,
    BridgeStepConnector,
    SeriesOverlay { emphasis_rank: u8, is_marker: bool },
    DataOtherOverlay,
    LineOverlay { emphasis_rank: u8, is_marker: bool },
    AxisLineMarkStroke,
    PointMarkerShape,
    DataLeader,
    DataBackdrop,
    DataLabel,
    InlineMarkLeader,
    InlineMarkBackdrop,
    InlineMarkLabel,
    GrowthArrowStroke,
    GrowthArrowArrowhead,
    GrowthArrowBackdrop,
    GrowthArrowLabel,
    CalloutLeader,
    CalloutMarker,
    CalloutBackdrop,
    CalloutArrowhead,
    CalloutLabel,
}

const fn emphasis_rank(emphasis: SeriesEmphasis) -> u8 {
    match emphasis {
        SeriesEmphasis::Muted => 0,
        SeriesEmphasis::Secondary => 1,
        SeriesEmphasis::Primary => 2,
    }
}

fn cartesian_marks(spec: &ChartRenderSpec) -> Option<&[ChartMark]> {
    match spec {
        ChartRenderSpec::TimelineBars(s) => Some(&s.marks),
        ChartRenderSpec::StackedTimelineBars(s) => Some(&s.marks),
        ChartRenderSpec::GroupedBars(s) => Some(&s.marks),
        ChartRenderSpec::MultiScenarioLines(s) => Some(&s.marks),
        ChartRenderSpec::StackedArea(s) => Some(&s.marks),
        ChartRenderSpec::VarianceBridge(s) => Some(&s.marks),
        ChartRenderSpec::HorizontalBars(s) => Some(&s.marks),
        ChartRenderSpec::GroupedHorizontalBars(s) => Some(&s.marks),
        ChartRenderSpec::StackedHorizontalBars(s) => Some(&s.marks),
        ChartRenderSpec::FootballField(s) => Some(&s.marks),
        ChartRenderSpec::Scatter(_)
        | ChartRenderSpec::Bubble(_)
        | ChartRenderSpec::XyLines(_)
        | ChartRenderSpec::Pie(_)
        | ChartRenderSpec::Donut(_)
        | ChartRenderSpec::Sankey(_)
        | ChartRenderSpec::Treemap(_)
        | ChartRenderSpec::GroupedTreemap(_) => None,
    }
}

fn xy_marks(spec: &ChartRenderSpec) -> Option<&[XyChartMark]> {
    match spec {
        ChartRenderSpec::Scatter(s) => Some(&s.marks),
        ChartRenderSpec::Bubble(s) => Some(&s.marks),
        ChartRenderSpec::XyLines(s) => Some(&s.marks),
        ChartRenderSpec::TimelineBars(_)
        | ChartRenderSpec::StackedTimelineBars(_)
        | ChartRenderSpec::GroupedBars(_)
        | ChartRenderSpec::MultiScenarioLines(_)
        | ChartRenderSpec::StackedArea(_)
        | ChartRenderSpec::VarianceBridge(_)
        | ChartRenderSpec::HorizontalBars(_)
        | ChartRenderSpec::GroupedHorizontalBars(_)
        | ChartRenderSpec::StackedHorizontalBars(_)
        | ChartRenderSpec::FootballField(_)
        | ChartRenderSpec::Pie(_)
        | ChartRenderSpec::Donut(_)
        | ChartRenderSpec::Sankey(_)
        | ChartRenderSpec::Treemap(_)
        | ChartRenderSpec::GroupedTreemap(_) => None,
    }
}

fn mark_kind_and_emphasis(
    spec: &ChartRenderSpec,
    mark_index: usize,
) -> Option<(ChartMarkKind, u8)> {
    if let Some(marks) = cartesian_marks(spec) {
        let mark = marks.get(mark_index)?;
        let emp = match mark {
            ChartMark::LineOverlay(lo) => emphasis_rank(lo.emphasis),
            ChartMark::ReferenceLine(_)
            | ChartMark::CategoryLine(_)
            | ChartMark::Band(_)
            | ChartMark::PointMarker(_)
            | ChartMark::Callout(_)
            | ChartMark::GrowthArrow(_) => 1,
        };
        return Some((mark.kind(), emp));
    }
    if let Some(marks) = xy_marks(spec) {
        let mark = marks.get(mark_index)?;
        return Some((mark.kind(), 1));
    }
    None
}

fn series_emphasis_rank(spec: &ChartRenderSpec, series_index: usize) -> u8 {
    match spec {
        ChartRenderSpec::MultiScenarioLines(s) => s
            .series
            .get(series_index)
            .map_or(1, |ser| emphasis_rank(ser.emphasis)),
        ChartRenderSpec::XyLines(s) => s
            .series
            .get(series_index)
            .map_or(1, |ser| emphasis_rank(ser.emphasis)),
        ChartRenderSpec::TimelineBars(_)
        | ChartRenderSpec::StackedTimelineBars(_)
        | ChartRenderSpec::GroupedBars(_)
        | ChartRenderSpec::StackedArea(_)
        | ChartRenderSpec::VarianceBridge(_)
        | ChartRenderSpec::HorizontalBars(_)
        | ChartRenderSpec::GroupedHorizontalBars(_)
        | ChartRenderSpec::StackedHorizontalBars(_)
        | ChartRenderSpec::FootballField(_)
        | ChartRenderSpec::Scatter(_)
        | ChartRenderSpec::Bubble(_)
        | ChartRenderSpec::Pie(_)
        | ChartRenderSpec::Donut(_)
        | ChartRenderSpec::Sankey(_)
        | ChartRenderSpec::Treemap(_)
        | ChartRenderSpec::GroupedTreemap(_) => 1,
    }
}

fn record_authored_key(counts: &mut IndexMap<SemanticChartKey, usize>, key: SemanticChartKey) {
    *counts.entry(key).or_insert(0) += 1;
}

fn record_cartesian_marks(counts: &mut IndexMap<SemanticChartKey, usize>, marks: &[ChartMark]) {
    for mark in marks {
        record_authored_key(
            counts,
            SemanticChartKey::Mark {
                kind: mark.kind(),
                label: mark.label().map(str::to_owned),
            },
        );
    }
}

fn record_xy_marks(counts: &mut IndexMap<SemanticChartKey, usize>, marks: &[XyChartMark]) {
    for mark in marks {
        record_authored_key(
            counts,
            SemanticChartKey::Mark {
                kind: mark.kind(),
                label: mark.label().map(str::to_owned),
            },
        );
    }
}

/// Counts authored item frequencies per `SemanticChartKey` across `spec`, returning the set of
/// ambiguous keys (count `> 1`) that must be excluded from cross-page matching.
fn collect_ambiguous_keys(spec: &ChartRenderSpec) -> IndexSet<SemanticChartKey> {
    let mut counts: IndexMap<SemanticChartKey, usize> = IndexMap::new();

    match spec {
        ChartRenderSpec::TimelineBars(s) => {
            for cat in &s.categories {
                record_authored_key(&mut counts, SemanticChartKey::SingleItem(cat.clone()));
            }
            record_cartesian_marks(&mut counts, &s.marks);
        }
        ChartRenderSpec::HorizontalBars(s) => {
            for cat in &s.categories {
                record_authored_key(&mut counts, SemanticChartKey::SingleItem(cat.clone()));
            }
            record_cartesian_marks(&mut counts, &s.marks);
        }
        ChartRenderSpec::GroupedBars(s) => {
            for cat in &s.categories {
                for ser in &s.series {
                    record_authored_key(
                        &mut counts,
                        SemanticChartKey::SeriesItem(cat.clone(), ser.name.clone()),
                    );
                }
            }
            record_cartesian_marks(&mut counts, &s.marks);
        }
        ChartRenderSpec::GroupedHorizontalBars(s) => {
            for cat in &s.categories {
                for ser in &s.series {
                    record_authored_key(
                        &mut counts,
                        SemanticChartKey::SeriesItem(cat.clone(), ser.name.clone()),
                    );
                }
            }
            record_cartesian_marks(&mut counts, &s.marks);
        }
        ChartRenderSpec::StackedTimelineBars(s) => {
            for cat in &s.categories {
                record_authored_key(&mut counts, SemanticChartKey::StackCategory(cat.clone()));
                for ser in &s.series {
                    record_authored_key(
                        &mut counts,
                        SemanticChartKey::SeriesItem(cat.clone(), ser.name.clone()),
                    );
                }
            }
            record_cartesian_marks(&mut counts, &s.marks);
        }
        ChartRenderSpec::StackedHorizontalBars(s) => {
            for cat in &s.categories {
                record_authored_key(&mut counts, SemanticChartKey::StackCategory(cat.clone()));
                for ser in &s.series {
                    record_authored_key(
                        &mut counts,
                        SemanticChartKey::SeriesItem(cat.clone(), ser.name.clone()),
                    );
                }
            }
            record_cartesian_marks(&mut counts, &s.marks);
        }
        ChartRenderSpec::VarianceBridge(s) => {
            for step in &s.steps {
                record_authored_key(
                    &mut counts,
                    SemanticChartKey::SingleItem(step.label.clone()),
                );
            }
            record_cartesian_marks(&mut counts, &s.marks);
        }
        ChartRenderSpec::MultiScenarioLines(s) => {
            for ser in &s.series {
                record_authored_key(&mut counts, SemanticChartKey::Series(ser.name.clone()));
            }
            record_cartesian_marks(&mut counts, &s.marks);
        }
        ChartRenderSpec::StackedArea(s) => {
            for ser in &s.series {
                record_authored_key(&mut counts, SemanticChartKey::Series(ser.name.clone()));
            }
            record_cartesian_marks(&mut counts, &s.marks);
        }
        ChartRenderSpec::FootballField(s) => {
            for label in s.range_labels() {
                record_authored_key(&mut counts, SemanticChartKey::SingleItem(label));
            }
            record_cartesian_marks(&mut counts, &s.marks);
        }
        ChartRenderSpec::Scatter(s) => {
            if s.series.len() == 1 {
                if let Some(ser) = s.series.first() {
                    for pt in &ser.points {
                        if let Some(lbl) = &pt.label {
                            record_authored_key(
                                &mut counts,
                                SemanticChartKey::SingleItem(lbl.clone()),
                            );
                        }
                    }
                }
            } else {
                for ser in &s.series {
                    for pt in &ser.points {
                        if let Some(lbl) = &pt.label {
                            record_authored_key(
                                &mut counts,
                                SemanticChartKey::SeriesItem(ser.name.clone(), lbl.clone()),
                            );
                        }
                    }
                }
            }
            record_xy_marks(&mut counts, &s.marks);
        }
        ChartRenderSpec::Bubble(s) => {
            if s.series.len() == 1 {
                if let Some(ser) = s.series.first() {
                    for pt in &ser.points {
                        if let Some(lbl) = &pt.label {
                            record_authored_key(
                                &mut counts,
                                SemanticChartKey::SingleItem(lbl.clone()),
                            );
                        }
                    }
                }
            } else {
                for ser in &s.series {
                    for pt in &ser.points {
                        if let Some(lbl) = &pt.label {
                            record_authored_key(
                                &mut counts,
                                SemanticChartKey::SeriesItem(ser.name.clone(), lbl.clone()),
                            );
                        }
                    }
                }
            }
            record_xy_marks(&mut counts, &s.marks);
        }
        ChartRenderSpec::XyLines(s) => {
            for ser in &s.series {
                record_authored_key(&mut counts, SemanticChartKey::Series(ser.name.clone()));
            }
            record_xy_marks(&mut counts, &s.marks);
        }
        ChartRenderSpec::Pie(s) => {
            for sl in &s.slices {
                record_authored_key(&mut counts, SemanticChartKey::SingleItem(sl.label.clone()));
            }
        }
        ChartRenderSpec::Donut(s) => {
            for sl in &s.slices {
                record_authored_key(&mut counts, SemanticChartKey::SingleItem(sl.label.clone()));
            }
        }
        ChartRenderSpec::Sankey(s) => {
            for stage in &s.stages {
                for node in &stage.nodes {
                    record_authored_key(&mut counts, SemanticChartKey::SankeyNode(node.id.clone()));
                }
            }
            for link in &s.links {
                record_authored_key(
                    &mut counts,
                    SemanticChartKey::SankeyLink(link.source.clone(), link.target.clone()),
                );
            }
        }
        ChartRenderSpec::Treemap(s) => {
            for item in &s.items {
                record_authored_key(
                    &mut counts,
                    SemanticChartKey::SingleItem(item.label.clone()),
                );
            }
        }
        ChartRenderSpec::GroupedTreemap(s) => {
            for group in &s.groups {
                record_authored_key(
                    &mut counts,
                    SemanticChartKey::TreemapGroup(group.label.clone()),
                );
                for item in &group.items {
                    record_authored_key(
                        &mut counts,
                        SemanticChartKey::SeriesItem(group.label.clone(), item.label.clone()),
                    );
                }
            }
        }
    }

    counts
        .into_iter()
        .filter_map(|(key, count)| (count > 1).then_some(key))
        .collect()
}

/// Derives a semantic matching key for `(spec, target)`, returning `None` for unlabeled XY points,
/// virtual `SankeyStage`, out-of-bounds indices, or ambiguous duplicate keys.
fn derive_semantic_key(
    spec: &ChartRenderSpec,
    target: &ChartTarget,
    same_node: bool,
    ambiguous: &IndexSet<SemanticChartKey>,
) -> Option<SemanticChartKey> {
    if same_node {
        return Some(SemanticChartKey::ExactTarget(target.clone()));
    }

    let key = match target {
        ChartTarget::Bar { category_index } => match spec {
            ChartRenderSpec::TimelineBars(s) => s
                .categories
                .get(*category_index)
                .map(|c| SemanticChartKey::SingleItem(c.clone())),
            ChartRenderSpec::HorizontalBars(s) => s
                .categories
                .get(*category_index)
                .map(|c| SemanticChartKey::SingleItem(c.clone())),
            ChartRenderSpec::StackedTimelineBars(_)
            | ChartRenderSpec::GroupedBars(_)
            | ChartRenderSpec::MultiScenarioLines(_)
            | ChartRenderSpec::StackedArea(_)
            | ChartRenderSpec::VarianceBridge(_)
            | ChartRenderSpec::GroupedHorizontalBars(_)
            | ChartRenderSpec::StackedHorizontalBars(_)
            | ChartRenderSpec::FootballField(_)
            | ChartRenderSpec::Scatter(_)
            | ChartRenderSpec::Bubble(_)
            | ChartRenderSpec::XyLines(_)
            | ChartRenderSpec::Pie(_)
            | ChartRenderSpec::Donut(_)
            | ChartRenderSpec::Sankey(_)
            | ChartRenderSpec::Treemap(_)
            | ChartRenderSpec::GroupedTreemap(_) => None,
        },
        ChartTarget::GroupedBar {
            category_index,
            series_index,
        } => match spec {
            ChartRenderSpec::GroupedBars(s) => {
                let cat = s.categories.get(*category_index)?;
                let ser = s.series.get(*series_index)?;
                Some(SemanticChartKey::SeriesItem(cat.clone(), ser.name.clone()))
            }
            ChartRenderSpec::GroupedHorizontalBars(s) => {
                let cat = s.categories.get(*category_index)?;
                let ser = s.series.get(*series_index)?;
                Some(SemanticChartKey::SeriesItem(cat.clone(), ser.name.clone()))
            }
            ChartRenderSpec::TimelineBars(_)
            | ChartRenderSpec::StackedTimelineBars(_)
            | ChartRenderSpec::MultiScenarioLines(_)
            | ChartRenderSpec::StackedArea(_)
            | ChartRenderSpec::VarianceBridge(_)
            | ChartRenderSpec::HorizontalBars(_)
            | ChartRenderSpec::StackedHorizontalBars(_)
            | ChartRenderSpec::FootballField(_)
            | ChartRenderSpec::Scatter(_)
            | ChartRenderSpec::Bubble(_)
            | ChartRenderSpec::XyLines(_)
            | ChartRenderSpec::Pie(_)
            | ChartRenderSpec::Donut(_)
            | ChartRenderSpec::Sankey(_)
            | ChartRenderSpec::Treemap(_)
            | ChartRenderSpec::GroupedTreemap(_) => None,
        },
        ChartTarget::StackedSegment {
            category_index,
            series_index,
        } => match spec {
            ChartRenderSpec::StackedTimelineBars(s) => {
                let cat = s.categories.get(*category_index)?;
                let ser = s.series.get(*series_index)?;
                Some(SemanticChartKey::SeriesItem(cat.clone(), ser.name.clone()))
            }
            ChartRenderSpec::StackedHorizontalBars(s) => {
                let cat = s.categories.get(*category_index)?;
                let ser = s.series.get(*series_index)?;
                Some(SemanticChartKey::SeriesItem(cat.clone(), ser.name.clone()))
            }
            ChartRenderSpec::TimelineBars(_)
            | ChartRenderSpec::GroupedBars(_)
            | ChartRenderSpec::MultiScenarioLines(_)
            | ChartRenderSpec::StackedArea(_)
            | ChartRenderSpec::VarianceBridge(_)
            | ChartRenderSpec::HorizontalBars(_)
            | ChartRenderSpec::GroupedHorizontalBars(_)
            | ChartRenderSpec::FootballField(_)
            | ChartRenderSpec::Scatter(_)
            | ChartRenderSpec::Bubble(_)
            | ChartRenderSpec::XyLines(_)
            | ChartRenderSpec::Pie(_)
            | ChartRenderSpec::Donut(_)
            | ChartRenderSpec::Sankey(_)
            | ChartRenderSpec::Treemap(_)
            | ChartRenderSpec::GroupedTreemap(_) => None,
        },
        ChartTarget::StackCategory { category_index } => match spec {
            ChartRenderSpec::StackedTimelineBars(s) => s
                .categories
                .get(*category_index)
                .map(|c| SemanticChartKey::StackCategory(c.clone())),
            ChartRenderSpec::StackedHorizontalBars(s) => s
                .categories
                .get(*category_index)
                .map(|c| SemanticChartKey::StackCategory(c.clone())),
            ChartRenderSpec::TimelineBars(_)
            | ChartRenderSpec::GroupedBars(_)
            | ChartRenderSpec::MultiScenarioLines(_)
            | ChartRenderSpec::StackedArea(_)
            | ChartRenderSpec::VarianceBridge(_)
            | ChartRenderSpec::HorizontalBars(_)
            | ChartRenderSpec::GroupedHorizontalBars(_)
            | ChartRenderSpec::FootballField(_)
            | ChartRenderSpec::Scatter(_)
            | ChartRenderSpec::Bubble(_)
            | ChartRenderSpec::XyLines(_)
            | ChartRenderSpec::Pie(_)
            | ChartRenderSpec::Donut(_)
            | ChartRenderSpec::Sankey(_)
            | ChartRenderSpec::Treemap(_)
            | ChartRenderSpec::GroupedTreemap(_) => None,
        },
        ChartTarget::BridgeStep { step_index } => match spec {
            ChartRenderSpec::VarianceBridge(s) => s
                .steps
                .get(*step_index)
                .map(|step| SemanticChartKey::SingleItem(step.label.clone())),
            ChartRenderSpec::TimelineBars(_)
            | ChartRenderSpec::StackedTimelineBars(_)
            | ChartRenderSpec::GroupedBars(_)
            | ChartRenderSpec::MultiScenarioLines(_)
            | ChartRenderSpec::StackedArea(_)
            | ChartRenderSpec::HorizontalBars(_)
            | ChartRenderSpec::GroupedHorizontalBars(_)
            | ChartRenderSpec::StackedHorizontalBars(_)
            | ChartRenderSpec::FootballField(_)
            | ChartRenderSpec::Scatter(_)
            | ChartRenderSpec::Bubble(_)
            | ChartRenderSpec::XyLines(_)
            | ChartRenderSpec::Pie(_)
            | ChartRenderSpec::Donut(_)
            | ChartRenderSpec::Sankey(_)
            | ChartRenderSpec::Treemap(_)
            | ChartRenderSpec::GroupedTreemap(_) => None,
        },
        ChartTarget::Series { series_index } => match spec {
            ChartRenderSpec::MultiScenarioLines(s) => s
                .series
                .get(*series_index)
                .map(|ser| SemanticChartKey::Series(ser.name.clone())),
            ChartRenderSpec::StackedArea(s) => s
                .series
                .get(*series_index)
                .map(|ser| SemanticChartKey::Series(ser.name.clone())),
            ChartRenderSpec::XyLines(s) => s
                .series
                .get(*series_index)
                .map(|ser| SemanticChartKey::Series(ser.name.clone())),
            ChartRenderSpec::TimelineBars(_)
            | ChartRenderSpec::StackedTimelineBars(_)
            | ChartRenderSpec::GroupedBars(_)
            | ChartRenderSpec::VarianceBridge(_)
            | ChartRenderSpec::HorizontalBars(_)
            | ChartRenderSpec::GroupedHorizontalBars(_)
            | ChartRenderSpec::StackedHorizontalBars(_)
            | ChartRenderSpec::FootballField(_)
            | ChartRenderSpec::Scatter(_)
            | ChartRenderSpec::Bubble(_)
            | ChartRenderSpec::Pie(_)
            | ChartRenderSpec::Donut(_)
            | ChartRenderSpec::Sankey(_)
            | ChartRenderSpec::Treemap(_)
            | ChartRenderSpec::GroupedTreemap(_) => None,
        },
        ChartTarget::Range { range_index } => match spec {
            ChartRenderSpec::FootballField(s) => match &s.mode {
                FootballFieldMode::Uniform { ranges, .. } => ranges
                    .get(*range_index)
                    .map(|r| SemanticChartKey::SingleItem(r.label.clone())),
                FootballFieldMode::Diverging { ranges, .. } => ranges
                    .get(*range_index)
                    .map(|r| SemanticChartKey::SingleItem(r.label.clone())),
            },
            ChartRenderSpec::TimelineBars(_)
            | ChartRenderSpec::StackedTimelineBars(_)
            | ChartRenderSpec::GroupedBars(_)
            | ChartRenderSpec::MultiScenarioLines(_)
            | ChartRenderSpec::StackedArea(_)
            | ChartRenderSpec::VarianceBridge(_)
            | ChartRenderSpec::HorizontalBars(_)
            | ChartRenderSpec::GroupedHorizontalBars(_)
            | ChartRenderSpec::StackedHorizontalBars(_)
            | ChartRenderSpec::Scatter(_)
            | ChartRenderSpec::Bubble(_)
            | ChartRenderSpec::XyLines(_)
            | ChartRenderSpec::Pie(_)
            | ChartRenderSpec::Donut(_)
            | ChartRenderSpec::Sankey(_)
            | ChartRenderSpec::Treemap(_)
            | ChartRenderSpec::GroupedTreemap(_) => None,
        },
        ChartTarget::XyPoint {
            series_index,
            point_index,
        } => match spec {
            ChartRenderSpec::Scatter(s) => {
                let ser = s.series.get(*series_index)?;
                let pt = ser.points.get(*point_index)?;
                let lbl = pt.label.as_ref()?;
                if s.series.len() == 1 {
                    Some(SemanticChartKey::SingleItem(lbl.clone()))
                } else {
                    Some(SemanticChartKey::SeriesItem(ser.name.clone(), lbl.clone()))
                }
            }
            ChartRenderSpec::Bubble(s) => {
                let ser = s.series.get(*series_index)?;
                let pt = ser.points.get(*point_index)?;
                let lbl = pt.label.as_ref()?;
                if s.series.len() == 1 {
                    Some(SemanticChartKey::SingleItem(lbl.clone()))
                } else {
                    Some(SemanticChartKey::SeriesItem(ser.name.clone(), lbl.clone()))
                }
            }
            ChartRenderSpec::TimelineBars(_)
            | ChartRenderSpec::StackedTimelineBars(_)
            | ChartRenderSpec::GroupedBars(_)
            | ChartRenderSpec::MultiScenarioLines(_)
            | ChartRenderSpec::StackedArea(_)
            | ChartRenderSpec::VarianceBridge(_)
            | ChartRenderSpec::HorizontalBars(_)
            | ChartRenderSpec::GroupedHorizontalBars(_)
            | ChartRenderSpec::StackedHorizontalBars(_)
            | ChartRenderSpec::FootballField(_)
            | ChartRenderSpec::XyLines(_)
            | ChartRenderSpec::Pie(_)
            | ChartRenderSpec::Donut(_)
            | ChartRenderSpec::Sankey(_)
            | ChartRenderSpec::Treemap(_)
            | ChartRenderSpec::GroupedTreemap(_) => None,
        },
        ChartTarget::Slice { slice_index } => match spec {
            ChartRenderSpec::Pie(s) => s
                .slices
                .get(*slice_index)
                .map(|sl| SemanticChartKey::SingleItem(sl.label.clone())),
            ChartRenderSpec::Donut(s) => s
                .slices
                .get(*slice_index)
                .map(|sl| SemanticChartKey::SingleItem(sl.label.clone())),
            ChartRenderSpec::TimelineBars(_)
            | ChartRenderSpec::StackedTimelineBars(_)
            | ChartRenderSpec::GroupedBars(_)
            | ChartRenderSpec::MultiScenarioLines(_)
            | ChartRenderSpec::StackedArea(_)
            | ChartRenderSpec::VarianceBridge(_)
            | ChartRenderSpec::HorizontalBars(_)
            | ChartRenderSpec::GroupedHorizontalBars(_)
            | ChartRenderSpec::StackedHorizontalBars(_)
            | ChartRenderSpec::FootballField(_)
            | ChartRenderSpec::Scatter(_)
            | ChartRenderSpec::Bubble(_)
            | ChartRenderSpec::XyLines(_)
            | ChartRenderSpec::Sankey(_)
            | ChartRenderSpec::Treemap(_)
            | ChartRenderSpec::GroupedTreemap(_) => None,
        },
        ChartTarget::DonutCenter {} => Some(SemanticChartKey::DonutCenter),
        ChartTarget::Tile {
            group_index,
            item_index,
        } => match (group_index, spec) {
            (None, ChartRenderSpec::Treemap(s)) => s
                .items
                .get(*item_index)
                .map(|item| SemanticChartKey::SingleItem(item.label.clone())),
            (Some(g), ChartRenderSpec::GroupedTreemap(s)) => {
                let grp = s.groups.get(*g)?;
                let item = grp.items.get(*item_index)?;
                Some(SemanticChartKey::SeriesItem(
                    grp.label.clone(),
                    item.label.clone(),
                ))
            }
            (
                None | Some(_),
                ChartRenderSpec::TimelineBars(_)
                | ChartRenderSpec::StackedTimelineBars(_)
                | ChartRenderSpec::GroupedBars(_)
                | ChartRenderSpec::MultiScenarioLines(_)
                | ChartRenderSpec::StackedArea(_)
                | ChartRenderSpec::VarianceBridge(_)
                | ChartRenderSpec::HorizontalBars(_)
                | ChartRenderSpec::GroupedHorizontalBars(_)
                | ChartRenderSpec::StackedHorizontalBars(_)
                | ChartRenderSpec::FootballField(_)
                | ChartRenderSpec::Scatter(_)
                | ChartRenderSpec::Bubble(_)
                | ChartRenderSpec::XyLines(_)
                | ChartRenderSpec::Pie(_)
                | ChartRenderSpec::Donut(_)
                | ChartRenderSpec::Sankey(_),
            )
            | (Some(_), ChartRenderSpec::Treemap(_))
            | (None, ChartRenderSpec::GroupedTreemap(_)) => None,
        },
        ChartTarget::TreemapGroup { group_index } => match spec {
            ChartRenderSpec::GroupedTreemap(s) => s
                .groups
                .get(*group_index)
                .map(|g| SemanticChartKey::TreemapGroup(g.label.clone())),
            ChartRenderSpec::TimelineBars(_)
            | ChartRenderSpec::StackedTimelineBars(_)
            | ChartRenderSpec::GroupedBars(_)
            | ChartRenderSpec::MultiScenarioLines(_)
            | ChartRenderSpec::StackedArea(_)
            | ChartRenderSpec::VarianceBridge(_)
            | ChartRenderSpec::HorizontalBars(_)
            | ChartRenderSpec::GroupedHorizontalBars(_)
            | ChartRenderSpec::StackedHorizontalBars(_)
            | ChartRenderSpec::FootballField(_)
            | ChartRenderSpec::Scatter(_)
            | ChartRenderSpec::Bubble(_)
            | ChartRenderSpec::XyLines(_)
            | ChartRenderSpec::Pie(_)
            | ChartRenderSpec::Donut(_)
            | ChartRenderSpec::Sankey(_)
            | ChartRenderSpec::Treemap(_) => None,
        },
        ChartTarget::SankeyStage { .. } => None,
        ChartTarget::SankeyNode { node_id } => Some(SemanticChartKey::SankeyNode(node_id.clone())),
        ChartTarget::SankeyLink {
            source_id,
            target_id,
        } => Some(SemanticChartKey::SankeyLink(
            source_id.clone(),
            target_id.clone(),
        )),
        ChartTarget::Mark { mark_index } => {
            if let Some(marks) = cartesian_marks(spec) {
                let m = marks.get(*mark_index)?;
                Some(SemanticChartKey::Mark {
                    kind: m.kind(),
                    label: m.label().map(str::to_owned),
                })
            } else if let Some(marks) = xy_marks(spec) {
                let m = marks.get(*mark_index)?;
                Some(SemanticChartKey::Mark {
                    kind: m.kind(),
                    label: m.label().map(str::to_owned),
                })
            } else {
                None
            }
        }
    }?;

    if ambiguous.contains(&key) {
        None
    } else {
        Some(key)
    }
}

/// Normalizes `(spec, target, part)` exhaustively so `Scatter` `XyPoint` `Marker` and `Lollipop`
/// `Bar` `Marker` map to `PrimaryBody` while `Lollipop` `Bar` `Shape` maps to `LollipopStem`.
fn normalize_chart_part(
    spec: &ChartRenderSpec,
    target: &ChartTarget,
    part: ChartPart,
) -> NormalizedChartPart {
    let default_part = match part {
        ChartPart::Shape => NormalizedChartPart::PrimaryBody,
        ChartPart::Stroke => NormalizedChartPart::Stroke,
        ChartPart::Connector => NormalizedChartPart::Connector,
        ChartPart::Marker => NormalizedChartPart::Marker,
        ChartPart::Arrowhead => NormalizedChartPart::Arrowhead,
        ChartPart::Leader => NormalizedChartPart::Leader,
        ChartPart::Label => NormalizedChartPart::Label,
        ChartPart::Backdrop => NormalizedChartPart::Backdrop,
    };

    match spec {
        ChartRenderSpec::Scatter(_) => match target {
            ChartTarget::XyPoint { .. } => match part {
                ChartPart::Marker => NormalizedChartPart::PrimaryBody,
                ChartPart::Shape
                | ChartPart::Stroke
                | ChartPart::Connector
                | ChartPart::Arrowhead
                | ChartPart::Leader
                | ChartPart::Label
                | ChartPart::Backdrop => default_part,
            },
            ChartTarget::Bar { .. }
            | ChartTarget::GroupedBar { .. }
            | ChartTarget::StackedSegment { .. }
            | ChartTarget::StackCategory { .. }
            | ChartTarget::BridgeStep { .. }
            | ChartTarget::Series { .. }
            | ChartTarget::Range { .. }
            | ChartTarget::Slice { .. }
            | ChartTarget::DonutCenter {}
            | ChartTarget::Tile { .. }
            | ChartTarget::TreemapGroup { .. }
            | ChartTarget::SankeyStage { .. }
            | ChartTarget::SankeyNode { .. }
            | ChartTarget::SankeyLink { .. }
            | ChartTarget::Mark { .. } => default_part,
        },
        ChartRenderSpec::TimelineBars(s) => match s.style {
            BarStyle::Bar => default_part,
            BarStyle::Lollipop => match target {
                ChartTarget::Bar { .. } => match part {
                    ChartPart::Marker => NormalizedChartPart::PrimaryBody,
                    ChartPart::Shape => NormalizedChartPart::LollipopStem,
                    ChartPart::Stroke
                    | ChartPart::Connector
                    | ChartPart::Arrowhead
                    | ChartPart::Leader
                    | ChartPart::Label
                    | ChartPart::Backdrop => default_part,
                },
                ChartTarget::GroupedBar { .. }
                | ChartTarget::StackedSegment { .. }
                | ChartTarget::StackCategory { .. }
                | ChartTarget::BridgeStep { .. }
                | ChartTarget::Series { .. }
                | ChartTarget::Range { .. }
                | ChartTarget::XyPoint { .. }
                | ChartTarget::Slice { .. }
                | ChartTarget::DonutCenter {}
                | ChartTarget::Tile { .. }
                | ChartTarget::TreemapGroup { .. }
                | ChartTarget::SankeyStage { .. }
                | ChartTarget::SankeyNode { .. }
                | ChartTarget::SankeyLink { .. }
                | ChartTarget::Mark { .. } => default_part,
            },
        },
        ChartRenderSpec::HorizontalBars(s) => match s.style {
            BarStyle::Bar => default_part,
            BarStyle::Lollipop => match target {
                ChartTarget::Bar { .. } => match part {
                    ChartPart::Marker => NormalizedChartPart::PrimaryBody,
                    ChartPart::Shape => NormalizedChartPart::LollipopStem,
                    ChartPart::Stroke
                    | ChartPart::Connector
                    | ChartPart::Arrowhead
                    | ChartPart::Leader
                    | ChartPart::Label
                    | ChartPart::Backdrop => default_part,
                },
                ChartTarget::GroupedBar { .. }
                | ChartTarget::StackedSegment { .. }
                | ChartTarget::StackCategory { .. }
                | ChartTarget::BridgeStep { .. }
                | ChartTarget::Series { .. }
                | ChartTarget::Range { .. }
                | ChartTarget::XyPoint { .. }
                | ChartTarget::Slice { .. }
                | ChartTarget::DonutCenter {}
                | ChartTarget::Tile { .. }
                | ChartTarget::TreemapGroup { .. }
                | ChartTarget::SankeyStage { .. }
                | ChartTarget::SankeyNode { .. }
                | ChartTarget::SankeyLink { .. }
                | ChartTarget::Mark { .. } => default_part,
            },
        },
        ChartRenderSpec::StackedTimelineBars(_)
        | ChartRenderSpec::GroupedBars(_)
        | ChartRenderSpec::MultiScenarioLines(_)
        | ChartRenderSpec::StackedArea(_)
        | ChartRenderSpec::VarianceBridge(_)
        | ChartRenderSpec::GroupedHorizontalBars(_)
        | ChartRenderSpec::StackedHorizontalBars(_)
        | ChartRenderSpec::FootballField(_)
        | ChartRenderSpec::Bubble(_)
        | ChartRenderSpec::XyLines(_)
        | ChartRenderSpec::Pie(_)
        | ChartRenderSpec::Donut(_)
        | ChartRenderSpec::Sankey(_)
        | ChartRenderSpec::Treemap(_)
        | ChartRenderSpec::GroupedTreemap(_) => default_part,
    }
}

fn compute_z_order_tier(
    spec: &ChartRenderSpec,
    target: &ChartTarget,
    norm_part: NormalizedChartPart,
) -> ZOrderTier {
    match target {
        ChartTarget::Mark { mark_index } => {
            let (kind, emp) = mark_kind_and_emphasis(spec, *mark_index)
                .unwrap_or((ChartMarkKind::ReferenceLine, 1));
            match kind {
                ChartMarkKind::Band => match norm_part {
                    NormalizedChartPart::PrimaryBody => ZOrderTier::BandPrimaryBody,
                    NormalizedChartPart::Stroke => ZOrderTier::BandStroke,
                    NormalizedChartPart::Leader => ZOrderTier::InlineMarkLeader,
                    NormalizedChartPart::Backdrop
                    | NormalizedChartPart::LollipopStem
                    | NormalizedChartPart::Connector
                    | NormalizedChartPart::Marker
                    | NormalizedChartPart::Arrowhead => ZOrderTier::InlineMarkBackdrop,
                    NormalizedChartPart::Label => ZOrderTier::InlineMarkLabel,
                },
                ChartMarkKind::LineOverlay => match norm_part {
                    NormalizedChartPart::Stroke
                    | NormalizedChartPart::PrimaryBody
                    | NormalizedChartPart::LollipopStem
                    | NormalizedChartPart::Connector
                    | NormalizedChartPart::Arrowhead => ZOrderTier::LineOverlay {
                        emphasis_rank: emp,
                        is_marker: false,
                    },
                    NormalizedChartPart::Marker => ZOrderTier::LineOverlay {
                        emphasis_rank: emp,
                        is_marker: true,
                    },
                    NormalizedChartPart::Leader => ZOrderTier::InlineMarkLeader,
                    NormalizedChartPart::Backdrop => ZOrderTier::InlineMarkBackdrop,
                    NormalizedChartPart::Label => ZOrderTier::InlineMarkLabel,
                },
                ChartMarkKind::ReferenceLine | ChartMarkKind::CategoryLine => match norm_part {
                    NormalizedChartPart::Stroke
                    | NormalizedChartPart::PrimaryBody
                    | NormalizedChartPart::LollipopStem
                    | NormalizedChartPart::Connector
                    | NormalizedChartPart::Marker
                    | NormalizedChartPart::Arrowhead => ZOrderTier::AxisLineMarkStroke,
                    NormalizedChartPart::Leader => ZOrderTier::InlineMarkLeader,
                    NormalizedChartPart::Backdrop => ZOrderTier::InlineMarkBackdrop,
                    NormalizedChartPart::Label => ZOrderTier::InlineMarkLabel,
                },
                ChartMarkKind::PointMarker => match norm_part {
                    NormalizedChartPart::Marker
                    | NormalizedChartPart::PrimaryBody
                    | NormalizedChartPart::LollipopStem
                    | NormalizedChartPart::Stroke
                    | NormalizedChartPart::Connector
                    | NormalizedChartPart::Arrowhead => ZOrderTier::PointMarkerShape,
                    NormalizedChartPart::Leader => ZOrderTier::InlineMarkLeader,
                    NormalizedChartPart::Backdrop => ZOrderTier::InlineMarkBackdrop,
                    NormalizedChartPart::Label => ZOrderTier::InlineMarkLabel,
                },
                ChartMarkKind::GrowthArrow => match norm_part {
                    NormalizedChartPart::Stroke
                    | NormalizedChartPart::PrimaryBody
                    | NormalizedChartPart::LollipopStem
                    | NormalizedChartPart::Connector
                    | NormalizedChartPart::Leader
                    | NormalizedChartPart::Marker => ZOrderTier::GrowthArrowStroke,
                    NormalizedChartPart::Arrowhead => ZOrderTier::GrowthArrowArrowhead,
                    NormalizedChartPart::Backdrop => ZOrderTier::GrowthArrowBackdrop,
                    NormalizedChartPart::Label => ZOrderTier::GrowthArrowLabel,
                },
                ChartMarkKind::Callout => match norm_part {
                    NormalizedChartPart::Leader
                    | NormalizedChartPart::Stroke
                    | NormalizedChartPart::Connector => ZOrderTier::CalloutLeader,
                    NormalizedChartPart::Marker
                    | NormalizedChartPart::PrimaryBody
                    | NormalizedChartPart::LollipopStem => ZOrderTier::CalloutMarker,
                    NormalizedChartPart::Backdrop => ZOrderTier::CalloutBackdrop,
                    NormalizedChartPart::Arrowhead => ZOrderTier::CalloutArrowhead,
                    NormalizedChartPart::Label => ZOrderTier::CalloutLabel,
                },
            }
        }
        ChartTarget::Bar { .. }
        | ChartTarget::GroupedBar { .. }
        | ChartTarget::StackedSegment { .. }
        | ChartTarget::StackCategory { .. }
        | ChartTarget::BridgeStep { .. }
        | ChartTarget::Series { .. }
        | ChartTarget::Range { .. }
        | ChartTarget::XyPoint { .. }
        | ChartTarget::Slice { .. }
        | ChartTarget::DonutCenter {}
        | ChartTarget::Tile { .. }
        | ChartTarget::TreemapGroup { .. }
        | ChartTarget::SankeyStage { .. }
        | ChartTarget::SankeyNode { .. }
        | ChartTarget::SankeyLink { .. } => match norm_part {
            NormalizedChartPart::LollipopStem => ZOrderTier::LollipopStem,
            NormalizedChartPart::PrimaryBody => match target {
                ChartTarget::SankeyLink { .. } | ChartTarget::TreemapGroup { .. } => {
                    ZOrderTier::DataBackdropBody
                }
                ChartTarget::Bar { .. }
                | ChartTarget::GroupedBar { .. }
                | ChartTarget::StackedSegment { .. }
                | ChartTarget::StackCategory { .. }
                | ChartTarget::BridgeStep { .. }
                | ChartTarget::Series { .. }
                | ChartTarget::Range { .. }
                | ChartTarget::XyPoint { .. }
                | ChartTarget::Slice { .. }
                | ChartTarget::DonutCenter {}
                | ChartTarget::Tile { .. }
                | ChartTarget::SankeyStage { .. }
                | ChartTarget::SankeyNode { .. }
                | ChartTarget::Mark { .. } => ZOrderTier::DataPrimaryBody,
            },
            NormalizedChartPart::Stroke => match target {
                ChartTarget::StackCategory { .. } => ZOrderTier::StackCategoryStroke,
                ChartTarget::Series { series_index } => ZOrderTier::SeriesOverlay {
                    emphasis_rank: series_emphasis_rank(spec, *series_index),
                    is_marker: false,
                },
                ChartTarget::Bar { .. }
                | ChartTarget::GroupedBar { .. }
                | ChartTarget::StackedSegment { .. }
                | ChartTarget::BridgeStep { .. }
                | ChartTarget::Range { .. }
                | ChartTarget::XyPoint { .. }
                | ChartTarget::Slice { .. }
                | ChartTarget::DonutCenter {}
                | ChartTarget::Tile { .. }
                | ChartTarget::TreemapGroup { .. }
                | ChartTarget::SankeyStage { .. }
                | ChartTarget::SankeyNode { .. }
                | ChartTarget::SankeyLink { .. }
                | ChartTarget::Mark { .. } => ZOrderTier::DataOtherOverlay,
            },
            NormalizedChartPart::Connector => match target {
                ChartTarget::BridgeStep { .. } => ZOrderTier::BridgeStepConnector,
                ChartTarget::Bar { .. }
                | ChartTarget::GroupedBar { .. }
                | ChartTarget::StackedSegment { .. }
                | ChartTarget::StackCategory { .. }
                | ChartTarget::Series { .. }
                | ChartTarget::Range { .. }
                | ChartTarget::XyPoint { .. }
                | ChartTarget::Slice { .. }
                | ChartTarget::DonutCenter {}
                | ChartTarget::Tile { .. }
                | ChartTarget::TreemapGroup { .. }
                | ChartTarget::SankeyStage { .. }
                | ChartTarget::SankeyNode { .. }
                | ChartTarget::SankeyLink { .. }
                | ChartTarget::Mark { .. } => ZOrderTier::DataOtherOverlay,
            },
            NormalizedChartPart::Marker => match target {
                ChartTarget::Series { series_index } => ZOrderTier::SeriesOverlay {
                    emphasis_rank: series_emphasis_rank(spec, *series_index),
                    is_marker: true,
                },
                ChartTarget::Bar { .. }
                | ChartTarget::GroupedBar { .. }
                | ChartTarget::StackedSegment { .. }
                | ChartTarget::StackCategory { .. }
                | ChartTarget::BridgeStep { .. }
                | ChartTarget::Range { .. }
                | ChartTarget::XyPoint { .. }
                | ChartTarget::Slice { .. }
                | ChartTarget::DonutCenter {}
                | ChartTarget::Tile { .. }
                | ChartTarget::TreemapGroup { .. }
                | ChartTarget::SankeyStage { .. }
                | ChartTarget::SankeyNode { .. }
                | ChartTarget::SankeyLink { .. }
                | ChartTarget::Mark { .. } => ZOrderTier::DataOtherOverlay,
            },
            NormalizedChartPart::Arrowhead => ZOrderTier::DataOtherOverlay,
            NormalizedChartPart::Leader => ZOrderTier::DataLeader,
            NormalizedChartPart::Backdrop => ZOrderTier::DataBackdrop,
            NormalizedChartPart::Label => ZOrderTier::DataLabel,
        },
    }
}

// ============================================================================
// Scene extraction with lockstep PreShapedChartText slot indexing
// ============================================================================

#[derive(Debug, Clone, Copy)]
enum PageAnchor {
    BaselineY(f64),
    BaselineX(f64),
    Center((f64, f64)),
}

fn shift_anchor(anchor: ChartGeometryAnchor, origin: ChartOrigin) -> PageAnchor {
    match anchor {
        ChartGeometryAnchor::BaselineY(y) => PageAnchor::BaselineY(origin.oy + f64::from(y.get())),
        ChartGeometryAnchor::BaselineX(x) => PageAnchor::BaselineX(origin.ox + f64::from(x.get())),
        ChartGeometryAnchor::Center(pt) => PageAnchor::Center((
            origin.ox + f64::from(pt.x.get()),
            origin.oy + f64::from(pt.y.get()),
        )),
    }
}

fn sum_pure_translations(transforms: &[Transform2D]) -> (f64, f64) {
    let mut tx = 0.0_f64;
    let mut ty = 0.0_f64;
    for tr in transforms {
        tx += f64::from(tr.translate_x);
        ty += f64::from(tr.translate_y);
    }
    (tx, ty)
}

fn intersect_clip_rects(a: [f32; 4], b: [f32; 4]) -> Option<[f32; 4]> {
    let x0 = a[0].max(b[0]);
    let y0 = a[1].max(b[1]);
    let x1 = (a[0] + a[2]).min(b[0] + b[2]);
    let y1 = (a[1] + a[3]).min(b[1] + b[3]);
    let w = x1 - x0;
    let h = y1 - y0;
    if x0.is_finite() && y0.is_finite() && w.is_finite() && h.is_finite() && w > 0.0 && h > 0.0 {
        Some([x0, y0, w, h])
    } else {
        None
    }
}

pub(super) struct ExtractedTextLeaf<'a> {
    pub(super) text: &'a ChartText,
    pub(super) origin: ChartOrigin,
    pub(super) text_slot: usize,
}

enum ChromeLeafKind<'a> {
    Geom(&'a ChartPrimitive),
    Text(ExtractedTextLeaf<'a>),
}

struct ChromeLeaf<'a> {
    inner_clip: Option<[f32; 4]>,
    kind: ChromeLeafKind<'a>,
}

struct ExtractedChromeBlock<'a> {
    block_seq: usize,
    kind: ChartChromeKind,
    clip_rect: Option<[f32; 4]>,
    opacity: f32,
    origin: ChartOrigin,
    unsnap_baseline_y: bool,
    leaves: Vec<ChromeLeaf<'a>>,
}

#[derive(Clone, Copy)]
pub(super) struct ExtractedGeomPrim<'a> {
    pub(super) prim: &'a ChartPrimitive,
    pub(super) origin: ChartOrigin,
    anchor: Option<PageAnchor>,
}

pub(super) struct LabelBlock<'a> {
    pub(super) leaves: Vec<ExtractedTextLeaf<'a>>,
    anchor: Option<PageAnchor>,
    pub(super) opacity: f64,
}

pub(super) struct ChartGroup<'a> {
    pub(super) target: ChartTarget,
    pub(super) norm_part: NormalizedChartPart,
    unmatched_mode: UnmatchedGroupMode,
    pub(super) match_key: Option<(SemanticChartKey, NormalizedChartPart)>,
    z_tier: ZOrderTier,
    pub(super) paint_order: usize,
    pub(super) clip_rect: Option<[f32; 4]>,
    pub(super) opacity: f64,
    pub(super) geoms: Vec<ExtractedGeomPrim<'a>>,
    pub(super) label_blocks: Vec<LabelBlock<'a>>,
}

pub(super) struct ExtractedChartScene<'a> {
    bg_chrome: Vec<ExtractedChromeBlock<'a>>,
    fg_chrome: Vec<ExtractedChromeBlock<'a>>,
    pub(super) groups: Vec<ChartGroup<'a>>,
    pub(super) matchable_index: IndexMap<(SemanticChartKey, NormalizedChartPart), usize>,
    pub(super) viewport_bbox: [f32; 4],
}

struct ExtractCtx<'a> {
    node_id: NodeId,
    spec: &'a ChartRenderSpec,
    node_origin: (f64, f64),
    overrides: Option<&'a ValidatedChartOverrides>,
    same_node: bool,
    ambiguous_keys: &'a IndexSet<SemanticChartKey>,
    text_cursor: usize,
    chrome_seq: usize,
    bg_chrome: Vec<ExtractedChromeBlock<'a>>,
    fg_chrome: Vec<ExtractedChromeBlock<'a>>,
    groups: Vec<ChartGroup<'a>>,
    matchable_index: IndexMap<(SemanticChartKey, NormalizedChartPart), usize>,
}

fn extract_chart_scene<'a>(
    node_id: NodeId,
    spec: &'a ChartRenderSpec,
    scene: &'a ChartScene,
    node_origin: (f64, f64),
    overrides: Option<&'a ValidatedChartOverrides>,
    same_node: bool,
    ambiguous_keys: &'a IndexSet<SemanticChartKey>,
) -> ExtractedChartScene<'a> {
    let mut ctx = ExtractCtx {
        node_id,
        spec,
        node_origin,
        overrides,
        same_node,
        ambiguous_keys,
        text_cursor: 0,
        chrome_seq: 0,
        bg_chrome: Vec::new(),
        fg_chrome: Vec::new(),
        groups: Vec::new(),
        matchable_index: IndexMap::new(),
    };

    extract_primitives(&mut ctx, &scene.primitives, None);

    let ox = node_origin.0 as f32;
    let oy = node_origin.1 as f32;
    let vw = scene.viewport.width().get();
    let vh = scene.viewport.height().get();
    let viewport_bbox = [ox, oy, ox + vw, oy + vh];

    ExtractedChartScene {
        bg_chrome: ctx.bg_chrome,
        fg_chrome: ctx.fg_chrome,
        groups: ctx.groups,
        matchable_index: ctx.matchable_index,
        viewport_bbox,
    }
}

fn collect_chrome_leaves<'a>(
    primitives: &'a [ChartPrimitive],
    node_origin: (f64, f64),
    eff_origin: ChartOrigin,
    inner_clip: Option<[f32; 4]>,
    text_cursor: &mut usize,
    out: &mut Vec<ChromeLeaf<'a>>,
) {
    for prim in primitives {
        match prim {
            ChartPrimitive::Rect { .. }
            | ChartPrimitive::Line { .. }
            | ChartPrimitive::Path { .. }
            | ChartPrimitive::Polygon { .. }
            | ChartPrimitive::Circle { .. } => {
                out.push(ChromeLeaf {
                    inner_clip,
                    kind: ChromeLeafKind::Geom(prim),
                });
            }
            ChartPrimitive::Text(chart_text) => {
                let text_slot = *text_cursor;
                *text_cursor += 1;
                out.push(ChromeLeaf {
                    inner_clip,
                    kind: ChromeLeafKind::Text(ExtractedTextLeaf {
                        text: chart_text,
                        origin: eff_origin,
                        text_slot,
                    }),
                });
            }
            ChartPrimitive::ClipRect { rect, children } => {
                let w = rect.width().get();
                let h = rect.height().get();
                if !w.is_finite() || !h.is_finite() || w <= 0.0 || h <= 0.0 {
                    *text_cursor += count_chart_texts(children);
                    continue;
                }
                let raw = [
                    (node_origin.0 + f64::from(rect.x().get())) as f32,
                    (node_origin.1 + f64::from(rect.y().get())) as f32,
                    w,
                    h,
                ];
                let next_clip = match inner_clip {
                    Some(parent) => match intersect_clip_rects(parent, raw) {
                        Some(inter) => Some(inter),
                        None => {
                            *text_cursor += count_chart_texts(children);
                            continue;
                        }
                    },
                    None => Some(raw),
                };
                collect_chrome_leaves(
                    children,
                    node_origin,
                    eff_origin,
                    next_clip,
                    text_cursor,
                    out,
                );
            }
            ChartPrimitive::Tagged { children, .. } => {
                collect_chrome_leaves(
                    children,
                    node_origin,
                    eff_origin,
                    inner_clip,
                    text_cursor,
                    out,
                );
            }
        }
    }
}

fn collect_target_leaves<'a>(
    primitives: &'a [ChartPrimitive],
    eff_origin: ChartOrigin,
    anchor: Option<PageAnchor>,
    text_cursor: &mut usize,
    geoms_out: &mut Vec<ExtractedGeomPrim<'a>>,
    texts_out: &mut Vec<ExtractedTextLeaf<'a>>,
) {
    for prim in primitives {
        match prim {
            ChartPrimitive::Rect { .. }
            | ChartPrimitive::Line { .. }
            | ChartPrimitive::Path { .. }
            | ChartPrimitive::Polygon { .. }
            | ChartPrimitive::Circle { .. } => {
                geoms_out.push(ExtractedGeomPrim {
                    prim,
                    origin: eff_origin,
                    anchor,
                });
            }
            ChartPrimitive::Text(chart_text) => {
                let text_slot = *text_cursor;
                *text_cursor += 1;
                texts_out.push(ExtractedTextLeaf {
                    text: chart_text,
                    origin: eff_origin,
                    text_slot,
                });
            }
            ChartPrimitive::ClipRect { rect, children } => {
                let w = rect.width().get();
                let h = rect.height().get();
                if !w.is_finite() || !h.is_finite() || w <= 0.0 || h <= 0.0 {
                    *text_cursor += count_chart_texts(children);
                    continue;
                }
                collect_target_leaves(
                    children,
                    eff_origin,
                    anchor,
                    text_cursor,
                    geoms_out,
                    texts_out,
                );
            }
            ChartPrimitive::Tagged { children, .. } => {
                collect_target_leaves(
                    children,
                    eff_origin,
                    anchor,
                    text_cursor,
                    geoms_out,
                    texts_out,
                );
            }
        }
    }
}

fn extract_primitives<'a>(
    ctx: &mut ExtractCtx<'a>,
    primitives: &'a [ChartPrimitive],
    current_clip: Option<[f32; 4]>,
) {
    for prim in primitives {
        match prim {
            ChartPrimitive::ClipRect { rect, children } => {
                let w = rect.width().get();
                let h = rect.height().get();
                if !w.is_finite() || !h.is_finite() || w <= 0.0 || h <= 0.0 {
                    ctx.text_cursor += count_chart_texts(children);
                    continue;
                }
                let raw = [
                    (ctx.node_origin.0 + f64::from(rect.x().get())) as f32,
                    (ctx.node_origin.1 + f64::from(rect.y().get())) as f32,
                    w,
                    h,
                ];
                let next_clip = match current_clip {
                    Some(parent) => match intersect_clip_rects(parent, raw) {
                        Some(inter) => inter,
                        None => {
                            ctx.text_cursor += count_chart_texts(children);
                            continue;
                        }
                    },
                    None => raw,
                };
                extract_primitives(ctx, children, Some(next_clip));
            }
            ChartPrimitive::Tagged { tag, children } => {
                if children.is_empty() {
                    continue;
                }
                let block_seq = if matches!(tag, ChartTag::Chrome(_)) {
                    let seq = ctx.chrome_seq;
                    ctx.chrome_seq += 1;
                    seq
                } else {
                    0
                };

                let (eff_origin, opacity, unsnap_baseline_y) = if let Some(ov) = ctx.overrides {
                    let resolved = resolve_chart_tag_override(ov, tag);
                    if is_tag_hidden(ov, tag, &resolved, children) {
                        ctx.text_cursor += count_chart_texts(children);
                        continue;
                    }
                    let (sub_tx, sub_ty) = sum_pure_translations(&resolved.transforms);
                    let unsnap = resolved
                        .transforms
                        .iter()
                        .any(Transform2D::unsnaps_baseline_y);
                    (
                        ChartOrigin {
                            node_id: ctx.node_id,
                            ox: ctx.node_origin.0 + sub_tx,
                            oy: ctx.node_origin.1 + sub_ty,
                        },
                        f64::from(resolved.opacity.clamp(0.0, 1.0)),
                        unsnap,
                    )
                } else {
                    (
                        ChartOrigin {
                            node_id: ctx.node_id,
                            ox: ctx.node_origin.0,
                            oy: ctx.node_origin.1,
                        },
                        1.0_f64,
                        false,
                    )
                };

                match tag {
                    ChartTag::Chrome(kind) => {
                        let mut leaves = Vec::new();
                        collect_chrome_leaves(
                            children,
                            ctx.node_origin,
                            eff_origin,
                            None,
                            &mut ctx.text_cursor,
                            &mut leaves,
                        );
                        if leaves.is_empty() {
                            continue;
                        }
                        let block = ExtractedChromeBlock {
                            block_seq,
                            kind: *kind,
                            clip_rect: current_clip,
                            opacity: opacity as f32,
                            origin: eff_origin,
                            unsnap_baseline_y,
                            leaves,
                        };
                        match kind {
                            ChartChromeKind::ForecastZone
                            | ChartChromeKind::Grid
                            | ChartChromeKind::Axis
                            | ChartChromeKind::StageHeader => ctx.bg_chrome.push(block),
                            ChartChromeKind::Legend => ctx.fg_chrome.push(block),
                        }
                    }
                    ChartTag::Target {
                        target,
                        part,
                        anchor,
                    } => {
                        let page_anchor = anchor.map(|a| shift_anchor(a, eff_origin));
                        let norm_part = normalize_chart_part(ctx.spec, target, *part);
                        let unmatched_mode = unmatched_group_mode(ctx.spec, target, norm_part);
                        let sem_key = derive_semantic_key(
                            ctx.spec,
                            target,
                            ctx.same_node,
                            ctx.ambiguous_keys,
                        );
                        let z_tier = compute_z_order_tier(ctx.spec, target, norm_part);

                        let mut block_geoms = Vec::new();
                        let mut block_texts = Vec::new();
                        collect_target_leaves(
                            children,
                            eff_origin,
                            page_anchor,
                            &mut ctx.text_cursor,
                            &mut block_geoms,
                            &mut block_texts,
                        );
                        if block_geoms.is_empty() && block_texts.is_empty() {
                            continue;
                        }

                        let group_idx = if let Some(key) = sem_key {
                            let mk = (key, norm_part);
                            if let Some(&existing) = ctx.matchable_index.get(&mk) {
                                existing
                            } else {
                                let idx = ctx.groups.len();
                                ctx.matchable_index.insert(mk.clone(), idx);
                                ctx.groups.push(ChartGroup {
                                    target: target.clone(),
                                    norm_part,
                                    unmatched_mode,
                                    match_key: Some(mk),
                                    z_tier,
                                    paint_order: idx,
                                    clip_rect: current_clip,
                                    opacity,
                                    geoms: Vec::new(),
                                    label_blocks: Vec::new(),
                                });
                                idx
                            }
                        } else {
                            let idx = ctx.groups.len();
                            ctx.groups.push(ChartGroup {
                                target: target.clone(),
                                norm_part,
                                unmatched_mode,
                                match_key: None,
                                z_tier,
                                paint_order: idx,
                                clip_rect: current_clip,
                                opacity,
                                geoms: Vec::new(),
                                label_blocks: Vec::new(),
                            });
                            idx
                        };

                        if let Some(group) = ctx.groups.get_mut(group_idx) {
                            if group.clip_rect.is_some() && current_clip.is_none() {
                                group.clip_rect = None;
                            }
                            group.geoms.extend(block_geoms);
                            if !block_texts.is_empty() {
                                group.label_blocks.push(LabelBlock {
                                    leaves: block_texts,
                                    anchor: page_anchor,
                                    opacity,
                                });
                            }
                        }
                    }
                }
            }
            ChartPrimitive::Text(_) => {
                ctx.text_cursor += 1;
            }
            ChartPrimitive::Rect { .. }
            | ChartPrimitive::Line { .. }
            | ChartPrimitive::Path { .. }
            | ChartPrimitive::Polygon { .. }
            | ChartPrimitive::Circle { .. } => {}
        }
    }
}

// ============================================================================
// Bounds & clip helpers
// ============================================================================

pub(super) fn geom_prim_page_bbox(g: &ExtractedGeomPrim<'_>) -> Option<[f32; 4]> {
    let ox = g.origin.ox as f32;
    let oy = g.origin.oy as f32;
    let mut acc = BboxAccum::new();
    match g.prim {
        ChartPrimitive::Rect { rect, stroke, .. } => {
            let pad = stroke.map_or(0.0, |s| s.width.get() * 0.5);
            acc.include_rect(
                ox + rect.x().get() - pad,
                oy + rect.y().get() - pad,
                rect.width().get() + pad * 2.0,
                rect.height().get() + pad * 2.0,
            );
        }
        ChartPrimitive::Line { start, end, stroke } => {
            let pad = stroke.width.get() * 0.5;
            let x0 = ox + start.x.get().min(end.x.get()) - pad;
            let y0 = oy + start.y.get().min(end.y.get()) - pad;
            let x1 = ox + start.x.get().max(end.x.get()) + pad;
            let y1 = oy + start.y.get().max(end.y.get()) + pad;
            acc.include_rect(x0, y0, x1 - x0, y1 - y0);
        }
        ChartPrimitive::Path {
            commands, stroke, ..
        } => {
            let pad = stroke.map_or(0.0, |s| s.width.get() * 2.5);
            for cmd in commands {
                match *cmd {
                    PathCommand::MoveTo(pt) | PathCommand::LineTo(pt) => {
                        acc.include_rect(
                            ox + pt.x.get() - pad,
                            oy + pt.y.get() - pad,
                            pad * 2.0,
                            pad * 2.0,
                        );
                    }
                    PathCommand::CubicTo { ctrl1, ctrl2, to } => {
                        for pt in [ctrl1, ctrl2, to] {
                            acc.include_rect(
                                ox + pt.x.get() - pad,
                                oy + pt.y.get() - pad,
                                pad * 2.0,
                                pad * 2.0,
                            );
                        }
                    }
                    PathCommand::Close => {}
                }
            }
        }
        ChartPrimitive::Polygon { points, stroke, .. } => {
            let pad = stroke.map_or(0.0, |s| s.width.get() * 2.5);
            for pt in points {
                acc.include_rect(
                    ox + pt.x.get() - pad,
                    oy + pt.y.get() - pad,
                    pad * 2.0,
                    pad * 2.0,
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
            acc.include_rect(
                ox + center.x.get() - r,
                oy + center.y.get() - r,
                r * 2.0,
                r * 2.0,
            );
        }
        ChartPrimitive::ClipRect { .. }
        | ChartPrimitive::Text(_)
        | ChartPrimitive::Tagged { .. } => {}
    }
    acc.finish()
}

fn include_text_leaf_bounds(
    leaf: &ExtractedTextLeaf<'_>,
    pre_shaped: &[Option<PreShapedChartText>],
    tight_acc: &mut BboxAccum,
    paint_acc: &mut BboxAccum,
) {
    match pre_shaped.get(leaf.text_slot) {
        Some(Some(pre)) => {
            let has_glyphs = pre
                .shaped
                .lines
                .iter()
                .any(|l| l.glyph_runs.iter().any(|r| !r.glyphs.is_empty()));
            if !has_glyphs {
                return;
            }
            let start_x = (leaf.origin.ox + pre.start_x_offset) as f32;
            let baseline_y = (leaf.origin.oy + pre.local_baseline_y) as f32;
            let sz = leaf.text.size.get().max(1.0);
            let w = pre.shaped.width.get().max(0.0);
            tight_acc.include_rect(start_x, baseline_y - sz * 0.9, w, sz * 1.2);
            paint_acc.include_rect(
                start_x - sz * 0.3,
                baseline_y - sz * 1.25,
                w + sz * 0.6,
                sz * 1.75,
            );
        }
        Some(None) => {}
        None => {
            let ox = leaf.origin.ox as f32;
            let oy = leaf.origin.oy as f32;
            include_chart_text_fallback_bounds(ox, oy, leaf.text, &mut |x, y, w, h| {
                tight_acc.include_rect(x, y, w, h);
                paint_acc.include_rect(x, y, w, h);
            });
        }
    }
}

pub(super) fn label_block_bounds(
    block: &LabelBlock<'_>,
    pre_shaped: &[Option<PreShapedChartText>],
) -> Option<([f32; 4], [f32; 4])> {
    let mut tight = BboxAccum::new();
    let mut paint = BboxAccum::new();
    for leaf in &block.leaves {
        include_text_leaf_bounds(leaf, pre_shaped, &mut tight, &mut paint);
    }
    Some((tight.finish()?, paint.finish()?))
}

pub(super) fn group_page_bbox(
    group: &ChartGroup<'_>,
    pre_shaped: &[Option<PreShapedChartText>],
    include_anchors: bool,
) -> Option<[f32; 4]> {
    let mut acc = BboxAccum::new();
    let mut dummy_tight = BboxAccum::new();
    for g in &group.geoms {
        if let Some(b) = geom_prim_page_bbox(g) {
            acc.include_bbox(b);
            if include_anchors {
                include_anchor_with_bbox(&mut acc, b, g.anchor);
            }
        }
    }
    for lb in &group.label_blocks {
        let mut lb_paint = BboxAccum::new();
        for leaf in &lb.leaves {
            include_text_leaf_bounds(leaf, pre_shaped, &mut dummy_tight, &mut lb_paint);
        }
        if let Some(b) = lb_paint.finish() {
            acc.include_bbox(b);
            if include_anchors {
                include_anchor_with_bbox(&mut acc, b, lb.anchor);
            }
        }
    }
    acc.finish()
}

fn include_anchor_with_bbox(acc: &mut BboxAccum, bbox: [f32; 4], anchor: Option<PageAnchor>) {
    match anchor {
        Some(PageAnchor::BaselineY(y_base)) => {
            let y = y_base as f32;
            acc.include_bbox([bbox[0], y, bbox[2], y]);
        }
        Some(PageAnchor::BaselineX(x_base)) => {
            let x = x_base as f32;
            acc.include_bbox([x, bbox[1], x, bbox[3]]);
        }
        Some(PageAnchor::Center((cx, cy))) => {
            let x = cx as f32;
            let y = cy as f32;
            acc.include_bbox([x, y, x, y]);
        }
        None => {}
    }
}

fn chrome_block_bbox(
    block: &ExtractedChromeBlock<'_>,
    pre_shaped: &[Option<PreShapedChartText>],
) -> Option<[f32; 4]> {
    let mut acc = BboxAccum::new();
    let mut dummy_tight = BboxAccum::new();
    for leaf in &block.leaves {
        match &leaf.kind {
            ChromeLeafKind::Geom(prim) => {
                let g = ExtractedGeomPrim {
                    prim,
                    origin: block.origin,
                    anchor: None,
                };
                if let Some(b) = geom_prim_page_bbox(&g) {
                    acc.include_bbox(b);
                }
            }
            ChromeLeafKind::Text(text_leaf) => {
                include_text_leaf_bounds(text_leaf, pre_shaped, &mut dummy_tight, &mut acc);
            }
        }
    }
    acc.finish()
}

fn chrome_layer_bbox(
    blocks: &[ExtractedChromeBlock<'_>],
    pre_shaped: &[Option<PreShapedChartText>],
) -> Option<[f32; 4]> {
    let mut acc = BboxAccum::new();
    for block in blocks {
        if let Some(b) = chrome_block_bbox(block, pre_shaped) {
            acc.include_bbox(b);
        }
    }
    acc.finish()
}

pub(super) fn with_optional_clip_rect<F>(
    target: &mut RenderTarget<'_>,
    clip_rect: Option<[f32; 4]>,
    draw: F,
) -> Result<(), F10Error>
where
    F: FnOnce(&mut RenderTarget<'_>) -> Result<(), F10Error>,
{
    let Some([x, y, w, h]) = clip_rect else {
        return draw(target);
    };
    if !x.is_finite() || !y.is_finite() || !w.is_finite() || !h.is_finite() || w <= 0.0 || h <= 0.0
    {
        return Ok(());
    }
    let Some(path) = rounded_rect_path(x, y, w, h, 0.0) else {
        return Ok(());
    };
    let page_ts = target.page_transform();
    target.with_clip_path(&path, FillRule::Winding, page_ts, draw)
}

#[derive(Debug, Clone, Copy)]
pub(super) enum ResolvedGroupClip {
    Unclipped,
    ClippedOut,
    Rect([f32; 4]),
}

/// Resolves matched group `ClipRect` continuity:
/// - Both endpoints clipped: ALWAYS clip to `lerp_rect_edges_f64(ra, rb, p)`.
/// - One-sided clip: relax to `Unclipped` when contained on the clipped endpoint, else smoothly
///   interpolate between the clipped rect and the union of the unclipped group's bbox + viewport.
/// - Neither endpoint clipped: `Unclipped`.
fn resolve_matched_group_clip(
    group_a: &ChartGroup<'_>,
    group_b: &ChartGroup<'_>,
    pre_a: &[Option<PreShapedChartText>],
    pre_b: &[Option<PreShapedChartText>],
    viewport_bbox_a: [f32; 4],
    viewport_bbox_b: [f32; 4],
    p: f64,
) -> ResolvedGroupClip {
    match (group_a.clip_rect, group_b.clip_rect) {
        (Some(ra), Some(rb)) => {
            let rect_p = lerp_rect_edges_f64(ra, rb, p);
            if rect_p[0].is_finite()
                && rect_p[1].is_finite()
                && rect_p[2].is_finite()
                && rect_p[3].is_finite()
                && rect_p[2] > 0.0
                && rect_p[3] > 0.0
            {
                ResolvedGroupClip::Rect(rect_p)
            } else {
                ResolvedGroupClip::ClippedOut
            }
        }
        (Some(ra), None) => {
            let Some(bbox_a) = group_page_bbox(group_a, pre_a, false) else {
                return ResolvedGroupClip::Unclipped;
            };
            if is_bbox_contained_in_rounded_rect(bbox_a, ra, 0.0) {
                return ResolvedGroupClip::Unclipped;
            }
            let target_b_bbox = match group_page_bbox(group_b, pre_b, false) {
                Some(bb) => union_bbox(bb, viewport_bbox_b),
                None => viewport_bbox_b,
            };
            let target_b_xywh = [
                target_b_bbox[0],
                target_b_bbox[1],
                (target_b_bbox[2] - target_b_bbox[0]).max(0.0),
                (target_b_bbox[3] - target_b_bbox[1]).max(0.0),
            ];
            let rect_p = lerp_rect_edges_f64(ra, target_b_xywh, p);
            if rect_p[2] > 0.0 && rect_p[3] > 0.0 {
                ResolvedGroupClip::Rect(rect_p)
            } else {
                ResolvedGroupClip::ClippedOut
            }
        }
        (None, Some(rb)) => {
            let Some(bbox_b) = group_page_bbox(group_b, pre_b, false) else {
                return ResolvedGroupClip::Unclipped;
            };
            if is_bbox_contained_in_rounded_rect(bbox_b, rb, 0.0) {
                return ResolvedGroupClip::Unclipped;
            }
            let target_a_bbox = match group_page_bbox(group_a, pre_a, false) {
                Some(ba) => union_bbox(ba, viewport_bbox_a),
                None => viewport_bbox_a,
            };
            let target_a_xywh = [
                target_a_bbox[0],
                target_a_bbox[1],
                (target_a_bbox[2] - target_a_bbox[0]).max(0.0),
                (target_a_bbox[3] - target_a_bbox[1]).max(0.0),
            ];
            let rect_p = lerp_rect_edges_f64(target_a_xywh, rb, p);
            if rect_p[2] > 0.0 && rect_p[3] > 0.0 {
                ResolvedGroupClip::Rect(rect_p)
            } else {
                ResolvedGroupClip::ClippedOut
            }
        }
        (None, None) => ResolvedGroupClip::Unclipped,
    }
}

// ============================================================================
// Primitive leaf painting & Chrome cross-fade
// ============================================================================

pub(super) fn paint_geom_with_origin(
    target: &mut RenderTarget<'_>,
    prim: &ChartPrimitive,
    origin: ChartOrigin,
) -> Result<(), F10Error> {
    match prim {
        ChartPrimitive::Rect {
            rect,
            radius,
            fill,
            stroke,
        } => paint_chart_rect(target, origin, *rect, *radius, *fill, *stroke),
        ChartPrimitive::Line { start, end, stroke } => {
            paint_chart_line(target, origin, *start, *end, *stroke)
        }
        ChartPrimitive::Path {
            commands,
            fill,
            stroke,
        } => paint_chart_path(target, origin, commands, *fill, *stroke),
        ChartPrimitive::Polygon {
            points,
            fill,
            stroke,
        } => paint_chart_polygon(target, origin, points, *fill, *stroke),
        ChartPrimitive::Circle {
            center,
            radius,
            fill,
            stroke,
        } => paint_chart_circle(target, origin, *center, *radius, *fill, *stroke),
        ChartPrimitive::ClipRect { .. }
        | ChartPrimitive::Text(_)
        | ChartPrimitive::Tagged { .. } => Ok(()),
    }
}

fn paint_chrome_blocks(
    target: &mut RenderTarget<'_>,
    fonts: &FontSet,
    glyph_cache: &mut GlyphOutlineCache,
    blocks: &[ExtractedChromeBlock<'_>],
    pre_shaped: &[Option<PreShapedChartText>],
) -> Result<(), F10Error> {
    for block in blocks {
        if block.opacity <= 0.0 || block.leaves.is_empty() {
            continue;
        }
        with_optional_clip_rect(target, block.clip_rect, |ct| {
            let paint_leaves = |lt: &mut RenderTarget<'_>,
                                gc: &mut GlyphOutlineCache|
             -> Result<(), F10Error> {
                for leaf in &block.leaves {
                    with_optional_clip_rect(lt, leaf.inner_clip, |it| match &leaf.kind {
                        ChromeLeafKind::Geom(prim) => {
                            paint_geom_with_origin(it, prim, block.origin)
                        }
                        ChromeLeafKind::Text(text_leaf) => {
                            let pre = pre_shaped.get(text_leaf.text_slot).and_then(Option::as_ref);
                            paint_chart_text(it, fonts, gc, text_leaf.origin, text_leaf.text, pre)
                        }
                    })?;
                }
                Ok(())
            };

            let paint_with_op =
                |t: &mut RenderTarget<'_>, gc: &mut GlyphOutlineCache| -> Result<(), F10Error> {
                    if block.opacity < 1.0 {
                        let Some(bbox) = chrome_block_bbox(block, pre_shaped) else {
                            return Ok(());
                        };
                        t.with_opacity_layer(block.opacity, bbox, |lt| paint_leaves(lt, gc))
                    } else {
                        paint_leaves(t, gc)
                    }
                };

            if block.unsnap_baseline_y {
                ct.with_page_transform(Transform::identity(), true, |ut| {
                    paint_with_op(ut, glyph_cache)
                })
            } else {
                paint_with_op(ct, glyph_cache)
            }
        })?;
    }
    Ok(())
}

fn chrome_layers_identical_for_same_node(
    blocks_a: &[ExtractedChromeBlock<'_>],
    blocks_b: &[ExtractedChromeBlock<'_>],
) -> bool {
    if blocks_a.len() != blocks_b.len() {
        return false;
    }
    for (ba, bb) in blocks_a.iter().zip(blocks_b.iter()) {
        if ba.block_seq != bb.block_seq
            || ba.kind != bb.kind
            || ba.opacity.to_bits() != bb.opacity.to_bits()
            || ba.origin.ox.to_bits() != bb.origin.ox.to_bits()
            || ba.origin.oy.to_bits() != bb.origin.oy.to_bits()
            || ba.unsnap_baseline_y != bb.unsnap_baseline_y
            || ba.clip_rect != bb.clip_rect
            || ba.leaves.len() != bb.leaves.len()
        {
            return false;
        }
    }
    true
}

struct ChromeLayerFadeArgs<'a> {
    fonts: &'a FontSet,
    glyph_cache: &'a mut GlyphOutlineCache,
    base_scale: f32,
    same_node_and_origin: bool,
    resting_snap_baseline_y: bool,
    blocks_a: &'a [ExtractedChromeBlock<'a>],
    blocks_b: &'a [ExtractedChromeBlock<'a>],
    pre_a: &'a [Option<PreShapedChartText>],
    pre_b: &'a [Option<PreShapedChartText>],
    t_eff: f64,
}

fn paint_chrome_layer(
    dst_target: &mut RenderTarget<'_>,
    args: ChromeLayerFadeArgs<'_>,
) -> Result<(), F10Error> {
    let ChromeLayerFadeArgs {
        fonts,
        glyph_cache,
        base_scale,
        same_node_and_origin,
        resting_snap_baseline_y,
        blocks_a,
        blocks_b,
        pre_a,
        pre_b,
        t_eff,
    } = args;

    if blocks_a.is_empty() && blocks_b.is_empty() {
        return Ok(());
    }

    // Same-node identical-Chrome fast path: zero offscreen allocation and bit-exact resting
    // baseline snapping when stationary without camera zoom.
    if same_node_and_origin && chrome_layers_identical_for_same_node(blocks_a, blocks_b) {
        let prev_snap = dst_target.snap_baseline_y;
        dst_target.snap_baseline_y = resting_snap_baseline_y;
        let res = paint_chrome_blocks(dst_target, fonts, glyph_cache, blocks_a, pre_a);
        dst_target.snap_baseline_y = prev_snap;
        return res;
    }

    let bbox_a = chrome_layer_bbox(blocks_a, pre_a);
    let bbox_b = chrome_layer_bbox(blocks_b, pre_b);
    let page_bbox = match (bbox_a, bbox_b) {
        (Some(a), Some(b)) => union_bbox(a, b),
        (Some(a), None) => a,
        (None, Some(b)) => b,
        (None, None) => return Ok(()),
    };

    let Some(px_bounds) = transform_bbox_corners(dst_target.page_transform(), page_bbox) else {
        return Ok(());
    };
    let Some((lx0, ly0, lw, lh)) = allocate_tight_actor_rect(dst_target, px_bounds)? else {
        return Ok(());
    };

    let off_ts = Transform::from_translate(-(lx0 as f32), -(ly0 as f32))
        .pre_concat(dst_target.page_transform());
    let w_b = (t_eff.clamp(0.0, 1.0) * 256.0).round() as u32;
    let w_a = 256_u32.saturating_sub(w_b);
    let blit_paint = PixmapPaint {
        opacity: 1.0,
        blend_mode: BlendMode::SourceOver,
        quality: FilterQuality::Nearest,
    };

    match (!blocks_a.is_empty(), !blocks_b.is_empty()) {
        (true, true) => {
            let mut pm_a = Pixmap::new(lw, lh).ok_or_else(|| F10Error::RasterEmitFailed {
                reason: format!("failed to allocate chart chrome layer A ({lw}x{lh})"),
            })?;
            let mut pm_b = Pixmap::new(lw, lh).ok_or_else(|| F10Error::RasterEmitFailed {
                reason: format!("failed to allocate chart chrome layer B ({lw}x{lh})"),
            })?;
            {
                let mut ta = RenderTarget::with_transform(
                    &mut pm_a,
                    dst_target.mask_pool,
                    base_scale,
                    off_ts,
                    false,
                );
                let res = paint_chrome_blocks(&mut ta, fonts, glyph_cache, blocks_a, pre_a);
                ta.finish();
                res?;
            }
            {
                let mut tb = RenderTarget::with_transform(
                    &mut pm_b,
                    dst_target.mask_pool,
                    base_scale,
                    off_ts,
                    false,
                );
                let res = paint_chrome_blocks(&mut tb, fonts, glyph_cache, blocks_b, pre_b);
                tb.finish();
                res?;
            }
            blend_pixmaps_premultiplied_in_place(&mut pm_a, &pm_b, t_eff as f32);
            dst_target.pixmap.draw_pixmap(
                lx0,
                ly0,
                pm_a.as_ref(),
                &blit_paint,
                Transform::identity(),
                dst_target.clips.active(),
            );
        }
        (true, false) => {
            let mut pm_a = Pixmap::new(lw, lh).ok_or_else(|| F10Error::RasterEmitFailed {
                reason: format!("failed to allocate chart chrome layer A ({lw}x{lh})"),
            })?;
            {
                let mut ta = RenderTarget::with_transform(
                    &mut pm_a,
                    dst_target.mask_pool,
                    base_scale,
                    off_ts,
                    false,
                );
                let res = paint_chrome_blocks(&mut ta, fonts, glyph_cache, blocks_a, pre_a);
                ta.finish();
                res?;
            }
            scale_pixmap_by_weight_u32(&mut pm_a, w_a);
            dst_target.pixmap.draw_pixmap(
                lx0,
                ly0,
                pm_a.as_ref(),
                &blit_paint,
                Transform::identity(),
                dst_target.clips.active(),
            );
        }
        (false, true) => {
            let mut pm_b = Pixmap::new(lw, lh).ok_or_else(|| F10Error::RasterEmitFailed {
                reason: format!("failed to allocate chart chrome layer B ({lw}x{lh})"),
            })?;
            {
                let mut tb = RenderTarget::with_transform(
                    &mut pm_b,
                    dst_target.mask_pool,
                    base_scale,
                    off_ts,
                    false,
                );
                let res = paint_chrome_blocks(&mut tb, fonts, glyph_cache, blocks_b, pre_b);
                tb.finish();
                res?;
            }
            scale_pixmap_by_weight_u32(&mut pm_b, w_b);
            dst_target.pixmap.draw_pixmap(
                lx0,
                ly0,
                pm_b.as_ref(),
                &blit_paint,
                Transform::identity(),
                dst_target.clips.active(),
            );
        }
        (false, false) => {}
    }

    Ok(())
}

// ============================================================================
// Unified path surface painter (fill + stroke + StrokeStyle cross-fade)
// ============================================================================

pub(super) struct PathSurfaceStyle {
    pub(super) fill_a: Option<Rgba>,
    pub(super) stroke_a: Option<ChartStroke>,
    pub(super) op_a: f64,
    pub(super) fill_b: Option<Rgba>,
    pub(super) stroke_b: Option<ChartStroke>,
    pub(super) op_b: f64,
    pub(super) p_geom: f64,
    pub(super) p_color: f64,
}

pub(super) fn paint_morphed_path_surface(
    target: &mut RenderTarget<'_>,
    base_scale: f32,
    path: &Path,
    style: PathSurfaceStyle,
) -> Result<(), F10Error> {
    let op_sub_p = lerp_f64(style.op_a, style.op_b, style.p_color);
    if !op_sub_p.is_finite() || op_sub_p <= 0.0 {
        return Ok(());
    }

    let fill_a = style.fill_a.filter(|c| c.a > 0);
    let fill_b = style.fill_b.filter(|c| c.a > 0);
    let stroke_a = style
        .stroke_a
        .filter(|s| s.color.a > 0 && s.width.is_positive());
    let stroke_b = style
        .stroke_b
        .filter(|s| s.color.a > 0 && s.width.is_positive());

    let has_fill = fill_a.is_some() || fill_b.is_some();
    let has_stroke = stroke_a.is_some() || stroke_b.is_some();
    if !has_fill && !has_stroke {
        return Ok(());
    }

    let needs_atomic_layer = has_fill && has_stroke && op_sub_p < 1.0;

    let draw_inner = |t: &mut RenderTarget<'_>,
                      wa: f64,
                      wb: f64,
                      in_atomic_layer: bool|
     -> Result<(), F10Error> {
        if has_fill {
            let color_p = lerp_premul_rgba_weighted(
                fill_a.unwrap_or(TRANSPARENT_RGBA),
                wa,
                fill_b.unwrap_or(TRANSPARENT_RGBA),
                wb,
                style.p_color,
            );
            if color_p.a > 0 {
                let paint = solid_paint(color_p);
                t.fill_path_in_page(path, &paint, FillRule::Winding);
            }
        }

        if has_stroke {
            let w_a = stroke_a.map_or(0.0, |s| f64::from(s.width.get()));
            let w_b = stroke_b.map_or(0.0, |s| f64::from(s.width.get()));
            let width_p = lerp_f64(w_a, w_b, style.p_geom) as f32;

            match (stroke_a, stroke_b) {
                (Some(sa), Some(sb)) if sa.style == sb.style => {
                    if is_stroke_weight_drawable(sa.style, width_p)
                        && let Ok(w_pt) = Pt::positive("morph_chart_stroke", width_p)
                    {
                        let color_p =
                            lerp_premul_rgba_weighted(sa.color, wa, sb.color, wb, style.p_color);
                        if color_p.a > 0 {
                            let (skia_stroke, col) = make_chart_stroke(ChartStroke {
                                color: color_p,
                                width: w_pt,
                                style: sa.style,
                            })?;
                            let paint = solid_paint(col);
                            t.stroke_path_in_page(path, &paint, &skia_stroke);
                        }
                    }
                }
                (Some(sa), None) => {
                    if is_stroke_weight_drawable(sa.style, width_p)
                        && let Ok(w_pt) = Pt::positive("morph_chart_stroke", width_p)
                    {
                        let color_p = lerp_premul_rgba_weighted(
                            sa.color,
                            wa,
                            TRANSPARENT_RGBA,
                            wb,
                            style.p_color,
                        );
                        if color_p.a > 0 {
                            let (skia_stroke, col) = make_chart_stroke(ChartStroke {
                                color: color_p,
                                width: w_pt,
                                style: sa.style,
                            })?;
                            let paint = solid_paint(col);
                            t.stroke_path_in_page(path, &paint, &skia_stroke);
                        }
                    }
                }
                (None, Some(sb)) => {
                    if is_stroke_weight_drawable(sb.style, width_p)
                        && let Ok(w_pt) = Pt::positive("morph_chart_stroke", width_p)
                    {
                        let color_p = lerp_premul_rgba_weighted(
                            TRANSPARENT_RGBA,
                            wa,
                            sb.color,
                            wb,
                            style.p_color,
                        );
                        if color_p.a > 0 {
                            let (skia_stroke, col) = make_chart_stroke(ChartStroke {
                                color: color_p,
                                width: w_pt,
                                style: sb.style,
                            })?;
                            let paint = solid_paint(col);
                            t.stroke_path_in_page(path, &paint, &skia_stroke);
                        }
                    }
                }
                (Some(sa), Some(sb)) => {
                    // Mismatched StrokeStyle (e.g. Solid <-> Dashed): render both into tight
                    // transparent pixmaps at interpolated `width_p` and `/ 256`-blend.
                    let draw_a = is_stroke_weight_drawable(sa.style, width_p);
                    let draw_b = is_stroke_weight_drawable(sb.style, width_p);
                    if (!draw_a && !draw_b) || !width_p.is_finite() || width_p <= 0.0 {
                        return Ok(());
                    }
                    let Ok(w_pt) = Pt::positive("morph_chart_stroke", width_p) else {
                        return Ok(());
                    };
                    let bounds = path.bounds();
                    let pad = width_p * 5.0 + 1.0;
                    let stroke_bbox = [
                        bounds.left() - pad,
                        bounds.top() - pad,
                        bounds.right() + pad,
                        bounds.bottom() + pad,
                    ];
                    let Some(px_bounds) = transform_bbox_corners(t.page_transform(), stroke_bbox)
                    else {
                        return Ok(());
                    };
                    let Some((lx0, ly0, lw, lh)) = allocate_tight_actor_rect(t, px_bounds)? else {
                        return Ok(());
                    };
                    let off_ts = Transform::from_translate(-(lx0 as f32), -(ly0 as f32))
                        .pre_concat(t.page_transform());

                    let (blend_p, scale_a, scale_b) = if in_atomic_layer {
                        let t_sub = if style.op_a == style.op_b {
                            style.p_color
                        } else {
                            ((style.p_color * style.op_b) / op_sub_p).clamp(0.0, 1.0)
                        };
                        (t_sub, 1.0_f64, 1.0_f64)
                    } else {
                        (style.p_color, style.op_a, style.op_b)
                    };

                    let w_b_u32 = (blend_p.clamp(0.0, 1.0) * 256.0).round() as u32;
                    let w_a_u32 = 256_u32.saturating_sub(w_b_u32);
                    let blit_paint = PixmapPaint {
                        opacity: 1.0,
                        blend_mode: BlendMode::SourceOver,
                        quality: FilterQuality::Nearest,
                    };

                    let render_one = |pm: &mut Pixmap,
                                      mask_pool: &mut super::paint::MaskPool,
                                      st: ChartStroke,
                                      op_scale: f64|
                     -> Result<(), F10Error> {
                        let (skia_stroke, col) = make_chart_stroke(ChartStroke {
                            color: st.color,
                            width: w_pt,
                            style: st.style,
                        })?;
                        let paint = solid_paint(col);
                        let mut sub_t =
                            RenderTarget::with_transform(pm, mask_pool, base_scale, off_ts, false);
                        sub_t.stroke_path_in_page(path, &paint, &skia_stroke);
                        sub_t.finish();
                        if op_scale < 1.0 {
                            scale_pixmap_premultiplied(pm, op_scale as f32);
                        }
                        Ok(())
                    };

                    match (draw_a, draw_b) {
                        (true, true) => {
                            let mut pm_a =
                                Pixmap::new(lw, lh).ok_or_else(|| F10Error::RasterEmitFailed {
                                    reason: format!(
                                        "failed to allocate chart stroke crossfade A ({lw}x{lh})"
                                    ),
                                })?;
                            let mut pm_b =
                                Pixmap::new(lw, lh).ok_or_else(|| F10Error::RasterEmitFailed {
                                    reason: format!(
                                        "failed to allocate chart stroke crossfade B ({lw}x{lh})"
                                    ),
                                })?;
                            render_one(&mut pm_a, t.mask_pool, sa, scale_a)?;
                            render_one(&mut pm_b, t.mask_pool, sb, scale_b)?;
                            blend_pixmaps_premultiplied_in_place(&mut pm_a, &pm_b, blend_p as f32);
                            t.pixmap.draw_pixmap(
                                lx0,
                                ly0,
                                pm_a.as_ref(),
                                &blit_paint,
                                Transform::identity(),
                                t.clips.active(),
                            );
                        }
                        (true, false) => {
                            let mut pm_a =
                                Pixmap::new(lw, lh).ok_or_else(|| F10Error::RasterEmitFailed {
                                    reason: format!(
                                        "failed to allocate chart stroke crossfade A ({lw}x{lh})"
                                    ),
                                })?;
                            render_one(&mut pm_a, t.mask_pool, sa, scale_a)?;
                            scale_pixmap_by_weight_u32(&mut pm_a, w_a_u32);
                            t.pixmap.draw_pixmap(
                                lx0,
                                ly0,
                                pm_a.as_ref(),
                                &blit_paint,
                                Transform::identity(),
                                t.clips.active(),
                            );
                        }
                        (false, true) => {
                            let mut pm_b =
                                Pixmap::new(lw, lh).ok_or_else(|| F10Error::RasterEmitFailed {
                                    reason: format!(
                                        "failed to allocate chart stroke crossfade B ({lw}x{lh})"
                                    ),
                                })?;
                            render_one(&mut pm_b, t.mask_pool, sb, scale_b)?;
                            scale_pixmap_by_weight_u32(&mut pm_b, w_b_u32);
                            t.pixmap.draw_pixmap(
                                lx0,
                                ly0,
                                pm_b.as_ref(),
                                &blit_paint,
                                Transform::identity(),
                                t.clips.active(),
                            );
                        }
                        (false, false) => {}
                    }
                }
                (None, None) => {}
            }
        }
        Ok(())
    };

    if needs_atomic_layer {
        let bounds = path.bounds();
        let max_w = stroke_a
            .map_or(0.0_f32, |s| s.width.get())
            .max(stroke_b.map_or(0.0_f32, |s| s.width.get()));
        let pad = max_w * 5.0 + 1.0;
        let prim_bbox = [
            bounds.left() - pad,
            bounds.top() - pad,
            bounds.right() + pad,
            bounds.bottom() + pad,
        ];
        let wa = style.op_a / op_sub_p;
        let wb = style.op_b / op_sub_p;
        target.with_opacity_layer(op_sub_p.clamp(0.0, 1.0) as f32, prim_bbox, |lt| {
            draw_inner(lt, wa, wb, true)
        })
    } else {
        draw_inner(target, style.op_a, style.op_b, false)
    }
}

// ============================================================================
// Exact verb-matched Path interpolation
// ============================================================================

fn try_build_exact_verb_morphed_path(
    origin_a: ChartOrigin,
    cmds_a: &[PathCommand],
    origin_b: ChartOrigin,
    cmds_b: &[PathCommand],
    p: f64,
) -> Option<Path> {
    if cmds_a.is_empty() || cmds_a.len() != cmds_b.len() {
        return None;
    }
    let mut pb = PathBuilder::new();
    for (ca, cb) in cmds_a.iter().zip(cmds_b.iter()) {
        match (*ca, *cb) {
            (PathCommand::MoveTo(pa), PathCommand::MoveTo(pb_pt)) => {
                let x = lerp_f64(
                    origin_a.ox + f64::from(pa.x.get()),
                    origin_b.ox + f64::from(pb_pt.x.get()),
                    p,
                ) as f32;
                let y = lerp_f64(
                    origin_a.oy + f64::from(pa.y.get()),
                    origin_b.oy + f64::from(pb_pt.y.get()),
                    p,
                ) as f32;
                if !x.is_finite() || !y.is_finite() {
                    return None;
                }
                pb.move_to(x, y);
            }
            (PathCommand::LineTo(pa), PathCommand::LineTo(pb_pt)) => {
                let x = lerp_f64(
                    origin_a.ox + f64::from(pa.x.get()),
                    origin_b.ox + f64::from(pb_pt.x.get()),
                    p,
                ) as f32;
                let y = lerp_f64(
                    origin_a.oy + f64::from(pa.y.get()),
                    origin_b.oy + f64::from(pb_pt.y.get()),
                    p,
                ) as f32;
                if !x.is_finite() || !y.is_finite() {
                    return None;
                }
                pb.line_to(x, y);
            }
            (
                PathCommand::CubicTo {
                    ctrl1: a1,
                    ctrl2: a2,
                    to: at,
                },
                PathCommand::CubicTo {
                    ctrl1: b1,
                    ctrl2: b2,
                    to: bt,
                },
            ) => {
                let c1x = lerp_f64(
                    origin_a.ox + f64::from(a1.x.get()),
                    origin_b.ox + f64::from(b1.x.get()),
                    p,
                ) as f32;
                let c1y = lerp_f64(
                    origin_a.oy + f64::from(a1.y.get()),
                    origin_b.oy + f64::from(b1.y.get()),
                    p,
                ) as f32;
                let c2x = lerp_f64(
                    origin_a.ox + f64::from(a2.x.get()),
                    origin_b.ox + f64::from(b2.x.get()),
                    p,
                ) as f32;
                let c2y = lerp_f64(
                    origin_a.oy + f64::from(a2.y.get()),
                    origin_b.oy + f64::from(b2.y.get()),
                    p,
                ) as f32;
                let tx = lerp_f64(
                    origin_a.ox + f64::from(at.x.get()),
                    origin_b.ox + f64::from(bt.x.get()),
                    p,
                ) as f32;
                let ty = lerp_f64(
                    origin_a.oy + f64::from(at.y.get()),
                    origin_b.oy + f64::from(bt.y.get()),
                    p,
                ) as f32;
                if !c1x.is_finite()
                    || !c1y.is_finite()
                    || !c2x.is_finite()
                    || !c2y.is_finite()
                    || !tx.is_finite()
                    || !ty.is_finite()
                {
                    return None;
                }
                pb.cubic_to(c1x, c1y, c2x, c2y, tx, ty);
            }
            (PathCommand::Close, PathCommand::Close) => {
                pb.close();
            }
            (
                PathCommand::MoveTo(_),
                PathCommand::LineTo(_) | PathCommand::CubicTo { .. } | PathCommand::Close,
            )
            | (
                PathCommand::LineTo(_),
                PathCommand::MoveTo(_) | PathCommand::CubicTo { .. } | PathCommand::Close,
            )
            | (
                PathCommand::CubicTo { .. },
                PathCommand::MoveTo(_) | PathCommand::LineTo(_) | PathCommand::Close,
            )
            | (
                PathCommand::Close,
                PathCommand::MoveTo(_) | PathCommand::LineTo(_) | PathCommand::CubicTo { .. },
            ) => return None,
        }
    }
    pb.finish()
}

// ============================================================================
// Tier 1 primitive morphers + Spec 4 cross-kind centroid cross-fade fallback
// ============================================================================

pub(super) fn shift_bbox(bbox: [f32; 4], dx: f64, dy: f64) -> [f32; 4] {
    [
        (f64::from(bbox[0]) + dx) as f32,
        (f64::from(bbox[1]) + dy) as f32,
        (f64::from(bbox[2]) + dx) as f32,
        (f64::from(bbox[3]) + dy) as f32,
    ]
}

pub(super) struct PrimPairArgs<'a> {
    pub(super) base_scale: f32,
    pub(super) ga: ExtractedGeomPrim<'a>,
    pub(super) op_a: f64,
    pub(super) gb: ExtractedGeomPrim<'a>,
    pub(super) op_b: f64,
    pub(super) p_geom: f64,
    pub(super) p_color: f64,
}

/// Cross-kind primitive fallback (`Rect <-> Circle`, `Rect <-> Path`, `Circle <-> Path`,
/// incompatible multi-subpath `Path`s, etc.) via centroid-aligned `/ 256` fixed-point
/// premultiplied cross-fade.
fn morph_primitive_crossfade(
    target: &mut RenderTarget<'_>,
    args: &PrimPairArgs<'_>,
) -> Result<(), F10Error> {
    let bbox_a = geom_prim_page_bbox(&args.ga);
    let bbox_b = geom_prim_page_bbox(&args.gb);
    let w_b = (args.p_color.clamp(0.0, 1.0) * 256.0).round() as u32;
    let w_a = 256_u32.saturating_sub(w_b);
    let blit_paint = PixmapPaint {
        opacity: 1.0,
        blend_mode: BlendMode::SourceOver,
        quality: FilterQuality::Nearest,
    };

    match (bbox_a, bbox_b) {
        (None, None) => Ok(()),
        (Some(ba), None) => {
            let Some(px_bounds) = transform_bbox_corners(target.page_transform(), ba) else {
                return Ok(());
            };
            let Some((lx0, ly0, lw, lh)) = allocate_tight_actor_rect(target, px_bounds)? else {
                return Ok(());
            };
            let off_ts = Transform::from_translate(-(lx0 as f32), -(ly0 as f32))
                .pre_concat(target.page_transform());
            let mut pm_a = Pixmap::new(lw, lh).ok_or_else(|| F10Error::RasterEmitFailed {
                reason: format!("failed to allocate chart crossfade A ({lw}x{lh})"),
            })?;
            {
                let mut ta = RenderTarget::with_transform(
                    &mut pm_a,
                    target.mask_pool,
                    args.base_scale,
                    off_ts,
                    false,
                );
                let res = paint_geom_with_origin(&mut ta, args.ga.prim, args.ga.origin);
                ta.finish();
                res?;
            }
            if args.op_a < 1.0 {
                scale_pixmap_premultiplied(&mut pm_a, args.op_a as f32);
            }
            scale_pixmap_by_weight_u32(&mut pm_a, w_a);
            target.pixmap.draw_pixmap(
                lx0,
                ly0,
                pm_a.as_ref(),
                &blit_paint,
                Transform::identity(),
                target.clips.active(),
            );
            Ok(())
        }
        (None, Some(bb)) => {
            let Some(px_bounds) = transform_bbox_corners(target.page_transform(), bb) else {
                return Ok(());
            };
            let Some((lx0, ly0, lw, lh)) = allocate_tight_actor_rect(target, px_bounds)? else {
                return Ok(());
            };
            let off_ts = Transform::from_translate(-(lx0 as f32), -(ly0 as f32))
                .pre_concat(target.page_transform());
            let mut pm_b = Pixmap::new(lw, lh).ok_or_else(|| F10Error::RasterEmitFailed {
                reason: format!("failed to allocate chart crossfade B ({lw}x{lh})"),
            })?;
            {
                let mut tb = RenderTarget::with_transform(
                    &mut pm_b,
                    target.mask_pool,
                    args.base_scale,
                    off_ts,
                    false,
                );
                let res = paint_geom_with_origin(&mut tb, args.gb.prim, args.gb.origin);
                tb.finish();
                res?;
            }
            if args.op_b < 1.0 {
                scale_pixmap_premultiplied(&mut pm_b, args.op_b as f32);
            }
            scale_pixmap_by_weight_u32(&mut pm_b, w_b);
            target.pixmap.draw_pixmap(
                lx0,
                ly0,
                pm_b.as_ref(),
                &blit_paint,
                Transform::identity(),
                target.clips.active(),
            );
            Ok(())
        }
        (Some(ba), Some(bb)) => {
            let cx_a = 0.5 * (f64::from(ba[0]) + f64::from(ba[2]));
            let cy_a = 0.5 * (f64::from(ba[1]) + f64::from(ba[3]));
            let cx_b = 0.5 * (f64::from(bb[0]) + f64::from(bb[2]));
            let cy_b = 0.5 * (f64::from(bb[1]) + f64::from(bb[3]));
            let cx_p = lerp_f64(cx_a, cx_b, args.p_geom);
            let cy_p = lerp_f64(cy_a, cy_b, args.p_geom);
            let dx_a = cx_p - cx_a;
            let dy_a = cy_p - cy_a;
            let dx_b = cx_p - cx_b;
            let dy_b = cy_p - cy_b;

            let page_bbox = union_bbox(shift_bbox(ba, dx_a, dy_a), shift_bbox(bb, dx_b, dy_b));
            let Some(px_bounds) = transform_bbox_corners(target.page_transform(), page_bbox) else {
                return Ok(());
            };
            let Some((lx0, ly0, lw, lh)) = allocate_tight_actor_rect(target, px_bounds)? else {
                return Ok(());
            };
            let off_ts = Transform::from_translate(-(lx0 as f32), -(ly0 as f32))
                .pre_concat(target.page_transform());

            let mut pm_a = Pixmap::new(lw, lh).ok_or_else(|| F10Error::RasterEmitFailed {
                reason: format!("failed to allocate chart crossfade A ({lw}x{lh})"),
            })?;
            let mut pm_b = Pixmap::new(lw, lh).ok_or_else(|| F10Error::RasterEmitFailed {
                reason: format!("failed to allocate chart crossfade B ({lw}x{lh})"),
            })?;

            let shifted_a = ChartOrigin {
                node_id: args.ga.origin.node_id,
                ox: args.ga.origin.ox + dx_a,
                oy: args.ga.origin.oy + dy_a,
            };
            let shifted_b = ChartOrigin {
                node_id: args.gb.origin.node_id,
                ox: args.gb.origin.ox + dx_b,
                oy: args.gb.origin.oy + dy_b,
            };

            {
                let mut ta = RenderTarget::with_transform(
                    &mut pm_a,
                    target.mask_pool,
                    args.base_scale,
                    off_ts,
                    false,
                );
                let res = paint_geom_with_origin(&mut ta, args.ga.prim, shifted_a);
                ta.finish();
                res?;
            }
            if args.op_a < 1.0 {
                scale_pixmap_premultiplied(&mut pm_a, args.op_a as f32);
            }

            {
                let mut tb = RenderTarget::with_transform(
                    &mut pm_b,
                    target.mask_pool,
                    args.base_scale,
                    off_ts,
                    false,
                );
                let res = paint_geom_with_origin(&mut tb, args.gb.prim, shifted_b);
                tb.finish();
                res?;
            }
            if args.op_b < 1.0 {
                scale_pixmap_premultiplied(&mut pm_b, args.op_b as f32);
            }

            blend_pixmaps_premultiplied_in_place(&mut pm_a, &pm_b, args.p_color as f32);
            target.pixmap.draw_pixmap(
                lx0,
                ly0,
                pm_a.as_ref(),
                &blit_paint,
                Transform::identity(),
                target.clips.active(),
            );
            Ok(())
        }
    }
}

/// Tier 2 closed-contour morpher for cross-kind single-loop closed chart primitives
/// (`Rect <-> Path`, `Rect <-> Circle`, `Rect <-> Polygon`, `Polygon <-> Circle`,
/// `Circle <-> Path`, `Polygon <-> Path`), falling back cleanly to `morph_primitive_crossfade`
/// on 2-subpath hollow rings (`1-slice donut`), open paths, or degenerate contours.
fn morph_closed_contour_pair(
    target: &mut RenderTarget<'_>,
    args: &PrimPairArgs<'_>,
) -> Result<(), F10Error> {
    let (Some(contour_a), Some(mut contour_b)) = (
        sample_closed_chart_contour(args.ga.prim, args.ga.origin, CONTOUR_SAMPLE_COUNT)?,
        sample_closed_chart_contour(args.gb.prim, args.gb.origin, CONTOUR_SAMPLE_COUNT)?,
    ) else {
        return morph_primitive_crossfade(target, args);
    };
    let Some(path) =
        build_morphed_closed_contour_path(&contour_a.points, &mut contour_b.points, args.p_geom)
    else {
        return morph_primitive_crossfade(target, args);
    };
    paint_morphed_path_surface(
        target,
        args.base_scale,
        &path,
        PathSurfaceStyle {
            fill_a: contour_a.fill,
            stroke_a: contour_a.stroke,
            op_a: args.op_a,
            fill_b: contour_b.fill,
            stroke_b: contour_b.stroke,
            op_b: args.op_b,
            p_geom: args.p_geom,
            p_color: args.p_color,
        },
    )
}

pub(super) fn morph_rect_pair_with_horiz_override(
    target: &mut RenderTarget<'_>,
    args: &PrimPairArgs<'_>,
    horiz_override: Option<(f64, f64)>,
) -> Result<(), F10Error> {
    let (
        ChartPrimitive::Rect {
            rect: ra,
            radius: rad_a,
            fill: fill_a,
            stroke: stroke_a,
        },
        ChartPrimitive::Rect {
            rect: rb,
            radius: rad_b,
            fill: fill_b,
            stroke: stroke_b,
        },
    ) = (args.ga.prim, args.gb.prim)
    else {
        return Ok(());
    };
    let p = args.p_geom;
    let rect_a = [
        (args.ga.origin.ox + f64::from(ra.x().get())) as f32,
        (args.ga.origin.oy + f64::from(ra.y().get())) as f32,
        ra.width().get(),
        ra.height().get(),
    ];
    let rect_b = [
        (args.gb.origin.ox + f64::from(rb.x().get())) as f32,
        (args.gb.origin.oy + f64::from(rb.y().get())) as f32,
        rb.width().get(),
        rb.height().get(),
    ];
    let mut rect_p = lerp_rect_edges_f64(rect_a, rect_b, p);
    if let Some((min_l, max_r)) = horiz_override {
        let base_l = f64::from(rect_p[0]);
        let base_r = base_l + f64::from(rect_p[2]);
        let exp_l = base_l.min(min_l);
        let exp_r = base_r.max(max_r);
        if exp_l.is_finite() && exp_r.is_finite() && exp_r > exp_l {
            rect_p[0] = exp_l as f32;
            rect_p[2] = (exp_r - exp_l) as f32;
        }
    }
    if !rect_p[0].is_finite()
        || !rect_p[1].is_finite()
        || !rect_p[2].is_finite()
        || !rect_p[3].is_finite()
        || rect_p[2] <= 0.0
        || rect_p[3] <= 0.0
    {
        return Ok(());
    }
    let r_a = clamp_radius(rad_a.get(), rect_a[2], rect_a[3]);
    let r_b = clamp_radius(rad_b.get(), rect_b[2], rect_b[3]);
    let r_p = clamp_radius(
        lerp_f64(f64::from(r_a), f64::from(r_b), p) as f32,
        rect_p[2],
        rect_p[3],
    );
    let Some(path) = rounded_rect_path(rect_p[0], rect_p[1], rect_p[2], rect_p[3], r_p) else {
        return Ok(());
    };
    paint_morphed_path_surface(
        target,
        args.base_scale,
        &path,
        PathSurfaceStyle {
            fill_a: *fill_a,
            stroke_a: *stroke_a,
            op_a: args.op_a,
            fill_b: *fill_b,
            stroke_b: *stroke_b,
            op_b: args.op_b,
            p_geom: p,
            p_color: args.p_color,
        },
    )
}

pub(super) fn morph_primitive_pair(
    target: &mut RenderTarget<'_>,
    args: PrimPairArgs<'_>,
) -> Result<(), F10Error> {
    let p = args.p_geom;
    match (args.ga.prim, args.gb.prim) {
        (ChartPrimitive::Rect { .. }, ChartPrimitive::Rect { .. }) => {
            morph_rect_pair_with_horiz_override(target, &args, None)
        }
        (
            ChartPrimitive::Circle {
                center: ca,
                radius: ra,
                fill: fill_a,
                stroke: stroke_a,
            },
            ChartPrimitive::Circle {
                center: cb,
                radius: rb,
                fill: fill_b,
                stroke: stroke_b,
            },
        ) => {
            let cx = lerp_f64(
                args.ga.origin.ox + f64::from(ca.x.get()),
                args.gb.origin.ox + f64::from(cb.x.get()),
                p,
            ) as f32;
            let cy = lerp_f64(
                args.ga.origin.oy + f64::from(ca.y.get()),
                args.gb.origin.oy + f64::from(cb.y.get()),
                p,
            ) as f32;
            let r = lerp_f64(f64::from(ra.get()), f64::from(rb.get()), p) as f32;
            if !cx.is_finite() || !cy.is_finite() || !r.is_finite() || r <= 0.0 {
                return Ok(());
            }
            let Some(path) = circle_path(cx, cy, r) else {
                return Ok(());
            };
            paint_morphed_path_surface(
                target,
                args.base_scale,
                &path,
                PathSurfaceStyle {
                    fill_a: *fill_a,
                    stroke_a: *stroke_a,
                    op_a: args.op_a,
                    fill_b: *fill_b,
                    stroke_b: *stroke_b,
                    op_b: args.op_b,
                    p_geom: p,
                    p_color: args.p_color,
                },
            )
        }
        (
            ChartPrimitive::Line {
                start: sa,
                end: ea,
                stroke: stroke_a,
            },
            ChartPrimitive::Line {
                start: sb,
                end: eb,
                stroke: stroke_b,
            },
        ) => {
            let sx = lerp_f64(
                args.ga.origin.ox + f64::from(sa.x.get()),
                args.gb.origin.ox + f64::from(sb.x.get()),
                p,
            ) as f32;
            let sy = lerp_f64(
                args.ga.origin.oy + f64::from(sa.y.get()),
                args.gb.origin.oy + f64::from(sb.y.get()),
                p,
            ) as f32;
            let ex = lerp_f64(
                args.ga.origin.ox + f64::from(ea.x.get()),
                args.gb.origin.ox + f64::from(eb.x.get()),
                p,
            ) as f32;
            let ey = lerp_f64(
                args.ga.origin.oy + f64::from(ea.y.get()),
                args.gb.origin.oy + f64::from(eb.y.get()),
                p,
            ) as f32;
            if !sx.is_finite()
                || !sy.is_finite()
                || !ex.is_finite()
                || !ey.is_finite()
                || (sx == ex && sy == ey)
            {
                return Ok(());
            }
            let mut pb = PathBuilder::new();
            pb.move_to(sx, sy);
            pb.line_to(ex, ey);
            let Some(path) = pb.finish() else {
                return Ok(());
            };
            paint_morphed_path_surface(
                target,
                args.base_scale,
                &path,
                PathSurfaceStyle {
                    fill_a: None,
                    stroke_a: Some(*stroke_a),
                    op_a: args.op_a,
                    fill_b: None,
                    stroke_b: Some(*stroke_b),
                    op_b: args.op_b,
                    p_geom: p,
                    p_color: args.p_color,
                },
            )
        }
        (
            ChartPrimitive::Polygon {
                points: pts_a_raw,
                fill: fill_a,
                stroke: stroke_a,
            },
            ChartPrimitive::Polygon {
                points: pts_b_raw,
                fill: fill_b,
                stroke: stroke_b,
            },
        ) => {
            if pts_a_raw.len() < 3 && pts_b_raw.len() < 3 {
                return Ok(());
            }
            if pts_a_raw.len() < 3 || pts_b_raw.len() < 3 {
                return morph_primitive_crossfade(target, &args);
            }
            let pts_a: Vec<(f64, f64)> = pts_a_raw
                .iter()
                .map(|pt| {
                    (
                        args.ga.origin.ox + f64::from(pt.x.get()),
                        args.ga.origin.oy + f64::from(pt.y.get()),
                    )
                })
                .collect();
            let mut pts_b: Vec<(f64, f64)> = pts_b_raw
                .iter()
                .map(|pt| {
                    (
                        args.gb.origin.ox + f64::from(pt.x.get()),
                        args.gb.origin.oy + f64::from(pt.y.get()),
                    )
                })
                .collect();

            let mut pb = PathBuilder::new();
            if pts_a.len() == pts_b.len() && pts_a.len() <= MAX_DIRECT_POLYGON_VERTS {
                align_closed_winding(&pts_a, &mut pts_b);
                let shift = best_cyclic_shift(&pts_a, &pts_b);
                if !push_interpolated_closed_loop(&mut pb, &pts_a, &pts_b, shift, p) {
                    return morph_primitive_crossfade(target, &args);
                }
            } else {
                let (Some(res_a), Some(mut res_b)) = (
                    resample_closed_polygon(&pts_a, CONTOUR_SAMPLE_COUNT),
                    resample_closed_polygon(&pts_b, CONTOUR_SAMPLE_COUNT),
                ) else {
                    return morph_primitive_crossfade(target, &args);
                };
                align_closed_winding(&res_a, &mut res_b);
                let shift = best_cyclic_shift(&res_a, &res_b);
                if !push_interpolated_closed_loop(&mut pb, &res_a, &res_b, shift, p) {
                    return morph_primitive_crossfade(target, &args);
                }
            }

            let Some(path) = pb.finish() else {
                return Ok(());
            };
            paint_morphed_path_surface(
                target,
                args.base_scale,
                &path,
                PathSurfaceStyle {
                    fill_a: *fill_a,
                    stroke_a: *stroke_a,
                    op_a: args.op_a,
                    fill_b: *fill_b,
                    stroke_b: *stroke_b,
                    op_b: args.op_b,
                    p_geom: p,
                    p_color: args.p_color,
                },
            )
        }
        (
            ChartPrimitive::Path {
                commands: cmds_a,
                fill: fill_a,
                stroke: stroke_a,
            },
            ChartPrimitive::Path {
                commands: cmds_b,
                fill: fill_b,
                stroke: stroke_b,
            },
        ) => {
            if cmds_a.is_empty() && cmds_b.is_empty() {
                return Ok(());
            }
            if let Some(exact_path) =
                try_build_exact_verb_morphed_path(args.ga.origin, cmds_a, args.gb.origin, cmds_b, p)
            {
                return paint_morphed_path_surface(
                    target,
                    args.base_scale,
                    &exact_path,
                    PathSurfaceStyle {
                        fill_a: *fill_a,
                        stroke_a: *stroke_a,
                        op_a: args.op_a,
                        fill_b: *fill_b,
                        stroke_b: *stroke_b,
                        op_b: args.op_b,
                        p_geom: p,
                        p_color: args.p_color,
                    },
                );
            }

            let skia_a = build_chart_path(args.ga.origin, cmds_a)?;
            let skia_b = build_chart_path(args.gb.origin, cmds_b)?;
            let parsed_a = skia_a.as_ref().map(parse_path);
            let parsed_b = skia_b.as_ref().map(parse_path);
            let sps_a = parsed_a
                .as_ref()
                .map_or(&[][..], |pp| pp.subpaths.as_slice());
            let sps_b = parsed_b
                .as_ref()
                .map_or(&[][..], |pp| pp.subpaths.as_slice());

            if sps_a.is_empty() && sps_b.is_empty() {
                return Ok(());
            }
            if sps_a.is_empty()
                || sps_a.len() != sps_b.len()
                || sps_a
                    .iter()
                    .zip(sps_b.iter())
                    .any(|(sa, sb)| sa.closed != sb.closed)
            {
                return morph_primitive_crossfade(target, &args);
            }

            let single_subpath = sps_a.len() == 1;
            let mut pb = PathBuilder::new();
            for (sa, sb) in sps_a.iter().zip(sps_b.iter()) {
                let pts_a = resample_subpath_uniform(sa, CONTOUR_SAMPLE_COUNT);
                let mut pts_b = resample_subpath_uniform(sb, CONTOUR_SAMPLE_COUNT);
                if pts_a.is_empty() || pts_a.len() != pts_b.len() {
                    return morph_primitive_crossfade(target, &args);
                }
                if sa.closed {
                    if single_subpath {
                        align_closed_winding(&pts_a, &mut pts_b);
                    }
                    let shift = best_cyclic_shift(&pts_a, &pts_b);
                    if !push_interpolated_closed_loop(&mut pb, &pts_a, &pts_b, shift, p) {
                        return morph_primitive_crossfade(target, &args);
                    }
                } else {
                    let mut started = false;
                    for (&(ax, ay), &(bx, by)) in pts_a.iter().zip(pts_b.iter()) {
                        let x = lerp_f64(ax, bx, p) as f32;
                        let y = lerp_f64(ay, by, p) as f32;
                        if !started {
                            pb.move_to(x, y);
                            started = true;
                        } else {
                            pb.line_to(x, y);
                        }
                    }
                }
            }

            let Some(path) = pb.finish() else {
                return Ok(());
            };
            paint_morphed_path_surface(
                target,
                args.base_scale,
                &path,
                PathSurfaceStyle {
                    fill_a: *fill_a,
                    stroke_a: *stroke_a,
                    op_a: args.op_a,
                    fill_b: *fill_b,
                    stroke_b: *stroke_b,
                    op_b: args.op_b,
                    p_geom: p,
                    p_color: args.p_color,
                },
            )
        }
        // Tier 2: Exhaustive cross-kind closed-primitive contour morphing (12 arms, zero wildcards).
        (
            ChartPrimitive::Rect { .. },
            ChartPrimitive::Circle { .. }
            | ChartPrimitive::Polygon { .. }
            | ChartPrimitive::Path { .. },
        )
        | (
            ChartPrimitive::Circle { .. },
            ChartPrimitive::Rect { .. }
            | ChartPrimitive::Polygon { .. }
            | ChartPrimitive::Path { .. },
        )
        | (
            ChartPrimitive::Polygon { .. },
            ChartPrimitive::Rect { .. }
            | ChartPrimitive::Circle { .. }
            | ChartPrimitive::Path { .. },
        )
        | (
            ChartPrimitive::Path { .. },
            ChartPrimitive::Rect { .. }
            | ChartPrimitive::Circle { .. }
            | ChartPrimitive::Polygon { .. },
        ) => morph_closed_contour_pair(target, &args),
        // Exhaustive cross-kind open `Line`-involving fallback arms (8 arms, zero wildcards).
        (
            ChartPrimitive::Line { .. },
            ChartPrimitive::Rect { .. }
            | ChartPrimitive::Circle { .. }
            | ChartPrimitive::Polygon { .. }
            | ChartPrimitive::Path { .. },
        )
        | (
            ChartPrimitive::Rect { .. }
            | ChartPrimitive::Circle { .. }
            | ChartPrimitive::Polygon { .. }
            | ChartPrimitive::Path { .. },
            ChartPrimitive::Line { .. },
        ) => morph_primitive_crossfade(target, &args),
        (
            ChartPrimitive::ClipRect { .. }
            | ChartPrimitive::Text(_)
            | ChartPrimitive::Tagged { .. },
            ChartPrimitive::Rect { .. }
            | ChartPrimitive::Line { .. }
            | ChartPrimitive::Path { .. }
            | ChartPrimitive::Polygon { .. }
            | ChartPrimitive::Circle { .. }
            | ChartPrimitive::ClipRect { .. }
            | ChartPrimitive::Text(_)
            | ChartPrimitive::Tagged { .. },
        )
        | (
            ChartPrimitive::Rect { .. }
            | ChartPrimitive::Line { .. }
            | ChartPrimitive::Path { .. }
            | ChartPrimitive::Polygon { .. }
            | ChartPrimitive::Circle { .. },
            ChartPrimitive::ClipRect { .. }
            | ChartPrimitive::Text(_)
            | ChartPrimitive::Tagged { .. },
        ) => Ok(()),
    }
}

// ============================================================================
// LabelBlock morphing (direct vector glide + centroid cross-fade)
// ============================================================================

fn preshaped_runs_match(pa: Option<&PreShapedChartText>, pb: Option<&PreShapedChartText>) -> bool {
    match (pa, pb) {
        (None, None) => true,
        (Some(_), None) | (None, Some(_)) => false,
        (Some(a), Some(b)) => {
            if a.shaped.lines.len() != b.shaped.lines.len() {
                return false;
            }
            for (la, lb) in a.shaped.lines.iter().zip(b.shaped.lines.iter()) {
                if la.glyph_runs.len() != lb.glyph_runs.len() {
                    return false;
                }
                for (ra, rb) in la.glyph_runs.iter().zip(lb.glyph_runs.iter()) {
                    if ra.blob_id != rb.blob_id
                        || ra.face_index != rb.face_index
                        || ra.font_size != rb.font_size
                        || ra.variations != rb.variations
                        || ra.glyphs.len() != rb.glyphs.len()
                    {
                        return false;
                    }
                    for (ga, gb) in ra.glyphs.iter().zip(rb.glyphs.iter()) {
                        if ga.id != gb.id
                            || ga.x_offset != gb.x_offset
                            || ga.y_offset != gb.y_offset
                            || ga.x_advance != gb.x_advance
                        {
                            return false;
                        }
                    }
                }
            }
            true
        }
    }
}

fn label_blocks_direct_eligible(
    block_a: &LabelBlock<'_>,
    block_b: &LabelBlock<'_>,
    pre_a: &[Option<PreShapedChartText>],
    pre_b: &[Option<PreShapedChartText>],
) -> bool {
    if block_a.leaves.is_empty() || block_a.leaves.len() != block_b.leaves.len() {
        return false;
    }
    for (la, lb) in block_a.leaves.iter().zip(block_b.leaves.iter()) {
        if la.text.content != lb.text.content
            || la.text.size != lb.text.size
            || la.text.weight != lb.text.weight
            || la.text.italic != lb.text.italic
            || la.text.tnum != lb.text.tnum
        {
            return false;
        }
        let pa = pre_a.get(la.text_slot).and_then(Option::as_ref);
        let pb = pre_b.get(lb.text_slot).and_then(Option::as_ref);
        if !preshaped_runs_match(pa, pb) {
            return false;
        }
    }
    true
}

const fn is_compact_mode(mode: ChartCompactMode) -> bool {
    match mode {
        ChartCompactMode::Regular => false,
        ChartCompactMode::Narrow | ChartCompactMode::Short | ChartCompactMode::NarrowAndShort => {
            true
        }
    }
}

enum LeafClass {
    StaticDirect,
    StaticStyleCrossFade,
    LiveTick {
        live_text: String,
        style_matches: bool,
    },
}

#[derive(Debug, Clone, Copy)]
enum LeafHorizAnchor {
    SameAnchor {
        anchor: ChartTextAnchor,
        anchor_x_p: f64,
    },
    FlippedCenter {
        cx_p: f64,
    },
}

impl LeafHorizAnchor {
    fn resolve_left(self, width: f64) -> f64 {
        match self {
            Self::SameAnchor { anchor, anchor_x_p } => match anchor {
                ChartTextAnchor::Start => anchor_x_p,
                ChartTextAnchor::Middle => anchor_x_p - 0.5 * width,
                ChartTextAnchor::End => anchor_x_p - width,
            },
            Self::FlippedCenter { cx_p } => cx_p - 0.5 * width,
        }
    }
}

enum PlannedTickLeaf {
    StaticDirect,
    SingleStyleLive {
        shaped: Arc<ShapedChartLabel>,
        left_x: f64,
        baseline_y_p: f64,
    },
    DualStyleLive {
        shaped_a: Arc<ShapedChartLabel>,
        shaped_b: Arc<ShapedChartLabel>,
        left_a: f64,
        left_b: f64,
        scale_a: f64,
        scale_b: f64,
        sz_p: f64,
        baseline_y_p: f64,
    },
    StaticDualStyle {
        left_a: f64,
        left_b: f64,
        scale_a: f64,
        scale_b: f64,
        sz_p: f64,
        baseline_y_p: f64,
    },
}

struct PlannedTickLabelBlock {
    leaves: Vec<PlannedTickLeaf>,
    live_min_x: f64,
    live_max_x: f64,
}

enum LabelBlockPlan {
    AllStaticDirect,
    CrossFade,
    LiveTick(PlannedTickLabelBlock),
}

struct TickPlanEnv<'a> {
    fonts: &'a FontSet,
    tick_shaper: &'a mut Option<OwnedTextShaper>,
    tick_texts: &'a mut TickTextCache,
    families_a: &'a [String],
    families_b: &'a [String],
    pre_a: &'a [Option<PreShapedChartText>],
    pre_b: &'a [Option<PreShapedChartText>],
    p_geom: f64,
}

/// Computes exact endpoint text bounds `[min_x, min_y, max_x, max_y]` in page `pt` across all
/// leaves in `block` from actual `ShapedGlyphRun` `ascent`/`descent` metrics.
fn endpoint_label_block_exact_bbox(
    block: &LabelBlock<'_>,
    pre_shaped: &[Option<PreShapedChartText>],
) -> Option<[f64; 4]> {
    let mut min_x = f64::INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut max_y = f64::NEG_INFINITY;
    let mut any = false;

    for leaf in &block.leaves {
        let pre = pre_shaped.get(leaf.text_slot)?.as_ref()?;
        let start_x = leaf.origin.ox + pre.start_x_offset;
        let w = f64::from(pre.shaped.width.get()).max(0.0);
        let base_y = leaf.origin.oy + pre.local_baseline_y;

        let mut leaf_top = f64::INFINITY;
        let mut leaf_bot = f64::NEG_INFINITY;
        for line in &pre.shaped.lines {
            for run in &line.glyph_runs {
                if run.glyphs.is_empty() || !run.font_size.is_positive() {
                    continue;
                }
                let run_base_y = base_y + f64::from(run.baseline_y.get()) - pre.first_baseline;
                let run_top = run_base_y - f64::from(run.ascent.get());
                let run_bot = run_base_y + f64::from(run.descent.get());
                leaf_top = leaf_top.min(run_top);
                leaf_bot = leaf_bot.max(run_bot);
            }
        }
        if !leaf_top.is_finite() || !leaf_bot.is_finite() {
            return None;
        }
        min_x = min_x.min(start_x);
        max_x = max_x.max(start_x + w);
        min_y = min_y.min(leaf_top);
        max_y = max_y.max(leaf_bot);
        any = true;
    }

    if any && min_x.is_finite() && min_y.is_finite() && max_x.is_finite() && max_y.is_finite() {
        Some([min_x, min_y, max_x, max_y])
    } else {
        None
    }
}

fn plan_tick_label_block(
    block_a: &LabelBlock<'_>,
    block_b: &LabelBlock<'_>,
    env: &mut TickPlanEnv<'_>,
) -> LabelBlockPlan {
    if block_a.leaves.is_empty() || block_a.leaves.len() != block_b.leaves.len() {
        return LabelBlockPlan::CrossFade;
    }

    let mut classes = Vec::with_capacity(block_a.leaves.len());
    let mut has_live_tick = false;

    for (la, lb) in block_a.leaves.iter().zip(block_b.leaves.iter()) {
        let (Some(pa), Some(pb)) = (
            env.pre_a.get(la.text_slot).and_then(Option::as_ref),
            env.pre_b.get(lb.text_slot).and_then(Option::as_ref),
        ) else {
            return if label_blocks_direct_eligible(block_a, block_b, env.pre_a, env.pre_b) {
                LabelBlockPlan::AllStaticDirect
            } else {
                LabelBlockPlan::CrossFade
            };
        };
        if !la.text.size.is_positive() || !lb.text.size.is_positive() {
            return LabelBlockPlan::CrossFade;
        }
        let style_matches = env.families_a == env.families_b
            && la.text.size == lb.text.size
            && la.text.weight == lb.text.weight
            && la.text.italic == lb.text.italic
            && la.text.tnum == lb.text.tnum;

        if la.text.content == lb.text.content {
            if style_matches && preshaped_runs_match(Some(pa), Some(pb)) {
                classes.push(LeafClass::StaticDirect);
            } else {
                classes.push(LeafClass::StaticStyleCrossFade);
            }
        } else if let (Some(na), Some(nb)) =
            (la.text.numeric.as_deref(), lb.text.numeric.as_deref())
            && let Some(Ok(live_text)) = na.format_lerped(nb, env.p_geom)
            && !live_text.is_empty()
        {
            has_live_tick = true;
            classes.push(LeafClass::LiveTick {
                live_text,
                style_matches,
            });
        } else {
            return LabelBlockPlan::CrossFade;
        }
    }

    if !has_live_tick {
        return if label_blocks_direct_eligible(block_a, block_b, env.pre_a, env.pre_b) {
            LabelBlockPlan::AllStaticDirect
        } else {
            LabelBlockPlan::CrossFade
        };
    }

    let mut planned = Vec::with_capacity(classes.len());
    let mut live_min_x = f64::INFINITY;
    let mut live_max_x = f64::NEG_INFINITY;

    for ((la, lb), class) in block_a
        .leaves
        .iter()
        .zip(block_b.leaves.iter())
        .zip(classes)
    {
        let (Some(pa), Some(pb)) = (
            env.pre_a.get(la.text_slot).and_then(Option::as_ref),
            env.pre_b.get(lb.text_slot).and_then(Option::as_ref),
        ) else {
            return LabelBlockPlan::CrossFade;
        };

        let baseline_y_p = lerp_f64(
            la.origin.oy + pa.local_baseline_y,
            lb.origin.oy + pb.local_baseline_y,
            env.p_geom,
        );
        if !baseline_y_p.is_finite() {
            return LabelBlockPlan::CrossFade;
        }

        let horiz_anchor = if la.text.anchor == lb.text.anchor {
            let anchor_x_p = lerp_f64(
                la.origin.ox + f64::from(la.text.position.x.get()),
                lb.origin.ox + f64::from(lb.text.position.x.get()),
                env.p_geom,
            );
            LeafHorizAnchor::SameAnchor {
                anchor: la.text.anchor,
                anchor_x_p,
            }
        } else {
            let cx_a = la.origin.ox + pa.start_x_offset + 0.5 * f64::from(pa.shaped.width.get());
            let cx_b = lb.origin.ox + pb.start_x_offset + 0.5 * f64::from(pb.shaped.width.get());
            LeafHorizAnchor::FlippedCenter {
                cx_p: lerp_f64(cx_a, cx_b, env.p_geom),
            }
        };

        match class {
            LeafClass::StaticDirect => {
                let left_x = lerp_f64(
                    la.origin.ox + pa.start_x_offset,
                    lb.origin.ox + pb.start_x_offset,
                    env.p_geom,
                );
                let w = f64::from(pa.shaped.width.get()).max(0.0);
                let right_x = left_x + w;
                if !left_x.is_finite() || !right_x.is_finite() {
                    return LabelBlockPlan::CrossFade;
                }
                live_min_x = live_min_x.min(left_x);
                live_max_x = live_max_x.max(right_x);
                planned.push(PlannedTickLeaf::StaticDirect);
            }
            LeafClass::LiveTick {
                live_text,
                style_matches: true,
            } => {
                let Some(shaped) = env.tick_texts.get_or_shape(
                    env.tick_shaper,
                    env.fonts,
                    TickTextRequest {
                        content: &live_text,
                        families: env.families_a,
                        size: la.text.size,
                        weight: la.text.weight,
                        italic: la.text.italic,
                        tnum: la.text.tnum,
                    },
                ) else {
                    return LabelBlockPlan::CrossFade;
                };
                let w = f64::from(shaped.shaped.width.get()).max(0.0);
                let left_x = horiz_anchor.resolve_left(w);
                let right_x = left_x + w;
                if !left_x.is_finite() || !right_x.is_finite() {
                    return LabelBlockPlan::CrossFade;
                }
                live_min_x = live_min_x.min(left_x);
                live_max_x = live_max_x.max(right_x);
                planned.push(PlannedTickLeaf::SingleStyleLive {
                    shaped,
                    left_x,
                    baseline_y_p,
                });
            }
            LeafClass::LiveTick {
                live_text,
                style_matches: false,
            } => {
                let Some(shaped_a) = env.tick_texts.get_or_shape(
                    env.tick_shaper,
                    env.fonts,
                    TickTextRequest {
                        content: &live_text,
                        families: env.families_a,
                        size: la.text.size,
                        weight: la.text.weight,
                        italic: la.text.italic,
                        tnum: la.text.tnum,
                    },
                ) else {
                    return LabelBlockPlan::CrossFade;
                };
                let Some(shaped_b) = env.tick_texts.get_or_shape(
                    env.tick_shaper,
                    env.fonts,
                    TickTextRequest {
                        content: &live_text,
                        families: env.families_b,
                        size: lb.text.size,
                        weight: lb.text.weight,
                        italic: lb.text.italic,
                        tnum: lb.text.tnum,
                    },
                ) else {
                    return LabelBlockPlan::CrossFade;
                };
                let sz_a = f64::from(la.text.size.get());
                let sz_b = f64::from(lb.text.size.get());
                let sz_p = lerp_f64(sz_a, sz_b, env.p_geom);
                let scale_a = sz_p / sz_a;
                let scale_b = sz_p / sz_b;
                let w_a = f64::from(shaped_a.shaped.width.get()).max(0.0) * scale_a;
                let w_b = f64::from(shaped_b.shaped.width.get()).max(0.0) * scale_b;
                let left_a = horiz_anchor.resolve_left(w_a);
                let left_b = horiz_anchor.resolve_left(w_b);
                if !scale_a.is_finite()
                    || scale_a <= 0.0
                    || !scale_b.is_finite()
                    || scale_b <= 0.0
                    || !left_a.is_finite()
                    || !left_b.is_finite()
                    || !w_a.is_finite()
                    || !w_b.is_finite()
                {
                    return LabelBlockPlan::CrossFade;
                }
                live_min_x = live_min_x.min(left_a.min(left_b));
                live_max_x = live_max_x.max((left_a + w_a).max(left_b + w_b));
                planned.push(PlannedTickLeaf::DualStyleLive {
                    shaped_a,
                    shaped_b,
                    left_a,
                    left_b,
                    scale_a,
                    scale_b,
                    sz_p,
                    baseline_y_p,
                });
            }
            LeafClass::StaticStyleCrossFade => {
                let sz_a = f64::from(la.text.size.get());
                let sz_b = f64::from(lb.text.size.get());
                let sz_p = lerp_f64(sz_a, sz_b, env.p_geom);
                let scale_a = sz_p / sz_a;
                let scale_b = sz_p / sz_b;
                let w_a = f64::from(pa.shaped.width.get()).max(0.0) * scale_a;
                let w_b = f64::from(pb.shaped.width.get()).max(0.0) * scale_b;
                let left_a = horiz_anchor.resolve_left(w_a);
                let left_b = horiz_anchor.resolve_left(w_b);
                if !scale_a.is_finite()
                    || scale_a <= 0.0
                    || !scale_b.is_finite()
                    || scale_b <= 0.0
                    || !left_a.is_finite()
                    || !left_b.is_finite()
                    || !w_a.is_finite()
                    || !w_b.is_finite()
                {
                    return LabelBlockPlan::CrossFade;
                }
                live_min_x = live_min_x.min(left_a.min(left_b));
                live_max_x = live_max_x.max((left_a + w_a).max(left_b + w_b));
                planned.push(PlannedTickLeaf::StaticDualStyle {
                    left_a,
                    left_b,
                    scale_a,
                    scale_b,
                    sz_p,
                    baseline_y_p,
                });
            }
        }
    }

    LabelBlockPlan::LiveTick(PlannedTickLabelBlock {
        leaves: planned,
        live_min_x,
        live_max_x,
    })
}

struct DualStyleLeafDraw<'a> {
    fonts: &'a FontSet,
    glyph_cache: &'a mut GlyphOutlineCache,
    base_scale: f32,
    shaped_a: &'a ShapedParagraph,
    first_baseline_a: f64,
    left_a: f64,
    scale_a: f64,
    color_a: Rgba,
    opacity_a: f64,
    shaped_b: &'a ShapedParagraph,
    first_baseline_b: f64,
    left_b: f64,
    scale_b: f64,
    color_b: Rgba,
    opacity_b: f64,
    sz_p: f64,
    baseline_y_p: f64,
    p_color: f64,
}

fn paint_dual_style_leaf(
    target: &mut RenderTarget<'_>,
    draw: DualStyleLeafDraw<'_>,
) -> Result<(), F10Error> {
    let sz = (draw.sz_p as f32).max(1.0);
    let w_a = (f64::from(draw.shaped_a.width.get()).max(0.0) * draw.scale_a) as f32;
    let w_b = (f64::from(draw.shaped_b.width.get()).max(0.0) * draw.scale_b) as f32;
    let x_min = (draw.left_a.min(draw.left_b) as f32) - sz * 0.35;
    let x_max =
        ((draw.left_a + f64::from(w_a)).max(draw.left_b + f64::from(w_b)) as f32) + sz * 0.35;
    let y_base = draw.baseline_y_p as f32;

    let mut max_asc = sz * 1.25;
    let mut max_desc = sz * 0.50;
    for (sh, sc) in [(draw.shaped_a, draw.scale_a), (draw.shaped_b, draw.scale_b)] {
        for line in &sh.lines {
            for run in &line.glyph_runs {
                max_asc = max_asc.max((f64::from(run.ascent.get()) * sc) as f32 + sz * 0.25);
                max_desc = max_desc.max((f64::from(run.descent.get()) * sc) as f32 + sz * 0.25);
            }
        }
    }
    let page_bbox = [x_min, y_base - max_asc, x_max, y_base + max_desc];
    let Some(px_bounds) = transform_bbox_corners(target.page_transform(), page_bbox) else {
        return Ok(());
    };
    let Some((lx0, ly0, lw, lh)) = allocate_tight_actor_rect(target, px_bounds)? else {
        return Ok(());
    };

    let off_ts =
        Transform::from_translate(-(lx0 as f32), -(ly0 as f32)).pre_concat(target.page_transform());

    let mut pm_a = Pixmap::new(lw, lh).ok_or_else(|| F10Error::RasterEmitFailed {
        reason: format!("failed to allocate dual-style tick label A ({lw}x{lh})"),
    })?;
    let mut pm_b = Pixmap::new(lw, lh).ok_or_else(|| F10Error::RasterEmitFailed {
        reason: format!("failed to allocate dual-style tick label B ({lw}x{lh})"),
    })?;

    let render_side = |pm: &mut Pixmap,
                       mask_pool: &mut super::paint::MaskPool,
                       gc: &mut GlyphOutlineCache,
                       shaped: &ShapedParagraph,
                       first_baseline: f64,
                       left: f64,
                       scale: f64,
                       color: Rgba,
                       opacity: f64|
     -> Result<(), F10Error> {
        if opacity <= 0.0 || color.a == 0 {
            return Ok(());
        }
        let sub_ts = off_ts
            .pre_translate(left as f32, draw.baseline_y_p as f32)
            .pre_scale(scale as f32, scale as f32);
        let mut sub_t = RenderTarget::with_transform(pm, mask_pool, draw.base_scale, sub_ts, false);
        let mut res = Ok(());
        'outer: for line in &shaped.lines {
            for run in &line.glyph_runs {
                if run.glyphs.is_empty() || !run.font_size.is_positive() {
                    continue;
                }
                let run_x = run.x.get();
                let run_y = (f64::from(run.baseline_y.get()) - first_baseline) as f32;
                if !run_x.is_finite() || !run_y.is_finite() {
                    continue;
                }
                if let Err(err) =
                    draw_shaped_glyph_run(&mut sub_t, draw.fonts, gc, run, run_x, run_y, color)
                {
                    res = Err(err);
                    break 'outer;
                }
            }
        }
        sub_t.finish();
        res?;
        if opacity < 1.0 {
            scale_pixmap_premultiplied(pm, opacity as f32);
        }
        Ok(())
    };

    render_side(
        &mut pm_a,
        target.mask_pool,
        draw.glyph_cache,
        draw.shaped_a,
        draw.first_baseline_a,
        draw.left_a,
        draw.scale_a,
        draw.color_a,
        draw.opacity_a,
    )?;
    render_side(
        &mut pm_b,
        target.mask_pool,
        draw.glyph_cache,
        draw.shaped_b,
        draw.first_baseline_b,
        draw.left_b,
        draw.scale_b,
        draw.color_b,
        draw.opacity_b,
    )?;

    blend_pixmaps_premultiplied_in_place(&mut pm_a, &pm_b, draw.p_color as f32);
    let blit_paint = PixmapPaint {
        opacity: 1.0,
        blend_mode: BlendMode::SourceOver,
        quality: FilterQuality::Nearest,
    };
    target.pixmap.draw_pixmap(
        lx0,
        ly0,
        pm_a.as_ref(),
        &blit_paint,
        Transform::identity(),
        target.clips.active(),
    );
    Ok(())
}

struct LabelPairArgs<'a> {
    fonts: &'a FontSet,
    glyph_cache: &'a mut GlyphOutlineCache,
    tick_shaper: &'a mut Option<OwnedTextShaper>,
    tick_texts: &'a mut TickTextCache,
    families_a: &'a [String],
    families_b: &'a [String],
    base_scale: f32,
    block_a: &'a LabelBlock<'a>,
    block_b: &'a LabelBlock<'a>,
    pre_a: &'a [Option<PreShapedChartText>],
    pre_b: &'a [Option<PreShapedChartText>],
    p_geom: f64,
    p_color: f64,
    preplanned: Option<LabelBlockPlan>,
}

struct StaticDirectLeafDraw<'a> {
    la: &'a ExtractedTextLeaf<'a>,
    lb: &'a ExtractedTextLeaf<'a>,
    pa: &'a PreShapedChartText,
    pb: &'a PreShapedChartText,
    color_p: Rgba,
    p_geom: f64,
}

fn draw_static_direct_leaf(
    target: &mut RenderTarget<'_>,
    fonts: &FontSet,
    glyph_cache: &mut GlyphOutlineCache,
    draw: StaticDirectLeafDraw<'_>,
) -> Result<(), F10Error> {
    let StaticDirectLeafDraw {
        la,
        lb,
        pa,
        pb,
        color_p,
        p_geom,
    } = draw;
    if color_p.a == 0 {
        return Ok(());
    }
    for (line_a, line_b) in pa.shaped.lines.iter().zip(pb.shaped.lines.iter()) {
        for (run_a, run_b) in line_a.glyph_runs.iter().zip(line_b.glyph_runs.iter()) {
            if run_a.glyphs.is_empty() || !run_a.font_size.is_positive() {
                continue;
            }
            let x_a = la.origin.ox + pa.start_x_offset + f64::from(run_a.x.get());
            let y_a = la.origin.oy + pa.local_baseline_y + f64::from(run_a.baseline_y.get())
                - pa.first_baseline;
            let x_b = lb.origin.ox + pb.start_x_offset + f64::from(run_b.x.get());
            let y_b = lb.origin.oy + pb.local_baseline_y + f64::from(run_b.baseline_y.get())
                - pb.first_baseline;
            let run_x = lerp_f64(x_a, x_b, p_geom) as f32;
            let run_y = lerp_f64(y_a, y_b, p_geom) as f32;
            if !run_x.is_finite() || !run_y.is_finite() {
                continue;
            }
            let _ =
                draw_shaped_glyph_run(target, fonts, glyph_cache, run_a, run_x, run_y, color_p)?;
        }
    }
    Ok(())
}

fn draw_single_style_live_leaf(
    target: &mut RenderTarget<'_>,
    fonts: &FontSet,
    glyph_cache: &mut GlyphOutlineCache,
    shaped: &ShapedChartLabel,
    left_x: f64,
    baseline_y_p: f64,
    color_p: Rgba,
) -> Result<(), F10Error> {
    if color_p.a == 0 {
        return Ok(());
    }
    for line in &shaped.shaped.lines {
        for run in &line.glyph_runs {
            if run.glyphs.is_empty() || !run.font_size.is_positive() {
                continue;
            }
            let run_x = (left_x + f64::from(run.x.get())) as f32;
            let run_y =
                (baseline_y_p + f64::from(run.baseline_y.get()) - shaped.first_baseline) as f32;
            if !run_x.is_finite() || !run_y.is_finite() {
                continue;
            }
            let _ = draw_shaped_glyph_run(target, fonts, glyph_cache, run, run_x, run_y, color_p)?;
        }
    }
    Ok(())
}

fn morph_label_block_pair(
    target: &mut RenderTarget<'_>,
    args: LabelPairArgs<'_>,
) -> Result<(), F10Error> {
    let LabelPairArgs {
        fonts,
        glyph_cache,
        tick_shaper,
        tick_texts,
        families_a,
        families_b,
        base_scale,
        block_a,
        block_b,
        pre_a,
        pre_b,
        p_geom,
        p_color,
        preplanned,
    } = args;

    let plan = match preplanned {
        Some(existing) => existing,
        None => plan_tick_label_block(
            block_a,
            block_b,
            &mut TickPlanEnv {
                fonts,
                tick_shaper,
                tick_texts,
                families_a,
                families_b,
                pre_a,
                pre_b,
                p_geom,
            },
        ),
    };

    match plan {
        LabelBlockPlan::AllStaticDirect => {
            let op_sub_p = lerp_f64(block_a.opacity, block_b.opacity, p_color);
            if !op_sub_p.is_finite() || op_sub_p <= 0.0 {
                return Ok(());
            }
            let (wa, wb) = if op_sub_p < 1.0 {
                (block_a.opacity / op_sub_p, block_b.opacity / op_sub_p)
            } else {
                (1.0, 1.0)
            };

            let mut bounds_acc = BboxAccum::new();
            for (la, lb) in block_a.leaves.iter().zip(block_b.leaves.iter()) {
                let (Some(pa), Some(pb)) = (
                    pre_a.get(la.text_slot).and_then(Option::as_ref),
                    pre_b.get(lb.text_slot).and_then(Option::as_ref),
                ) else {
                    continue;
                };
                let start_x = lerp_f64(
                    la.origin.ox + pa.start_x_offset,
                    lb.origin.ox + pb.start_x_offset,
                    p_geom,
                ) as f32;
                let base_y = lerp_f64(
                    la.origin.oy + pa.local_baseline_y,
                    lb.origin.oy + pb.local_baseline_y,
                    p_geom,
                ) as f32;
                let sz = la.text.size.get().max(1.0);
                let w = pa.shaped.width.get().max(0.0);
                bounds_acc.include_rect(
                    start_x - sz * 0.3,
                    base_y - sz * 1.25,
                    w + sz * 0.6,
                    sz * 1.75,
                );
            }
            let Some(interp_bounds) = bounds_acc.finish() else {
                return Ok(());
            };

            let draw_direct = |t: &mut RenderTarget<'_>,
                               gc: &mut GlyphOutlineCache|
             -> Result<(), F10Error> {
                for (la, lb) in block_a.leaves.iter().zip(block_b.leaves.iter()) {
                    let (Some(pa), Some(pb)) = (
                        pre_a.get(la.text_slot).and_then(Option::as_ref),
                        pre_b.get(lb.text_slot).and_then(Option::as_ref),
                    ) else {
                        continue;
                    };
                    let color_p =
                        lerp_premul_rgba_weighted(la.text.color, wa, lb.text.color, wb, p_color);
                    draw_static_direct_leaf(
                        t,
                        fonts,
                        gc,
                        StaticDirectLeafDraw {
                            la,
                            lb,
                            pa,
                            pb,
                            color_p,
                            p_geom,
                        },
                    )?;
                }
                Ok(())
            };

            return if op_sub_p < 1.0 {
                target.with_opacity_layer(op_sub_p.clamp(0.0, 1.0) as f32, interp_bounds, |lt| {
                    draw_direct(lt, glyph_cache)
                })
            } else {
                draw_direct(target, glyph_cache)
            };
        }
        LabelBlockPlan::LiveTick(planned) => {
            let op_sub_p = lerp_f64(block_a.opacity, block_b.opacity, p_color);
            if !op_sub_p.is_finite() || op_sub_p <= 0.0 {
                return Ok(());
            }
            let (wa, wb) = if op_sub_p < 1.0 {
                (block_a.opacity / op_sub_p, block_b.opacity / op_sub_p)
            } else {
                (1.0, 1.0)
            };

            for ((la, lb), leaf_plan) in block_a
                .leaves
                .iter()
                .zip(block_b.leaves.iter())
                .zip(planned.leaves)
            {
                let (Some(pa), Some(pb)) = (
                    pre_a.get(la.text_slot).and_then(Option::as_ref),
                    pre_b.get(lb.text_slot).and_then(Option::as_ref),
                ) else {
                    continue;
                };
                match leaf_plan {
                    PlannedTickLeaf::StaticDirect => {
                        let color_p = lerp_premul_rgba_weighted(
                            la.text.color,
                            wa,
                            lb.text.color,
                            wb,
                            p_color,
                        );
                        if op_sub_p < 1.0 {
                            let start_x = lerp_f64(
                                la.origin.ox + pa.start_x_offset,
                                lb.origin.ox + pb.start_x_offset,
                                p_geom,
                            ) as f32;
                            let base_y = lerp_f64(
                                la.origin.oy + pa.local_baseline_y,
                                lb.origin.oy + pb.local_baseline_y,
                                p_geom,
                            ) as f32;
                            let sz = la.text.size.get().max(1.0);
                            let w = pa.shaped.width.get().max(0.0);
                            let bbox = [
                                start_x - sz * 0.3,
                                base_y - sz * 1.25,
                                start_x + w + sz * 0.3,
                                base_y + sz * 0.5,
                            ];
                            target.with_opacity_layer(
                                op_sub_p.clamp(0.0, 1.0) as f32,
                                bbox,
                                |lt| {
                                    draw_static_direct_leaf(
                                        lt,
                                        fonts,
                                        glyph_cache,
                                        StaticDirectLeafDraw {
                                            la,
                                            lb,
                                            pa,
                                            pb,
                                            color_p,
                                            p_geom,
                                        },
                                    )
                                },
                            )?;
                        } else {
                            draw_static_direct_leaf(
                                target,
                                fonts,
                                glyph_cache,
                                StaticDirectLeafDraw {
                                    la,
                                    lb,
                                    pa,
                                    pb,
                                    color_p,
                                    p_geom,
                                },
                            )?;
                        }
                    }
                    PlannedTickLeaf::SingleStyleLive {
                        shaped,
                        left_x,
                        baseline_y_p,
                    } => {
                        let color_p = lerp_premul_rgba_weighted(
                            la.text.color,
                            wa,
                            lb.text.color,
                            wb,
                            p_color,
                        );
                        if op_sub_p < 1.0 {
                            let sz = la.text.size.get().max(1.0);
                            let w = shaped.shaped.width.get().max(0.0);
                            let lx = left_x as f32;
                            let by = baseline_y_p as f32;
                            let bbox = [
                                lx - sz * 0.3,
                                by - sz * 1.25,
                                lx + w + sz * 0.3,
                                by + sz * 0.5,
                            ];
                            target.with_opacity_layer(
                                op_sub_p.clamp(0.0, 1.0) as f32,
                                bbox,
                                |lt| {
                                    draw_single_style_live_leaf(
                                        lt,
                                        fonts,
                                        glyph_cache,
                                        &shaped,
                                        left_x,
                                        baseline_y_p,
                                        color_p,
                                    )
                                },
                            )?;
                        } else {
                            draw_single_style_live_leaf(
                                target,
                                fonts,
                                glyph_cache,
                                &shaped,
                                left_x,
                                baseline_y_p,
                                color_p,
                            )?;
                        }
                    }
                    PlannedTickLeaf::DualStyleLive {
                        shaped_a,
                        shaped_b,
                        left_a,
                        left_b,
                        scale_a,
                        scale_b,
                        sz_p,
                        baseline_y_p,
                    } => {
                        paint_dual_style_leaf(
                            target,
                            DualStyleLeafDraw {
                                fonts,
                                glyph_cache,
                                base_scale,
                                shaped_a: &shaped_a.shaped,
                                first_baseline_a: shaped_a.first_baseline,
                                left_a,
                                scale_a,
                                color_a: la.text.color,
                                opacity_a: block_a.opacity,
                                shaped_b: &shaped_b.shaped,
                                first_baseline_b: shaped_b.first_baseline,
                                left_b,
                                scale_b,
                                color_b: lb.text.color,
                                opacity_b: block_b.opacity,
                                sz_p,
                                baseline_y_p,
                                p_color,
                            },
                        )?;
                    }
                    PlannedTickLeaf::StaticDualStyle {
                        left_a,
                        left_b,
                        scale_a,
                        scale_b,
                        sz_p,
                        baseline_y_p,
                    } => {
                        paint_dual_style_leaf(
                            target,
                            DualStyleLeafDraw {
                                fonts,
                                glyph_cache,
                                base_scale,
                                shaped_a: &pa.shaped,
                                first_baseline_a: pa.first_baseline,
                                left_a,
                                scale_a,
                                color_a: la.text.color,
                                opacity_a: block_a.opacity,
                                shaped_b: &pb.shaped,
                                first_baseline_b: pb.first_baseline,
                                left_b,
                                scale_b,
                                color_b: lb.text.color,
                                opacity_b: block_b.opacity,
                                sz_p,
                                baseline_y_p,
                                p_color,
                            },
                        )?;
                    }
                }
            }
            return Ok(());
        }
        LabelBlockPlan::CrossFade => {}
    }

    // Centroid cross-fade glide reusing cached `PreShapedChartText` (zero `parley` re-shaping).
    let bounds_a = label_block_bounds(block_a, pre_a);
    let bounds_b = label_block_bounds(block_b, pre_b);
    let w_b = (p_color.clamp(0.0, 1.0) * 256.0).round() as u32;
    let w_a = 256_u32.saturating_sub(w_b);
    let blit_paint = PixmapPaint {
        opacity: 1.0,
        blend_mode: BlendMode::SourceOver,
        quality: FilterQuality::Nearest,
    };

    let render_shifted_block = |pm: &mut Pixmap,
                                mask_pool: &mut super::paint::MaskPool,
                                gc: &mut GlyphOutlineCache,
                                off_ts: Transform,
                                block: &LabelBlock<'_>,
                                pre_slice: &[Option<PreShapedChartText>],
                                dx: f64,
                                dy: f64|
     -> Result<(), F10Error> {
        let mut sub_t = RenderTarget::with_transform(pm, mask_pool, base_scale, off_ts, false);
        let mut res = Ok(());
        for leaf in &block.leaves {
            let shifted = ChartOrigin {
                node_id: leaf.origin.node_id,
                ox: leaf.origin.ox + dx,
                oy: leaf.origin.oy + dy,
            };
            let pre = pre_slice.get(leaf.text_slot).and_then(Option::as_ref);
            if let Err(err) = paint_chart_text(&mut sub_t, fonts, gc, shifted, leaf.text, pre) {
                res = Err(err);
                break;
            }
        }
        sub_t.finish();
        res?;
        if block.opacity < 1.0 {
            scale_pixmap_premultiplied(pm, block.opacity as f32);
        }
        Ok(())
    };

    match (bounds_a, bounds_b) {
        (None, None) => Ok(()),
        (Some((_, paint_a)), None) => {
            let Some(px_bounds) = transform_bbox_corners(target.page_transform(), paint_a) else {
                return Ok(());
            };
            let Some((lx0, ly0, lw, lh)) = allocate_tight_actor_rect(target, px_bounds)? else {
                return Ok(());
            };
            let off_ts = Transform::from_translate(-(lx0 as f32), -(ly0 as f32))
                .pre_concat(target.page_transform());
            let mut pm_a = Pixmap::new(lw, lh).ok_or_else(|| F10Error::RasterEmitFailed {
                reason: format!("failed to allocate chart label fade A ({lw}x{lh})"),
            })?;
            render_shifted_block(
                &mut pm_a,
                target.mask_pool,
                glyph_cache,
                off_ts,
                block_a,
                pre_a,
                0.0,
                0.0,
            )?;
            scale_pixmap_by_weight_u32(&mut pm_a, w_a);
            target.pixmap.draw_pixmap(
                lx0,
                ly0,
                pm_a.as_ref(),
                &blit_paint,
                Transform::identity(),
                target.clips.active(),
            );
            Ok(())
        }
        (None, Some((_, paint_b))) => {
            let Some(px_bounds) = transform_bbox_corners(target.page_transform(), paint_b) else {
                return Ok(());
            };
            let Some((lx0, ly0, lw, lh)) = allocate_tight_actor_rect(target, px_bounds)? else {
                return Ok(());
            };
            let off_ts = Transform::from_translate(-(lx0 as f32), -(ly0 as f32))
                .pre_concat(target.page_transform());
            let mut pm_b = Pixmap::new(lw, lh).ok_or_else(|| F10Error::RasterEmitFailed {
                reason: format!("failed to allocate chart label fade B ({lw}x{lh})"),
            })?;
            render_shifted_block(
                &mut pm_b,
                target.mask_pool,
                glyph_cache,
                off_ts,
                block_b,
                pre_b,
                0.0,
                0.0,
            )?;
            scale_pixmap_by_weight_u32(&mut pm_b, w_b);
            target.pixmap.draw_pixmap(
                lx0,
                ly0,
                pm_b.as_ref(),
                &blit_paint,
                Transform::identity(),
                target.clips.active(),
            );
            Ok(())
        }
        (Some((tight_a, paint_a)), Some((tight_b, paint_b))) => {
            let cx_a = 0.5 * (f64::from(tight_a[0]) + f64::from(tight_a[2]));
            let cy_a = 0.5 * (f64::from(tight_a[1]) + f64::from(tight_a[3]));
            let cx_b = 0.5 * (f64::from(tight_b[0]) + f64::from(tight_b[2]));
            let cy_b = 0.5 * (f64::from(tight_b[1]) + f64::from(tight_b[3]));
            let cx_p = lerp_f64(cx_a, cx_b, p_geom);
            let cy_p = lerp_f64(cy_a, cy_b, p_geom);
            let dx_a = cx_p - cx_a;
            let dy_a = cy_p - cy_a;
            let dx_b = cx_p - cx_b;
            let dy_b = cy_p - cy_b;

            let page_bbox = union_bbox(
                shift_bbox(paint_a, dx_a, dy_a),
                shift_bbox(paint_b, dx_b, dy_b),
            );
            let Some(px_bounds) = transform_bbox_corners(target.page_transform(), page_bbox) else {
                return Ok(());
            };
            let Some((lx0, ly0, lw, lh)) = allocate_tight_actor_rect(target, px_bounds)? else {
                return Ok(());
            };
            let off_ts = Transform::from_translate(-(lx0 as f32), -(ly0 as f32))
                .pre_concat(target.page_transform());

            let mut pm_a = Pixmap::new(lw, lh).ok_or_else(|| F10Error::RasterEmitFailed {
                reason: format!("failed to allocate chart label crossfade A ({lw}x{lh})"),
            })?;
            let mut pm_b = Pixmap::new(lw, lh).ok_or_else(|| F10Error::RasterEmitFailed {
                reason: format!("failed to allocate chart label crossfade B ({lw}x{lh})"),
            })?;

            render_shifted_block(
                &mut pm_a,
                target.mask_pool,
                glyph_cache,
                off_ts,
                block_a,
                pre_a,
                dx_a,
                dy_a,
            )?;
            render_shifted_block(
                &mut pm_b,
                target.mask_pool,
                glyph_cache,
                off_ts,
                block_b,
                pre_b,
                dx_b,
                dy_b,
            )?;

            blend_pixmaps_premultiplied_in_place(&mut pm_a, &pm_b, p_color as f32);
            target.pixmap.draw_pixmap(
                lx0,
                ly0,
                pm_a.as_ref(),
                &blit_paint,
                Transform::identity(),
                target.clips.active(),
            );
            Ok(())
        }
    }
}

// ============================================================================
// Unmatched entering / exiting choreography (`revealChart`-aligned anchors)
// ============================================================================

fn anchor_enter_exit_transform(anchor: Option<PageAnchor>, u: f64) -> Option<Transform> {
    let ts = match anchor? {
        PageAnchor::BaselineY(y_base) => {
            Transform::from_row(1.0, 0.0, 0.0, u as f32, 0.0, (y_base * (1.0 - u)) as f32)
        }
        PageAnchor::BaselineX(x_base) => {
            Transform::from_row(u as f32, 0.0, 0.0, 1.0, (x_base * (1.0 - u)) as f32, 0.0)
        }
        PageAnchor::Center((cx, cy)) => {
            let s = 0.85 + 0.15 * u;
            Transform::from_row(
                s as f32,
                0.0,
                0.0,
                s as f32,
                (cx * (1.0 - s)) as f32,
                (cy * (1.0 - s)) as f32,
            )
        }
    };
    ts.is_finite().then_some(ts)
}

fn paint_geom_with_anchor(
    target: &mut RenderTarget<'_>,
    g: &ExtractedGeomPrim<'_>,
    u_geom: f64,
    apply_anchor: bool,
) -> Result<(), F10Error> {
    let anchor = apply_anchor.then_some(g.anchor).flatten();
    if let Some(ts) = anchor_enter_exit_transform(anchor, u_geom) {
        target.with_page_transform(ts, true, |at| paint_geom_with_origin(at, g.prim, g.origin))
    } else {
        paint_geom_with_origin(target, g.prim, g.origin)
    }
}

fn paint_label_block_with_anchor(
    target: &mut RenderTarget<'_>,
    fonts: &FontSet,
    glyph_cache: &mut GlyphOutlineCache,
    block: &LabelBlock<'_>,
    pre_shaped: &[Option<PreShapedChartText>],
    u_geom: f64,
    apply_anchor: bool,
) -> Result<(), F10Error> {
    let draw = |t: &mut RenderTarget<'_>, gc: &mut GlyphOutlineCache| -> Result<(), F10Error> {
        for leaf in &block.leaves {
            let pre = pre_shaped.get(leaf.text_slot).and_then(Option::as_ref);
            paint_chart_text(t, fonts, gc, leaf.origin, leaf.text, pre)?;
        }
        Ok(())
    };
    let anchor = apply_anchor.then_some(block.anchor).flatten();
    if let Some(ts) = anchor_enter_exit_transform(anchor, u_geom) {
        target.with_page_transform(ts, true, |at| draw(at, glyph_cache))
    } else {
        draw(target, glyph_cache)
    }
}

fn paint_unmatched_group(
    target: &mut RenderTarget<'_>,
    fonts: &FontSet,
    glyph_cache: &mut GlyphOutlineCache,
    group: &ChartGroup<'_>,
    pre_shaped: &[Option<PreShapedChartText>],
    factors: UnmatchedFadeFactors,
) -> Result<(), F10Error> {
    let eff_op = group.opacity * factors.u_alpha;
    if !factors.u_geom.is_finite() || factors.u_geom <= 0.0 || !eff_op.is_finite() || eff_op <= 0.0
    {
        return Ok(());
    }
    let Some(group_bbox) = group_page_bbox(group, pre_shaped, factors.apply_anchor) else {
        return Ok(());
    };

    with_optional_clip_rect(target, group.clip_rect, |ct| {
        let draw_items =
            |lt: &mut RenderTarget<'_>, gc: &mut GlyphOutlineCache| -> Result<(), F10Error> {
                for g in &group.geoms {
                    paint_geom_with_anchor(lt, g, factors.u_geom, factors.apply_anchor)?;
                }
                for lb in &group.label_blocks {
                    paint_label_block_with_anchor(
                        lt,
                        fonts,
                        gc,
                        lb,
                        pre_shaped,
                        factors.u_geom,
                        factors.apply_anchor,
                    )?;
                }
                Ok(())
            };

        if eff_op < 1.0 {
            ct.with_opacity_layer(eff_op.clamp(0.0, 1.0) as f32, group_bbox, |lt| {
                draw_items(lt, glyph_cache)
            })
        } else {
            draw_items(ct, glyph_cache)
        }
    })
}

fn paint_excess_geom(
    target: &mut RenderTarget<'_>,
    g: &ExtractedGeomPrim<'_>,
    item_op: f64,
    factors: UnmatchedFadeFactors,
) -> Result<(), F10Error> {
    let eff_op = item_op * factors.u_alpha;
    if !factors.u_geom.is_finite() || factors.u_geom <= 0.0 || !eff_op.is_finite() || eff_op <= 0.0
    {
        return Ok(());
    }
    let Some(base_bbox) = geom_prim_page_bbox(g) else {
        return Ok(());
    };
    let mut acc = BboxAccum::new();
    acc.include_bbox(base_bbox);
    if factors.apply_anchor {
        include_anchor_with_bbox(&mut acc, base_bbox, g.anchor);
    }
    let Some(layer_bbox) = acc.finish() else {
        return Ok(());
    };
    if eff_op < 1.0 {
        target.with_opacity_layer(eff_op.clamp(0.0, 1.0) as f32, layer_bbox, |lt| {
            paint_geom_with_anchor(lt, g, factors.u_geom, factors.apply_anchor)
        })
    } else {
        paint_geom_with_anchor(target, g, factors.u_geom, factors.apply_anchor)
    }
}

fn paint_excess_label_block(
    target: &mut RenderTarget<'_>,
    fonts: &FontSet,
    glyph_cache: &mut GlyphOutlineCache,
    block: &LabelBlock<'_>,
    pre_shaped: &[Option<PreShapedChartText>],
    factors: UnmatchedFadeFactors,
) -> Result<(), F10Error> {
    let eff_op = block.opacity * factors.u_alpha;
    if !factors.u_geom.is_finite() || factors.u_geom <= 0.0 || !eff_op.is_finite() || eff_op <= 0.0
    {
        return Ok(());
    }
    let Some((_, paint_bbox)) = label_block_bounds(block, pre_shaped) else {
        return Ok(());
    };
    let mut acc = BboxAccum::new();
    acc.include_bbox(paint_bbox);
    if factors.apply_anchor {
        include_anchor_with_bbox(&mut acc, paint_bbox, block.anchor);
    }
    let Some(layer_bbox) = acc.finish() else {
        return Ok(());
    };
    if eff_op < 1.0 {
        target.with_opacity_layer(eff_op.clamp(0.0, 1.0) as f32, layer_bbox, |lt| {
            paint_label_block_with_anchor(
                lt,
                fonts,
                glyph_cache,
                block,
                pre_shaped,
                factors.u_geom,
                factors.apply_anchor,
            )
        })
    } else {
        paint_label_block_with_anchor(
            target,
            fonts,
            glyph_cache,
            block,
            pre_shaped,
            factors.u_geom,
            factors.apply_anchor,
        )
    }
}

// ============================================================================
// Matched group pairing (with footballField Range Marker kind partitioning)
// ============================================================================

struct MatchedGroupCtx<'a> {
    fonts: &'a FontSet,
    glyph_cache: &'a mut GlyphOutlineCache,
    tick_shaper: &'a mut Option<OwnedTextShaper>,
    tick_texts: &'a mut TickTextCache,
    families_a: &'a [String],
    families_b: &'a [String],
    base_scale: f32,
    pre_a: &'a [Option<PreShapedChartText>],
    pre_b: &'a [Option<PreShapedChartText>],
    p_geom: f64,
    p_color: f64,
    backdrop_horiz_override: Option<(f64, f64)>,
    preplanned_label: Option<LabelBlockPlan>,
}

#[derive(Clone, Copy)]
struct PairedGeomBlend {
    base_scale: f32,
    op_a: f64,
    op_b: f64,
    mode_a: UnmatchedGroupMode,
    mode_b: UnmatchedGroupMode,
    p_geom: f64,
    p_color: f64,
}

fn paint_paired_geom_slices(
    target: &mut RenderTarget<'_>,
    geoms_a: &[ExtractedGeomPrim<'_>],
    geoms_b: &[ExtractedGeomPrim<'_>],
    blend: PairedGeomBlend,
) -> Result<(), F10Error> {
    let paired = geoms_a.len().min(geoms_b.len());
    for (&ga, &gb) in geoms_a.iter().zip(geoms_b.iter()) {
        morph_primitive_pair(
            target,
            PrimPairArgs {
                base_scale: blend.base_scale,
                ga,
                op_a: blend.op_a,
                gb,
                op_b: blend.op_b,
                p_geom: blend.p_geom,
                p_color: blend.p_color,
            },
        )?;
    }
    let exit_factors = resolve_unmatched_fade(blend.mode_a, false, blend.p_geom, blend.p_color);
    for ga in geoms_a.iter().skip(paired) {
        paint_excess_geom(target, ga, blend.op_a, exit_factors)?;
    }
    let enter_factors = resolve_unmatched_fade(blend.mode_b, true, blend.p_geom, blend.p_color);
    for gb in geoms_b.iter().skip(paired) {
        paint_excess_geom(target, gb, blend.op_b, enter_factors)?;
    }
    Ok(())
}

fn partition_range_markers<'a>(
    geoms: &[ExtractedGeomPrim<'a>],
) -> (
    Vec<ExtractedGeomPrim<'a>>,
    Vec<ExtractedGeomPrim<'a>>,
    Vec<ExtractedGeomPrim<'a>>,
) {
    let mut diamonds = Vec::new();
    let mut dots = Vec::new();
    let mut other = Vec::new();
    for &g in geoms {
        match g.prim {
            ChartPrimitive::Polygon { .. } => diamonds.push(g),
            ChartPrimitive::Circle { .. } => dots.push(g),
            ChartPrimitive::Rect { .. }
            | ChartPrimitive::Line { .. }
            | ChartPrimitive::Path { .. }
            | ChartPrimitive::ClipRect { .. }
            | ChartPrimitive::Text(_)
            | ChartPrimitive::Tagged { .. } => other.push(g),
        }
    }
    (diamonds, dots, other)
}

fn paint_matched_group(
    target: &mut RenderTarget<'_>,
    ctx: &mut MatchedGroupCtx<'_>,
    group_a: &ChartGroup<'_>,
    group_b: &ChartGroup<'_>,
) -> Result<(), F10Error> {
    if !group_a.geoms.is_empty() || !group_b.geoms.is_empty() {
        let is_range_marker = matches!(group_a.target, ChartTarget::Range { .. })
            && matches!(group_b.target, ChartTarget::Range { .. })
            && group_b.norm_part == NormalizedChartPart::Marker;

        let blend = PairedGeomBlend {
            base_scale: ctx.base_scale,
            op_a: group_a.opacity,
            op_b: group_b.opacity,
            mode_a: group_a.unmatched_mode,
            mode_b: group_b.unmatched_mode,
            p_geom: ctx.p_geom,
            p_color: ctx.p_color,
        };
        if is_range_marker {
            let (diamonds_a, dots_a, other_a) = partition_range_markers(&group_a.geoms);
            let (diamonds_b, dots_b, other_b) = partition_range_markers(&group_b.geoms);
            paint_paired_geom_slices(target, &diamonds_a, &diamonds_b, blend)?;
            paint_paired_geom_slices(target, &dots_a, &dots_b, blend)?;
            paint_paired_geom_slices(target, &other_a, &other_b, blend)?;
        } else if let Some(horiz_override) = ctx.backdrop_horiz_override
            && let ([ga], [gb]) = (group_a.geoms.as_slice(), group_b.geoms.as_slice())
        {
            morph_rect_pair_with_horiz_override(
                target,
                &PrimPairArgs {
                    base_scale: blend.base_scale,
                    ga: *ga,
                    op_a: blend.op_a,
                    gb: *gb,
                    op_b: blend.op_b,
                    p_geom: blend.p_geom,
                    p_color: blend.p_color,
                },
                Some(horiz_override),
            )?;
        } else {
            paint_paired_geom_slices(target, &group_a.geoms, &group_b.geoms, blend)?;
        }
    }

    if !group_a.label_blocks.is_empty() || !group_b.label_blocks.is_empty() {
        let paired = group_a.label_blocks.len().min(group_b.label_blocks.len());
        let mut preplanned_first = ctx.preplanned_label.take();
        for (ba, bb) in group_a.label_blocks.iter().zip(group_b.label_blocks.iter()) {
            morph_label_block_pair(
                target,
                LabelPairArgs {
                    fonts: ctx.fonts,
                    glyph_cache: ctx.glyph_cache,
                    tick_shaper: ctx.tick_shaper,
                    tick_texts: ctx.tick_texts,
                    families_a: ctx.families_a,
                    families_b: ctx.families_b,
                    base_scale: ctx.base_scale,
                    block_a: ba,
                    block_b: bb,
                    pre_a: ctx.pre_a,
                    pre_b: ctx.pre_b,
                    p_geom: ctx.p_geom,
                    p_color: ctx.p_color,
                    preplanned: preplanned_first.take(),
                },
            )?;
        }
        let exit_factors =
            resolve_unmatched_fade(group_a.unmatched_mode, false, ctx.p_geom, ctx.p_color);
        for ba in group_a.label_blocks.iter().skip(paired) {
            paint_excess_label_block(
                target,
                ctx.fonts,
                ctx.glyph_cache,
                ba,
                ctx.pre_a,
                exit_factors,
            )?;
        }
        let enter_factors =
            resolve_unmatched_fade(group_b.unmatched_mode, true, ctx.p_geom, ctx.p_color);
        for bb in group_b.label_blocks.iter().skip(paired) {
            paint_excess_label_block(
                target,
                ctx.fonts,
                ctx.glyph_cache,
                bb,
                ctx.pre_b,
                enter_factors,
            )?;
        }
    }

    Ok(())
}

// ============================================================================
// Top-level semantic chart morph renderer
// ============================================================================

#[derive(Debug, Clone, Copy)]
enum RenderItemKind {
    Exiting { idx_a: usize },
    Matched { idx_a: usize, idx_b: usize },
    Entering { idx_b: usize },
    SplitMerge { split_idx: usize },
    SplitTreemapCard { card_idx: usize },
}

#[derive(Debug, Clone, Copy)]
struct RenderItem {
    z_tier: ZOrderTier,
    phase: u8,
    paint_order: usize,
    kind: RenderItemKind,
}

/// Renders a matched `BoundNode::Chart` actor pair directly in `page_pt` space with semantic
/// element matching, rock-solid Chrome cross-fade, exact Tier 1 morphers, and atomic outer opacity.
pub(super) fn render_chart_actor(
    dst_target: &mut RenderTarget<'_>,
    args: ChartMorphArgs<'_>,
) -> Result<(), F10Error> {
    if args.scene_a.primitives.is_empty() && args.scene_b.primitives.is_empty() {
        return Ok(());
    }
    if !args.origin_a.0.is_finite()
        || !args.origin_a.1.is_finite()
        || !args.origin_b.0.is_finite()
        || !args.origin_b.1.is_finite()
    {
        return Err(F10Error::RasterEmitFailed {
            reason: format!(
                "non-finite chart morph origins ({:?}, {:?})",
                args.origin_a, args.origin_b
            ),
        });
    }

    let p = f64::from(args.progress);
    let eff_op_a = f64::from(args.eff_op_a);
    let eff_op_b = f64::from(args.eff_op_b);
    let op_p_f64 = lerp_f64(eff_op_a, eff_op_b, p);
    if !op_p_f64.is_finite() || op_p_f64 <= 0.0 {
        return Ok(());
    }
    let op_p = op_p_f64.clamp(0.0, 1.0) as f32;
    let t_eff = if eff_op_a == eff_op_b {
        p
    } else {
        ((p * eff_op_b) / op_p_f64).clamp(0.0, 1.0)
    };

    // Pre-shape and cache both endpoints upfront BEFORE borrowing immutable slices so
    // `from_node == to_node` borrows cleanly without aliasing conflicts.
    ensure_chart_preshaped(args.chart_texts, args.from_node, args.scene_a, args.fonts);
    ensure_chart_preshaped(args.chart_texts, args.to_node, args.scene_b, args.fonts);
    let pre_a = args
        .chart_texts
        .get(&args.from_node)
        .map(Vec::as_slice)
        .unwrap_or(&[]);
    let pre_b = args
        .chart_texts
        .get(&args.to_node)
        .map(Vec::as_slice)
        .unwrap_or(&[]);

    let same_node = args.from_node == args.to_node;
    let same_node_and_origin = same_node
        && args.origin_a.0.to_bits() == args.origin_b.0.to_bits()
        && args.origin_a.1.to_bits() == args.origin_b.1.to_bits();

    let (ambiguous_a, ambiguous_b) = if same_node {
        (IndexSet::new(), IndexSet::new())
    } else {
        (
            collect_ambiguous_keys(&args.chart_a.spec),
            collect_ambiguous_keys(&args.chart_b.spec),
        )
    };

    let ext_a = extract_chart_scene(
        args.from_node,
        &args.chart_a.spec,
        args.scene_a,
        args.origin_a,
        args.ov_a,
        same_node,
        &ambiguous_a,
    );
    let ext_b = extract_chart_scene(
        args.to_node,
        &args.chart_b.spec,
        args.scene_b,
        args.origin_b,
        args.ov_b,
        same_node,
        &ambiguous_b,
    );

    let mut matched_a: IndexSet<usize> = IndexSet::new();
    let mut matched_b: IndexSet<usize> = IndexSet::new();
    let mut render_items: Vec<RenderItem> =
        Vec::with_capacity(ext_a.groups.len() + ext_b.groups.len());

    // Pass 1: exact 1:1 semantic key matching.
    for (idx_a, grp_a) in ext_a.groups.iter().enumerate() {
        if let Some(mk) = &grp_a.match_key
            && let Some(&idx_b) = ext_b.matchable_index.get(mk)
            && let Some(grp_b) = ext_b.groups.get(idx_b)
        {
            matched_a.insert(idx_a);
            matched_b.insert(idx_b);
            render_items.push(RenderItem {
                z_tier: grp_b.z_tier,
                phase: 1,
                paint_order: grp_b.paint_order,
                kind: RenderItemKind::Matched { idx_a, idx_b },
            });
        }
    }

    // Pass 2: rectangular 1-to-N split & N-to-1 merge (skipped on same_node).
    let split_plan = if same_node {
        SplitMergePlan::empty()
    } else {
        plan_chart_split_merge(
            &args.chart_a.spec,
            &args.chart_b.spec,
            &ext_a,
            &ext_b,
            &matched_a,
            &matched_b,
        )
    };

    for (split_idx, split_grp) in split_plan.groups.iter().enumerate() {
        let parent_paint_order = match split_grp.direction {
            SplitDirection::Split => ext_a
                .groups
                .get(split_grp.parent_group_idx)
                .map_or(split_idx, |g| g.paint_order),
            SplitDirection::Merge => ext_b
                .groups
                .get(split_grp.parent_group_idx)
                .map_or(split_idx, |g| g.paint_order),
        };
        render_items.push(RenderItem {
            z_tier: ZOrderTier::DataPrimaryBody,
            phase: 1,
            paint_order: parent_paint_order,
            kind: RenderItemKind::SplitMerge { split_idx },
        });
    }

    for (card_idx, card) in split_plan.treemap_cards.iter().enumerate() {
        let card_paint_order = match card.direction {
            SplitDirection::Split => ext_b
                .groups
                .get(card.card_group_idx)
                .map_or(card_idx, |g| g.paint_order),
            SplitDirection::Merge => ext_a
                .groups
                .get(card.card_group_idx)
                .map_or(card_idx, |g| g.paint_order),
        };
        render_items.push(RenderItem {
            z_tier: ZOrderTier::DataBackdropBody,
            phase: 1,
            paint_order: card_paint_order,
            kind: RenderItemKind::SplitTreemapCard { card_idx },
        });
    }

    let split_dir = split_plan.direction();
    for &(idx_a, idx_b) in &split_plan.matched_companion_labels {
        if let (Some(grp_a), Some(grp_b)) = (ext_a.groups.get(idx_a), ext_b.groups.get(idx_b)) {
            let paint_order = match split_dir {
                Some(SplitDirection::Split) => grp_a.paint_order,
                Some(SplitDirection::Merge) | None => grp_b.paint_order,
            };
            render_items.push(RenderItem {
                z_tier: ZOrderTier::DataLabel,
                phase: 1,
                paint_order,
                kind: RenderItemKind::Matched { idx_a, idx_b },
            });
        }
    }

    for &(idx_a, idx_b) in &split_plan.matched_companion_backdrops {
        if let (Some(grp_a), Some(grp_b)) = (ext_a.groups.get(idx_a), ext_b.groups.get(idx_b)) {
            let paint_order = match split_dir {
                Some(SplitDirection::Split) => grp_a.paint_order,
                Some(SplitDirection::Merge) | None => grp_b.paint_order,
            };
            render_items.push(RenderItem {
                z_tier: ZOrderTier::DataBackdrop,
                phase: 1,
                paint_order,
                kind: RenderItemKind::Matched { idx_a, idx_b },
            });
        }
    }

    for (idx_a, grp_a) in ext_a.groups.iter().enumerate() {
        if !matched_a.contains(&idx_a) && !split_plan.claimed_a.contains(&idx_a) {
            render_items.push(RenderItem {
                z_tier: grp_a.z_tier,
                phase: 0,
                paint_order: grp_a.paint_order,
                kind: RenderItemKind::Exiting { idx_a },
            });
        }
    }

    for (idx_b, grp_b) in ext_b.groups.iter().enumerate() {
        if !matched_b.contains(&idx_b) && !split_plan.claimed_b.contains(&idx_b) {
            render_items.push(RenderItem {
                z_tier: grp_b.z_tier,
                phase: 1,
                paint_order: grp_b.paint_order,
                kind: RenderItemKind::Entering { idx_b },
            });
        }
    }

    render_items.sort_by_key(|item| (item.z_tier, item.phase, item.paint_order));

    let mut matched_segments: Vec<MatchedSegmentRectPair> = Vec::new();
    for item in &render_items {
        let (idx_a, idx_b) = match item.kind {
            RenderItemKind::Matched { idx_a, idx_b } => (idx_a, idx_b),
            RenderItemKind::Exiting { .. }
            | RenderItemKind::Entering { .. }
            | RenderItemKind::SplitMerge { .. }
            | RenderItemKind::SplitTreemapCard { .. } => continue,
        };
        let (Some(grp_a), Some(grp_b)) = (ext_a.groups.get(idx_a), ext_b.groups.get(idx_b)) else {
            continue;
        };
        if grp_a.norm_part != NormalizedChartPart::PrimaryBody
            || grp_b.norm_part != NormalizedChartPart::PrimaryBody
        {
            continue;
        }
        let cat_a = match grp_a.target {
            ChartTarget::StackedSegment { category_index, .. } => Some(category_index),
            ChartTarget::Bar { .. }
            | ChartTarget::GroupedBar { .. }
            | ChartTarget::StackCategory { .. }
            | ChartTarget::BridgeStep { .. }
            | ChartTarget::Series { .. }
            | ChartTarget::Range { .. }
            | ChartTarget::XyPoint { .. }
            | ChartTarget::Slice { .. }
            | ChartTarget::DonutCenter {}
            | ChartTarget::Tile { .. }
            | ChartTarget::TreemapGroup { .. }
            | ChartTarget::SankeyStage { .. }
            | ChartTarget::SankeyNode { .. }
            | ChartTarget::SankeyLink { .. }
            | ChartTarget::Mark { .. } => None,
        };
        let cat_b = match grp_b.target {
            ChartTarget::StackedSegment { category_index, .. } => Some(category_index),
            ChartTarget::Bar { .. }
            | ChartTarget::GroupedBar { .. }
            | ChartTarget::StackCategory { .. }
            | ChartTarget::BridgeStep { .. }
            | ChartTarget::Series { .. }
            | ChartTarget::Range { .. }
            | ChartTarget::XyPoint { .. }
            | ChartTarget::Slice { .. }
            | ChartTarget::DonutCenter {}
            | ChartTarget::Tile { .. }
            | ChartTarget::TreemapGroup { .. }
            | ChartTarget::SankeyStage { .. }
            | ChartTarget::SankeyNode { .. }
            | ChartTarget::SankeyLink { .. }
            | ChartTarget::Mark { .. } => None,
        };
        if cat_a.is_none() && cat_b.is_none() {
            continue;
        }
        if let (Some(edges_a), Some(edges_b)) = (
            single_group_rect_edges(grp_a),
            single_group_rect_edges(grp_b),
        ) {
            matched_segments.push(MatchedSegmentRectPair {
                cat_a,
                cat_b,
                paint_order_a: grp_a.paint_order,
                paint_order_b: grp_b.paint_order,
                edges_a,
                edges_b,
            });
        }
    }

    // Register Pass 2 split/merge StackedSegment slices into `matched_segments` for moving-seam
    // StackCategory separator tracking (`0.86..1.0` Split / `0.0..0.14` Merge).
    for split_grp in &split_plan.groups {
        let (ext_one, ext_many) = match split_grp.direction {
            SplitDirection::Split => (&ext_a, &ext_b),
            SplitDirection::Merge => (&ext_b, &ext_a),
        };
        let Some(parent_grp) = ext_one.groups.get(split_grp.parent_group_idx) else {
            continue;
        };
        let mut push_segment_pair = |child_group_idx: usize,
                                     start_edges: [f64; 4],
                                     target_edges: [f64; 4],
                                     require_rect_child: bool| {
            let Some(child_grp) = ext_many.groups.get(child_group_idx) else {
                return;
            };
            let category_index = match child_grp.target {
                ChartTarget::StackedSegment { category_index, .. } => category_index,
                ChartTarget::Bar { .. }
                | ChartTarget::GroupedBar { .. }
                | ChartTarget::StackCategory { .. }
                | ChartTarget::BridgeStep { .. }
                | ChartTarget::Series { .. }
                | ChartTarget::Range { .. }
                | ChartTarget::XyPoint { .. }
                | ChartTarget::Slice { .. }
                | ChartTarget::DonutCenter {}
                | ChartTarget::Tile { .. }
                | ChartTarget::TreemapGroup { .. }
                | ChartTarget::SankeyStage { .. }
                | ChartTarget::SankeyNode { .. }
                | ChartTarget::SankeyLink { .. }
                | ChartTarget::Mark { .. } => return,
            };
            if require_rect_child && single_rect_prim(child_grp).is_none() {
                return;
            }
            match split_grp.direction {
                SplitDirection::Split => matched_segments.push(MatchedSegmentRectPair {
                    cat_a: None,
                    cat_b: Some(category_index),
                    paint_order_a: parent_grp.paint_order,
                    paint_order_b: child_grp.paint_order,
                    edges_a: start_edges,
                    edges_b: target_edges,
                }),
                SplitDirection::Merge => matched_segments.push(MatchedSegmentRectPair {
                    cat_a: Some(category_index),
                    cat_b: None,
                    paint_order_a: child_grp.paint_order,
                    paint_order_b: parent_grp.paint_order,
                    edges_a: target_edges,
                    edges_b: start_edges,
                }),
            }
        };

        match &split_grp.geometry {
            SplitGeometryPlan::Rect { slices, .. } => {
                for slice in slices {
                    push_segment_pair(
                        slice.child_group_idx,
                        [
                            slice.start_rect.x0,
                            slice.start_rect.y0,
                            slice.start_rect.x1,
                            slice.start_rect.y1,
                        ],
                        [
                            slice.target_rect.x0,
                            slice.target_rect.y0,
                            slice.target_rect.x1,
                            slice.target_rect.y1,
                        ],
                        false,
                    );
                }
            }
            SplitGeometryPlan::Contour { slices, .. } => {
                for slice in slices {
                    push_segment_pair(
                        slice.child_group_idx,
                        [
                            slice.start_bbox.x0,
                            slice.start_bbox.y0,
                            slice.start_bbox.x1,
                            slice.start_bbox.y1,
                        ],
                        [
                            slice.target_bbox.x0,
                            slice.target_bbox.y0,
                            slice.target_bbox.x1,
                            slice.target_bbox.y1,
                        ],
                        true,
                    );
                }
            }
            SplitGeometryPlan::SingleContourFallback {
                parent_bbox,
                child_group_idx,
                target_bbox,
            } => {
                push_segment_pair(
                    *child_group_idx,
                    [
                        parent_bbox.x0,
                        parent_bbox.y0,
                        parent_bbox.x1,
                        parent_bbox.y1,
                    ],
                    [
                        target_bbox.x0,
                        target_bbox.y0,
                        target_bbox.x1,
                        target_bbox.y1,
                    ],
                    true,
                );
            }
        }
    }

    // Pre-plan 1:1 matched `(Backdrop, Label)` pairs sharing a `SemanticChartKey` before the tier
    // loop so `DataBackdrop`/`InlineMarkBackdrop` expand horizontally around live ticked labels
    // and reuse the `PlannedTickLabelBlock` during label rendering with zero duplicate work.
    let mut matched_label_by_key: IndexMap<&SemanticChartKey, (usize, usize)> = IndexMap::new();
    for item in &render_items {
        let (idx_a, idx_b) = match item.kind {
            RenderItemKind::Matched { idx_a, idx_b } => (idx_a, idx_b),
            RenderItemKind::Exiting { .. }
            | RenderItemKind::Entering { .. }
            | RenderItemKind::SplitMerge { .. }
            | RenderItemKind::SplitTreemapCard { .. } => continue,
        };
        let (Some(grp_a), Some(grp_b)) = (ext_a.groups.get(idx_a), ext_b.groups.get(idx_b)) else {
            continue;
        };
        if grp_a.norm_part == NormalizedChartPart::Label
            && grp_b.norm_part == NormalizedChartPart::Label
            && let Some((sem_key, _)) = &grp_b.match_key
        {
            matched_label_by_key.insert(sem_key, (idx_a, idx_b));
        }
    }

    let min_pad_x_a = label_backdrop_pad_x_pt(is_compact_mode(args.scene_a.compact_mode)) - 0.05;
    let min_pad_x_b = label_backdrop_pad_x_pt(is_compact_mode(args.scene_b.compact_mode)) - 0.05;
    let mut expanded_backdrops: IndexMap<(usize, usize), (f64, f64)> = IndexMap::new();
    let mut preplanned_labels: IndexMap<(usize, usize), LabelBlockPlan> = IndexMap::new();

    for item in &render_items {
        let (bd_idx_a, bd_idx_b) = match item.kind {
            RenderItemKind::Matched {
                idx_a: bd_idx_a,
                idx_b: bd_idx_b,
            } => (bd_idx_a, bd_idx_b),
            RenderItemKind::Exiting { .. }
            | RenderItemKind::Entering { .. }
            | RenderItemKind::SplitMerge { .. }
            | RenderItemKind::SplitTreemapCard { .. } => continue,
        };
        let (Some(bd_a), Some(bd_b)) = (ext_a.groups.get(bd_idx_a), ext_b.groups.get(bd_idx_b))
        else {
            continue;
        };
        if bd_a.norm_part != NormalizedChartPart::Backdrop
            || bd_b.norm_part != NormalizedChartPart::Backdrop
        {
            continue;
        }
        let (Some(edges_bd_a), Some(edges_bd_b)) =
            (single_group_rect_edges(bd_a), single_group_rect_edges(bd_b))
        else {
            continue;
        };
        let Some((sem_key, _)) = &bd_b.match_key else {
            continue;
        };
        let Some(&(lbl_idx_a, lbl_idx_b)) = matched_label_by_key.get(sem_key) else {
            continue;
        };
        let (Some(lbl_a), Some(lbl_b)) = (ext_a.groups.get(lbl_idx_a), ext_b.groups.get(lbl_idx_b))
        else {
            continue;
        };
        let ([block_a], [block_b]) = (lbl_a.label_blocks.as_slice(), lbl_b.label_blocks.as_slice())
        else {
            continue;
        };
        let (Some([ta_l, ta_t, ta_r, ta_b]), Some([tb_l, tb_t, tb_r, tb_b])) = (
            endpoint_label_block_exact_bbox(block_a, pre_a),
            endpoint_label_block_exact_bbox(block_b, pre_b),
        ) else {
            continue;
        };
        let pad_l_a = ta_l - edges_bd_a[0];
        let pad_r_a = edges_bd_a[2] - ta_r;
        let pad_l_b = tb_l - edges_bd_b[0];
        let pad_r_b = edges_bd_b[2] - tb_r;
        let encloses_a = pad_l_a >= min_pad_x_a
            && pad_r_a >= min_pad_x_a
            && edges_bd_a[1] <= ta_t + 0.5
            && edges_bd_a[3] >= ta_b - 0.5;
        let encloses_b = pad_l_b >= min_pad_x_b
            && pad_r_b >= min_pad_x_b
            && edges_bd_b[1] <= tb_t + 0.5
            && edges_bd_b[3] >= tb_b - 0.5;
        if !encloses_a || !encloses_b {
            continue;
        }
        let plan = plan_tick_label_block(
            block_a,
            block_b,
            &mut TickPlanEnv {
                fonts: args.fonts,
                tick_shaper: args.tick_shaper,
                tick_texts: args.tick_texts,
                families_a: &args.scene_a.font_families,
                families_b: &args.scene_b.font_families,
                pre_a,
                pre_b,
                p_geom: p,
            },
        );
        if let LabelBlockPlan::LiveTick(ref planned) = plan
            && planned.live_min_x.is_finite()
            && planned.live_max_x.is_finite()
            && planned.live_max_x > planned.live_min_x
        {
            let pad_l_p = lerp_f64(pad_l_a, pad_l_b, p);
            let pad_r_p = lerp_f64(pad_r_a, pad_r_b, p);
            expanded_backdrops.insert(
                (bd_idx_a, bd_idx_b),
                (planned.live_min_x - pad_l_p, planned.live_max_x + pad_r_p),
            );
        }
        preplanned_labels.insert((lbl_idx_a, lbl_idx_b), plan);
    }

    let glyph_cache = args.glyph_cache;
    let tick_shaper = args.tick_shaper;
    let tick_texts = args.tick_texts;
    let families_a = args.scene_a.font_families.as_slice();
    let families_b = args.scene_b.font_families.as_slice();
    let fonts = args.fonts;
    let base_scale = args.base_scale;
    let resting_snap_baseline_y = args.resting_snap_baseline_y;

    let mut paint_contents = |t: &mut RenderTarget<'_>| -> Result<(), F10Error> {
        // Tier 1: Background Chrome (ForecastZone, Grid, Axis, StageHeader).
        // Kept outside the unsnapped wrapper so stationary same-node identical Chrome restores
        // `resting_snap_baseline_y` for bit-exact resting parity while moving/cross-fading
        // Chrome and zoomed cameras stay unsnapped.
        paint_chrome_layer(
            t,
            ChromeLayerFadeArgs {
                fonts,
                glyph_cache,
                base_scale,
                same_node_and_origin,
                resting_snap_baseline_y,
                blocks_a: &ext_a.bg_chrome,
                blocks_b: &ext_b.bg_chrome,
                pre_a,
                pre_b,
                t_eff,
            },
        )?;

        // Tiers 2..=9: Semantic data & mark layers in deterministic z-order with unsnapped
        // vertical motion for smooth gliding chart labels.
        let split_ctx = SplitRenderCtx {
            base_scale,
            ext_a: &ext_a,
            ext_b: &ext_b,
            pre_a,
            pre_b,
            p_geom: p,
            p_color: t_eff,
        };
        t.with_page_transform(Transform::identity(), true, |ut| {
            for item in &render_items {
                match item.kind {
                    RenderItemKind::Exiting { idx_a } => {
                        if let Some(grp_a) = ext_a.groups.get(idx_a) {
                            let mut handled = paint_tracked_stack_separators(
                                ut,
                                grp_a,
                                false,
                                p,
                                t_eff,
                                &matched_segments,
                            )?;
                            if !handled {
                                let mut tctx = TrackedLabelCtx {
                                    fonts,
                                    glyph_cache,
                                    scene: &ext_a,
                                    pre_shaped: pre_a,
                                    p_geom: p,
                                    p_color: t_eff,
                                };
                                handled = paint_tracked_child_group(
                                    ut,
                                    &mut tctx,
                                    grp_a,
                                    &split_plan.tracked_child_a,
                                )?;
                                if !handled {
                                    handled = paint_tracked_parent_group(
                                        ut,
                                        &mut tctx,
                                        grp_a,
                                        &split_plan.tracked_parent_a,
                                    )?;
                                }
                            }
                            if !handled {
                                let factors =
                                    resolve_unmatched_fade(grp_a.unmatched_mode, false, p, t_eff);
                                paint_unmatched_group(
                                    ut,
                                    fonts,
                                    glyph_cache,
                                    grp_a,
                                    pre_a,
                                    factors,
                                )?;
                            }
                        }
                    }
                    RenderItemKind::Entering { idx_b } => {
                        if let Some(grp_b) = ext_b.groups.get(idx_b) {
                            let mut handled = paint_tracked_stack_separators(
                                ut,
                                grp_b,
                                true,
                                p,
                                t_eff,
                                &matched_segments,
                            )?;
                            if !handled {
                                let mut tctx = TrackedLabelCtx {
                                    fonts,
                                    glyph_cache,
                                    scene: &ext_b,
                                    pre_shaped: pre_b,
                                    p_geom: p,
                                    p_color: t_eff,
                                };
                                handled = paint_tracked_child_group(
                                    ut,
                                    &mut tctx,
                                    grp_b,
                                    &split_plan.tracked_child_b,
                                )?;
                                if !handled {
                                    handled = paint_tracked_parent_group(
                                        ut,
                                        &mut tctx,
                                        grp_b,
                                        &split_plan.tracked_parent_b,
                                    )?;
                                }
                            }
                            if !handled {
                                let factors =
                                    resolve_unmatched_fade(grp_b.unmatched_mode, true, p, t_eff);
                                paint_unmatched_group(
                                    ut,
                                    fonts,
                                    glyph_cache,
                                    grp_b,
                                    pre_b,
                                    factors,
                                )?;
                            }
                        }
                    }
                    RenderItemKind::SplitMerge { split_idx } => {
                        if let Some(split_grp) = split_plan.groups.get(split_idx) {
                            render_split_merge_group(ut, &split_ctx, split_grp)?;
                        }
                    }
                    RenderItemKind::SplitTreemapCard { card_idx } => {
                        if let Some(card) = split_plan.treemap_cards.get(card_idx) {
                            render_split_treemap_card(ut, &split_ctx, card)?;
                        }
                    }
                    RenderItemKind::Matched { idx_a, idx_b } => {
                        if let (Some(grp_a), Some(grp_b)) =
                            (ext_a.groups.get(idx_a), ext_b.groups.get(idx_b))
                        {
                            let clip = resolve_matched_group_clip(
                                grp_a,
                                grp_b,
                                pre_a,
                                pre_b,
                                ext_a.viewport_bbox,
                                ext_b.viewport_bbox,
                                p,
                            );
                            let clip_opt = match clip {
                                ResolvedGroupClip::Unclipped => None,
                                ResolvedGroupClip::ClippedOut => continue,
                                ResolvedGroupClip::Rect(r) => Some(r),
                            };
                            let backdrop_horiz_override =
                                expanded_backdrops.get(&(idx_a, idx_b)).copied();
                            let preplanned_label = preplanned_labels.swap_remove(&(idx_a, idx_b));
                            with_optional_clip_rect(ut, clip_opt, |ct| {
                                let mut mctx = MatchedGroupCtx {
                                    fonts,
                                    glyph_cache,
                                    tick_shaper,
                                    tick_texts,
                                    families_a,
                                    families_b,
                                    base_scale,
                                    pre_a,
                                    pre_b,
                                    p_geom: p,
                                    p_color: t_eff,
                                    backdrop_horiz_override,
                                    preplanned_label,
                                };
                                paint_matched_group(ct, &mut mctx, grp_a, grp_b)
                            })?;
                        }
                    }
                }
            }
            Ok(())
        })?;

        // Tier 10: Foreground Chrome (Legend cards always paint strictly above data & marks).
        paint_chrome_layer(
            t,
            ChromeLayerFadeArgs {
                fonts,
                glyph_cache,
                base_scale,
                same_node_and_origin,
                resting_snap_baseline_y,
                blocks_a: &ext_a.fg_chrome,
                blocks_b: &ext_b.fg_chrome,
                pre_a,
                pre_b,
                t_eff,
            },
        )
    };

    if op_p < 1.0 {
        let mut union_acc = BboxAccum::new();
        include_chart_bounds(
            args.origin_a.0 as f32,
            args.origin_a.1 as f32,
            args.scene_a,
            args.ov_a,
            &mut |x, y, w, h| union_acc.include_rect(x, y, w, h),
        );
        include_chart_bounds(
            args.origin_b.0 as f32,
            args.origin_b.1 as f32,
            args.scene_b,
            args.ov_b,
            &mut |x, y, w, h| union_acc.include_rect(x, y, w, h),
        );
        let Some(union_chart_bbox) = union_acc.finish() else {
            return Ok(());
        };
        dst_target.with_opacity_layer(op_p, union_chart_bbox, paint_contents)
    } else {
        paint_contents(dst_target)
    }
}

#[cfg(test)]
#[path = "morph_chart_tests.rs"]
mod tests;
