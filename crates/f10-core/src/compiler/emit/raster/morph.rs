//! Slide-to-slide morph compositor: cached 1:1 `NodeSpec.id` topology pairing,
//! top-down effective endpoint & `clip: true` ancestor propagation, `f64` reciprocal-zoom optical
//! dolly camera interpolation, exclusion-filtered behind/foreground layering with zero-blink
//! identical-page static-chrome continuity, split `Box` z-order, wrapper elision, unified
//! `clip: true` container continuity, crisp `page_pt`-space vector morphers (`VectorBox`,
//! `VectorImage`, `VectorTextDirect`, `VectorTextCrossFade`, `VectorRule`), and exact `/ 256`
//! fixed-point premultiplied View-Transition actor blending.

use indexmap::{IndexMap, IndexSet};
use tiny_skia::{
    BlendMode, Color, FillRule, FilterQuality, Pixmap, PixmapPaint, Rect as SkiaRect, Transform,
};

use crate::compiler::CompiledInner;
use crate::compiler::bind::{
    BoundBox, BoundBoxStroke, BoundBoxStrokeSides, BoundConnector, BoundDocument, BoundFill,
    BoundNode, BoundRule, BoundStrokeSide, BoundText, ImageAssetId,
};
use crate::compiler::emit::common::{
    ClassifiedFill, clamp_radius, classify_fill, is_degenerate_uniform_stroke,
};
use crate::compiler::emit::frame::{
    CameraViewportMetrics, StrokeReveal, ValidatedCamera, ValidatedFrameState,
    ValidatedMorphOverrides,
};
use crate::compiler::emit::raster::paint::{
    MaskPool, RasterImageDrawRequest, RenderTarget, build_transform_2d, draw_arrowed_segment,
    paint_box_stroke, paint_raster_image, paint_rect_fill, preblend_rgba_over_white,
    resolve_anchor_point, rounded_rect_path, solid_paint, transform_bbox_corners,
};
#[cfg(feature = "svg")]
use crate::compiler::emit::raster::paint::{SvgImageDrawRequest, paint_svg_image};
use crate::compiler::emit::raster::text::{
    UnderlineDrawArgs, draw_shaped_glyph_run, draw_text_underline_segment, paint_paragraph,
};
use crate::compiler::emit::raster::{
    ActorRenderFilter, BoxPaintPart, FullCanvasTransition, FullCanvasTransitionParams,
    MorphPaintMode, RasterCaches, RasterContext, ResolvedCameraProjection, ResolvedPageViewport,
    UnmatchedPass, UnmatchedPassFilter, camera_viewport_px_for_page,
    compute_subtree_bounds_excluding, ensure_pixmap_size, expand_bbox_by_transform,
    paint_full_canvas_transition, paint_page_shell, paragraph_paint_bounds, rect_to_bbox,
    resolve_camera_projection, resolve_page_viewport,
};
use crate::compiler::emit::{MAX_RASTER_CANVAS_BYTES, MAX_RASTER_EDGE_PX, RasterSize};
use crate::compiler::ingest::ValidatedGridItems;
use crate::compiler::layout::{LaidOutConnector, LaidOutDiagram, LaidOutDocument, LaidOutNodeKind};
use crate::error::F10Error;
use crate::geometry::{Pt, Rect, Size};
use crate::id::NodeId;
use crate::images::DecodedImagePayload;
use crate::spec::{ArrowHead, Direction, ImageFit, Rgba, StrokeStyle};
use crate::text::{
    PhysicalTextAlign, ShapedGlyphRun, ShapedLine, ShapedParagraph, resolve_physical_align,
};

/// Maximum cached `MorphTopologyKey` static topologies retained per `RasterSession`.
pub(super) const MAX_MORPH_TOPOLOGY_CACHE_ENTRIES: usize = 256;

/// Canonical cache key isolating per-`(from_idx, to_idx)` morph topologies by sorted overrides.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(super) struct MorphTopologyKey {
    pub from_idx: usize,
    pub to_idx: usize,
    pub overrides: ValidatedMorphOverrides,
}

/// Origin of a 1:1 `TopologyPair` recorded in `MorphTopology`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum MorphPairOrigin {
    ExplicitPair,
    ExplicitId,
    DiagramScoped {
        from_diagram: NodeId,
        to_diagram: NodeId,
    },
}

/// Single strict 1:1 matched node pair between `from_page` and `to_page`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct TopologyPair {
    pub from_node: NodeId,
    pub to_node: NodeId,
    pub origin: MorphPairOrigin,
}

/// Static `(from_idx, to_idx)` node pairing cached once per `RasterSession`.
#[derive(Debug, Clone)]
pub(super) struct MorphTopology {
    pub pairs: Vec<TopologyPair>,
    pub from_matched: IndexSet<NodeId>,
    pub to_matched: IndexSet<NodeId>,
}

impl MorphTopology {
    /// Builds a strict 1:1 `(NodeId, NodeId)` bijection ordered in `to_page` AST pre-order under
    /// 3-step precedence (`ExplicitPair > ExplicitId > DiagramScoped`):
    /// - Step 1: explicit `pairs` overrides (`MorphPairOrigin::ExplicitPair`), preempting auto-ID.
    /// - Step 2: page-wide `NodeSpec.id` (`MorphPairOrigin::ExplicitId`), skipping excluded/claimed.
    /// - Step 3 (strictly when `from_page.size == to_page.size`): lexical `box.anchor` and
    ///   matched connector label roots scoped inside each Step 1/2 matched `Diagram` pair
    ///   (`MorphPairOrigin::DiagramScoped`), skipping excluded and already-claimed endpoints.
    pub(super) fn build(
        doc: &BoundDocument,
        from_idx: usize,
        to_idx: usize,
        overrides: &ValidatedMorphOverrides,
    ) -> Self {
        let (Some(from_page), Some(to_page)) = (doc.pages.get(from_idx), doc.pages.get(to_idx))
        else {
            return Self {
                pairs: Vec::new(),
                from_matched: IndexSet::new(),
                to_matched: IndexSet::new(),
            };
        };

        let mut pairs = Vec::new();
        let mut from_matched = IndexSet::new();
        let mut to_matched = IndexSet::new();

        // Step 1: explicit `pairs` overrides preempt automatic same-ID matching on both sides.
        for &(from_node, to_node) in &overrides.explicit_pairs {
            if from_matched.contains(&from_node) || to_matched.contains(&to_node) {
                continue;
            }
            from_matched.insert(from_node);
            to_matched.insert(to_node);
            pairs.push(TopologyPair {
                from_node,
                to_node,
                origin: MorphPairOrigin::ExplicitPair,
            });
        }

        // Step 2: page-wide `NodeSpec.id` matching, respecting `exclude` and Step 1 claims.
        for (elem_id, &to_node) in &to_page.node_by_element_id {
            let Some(&from_node) = from_page.node_by_element_id.get(elem_id) else {
                continue;
            };
            if overrides.is_excluded_from(from_node)
                || overrides.is_excluded_to(to_node)
                || from_matched.contains(&from_node)
                || to_matched.contains(&to_node)
            {
                continue;
            }
            from_matched.insert(from_node);
            to_matched.insert(to_node);
            pairs.push(TopologyPair {
                from_node,
                to_node,
                origin: MorphPairOrigin::ExplicitId,
            });
        }

        pairs.sort_by_key(|pair| pair.to_node);

        // Step 3: diagram-scoped lexical `box.anchor` and connector-label pairing on same-size pages.
        if from_page.size == to_page.size {
            let phase1_len = pairs.len();
            let mut diagram_scoped_pairs: Vec<TopologyPair> = Vec::new();
            for idx in 0..phase1_len {
                let Some(&pair) = pairs.get(idx) else {
                    continue;
                };
                let (Some(bn_a), Some(bn_b)) = (doc.node(pair.from_node), doc.node(pair.to_node))
                else {
                    continue;
                };
                let (BoundNode::Diagram(diag_a), BoundNode::Diagram(diag_b)) =
                    (&bn_a.kind, &bn_b.kind)
                else {
                    continue;
                };
                let origin = MorphPairOrigin::DiagramScoped {
                    from_diagram: pair.from_node,
                    to_diagram: pair.to_node,
                };

                let mut try_insert = |fn_id: NodeId, tn_id: NodeId| {
                    if !overrides.is_excluded_from(fn_id)
                        && !overrides.is_excluded_to(tn_id)
                        && !from_matched.contains(&fn_id)
                        && !to_matched.contains(&tn_id)
                    {
                        from_matched.insert(fn_id);
                        to_matched.insert(tn_id);
                        diagram_scoped_pairs.push(TopologyPair {
                            from_node: fn_id,
                            to_node: tn_id,
                            origin,
                        });
                    }
                };

                for (anchor_id, &to_anchor_node) in &diag_b.anchors {
                    if let Some(&from_anchor_node) = diag_a.anchors.get(anchor_id) {
                        try_insert(from_anchor_node, to_anchor_node);
                    }
                }

                let same_node = pair.from_node == pair.to_node;
                let matching =
                    super::morph_diagram::match_diagram_connectors(diag_a, diag_b, same_node);
                for ep in &matching.matched_edges {
                    if let (Some(BoundConnector::Edge(ea)), Some(BoundConnector::Edge(eb))) = (
                        diag_a.connectors.get(ep.from_conn_idx),
                        diag_b.connectors.get(ep.to_conn_idx),
                    ) {
                        for (la, lb) in ea.labels.iter().zip(&eb.labels) {
                            try_insert(la.node, lb.node);
                        }
                    }
                }
                for bp in &matching.matched_buses {
                    if let (Some(BoundConnector::Bus(ba)), Some(BoundConnector::Bus(bb))) = (
                        diag_a.connectors.get(bp.from_conn_idx),
                        diag_b.connectors.get(bp.to_conn_idx),
                    ) {
                        for (la, lb) in ba.labels.iter().zip(&bb.labels) {
                            try_insert(la.node, lb.node);
                        }
                        for br in &bp.matched_branches {
                            if let (Some(bra), Some(brb)) = (
                                ba.branches.get(br.from_branch_idx),
                                bb.branches.get(br.to_branch_idx),
                            ) {
                                for (la, lb) in bra.labels.iter().zip(&brb.labels) {
                                    try_insert(la.node, lb.node);
                                }
                            }
                        }
                    }
                }
            }
            if !diagram_scoped_pairs.is_empty() {
                pairs.extend(diagram_scoped_pairs);
                pairs.sort_by_key(|pair| pair.to_node);
            }
        }

        Self {
            pairs,
            from_matched,
            to_matched,
        }
    }
}

pub(super) const TRANSPARENT_RGBA: Rgba = Rgba {
    r: 0,
    g: 0,
    b: 0,
    a: 0,
};

const EMPTY_STROKE_SIDES: BoundBoxStrokeSides = BoundBoxStrokeSides {
    top: None,
    right: None,
    bottom: None,
    left: None,
};

/// Single strict positive-size finite `Box(clip: true)` ancestor recorded in `ClipAncestorArena`.
#[derive(Debug, Clone, Copy)]
pub(super) struct ClipAncestorNode {
    pub box_node: NodeId,
    pub rect: [f32; 4], // [x, y, w, h] in page_pt after box effective_ts
    pub radius: f32,    // clamped corner radius in page_pt
    pub parent: Option<u32>,
}

/// Flat per-endpoint arena of `Box(clip: true)` ancestors avoiding per-node `Vec` allocations.
#[derive(Debug, Default)]
pub(super) struct ClipAncestorArena {
    nodes: Vec<ClipAncestorNode>,
}

impl ClipAncestorArena {
    fn push(&mut self, node: ClipAncestorNode) -> Option<u32> {
        let idx = u32::try_from(self.nodes.len()).ok()?;
        self.nodes.push(node);
        Some(idx)
    }

    fn collect_outermost_to_innermost(&self, head: Option<u32>) -> Vec<ClipAncestorNode> {
        let mut out = Vec::new();
        let mut cur = head;
        let max_steps = self.nodes.len();
        for _ in 0..max_steps {
            let Some(idx) = cur else {
                break;
            };
            let Some(&node) = self.nodes.get(idx as usize) else {
                break;
            };
            out.push(node);
            cur = node.parent;
        }
        out.reverse();
        out
    }
}

/// Cumulative top-down endpoint opacity, transform, geometry-visibility, reveal, and clip state.
#[derive(Debug, Clone, Copy)]
pub(super) struct EndpointNodeState {
    pub ancestor_opacity: f32,
    pub own_opacity: f32,
    pub effective_opacity: f32,
    pub ancestor_ts: Transform,
    pub effective_ts: Transform,
    pub hidden_by_geometry: bool,
    pub node_stroke_reveal: Option<StrokeReveal>,
    pub clip_chain: Option<u32>,
}

/// Rendering strategy assigned per candidate-active matched pair.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum MorphActorMode {
    ElidedWrapper,
    VectorBox,
    VectorImage,
    VectorTextDirect,
    VectorTextCrossFade,
    VectorRule,
    Chart,
    Diagram,
    ViewTransition,
}

/// Resolved per-call matched actor state ready for recursive `to_page` scheduling.
#[derive(Debug, Clone, Copy)]
pub(super) struct ResolvedMorphActor {
    pub from_node: NodeId,
    pub to_node: NodeId,
    pub from_state: EndpointNodeState,
    pub to_state: EndpointNodeState,
    pub mode: MorphActorMode,
    pub split_box_around_descendants: bool,
    pub has_unmatched_interior_from: bool,
    pub has_unmatched_interior_to: bool,
}

/// Borrowed execution context passed from `RasterSession::paint_transition_to_scratch`.
pub(super) struct MorphTransitionCtx<'a> {
    pub inner: &'a CompiledInner,
    pub caches: &'a mut RasterCaches,
    pub scratch_pixmap: &'a mut Option<Pixmap>,
    pub transition_from_pixmap: &'a mut Option<Pixmap>,
    pub transition_to_pixmap: &'a mut Option<Pixmap>,
    pub topology: &'a MorphTopology,
    pub from_idx: usize,
    pub to_idx: usize,
    pub size_mode: RasterSize,
    pub active_from: Option<&'a ValidatedFrameState>,
    pub active_to: Option<&'a ValidatedFrameState>,
    pub progress: f32,
    pub target_w: u32,
    pub target_h: u32,
}

pub(super) struct UnmatchedLayerPlan {
    pub(super) foreground_roots: IndexSet<NodeId>,
    pub(super) foreground_ancestors: IndexSet<NodeId>,
    pub(super) foreground_diagram_connectors: IndexSet<NodeId>,
    pub(super) has_behind_content: bool,
    pub(super) has_foreground_content: bool,
}

pub(super) struct DiagramActorPlan {
    pub(super) child_plan_from: UnmatchedLayerPlan,
    pub(super) child_plan_to: UnmatchedLayerPlan,
    pub(super) child_has_unmatched_ov: bool,
    pub(super) label_plans_from: IndexMap<NodeId, UnmatchedLayerPlan>,
    pub(super) label_plans_to: IndexMap<NodeId, UnmatchedLayerPlan>,
    pub(super) labels_have_unmatched_ov: bool,
}

pub(super) struct ResolvedMorphFrame {
    pub(super) actors_by_to_node: IndexMap<NodeId, ResolvedMorphActor>,
    pub(super) active_excluded_from: IndexSet<NodeId>,
    pub(super) active_excluded_to: IndexSet<NodeId>,
    pub(super) from_clip_arena: ClipAncestorArena,
    pub(super) to_clip_arena: ClipAncestorArena,
    pub(super) plan_from: UnmatchedLayerPlan,
    pub(super) plan_to: UnmatchedLayerPlan,
    pub(super) diagram_plans: IndexMap<NodeId, DiagramActorPlan>,
}

struct MorphActorDrawEnv<'a> {
    inner: &'a CompiledInner,
    glyph_cache: &'a mut super::text::GlyphOutlineCache,
    raster_images: &'a mut IndexMap<ImageAssetId, Option<Pixmap>>,
    chart_texts:
        &'a mut IndexMap<NodeId, Vec<Option<crate::compiler::inspect::chart::PreShapedChartText>>>,
    dashed_paths: &'a mut super::stroke::DashedPathCache,
    tick_shaper: &'a mut Option<crate::text::OwnedTextShaper>,
    tick_texts: &'a mut super::TickTextCache,
    from_idx: usize,
    to_idx: usize,
    same_page_idx: bool,
    same_page_size: bool,
    active_from: Option<&'a ValidatedFrameState>,
    active_to: Option<&'a ValidatedFrameState>,
    vp_from: ResolvedPageViewport,
    vp_to: ResolvedPageViewport,
    endpoint_ts_a: Transform,
    endpoint_ts_b: Transform,
    resting_snap_baseline_y: bool,
    alpha_a: f32,
    alpha_b: f32,
    active_excluded_from: &'a IndexSet<NodeId>,
    active_excluded_to: &'a IndexSet<NodeId>,
    actors_by_to_node: &'a IndexMap<NodeId, ResolvedMorphActor>,
    from_clip_arena: &'a ClipAncestorArena,
    to_clip_arena: &'a ClipAncestorArena,
    diagram_plans: &'a IndexMap<NodeId, DiagramActorPlan>,
    progress: f32,
}

#[inline]
fn normalize_f64_zero(v: f64) -> f64 {
    if v == 0.0 { 0.0 } else { v }
}

#[inline]
pub(super) fn lerp_f64(a: f64, b: f64, p: f64) -> f64 {
    a + (b - a) * p
}

#[inline]
fn is_pure_translation(ts: Transform) -> bool {
    ts.sx == 1.0
        && ts.sy == 1.0
        && ts.kx == 0.0
        && ts.ky == 0.0
        && ts.tx.is_finite()
        && ts.ty.is_finite()
}

#[inline]
pub(super) fn xywh_to_bbox(rect: [f32; 4]) -> [f32; 4] {
    [rect[0], rect[1], rect[0] + rect[2], rect[1] + rect[3]]
}

#[inline]
fn bbox_to_xywh(bbox: [f32; 4]) -> [f32; 4] {
    [
        bbox[0],
        bbox[1],
        (bbox[2] - bbox[0]).max(0.0),
        (bbox[3] - bbox[1]).max(0.0),
    ]
}

#[inline]
pub(super) fn union_bbox(a: [f32; 4], b: [f32; 4]) -> [f32; 4] {
    [
        a[0].min(b[0]),
        a[1].min(b[1]),
        a[2].max(b[2]),
        a[3].max(b[3]),
    ]
}

/// Linearly interpolates `[x, y, w, h]` rectangle edges `(x0, y0, x1, y1)` in `f64`, returning
/// `[x0, y0, (x1 - x0).max(0.0), (y1 - y0).max(0.0)]`. Shared by `VectorBox`, `VectorImage`,
/// `morph_chart`, and `resolve_actor_clips` so card edges and `clip: true` masks stay bit-identical.
pub(super) fn lerp_rect_edges_f64(ra: [f32; 4], rb: [f32; 4], p: f64) -> [f32; 4] {
    let ax0 = f64::from(ra[0]);
    let ay0 = f64::from(ra[1]);
    let ax1 = ax0 + f64::from(ra[2]);
    let ay1 = ay0 + f64::from(ra[3]);
    let bx0 = f64::from(rb[0]);
    let by0 = f64::from(rb[1]);
    let bx1 = bx0 + f64::from(rb[2]);
    let by1 = by0 + f64::from(rb[3]);
    let x0 = lerp_f64(ax0, bx0, p);
    let y0 = lerp_f64(ay0, by0, p);
    let x1 = lerp_f64(ax1, bx1, p);
    let y1 = lerp_f64(ay1, by1, p);
    [
        x0 as f32,
        y0 as f32,
        (x1 - x0).max(0.0) as f32,
        (y1 - y0).max(0.0) as f32,
    ]
}

/// Deterministic `f64` opacity-weighted premultiplied RGBA interpolation preventing dark fringe
/// when fading from transparent and matching `/ 256` fixed-point midpoint rounding on equal-opacity
/// opaque pairs (`#ff0000` <-> `#0000ff` at `p = 0.5` -> `[128, 0, 128, 255]`).
pub(super) fn lerp_premul_rgba_weighted(
    ca: Rgba,
    wa_scale: f64,
    cb: Rgba,
    wb_scale: f64,
    p: f64,
) -> Rgba {
    let aa = (f64::from(ca.a) / 255.0) * wa_scale;
    let ab = (f64::from(cb.a) / 255.0) * wb_scale;
    let one_minus_p = 1.0 - p;
    let out_a = one_minus_p * aa + p * ab;
    if !out_a.is_finite() || out_a <= 0.0 {
        return TRANSPARENT_RGBA;
    }
    let ch = |a_u8: u8, b_u8: u8| -> u8 {
        let c_pm =
            one_minus_p * (f64::from(a_u8) / 255.0) * aa + p * (f64::from(b_u8) / 255.0) * ab;
        let v = (c_pm / out_a).clamp(0.0, 1.0);
        (v * 255.0).round() as u8
    };
    Rgba {
        r: ch(ca.r, cb.r),
        g: ch(ca.g, cb.g),
        b: ch(ca.b, cb.b),
        a: (out_a.clamp(0.0, 1.0) * 255.0).round() as u8,
    }
}

/// Validates finiteness of pixel-space bounds, applies `+-2px` AA padding, clamps to
/// `target.pixmap` dimensions, and enforces `MAX_RASTER_EDGE_PX` and `MAX_RASTER_CANVAS_BYTES`.
pub(super) fn allocate_tight_actor_rect(
    target: &RenderTarget<'_>,
    px_bounds: [f32; 4],
) -> Result<Option<(i32, i32, u32, u32)>, F10Error> {
    let [px_min_x, px_min_y, px_max_x, px_max_y] = px_bounds;
    if !px_min_x.is_finite()
        || !px_min_y.is_finite()
        || !px_max_x.is_finite()
        || !px_max_y.is_finite()
    {
        return Ok(None);
    }

    let dst_w_f32 = target.pixmap.width() as f32;
    let dst_h_f32 = target.pixmap.height() as f32;
    let lx0 = (px_min_x.floor() - 2.0).clamp(0.0, dst_w_f32) as i32;
    let ly0 = (px_min_y.floor() - 2.0).clamp(0.0, dst_h_f32) as i32;
    let lx1 = (px_max_x.ceil() + 2.0).clamp(0.0, dst_w_f32) as i32;
    let ly1 = (px_max_y.ceil() + 2.0).clamp(0.0, dst_h_f32) as i32;
    if lx1 <= lx0 || ly1 <= ly0 {
        return Ok(None);
    }

    let lw = (lx1 - lx0) as u32;
    let lh = (ly1 - ly0) as u32;
    let total_bytes = u64::from(lw)
        .checked_mul(u64::from(lh))
        .and_then(|px| px.checked_mul(4));
    if lw > MAX_RASTER_EDGE_PX
        || lh > MAX_RASTER_EDGE_PX
        || total_bytes.is_none_or(|b| b > MAX_RASTER_CANVAS_BYTES as u64)
    {
        return Err(F10Error::RasterEmitFailed {
            reason: format!("morph actor layer ({lw}x{lh}) exceeds raster limits"),
        });
    }

    Ok(Some((lx0, ly0, lw, lh)))
}

#[inline]
pub(super) fn is_stroke_weight_drawable(style: StrokeStyle, weight: f32) -> bool {
    if !weight.is_finite() {
        return false;
    }
    match style {
        StrokeStyle::Solid => weight > 1e-4,
        StrokeStyle::Dashed | StrokeStyle::Dotted => weight >= 1e-2,
    }
}

/// Diagonal-safe arrowhead padding covering 45-degree rotated triangle base corners cleanly.
fn rule_arrow_pad(weight: f32, start_arrow: ArrowHead, end_arrow: ArrowHead) -> f32 {
    let w64 = f64::from(weight.max(0.0));
    let mut pad = w64 * 0.5;
    for head in [start_arrow, end_arrow] {
        if let Some(dims) = head.dimensions(w64) {
            pad = pad.max(dims.length.hypot(dims.width * 0.5));
        }
    }
    pad as f32
}

/// Exact `f64` rounded-rect containment check: axis-aligned containment within `1e-4` tolerance
/// plus all 4 corner quarter-circle distance tests when `radius > 1e-4`.
pub(super) fn is_bbox_contained_in_rounded_rect(
    bbox: [f32; 4],
    clip_rect: [f32; 4],
    clip_radius: f32,
) -> bool {
    const EPS: f64 = 1e-4;
    let [bx0, by0, bx1, by1] = bbox;
    let [cx, cy, cw, ch] = clip_rect;
    if !bx0.is_finite()
        || !by0.is_finite()
        || !bx1.is_finite()
        || !by1.is_finite()
        || !cx.is_finite()
        || !cy.is_finite()
        || !cw.is_finite()
        || !ch.is_finite()
        || cw <= 0.0
        || ch <= 0.0
    {
        return false;
    }

    let bx0 = f64::from(bx0);
    let by0 = f64::from(by0);
    let bx1 = f64::from(bx1);
    let by1 = f64::from(by1);
    let cx0 = f64::from(cx);
    let cy0 = f64::from(cy);
    let cx1 = cx0 + f64::from(cw);
    let cy1 = cy0 + f64::from(ch);

    if bx0 < cx0 - EPS || by0 < cy0 - EPS || bx1 > cx1 + EPS || by1 > cy1 + EPS {
        return false;
    }

    let r = f64::from(clamp_radius(clip_radius, cw, ch));
    if r <= EPS {
        return true;
    }

    let corners = [(bx0, by0), (bx1, by0), (bx0, by1), (bx1, by1)];
    for (px, py) in corners {
        if px < cx0 + r && py < cy0 + r && (cx0 + r - px).hypot(cy0 + r - py) > r + EPS {
            return false;
        }
        if px > cx1 - r && py < cy0 + r && (px - (cx1 - r)).hypot(cy0 + r - py) > r + EPS {
            return false;
        }
        if px < cx0 + r && py > cy1 - r && (cx0 + r - px).hypot(py - (cy1 - r)) > r + EPS {
            return false;
        }
        if px > cx1 - r && py > cy1 - r && (px - (cx1 - r)).hypot(py - (cy1 - r)) > r + EPS {
            return false;
        }
    }
    true
}

#[inline]
fn blend_u8_fixed(a: u8, b: u8, w_a: u32, w_b: u32) -> u8 {
    ((u32::from(a) * w_a + u32::from(b) * w_b + 128) >> 8) as u8
}

/// Blends premultiplied RGBA8 `other` into `dst` in place using exact `/ 256` fixed-point math:
/// `w_b = round(progress * 256)`, `w_a = 256 - w_b`, preserving `r, g, b <= a`, zero midpoint
/// alpha dip (`(255, 255) -> 255`), and cross-target native/WASM bit parity.
pub(super) fn blend_pixmaps_premultiplied_in_place(
    dst: &mut Pixmap,
    other: &Pixmap,
    progress: f32,
) {
    let w_b = (f64::from(progress).clamp(0.0, 1.0) * 256.0).round() as u32;
    let w_a = 256_u32.saturating_sub(w_b);
    for (a, &b) in dst.data_mut().iter_mut().zip(other.data().iter()) {
        *a = blend_u8_fixed(*a, b, w_a, w_b);
    }
}

/// Scales premultiplied RGBA8 bytes in place by an exact `/ 256` integer weight `w` (`0..=256`).
pub(super) fn scale_pixmap_by_weight_u32(pixmap: &mut Pixmap, w: u32) {
    if w >= 256 {
        return;
    }
    if w == 0 {
        pixmap.fill(Color::TRANSPARENT);
        return;
    }
    for byte in pixmap.data_mut() {
        *byte = ((u32::from(*byte) * w + 128) >> 8) as u8;
    }
}

/// Scales premultiplied RGBA8 bytes in place by `opacity` using exact `/ 256` fixed-point math,
/// preserving `r, g, b <= a` across all inputs.
pub(super) fn scale_pixmap_premultiplied(pixmap: &mut Pixmap, opacity: f32) {
    if opacity >= 1.0 {
        return;
    }
    let w = (f64::from(opacity).clamp(0.0, 1.0) * 256.0).round() as u32;
    scale_pixmap_by_weight_u32(pixmap, w);
}

/// Exhaustive 12-variant AST child traversal matching `paint_diagram` paint order (`child` ->
/// `Edge.label_nodes` / `Bus.trunk_label_nodes` -> `Bus.branch_label_nodes`).
fn for_each_child_node(
    doc: &BoundDocument,
    layout: &LaidOutDocument,
    node_id: NodeId,
    mut visit: impl FnMut(NodeId),
) {
    let Some(bound_node) = doc.node(node_id) else {
        return;
    };
    match &bound_node.kind {
        BoundNode::Box(bound_box) => {
            if let Some(child_id) = bound_box.child {
                visit(child_id);
            }
        }
        BoundNode::Stack(stack) => {
            for item in &stack.children {
                visit(item.node);
            }
        }
        BoundNode::Row(row) => {
            for item in &row.children {
                visit(item.node);
            }
        }
        BoundNode::Grid(grid) => match &grid.items {
            ValidatedGridItems::Pinned(items) => {
                for item in items {
                    visit(item.node);
                }
            }
            ValidatedGridItems::Auto(items) => {
                for item in items {
                    visit(item.node);
                }
            }
        },
        BoundNode::Layer(layer) => {
            for item in &layer.children {
                visit(item.node);
            }
        }
        BoundNode::Diagram(diagram) => {
            visit(diagram.child);
            if let Some(laid_out) = layout.node(node_id)
                && let LaidOutNodeKind::Diagram(ld) = &laid_out.kind
            {
                for conn in &ld.connectors {
                    match conn {
                        LaidOutConnector::Edge { label_nodes, .. } => {
                            for &lbl in label_nodes {
                                visit(lbl);
                            }
                        }
                        LaidOutConnector::Bus {
                            trunk_label_nodes,
                            branch_label_nodes,
                            ..
                        } => {
                            for &lbl in trunk_label_nodes {
                                visit(lbl);
                            }
                            for branch_labels in branch_label_nodes {
                                for &lbl in branch_labels {
                                    visit(lbl);
                                }
                            }
                        }
                    }
                }
            }
        }
        BoundNode::Text(_)
        | BoundNode::List(_)
        | BoundNode::Table(_)
        | BoundNode::Image(_)
        | BoundNode::Chart(_)
        | BoundNode::Rule(_) => {}
    }
}

#[inline]
fn is_endpoint_hidden(st: EndpointNodeState) -> bool {
    st.own_opacity <= 0.0
        || st.effective_opacity <= 0.0
        || st.hidden_by_geometry
        || st.node_stroke_reveal.is_some_and(|sr| sr.progress <= 0.0)
}

#[cfg(test)]
pub(super) fn propagate_endpoint_states_for_test(
    doc: &BoundDocument,
    layout: &LaidOutDocument,
    page_root: Option<NodeId>,
    frame: Option<&ValidatedFrameState>,
) -> IndexMap<NodeId, EndpointNodeState> {
    propagate_endpoint_states(doc, layout, page_root, frame).0
}

fn propagate_endpoint_states(
    doc: &BoundDocument,
    layout: &LaidOutDocument,
    page_root: Option<NodeId>,
    frame: Option<&ValidatedFrameState>,
) -> (IndexMap<NodeId, EndpointNodeState>, ClipAncestorArena) {
    struct PropagateCtx<'a> {
        doc: &'a BoundDocument,
        layout: &'a LaidOutDocument,
        frame: Option<&'a ValidatedFrameState>,
        out: IndexMap<NodeId, EndpointNodeState>,
        clip_arena: ClipAncestorArena,
    }

    fn walk(
        pctx: &mut PropagateCtx<'_>,
        node_id: NodeId,
        ancestor_opacity: f32,
        ancestor_ts: Transform,
        ancestor_hidden_by_geometry: bool,
        ancestor_clip_chain: Option<u32>,
    ) {
        let (Some(bound_node), Some(laid_out_node)) =
            (pctx.doc.node(node_id), pctx.layout.node(node_id))
        else {
            return;
        };

        let node_ov = pctx
            .frame
            .and_then(|fs| fs.node_overrides.get(&node_id))
            .filter(|ov| !ov.is_resting_identity());

        let ov_opacity = node_ov.and_then(|o| o.opacity).unwrap_or(1.0);
        let own_opacity = match &bound_node.kind {
            BoundNode::Box(bound_box) => {
                let box_op = if bound_box.opacity.is_finite() {
                    bound_box.opacity.clamp(0.0, 1.0)
                } else {
                    1.0
                };
                box_op * ov_opacity
            }
            BoundNode::Stack(_)
            | BoundNode::Row(_)
            | BoundNode::Grid(_)
            | BoundNode::Layer(_)
            | BoundNode::Diagram(_)
            | BoundNode::Text(_)
            | BoundNode::List(_)
            | BoundNode::Table(_)
            | BoundNode::Image(_)
            | BoundNode::Chart(_)
            | BoundNode::Rule(_) => ov_opacity,
        };
        let effective_opacity = ancestor_opacity * own_opacity;

        let own_tr = node_ov.and_then(|o| o.transform);
        let own_singular = own_tr.is_some_and(|t| t.is_singular());
        let rect_bbox = rect_to_bbox(laid_out_node.rect);
        let local_ts = own_tr.and_then(|tr| {
            let anchor = resolve_anchor_point(tr.anchor, rect_bbox, None);
            build_transform_2d(tr, anchor)
        });
        let effective_ts = match local_ts {
            Some(local) => ancestor_ts.pre_concat(local),
            None => ancestor_ts,
        };
        let non_finite_ts = !effective_ts.is_finite();

        let w = laid_out_node.rect.width().get();
        let h = laid_out_node.rect.height().get();
        let own_zero_size = !w.is_finite() || !h.is_finite() || w <= 0.0 || h <= 0.0;
        let self_hidden_by_geometry =
            ancestor_hidden_by_geometry || own_singular || non_finite_ts || own_zero_size;

        let clips_out_children =
            matches!(&bound_node.kind, BoundNode::Box(b) if b.clip && own_zero_size);
        let child_ancestor_hidden =
            ancestor_hidden_by_geometry || own_singular || non_finite_ts || clips_out_children;

        let node_stroke_reveal = node_ov.and_then(|o| o.stroke_reveal);

        // A `Box` never clips its own fill or stroke, only its strict descendants.
        pctx.out.insert(
            node_id,
            EndpointNodeState {
                ancestor_opacity,
                own_opacity,
                effective_opacity,
                ancestor_ts,
                effective_ts,
                hidden_by_geometry: self_hidden_by_geometry,
                node_stroke_reveal,
                clip_chain: ancestor_clip_chain,
            },
        );

        let child_clip_chain = match &bound_node.kind {
            BoundNode::Box(bound_box)
                if bound_box.clip && !own_zero_size && !own_singular && !non_finite_ts =>
            {
                if let Some([tx0, ty0, tx1, ty1]) = transform_bbox_corners(effective_ts, rect_bbox)
                {
                    let tw = tx1 - tx0;
                    let th = ty1 - ty0;
                    if tw.is_finite() && th.is_finite() && tw > 0.0 && th > 0.0 {
                        let r_rest = clamp_radius(bound_box.radius.get(), w, h);
                        let scale_min = effective_ts.sx.abs().min(effective_ts.sy.abs());
                        let scaled_r = clamp_radius(r_rest * scale_min, tw, th);
                        pctx.clip_arena
                            .push(ClipAncestorNode {
                                box_node: node_id,
                                rect: [tx0, ty0, tw, th],
                                radius: scaled_r,
                                parent: ancestor_clip_chain,
                            })
                            .or(ancestor_clip_chain)
                    } else {
                        ancestor_clip_chain
                    }
                } else {
                    ancestor_clip_chain
                }
            }
            BoundNode::Box(_)
            | BoundNode::Stack(_)
            | BoundNode::Row(_)
            | BoundNode::Grid(_)
            | BoundNode::Layer(_)
            | BoundNode::Diagram(_)
            | BoundNode::Text(_)
            | BoundNode::List(_)
            | BoundNode::Table(_)
            | BoundNode::Image(_)
            | BoundNode::Chart(_)
            | BoundNode::Rule(_) => ancestor_clip_chain,
        };

        let mut children = Vec::new();
        for_each_child_node(pctx.doc, pctx.layout, node_id, |child_id| {
            children.push(child_id);
        });
        for child_id in children {
            walk(
                pctx,
                child_id,
                effective_opacity,
                effective_ts,
                child_ancestor_hidden,
                child_clip_chain,
            );
        }
    }

    let mut pctx = PropagateCtx {
        doc,
        layout,
        frame,
        out: IndexMap::new(),
        clip_arena: ClipAncestorArena::default(),
    };
    if let Some(root_id) = page_root {
        walk(&mut pctx, root_id, 1.0, Transform::identity(), false, None);
    }
    (pctx.out, pctx.clip_arena)
}

fn is_layout_wrapper(doc: &BoundDocument, node_id: NodeId) -> bool {
    doc.node(node_id).is_some_and(|n| {
        matches!(
            &n.kind,
            BoundNode::Stack(_) | BoundNode::Row(_) | BoundNode::Grid(_) | BoundNode::Layer(_)
        )
    })
}

fn is_stroked_box(doc: &BoundDocument, node_id: NodeId) -> bool {
    doc.node(node_id)
        .is_some_and(|n| matches!(&n.kind, BoundNode::Box(b) if b.stroke.is_some()))
}

fn node_paints_itself(doc: &BoundDocument, node_id: NodeId, st: EndpointNodeState) -> bool {
    if is_endpoint_hidden(st) {
        return false;
    }
    let Some(bound_node) = doc.node(node_id) else {
        return false;
    };
    match &bound_node.kind {
        BoundNode::Stack(_) | BoundNode::Row(_) | BoundNode::Grid(_) | BoundNode::Layer(_) => false,
        BoundNode::Box(bound_box) => bound_box.fill.is_some() || bound_box.stroke.is_some(),
        BoundNode::Diagram(diagram) => !diagram.connectors.is_empty(),
        BoundNode::Text(_)
        | BoundNode::List(_)
        | BoundNode::Table(_)
        | BoundNode::Image(_)
        | BoundNode::Chart(_)
        | BoundNode::Rule(_) => true,
    }
}

fn has_unmatched_painted_descendant(
    doc: &BoundDocument,
    layout: &LaidOutDocument,
    root_id: NodeId,
    states: &IndexMap<NodeId, EndpointNodeState>,
    candidate_set: &IndexSet<NodeId>,
) -> bool {
    fn walk(
        doc: &BoundDocument,
        layout: &LaidOutDocument,
        node_id: NodeId,
        states: &IndexMap<NodeId, EndpointNodeState>,
        candidate_set: &IndexSet<NodeId>,
    ) -> bool {
        if candidate_set.contains(&node_id) {
            return false;
        }
        let Some(&st) = states.get(&node_id) else {
            return false;
        };
        if st.effective_opacity <= 0.0 {
            return false;
        }
        if node_paints_itself(doc, node_id, st) {
            return true;
        }
        let mut found = false;
        for_each_child_node(doc, layout, node_id, |child_id| {
            if !found && walk(doc, layout, child_id, states, candidate_set) {
                found = true;
            }
        });
        found
    }

    let mut found = false;
    for_each_child_node(doc, layout, root_id, |child_id| {
        if !found && walk(doc, layout, child_id, states, candidate_set) {
            found = true;
        }
    });
    found
}

fn has_strict_descendant_in(
    doc: &BoundDocument,
    layout: &LaidOutDocument,
    root_id: NodeId,
    target_set: &IndexSet<NodeId>,
) -> bool {
    fn walk(
        doc: &BoundDocument,
        layout: &LaidOutDocument,
        node_id: NodeId,
        target_set: &IndexSet<NodeId>,
    ) -> bool {
        if target_set.contains(&node_id) {
            return true;
        }
        let mut found = false;
        for_each_child_node(doc, layout, node_id, |child_id| {
            if !found && walk(doc, layout, child_id, target_set) {
                found = true;
            }
        });
        found
    }

    let mut found = false;
    for_each_child_node(doc, layout, root_id, |child_id| {
        if !found && walk(doc, layout, child_id, target_set) {
            found = true;
        }
    });
    found
}

fn subtree_has_behind_painted_content(
    doc: &BoundDocument,
    layout: &LaidOutDocument,
    node_id: NodeId,
    states: &IndexMap<NodeId, EndpointNodeState>,
    excluded: &IndexSet<NodeId>,
    foreground_roots: &IndexSet<NodeId>,
    foreground_diagram_connectors: &IndexSet<NodeId>,
) -> bool {
    if excluded.contains(&node_id) || foreground_roots.contains(&node_id) {
        return false;
    }
    let Some(bound_node) = doc.node(node_id) else {
        return false;
    };
    let Some(&st) = states.get(&node_id) else {
        return false;
    };
    if st.effective_opacity <= 0.0 {
        return false;
    }
    let paints_in_behind = if is_endpoint_hidden(st) {
        false
    } else {
        match &bound_node.kind {
            BoundNode::Stack(_) | BoundNode::Row(_) | BoundNode::Grid(_) | BoundNode::Layer(_) => {
                false
            }
            BoundNode::Box(bound_box) => bound_box.fill.is_some() || bound_box.stroke.is_some(),
            BoundNode::Diagram(diagram) => {
                !diagram.connectors.is_empty() && !foreground_diagram_connectors.contains(&node_id)
            }
            BoundNode::Text(_)
            | BoundNode::List(_)
            | BoundNode::Table(_)
            | BoundNode::Image(_)
            | BoundNode::Chart(_)
            | BoundNode::Rule(_) => true,
        }
    };
    if paints_in_behind {
        return true;
    }
    let mut found = false;
    for_each_child_node(doc, layout, node_id, |child_id| {
        if !found
            && subtree_has_behind_painted_content(
                doc,
                layout,
                child_id,
                states,
                excluded,
                foreground_roots,
                foreground_diagram_connectors,
            )
        {
            found = true;
        }
    });
    found
}

fn classify_unmatched_layers(
    doc: &BoundDocument,
    layout: &LaidOutDocument,
    page_root: Option<NodeId>,
    states: &IndexMap<NodeId, EndpointNodeState>,
    active_excluded: &IndexSet<NodeId>,
) -> UnmatchedLayerPlan {
    struct WalkState<'a> {
        doc: &'a BoundDocument,
        layout: &'a LaidOutDocument,
        active_excluded: &'a IndexSet<NodeId>,
        foreground_roots: IndexSet<NodeId>,
        foreground_ancestors: IndexSet<NodeId>,
        foreground_diagram_connectors: IndexSet<NodeId>,
    }

    fn walk(ws: &mut WalkState<'_>, node_id: NodeId) -> (bool, bool) {
        if ws.active_excluded.contains(&node_id) {
            return (true, false);
        }
        let Some(bound_node) = ws.doc.node(node_id) else {
            return (false, false);
        };

        match &bound_node.kind {
            BoundNode::Layer(layer) => {
                let mut seen_matched = false;
                let mut any_fg = false;
                for item in &layer.children {
                    let (child_matched, child_fg) = walk(ws, item.node);
                    if child_matched {
                        seen_matched = true;
                        if child_fg {
                            any_fg = true;
                        }
                    } else if seen_matched {
                        ws.foreground_roots.insert(item.node);
                        any_fg = true;
                    }
                }
                if any_fg {
                    ws.foreground_ancestors.insert(node_id);
                }
                (seen_matched, any_fg)
            }
            BoundNode::Diagram(diagram) => {
                let (child_matched, child_fg) = walk(ws, diagram.child);
                let mut any_matched = child_matched;
                let mut any_fg = child_fg;
                let mut any_label_matched = false;
                let mut unmatched_label_roots: Vec<NodeId> = Vec::new();

                if let Some(laid_out) = ws.layout.node(node_id)
                    && let LaidOutNodeKind::Diagram(ld) = &laid_out.kind
                {
                    let mut handle_label = |ws: &mut WalkState<'_>, lbl_id: NodeId| {
                        let (lm, lfg) = walk(ws, lbl_id);
                        if lm {
                            any_matched = true;
                            any_label_matched = true;
                            if lfg {
                                any_fg = true;
                            }
                        } else {
                            unmatched_label_roots.push(lbl_id);
                        }
                    };
                    for conn in &ld.connectors {
                        match conn {
                            LaidOutConnector::Edge { label_nodes, .. } => {
                                for &lbl_id in label_nodes {
                                    handle_label(ws, lbl_id);
                                }
                            }
                            LaidOutConnector::Bus {
                                trunk_label_nodes,
                                branch_label_nodes,
                                ..
                            } => {
                                for &lbl_id in trunk_label_nodes {
                                    handle_label(ws, lbl_id);
                                }
                                for branch_labels in branch_label_nodes {
                                    for &lbl_id in branch_labels {
                                        handle_label(ws, lbl_id);
                                    }
                                }
                            }
                        }
                    }
                }

                if child_matched {
                    for lbl_id in unmatched_label_roots {
                        ws.foreground_roots.insert(lbl_id);
                        any_fg = true;
                    }
                    if !any_label_matched && !diagram.connectors.is_empty() {
                        ws.foreground_diagram_connectors.insert(node_id);
                        any_fg = true;
                    }
                }

                if any_fg {
                    ws.foreground_ancestors.insert(node_id);
                }
                (any_matched, any_fg)
            }
            BoundNode::Box(bound_box) => {
                if let Some(child_id) = bound_box.child {
                    let (cm, cfg) = walk(ws, child_id);
                    if cfg {
                        ws.foreground_ancestors.insert(node_id);
                    }
                    (cm, cfg)
                } else {
                    (false, false)
                }
            }
            BoundNode::Stack(stack) => {
                let mut any_matched = false;
                let mut any_fg = false;
                for item in &stack.children {
                    let (cm, cfg) = walk(ws, item.node);
                    any_matched |= cm;
                    any_fg |= cfg;
                }
                if any_fg {
                    ws.foreground_ancestors.insert(node_id);
                }
                (any_matched, any_fg)
            }
            BoundNode::Row(row) => {
                let mut any_matched = false;
                let mut any_fg = false;
                for item in &row.children {
                    let (cm, cfg) = walk(ws, item.node);
                    any_matched |= cm;
                    any_fg |= cfg;
                }
                if any_fg {
                    ws.foreground_ancestors.insert(node_id);
                }
                (any_matched, any_fg)
            }
            BoundNode::Grid(grid) => {
                let mut any_matched = false;
                let mut any_fg = false;
                match &grid.items {
                    ValidatedGridItems::Pinned(items) => {
                        for item in items {
                            let (cm, cfg) = walk(ws, item.node);
                            any_matched |= cm;
                            any_fg |= cfg;
                        }
                    }
                    ValidatedGridItems::Auto(items) => {
                        for item in items {
                            let (cm, cfg) = walk(ws, item.node);
                            any_matched |= cm;
                            any_fg |= cfg;
                        }
                    }
                }
                if any_fg {
                    ws.foreground_ancestors.insert(node_id);
                }
                (any_matched, any_fg)
            }
            BoundNode::Text(_)
            | BoundNode::List(_)
            | BoundNode::Table(_)
            | BoundNode::Image(_)
            | BoundNode::Chart(_)
            | BoundNode::Rule(_) => (false, false),
        }
    }

    let mut ws = WalkState {
        doc,
        layout,
        active_excluded,
        foreground_roots: IndexSet::new(),
        foreground_ancestors: IndexSet::new(),
        foreground_diagram_connectors: IndexSet::new(),
    };

    if let Some(root_id) = page_root {
        let _ = walk(&mut ws, root_id);
    }

    let has_behind_content = page_root.is_some_and(|root_id| {
        subtree_has_behind_painted_content(
            doc,
            layout,
            root_id,
            states,
            active_excluded,
            &ws.foreground_roots,
            &ws.foreground_diagram_connectors,
        )
    });
    let has_foreground_content =
        !ws.foreground_roots.is_empty() || !ws.foreground_diagram_connectors.is_empty();

    UnmatchedLayerPlan {
        foreground_roots: ws.foreground_roots,
        foreground_ancestors: ws.foreground_ancestors,
        foreground_diagram_connectors: ws.foreground_diagram_connectors,
        has_behind_content,
        has_foreground_content,
    }
}

fn is_compatible_image_fit(fit_a: ImageFit, fit_b: ImageFit) -> bool {
    match (fit_a, fit_b) {
        (ImageFit::Cover, ImageFit::Cover)
        | (ImageFit::Contain, ImageFit::Contain)
        | (ImageFit::Fill, ImageFit::Fill)
        | (ImageFit::Cover, ImageFit::Contain)
        | (ImageFit::Contain, ImageFit::Cover) => true,
        (ImageFit::Fill, ImageFit::Cover | ImageFit::Contain)
        | (ImageFit::Cover | ImageFit::Contain, ImageFit::Fill) => false,
    }
}

/// Collects positive-length (`seg_end > seg_start`) paragraph-local underline segments for one
/// shaped glyph run after applying `line.link_spans` clipping matching `paint_paragraph`.
fn collect_run_underline_segments(
    line: &ShapedLine,
    glyph_run: &ShapedGlyphRun,
    run_link_index: Option<usize>,
) -> Vec<(f32, f32)> {
    let run_start = glyph_run.x.get();
    let run_end = run_start + glyph_run.advance.get();
    let mut out = Vec::new();
    if let Some(link_idx) = run_link_index {
        for span in &line.link_spans {
            if usize::try_from(span.link_index).ok() != Some(link_idx) {
                continue;
            }
            let span_start = span.rect.x().get();
            let span_end = span_start + span.rect.width().get();
            let seg_start = run_start.max(span_start);
            let seg_end = run_end.min(span_end);
            if seg_end > seg_start {
                out.push((seg_start, seg_end));
            }
        }
    } else if run_end > run_start {
        out.push((run_start, run_end));
    }
    out
}

/// Strict structural, glyph, variation, and `link_spans` underline eligibility check for
/// `MorphActorMode::VectorTextDirect`.
fn is_vector_text_direct_eligible(
    text_a: &BoundText,
    para_a: &ShapedParagraph,
    text_b: &BoundText,
    para_b: &ShapedParagraph,
) -> bool {
    if para_a.lines.len() != para_b.lines.len() {
        return false;
    }
    for (line_a, line_b) in para_a.lines.iter().zip(&para_b.lines) {
        if line_a.glyph_runs.len() != line_b.glyph_runs.len() {
            return false;
        }
        for (run_a, run_b) in line_a.glyph_runs.iter().zip(&line_b.glyph_runs) {
            let (Some(idx_a), Some(idx_b)) = (
                usize::try_from(run_a.run_index).ok(),
                usize::try_from(run_b.run_index).ok(),
            ) else {
                return false;
            };
            let (Some(br_a), Some(br_b)) = (text_a.runs.get(idx_a), text_b.runs.get(idx_b)) else {
                return false;
            };
            if run_a.blob_id != run_b.blob_id
                || run_a.face_index != run_b.face_index
                || run_a.font_size != run_b.font_size
                || run_a.variations != run_b.variations
                || run_a.advance != run_b.advance
                || run_a.glyphs.len() != run_b.glyphs.len()
                || br_a.style.underline != br_b.style.underline
            {
                return false;
            }
            for (ga, gb) in run_a.glyphs.iter().zip(&run_b.glyphs) {
                if ga.id != gb.id
                    || ga.x_offset != gb.x_offset
                    || ga.y_offset != gb.y_offset
                    || ga.x_advance != gb.x_advance
                {
                    return false;
                }
            }
            if br_a.style.underline
                && (run_a.underline_thickness.is_positive()
                    || run_b.underline_thickness.is_positive())
            {
                if run_a.underline_thickness != run_b.underline_thickness
                    || run_a.underline_offset != run_b.underline_offset
                {
                    return false;
                }
                let segs_a = collect_run_underline_segments(line_a, run_a, br_a.link_index);
                let segs_b = collect_run_underline_segments(line_b, run_b, br_b.link_index);
                if segs_a.len() != segs_b.len() {
                    return false;
                }
            }
        }
    }
    true
}

#[derive(Debug, Clone, Copy)]
struct TextInkMetrics {
    min_x: f64,
    max_x: f64,
    min_y: f64,
    max_y: f64,
    first_line_h: f64,
}

/// Computes visible typographic ink span and `first_line_h` scale reference in `f64`, matching
/// `extract_span_rects` horizontal visible/RTL hanging-advance handling.
fn compute_text_ink_metrics(
    ox: f32,
    oy: f32,
    paragraph: &ShapedParagraph,
) -> Option<TextInkMetrics> {
    let ox64 = f64::from(ox);
    let oy64 = f64::from(oy);
    let mut min_x = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_y = f64::NEG_INFINITY;
    let mut first_line_h: Option<f64> = None;

    for line in &paragraph.lines {
        if !line.visible_advance.is_positive() {
            continue;
        }
        let mut line_top = f64::INFINITY;
        let mut line_bottom = f64::NEG_INFINITY;
        let mut has_run = false;
        for run in &line.glyph_runs {
            if run.glyphs.is_empty() || !run.font_size.is_positive() {
                continue;
            }
            let by = oy64 + f64::from(run.baseline_y.get());
            let top = by - f64::from(run.ascent.get());
            let bottom = by + f64::from(run.descent.get());
            line_top = line_top.min(top);
            line_bottom = line_bottom.max(bottom);
            has_run = true;
        }
        if !has_run {
            continue;
        }

        let hanging =
            (f64::from(line.advance.get()) - f64::from(line.visible_advance.get())).max(0.0);
        let base_x = ox64 + f64::from(line.offset_x.get());
        let (lx0, lx1) = if paragraph.is_rtl {
            (base_x + hanging, base_x + f64::from(line.advance.get()))
        } else {
            (base_x, base_x + f64::from(line.visible_advance.get()))
        };

        min_x = min_x.min(lx0);
        max_x = max_x.max(lx1);
        min_y = min_y.min(line_top);
        max_y = max_y.max(line_bottom);

        if first_line_h.is_none() {
            let raw_h = line_bottom - line_top;
            let h = if raw_h.is_finite() && raw_h > 0.0 {
                raw_h
            } else {
                f64::from(line.height.get().max(1.0))
            };
            first_line_h = Some(h);
        }
    }

    let flh = first_line_h?;
    if min_x.is_finite() && max_x.is_finite() && min_y.is_finite() && max_y.is_finite() {
        Some(TextInkMetrics {
            min_x,
            max_x,
            min_y,
            max_y,
            first_line_h: flh,
        })
    } else {
        None
    }
}

/// Returns `true` when `paragraph` contains at least one positive-length underlined run/link span.
fn has_rendered_underline(bound_text: &BoundText, paragraph: &ShapedParagraph) -> bool {
    for line in &paragraph.lines {
        for run in &line.glyph_runs {
            if run.glyphs.is_empty()
                || !run.font_size.is_positive()
                || !run.underline_thickness.is_positive()
            {
                continue;
            }
            let Some(run_idx) = usize::try_from(run.run_index).ok() else {
                continue;
            };
            let Some(br) = bound_text.runs.get(run_idx) else {
                continue;
            };
            if br.style.underline
                && !collect_run_underline_segments(line, run, br.link_index).is_empty()
            {
                return true;
            }
        }
    }
    false
}

struct ClassifyActorCtx<'a> {
    doc: &'a BoundDocument,
    layout: &'a LaidOutDocument,
    same_page_size: bool,
    active_from: Option<&'a ValidatedFrameState>,
    active_to: Option<&'a ValidatedFrameState>,
}

/// Classifies a non-elided candidate-active matched pair under the strict `page_pt`-only gate.
fn classify_vector_actor_mode(
    ctx: &ClassifyActorCtx<'_>,
    pair: TopologyPair,
    from_st: EndpointNodeState,
    to_st: EndpointNodeState,
) -> MorphActorMode {
    if !ctx.same_page_size
        || !is_pure_translation(from_st.effective_ts)
        || !is_pure_translation(to_st.effective_ts)
        || !from_st
            .node_stroke_reveal
            .is_none_or(|sr| sr.is_resting_identity())
        || !to_st
            .node_stroke_reveal
            .is_none_or(|sr| sr.is_resting_identity())
    {
        return MorphActorMode::ViewTransition;
    }

    let (Some(from_node), Some(to_node), Some(from_lo), Some(to_lo)) = (
        ctx.doc.node(pair.from_node),
        ctx.doc.node(pair.to_node),
        ctx.layout.node(pair.from_node),
        ctx.layout.node(pair.to_node),
    ) else {
        return MorphActorMode::ViewTransition;
    };

    match &from_node.kind {
        BoundNode::Box(_) => match &to_node.kind {
            BoundNode::Box(_) => MorphActorMode::VectorBox,
            BoundNode::Stack(_)
            | BoundNode::Row(_)
            | BoundNode::Grid(_)
            | BoundNode::Layer(_)
            | BoundNode::Diagram(_)
            | BoundNode::Text(_)
            | BoundNode::List(_)
            | BoundNode::Table(_)
            | BoundNode::Image(_)
            | BoundNode::Chart(_)
            | BoundNode::Rule(_) => MorphActorMode::ViewTransition,
        },
        BoundNode::Image(img_a) => match &to_node.kind {
            BoundNode::Image(img_b) => {
                if img_a.asset_id != img_b.asset_id
                    || !is_compatible_image_fit(img_a.fit, img_b.fit)
                    || ctx.doc.image(img_a.asset_id).is_none()
                {
                    return MorphActorMode::ViewTransition;
                }
                let (
                    LaidOutNodeKind::Image { draw_rect: draw_a },
                    LaidOutNodeKind::Image { draw_rect: draw_b },
                ) = (&from_lo.kind, &to_lo.kind)
                else {
                    return MorphActorMode::ViewTransition;
                };
                if !draw_a.width().is_positive()
                    || !draw_a.height().is_positive()
                    || !draw_b.width().is_positive()
                    || !draw_b.height().is_positive()
                {
                    return MorphActorMode::ViewTransition;
                }
                #[cfg(feature = "svg")]
                {
                    let has_svg_ov_a = ctx
                        .active_from
                        .and_then(|fs| fs.svg_overrides.get(&pair.from_node))
                        .is_some_and(|ov| ov.has_active);
                    let has_svg_ov_b = ctx
                        .active_to
                        .and_then(|fs| fs.svg_overrides.get(&pair.to_node))
                        .is_some_and(|ov| ov.has_active);
                    if has_svg_ov_a || has_svg_ov_b {
                        return MorphActorMode::ViewTransition;
                    }
                }
                MorphActorMode::VectorImage
            }
            BoundNode::Box(_)
            | BoundNode::Stack(_)
            | BoundNode::Row(_)
            | BoundNode::Grid(_)
            | BoundNode::Layer(_)
            | BoundNode::Diagram(_)
            | BoundNode::Text(_)
            | BoundNode::List(_)
            | BoundNode::Table(_)
            | BoundNode::Chart(_)
            | BoundNode::Rule(_) => MorphActorMode::ViewTransition,
        },
        BoundNode::Text(text_a) => match &to_node.kind {
            BoundNode::Text(text_b) => {
                let (LaidOutNodeKind::Text(para_a), LaidOutNodeKind::Text(para_b)) =
                    (&from_lo.kind, &to_lo.kind)
                else {
                    return MorphActorMode::ViewTransition;
                };
                if is_vector_text_direct_eligible(text_a, para_a, text_b, para_b) {
                    return MorphActorMode::VectorTextDirect;
                }
                let ink_a = compute_text_ink_metrics(0.0, 0.0, para_a);
                let ink_b = compute_text_ink_metrics(0.0, 0.0, para_b);
                if (ink_a.is_none() && has_rendered_underline(text_a, para_a))
                    || (ink_b.is_none() && has_rendered_underline(text_b, para_b))
                {
                    return MorphActorMode::ViewTransition;
                }
                MorphActorMode::VectorTextCrossFade
            }
            BoundNode::Box(_)
            | BoundNode::Stack(_)
            | BoundNode::Row(_)
            | BoundNode::Grid(_)
            | BoundNode::Layer(_)
            | BoundNode::Diagram(_)
            | BoundNode::List(_)
            | BoundNode::Table(_)
            | BoundNode::Image(_)
            | BoundNode::Chart(_)
            | BoundNode::Rule(_) => MorphActorMode::ViewTransition,
        },
        BoundNode::Rule(_) => match &to_node.kind {
            BoundNode::Rule(_) => MorphActorMode::VectorRule,
            BoundNode::Box(_)
            | BoundNode::Stack(_)
            | BoundNode::Row(_)
            | BoundNode::Grid(_)
            | BoundNode::Layer(_)
            | BoundNode::Diagram(_)
            | BoundNode::Text(_)
            | BoundNode::List(_)
            | BoundNode::Table(_)
            | BoundNode::Image(_)
            | BoundNode::Chart(_) => MorphActorMode::ViewTransition,
        },
        BoundNode::Chart(_) => match &to_node.kind {
            BoundNode::Chart(_) => {
                let (LaidOutNodeKind::Chart(scene_a), LaidOutNodeKind::Chart(scene_b)) =
                    (&from_lo.kind, &to_lo.kind)
                else {
                    return MorphActorMode::ViewTransition;
                };
                let partial_a = ctx
                    .active_from
                    .and_then(|fs| fs.chart_overrides.get(&pair.from_node))
                    .filter(|ov| ov.has_active)
                    .is_some_and(|ov| {
                        super::morph_chart::chart_has_partial_visible_override(scene_a, ov)
                    });
                let partial_b = ctx
                    .active_to
                    .and_then(|fs| fs.chart_overrides.get(&pair.to_node))
                    .filter(|ov| ov.has_active)
                    .is_some_and(|ov| {
                        super::morph_chart::chart_has_partial_visible_override(scene_b, ov)
                    });
                if partial_a || partial_b {
                    MorphActorMode::ViewTransition
                } else {
                    MorphActorMode::Chart
                }
            }
            BoundNode::Box(_)
            | BoundNode::Stack(_)
            | BoundNode::Row(_)
            | BoundNode::Grid(_)
            | BoundNode::Layer(_)
            | BoundNode::Diagram(_)
            | BoundNode::Text(_)
            | BoundNode::List(_)
            | BoundNode::Table(_)
            | BoundNode::Image(_)
            | BoundNode::Rule(_) => MorphActorMode::ViewTransition,
        },
        BoundNode::Diagram(_) => match &to_node.kind {
            BoundNode::Diagram(_) => {
                let (LaidOutNodeKind::Diagram(_), LaidOutNodeKind::Diagram(_)) =
                    (&from_lo.kind, &to_lo.kind)
                else {
                    return MorphActorMode::ViewTransition;
                };
                MorphActorMode::Diagram
            }
            BoundNode::Box(_)
            | BoundNode::Stack(_)
            | BoundNode::Row(_)
            | BoundNode::Grid(_)
            | BoundNode::Layer(_)
            | BoundNode::Text(_)
            | BoundNode::List(_)
            | BoundNode::Table(_)
            | BoundNode::Image(_)
            | BoundNode::Chart(_)
            | BoundNode::Rule(_) => MorphActorMode::ViewTransition,
        },
        BoundNode::Stack(_)
        | BoundNode::Row(_)
        | BoundNode::Grid(_)
        | BoundNode::Layer(_)
        | BoundNode::List(_)
        | BoundNode::Table(_) => MorphActorMode::ViewTransition,
    }
}

#[cfg(test)]
pub(super) fn resolve_morph_frame_for_test(
    doc: &BoundDocument,
    layout: &LaidOutDocument,
    topology: &MorphTopology,
    from_idx: usize,
    to_idx: usize,
    active_from: Option<&ValidatedFrameState>,
    active_to: Option<&ValidatedFrameState>,
) -> Option<ResolvedMorphFrame> {
    resolve_morph_frame(
        doc,
        layout,
        topology,
        from_idx,
        to_idx,
        active_from,
        active_to,
    )
}

fn collect_diagram_label_roots(laid_out_diagram: &LaidOutDiagram) -> Vec<NodeId> {
    let mut out = Vec::new();
    for conn in &laid_out_diagram.connectors {
        match conn {
            LaidOutConnector::Edge { label_nodes, .. } => {
                out.extend_from_slice(label_nodes);
            }
            LaidOutConnector::Bus {
                trunk_label_nodes,
                branch_label_nodes,
                ..
            } => {
                out.extend_from_slice(trunk_label_nodes);
                for branch_labels in branch_label_nodes {
                    out.extend_from_slice(branch_labels);
                }
            }
        }
    }
    out
}

fn node_has_active_override(fs: &ValidatedFrameState, nid: NodeId) -> bool {
    if fs
        .node_overrides
        .get(&nid)
        .is_some_and(|ov| !ov.is_resting_identity())
    {
        return true;
    }
    if fs.chart_overrides.get(&nid).is_some_and(|ov| ov.has_active) {
        return true;
    }
    if fs.table_overrides.get(&nid).is_some_and(|ov| ov.has_active) {
        return true;
    }
    if fs
        .list_overrides
        .get(&nid)
        .is_some_and(|items| items.values().any(|ov| !ov.is_resting_identity()))
    {
        return true;
    }
    if fs
        .diagram_overrides
        .get(&nid)
        .is_some_and(|ov| ov.has_active)
    {
        return true;
    }
    #[cfg(feature = "svg")]
    if fs.svg_overrides.get(&nid).is_some_and(|ov| ov.has_active) {
        return true;
    }
    false
}

fn subtree_has_unmatched_overrides(
    doc: &BoundDocument,
    layout: &LaidOutDocument,
    root_id: NodeId,
    frame: Option<&ValidatedFrameState>,
    active_excluded: &IndexSet<NodeId>,
) -> bool {
    let Some(fs) = frame else {
        return false;
    };
    fn walk(
        doc: &BoundDocument,
        layout: &LaidOutDocument,
        node_id: NodeId,
        fs: &ValidatedFrameState,
        active_excluded: &IndexSet<NodeId>,
    ) -> bool {
        if active_excluded.contains(&node_id) {
            return false;
        }
        if node_has_active_override(fs, node_id) {
            return true;
        }
        let mut found = false;
        for_each_child_node(doc, layout, node_id, |child_id| {
            if !found && walk(doc, layout, child_id, fs, active_excluded) {
                found = true;
            }
        });
        found
    }
    walk(doc, layout, root_id, fs, active_excluded)
}

/// Returns `true` when `excluded_from` and `excluded_to` differ on `root_id` or any reachable
/// unmatched descendant (stopping without descending into mutually excluded actors).
fn subtree_exclusions_differ(
    doc: &BoundDocument,
    layout: &LaidOutDocument,
    root_id: NodeId,
    excluded_from: &IndexSet<NodeId>,
    excluded_to: &IndexSet<NodeId>,
) -> bool {
    let in_from = excluded_from.contains(&root_id);
    let in_to = excluded_to.contains(&root_id);
    if in_from != in_to {
        return true;
    }
    if in_from {
        return false;
    }
    let mut differs = false;
    for_each_child_node(doc, layout, root_id, |child_id| {
        if !differs && subtree_exclusions_differ(doc, layout, child_id, excluded_from, excluded_to)
        {
            differs = true;
        }
    });
    differs
}

fn resolve_morph_frame(
    doc: &BoundDocument,
    layout: &LaidOutDocument,
    topology: &MorphTopology,
    from_idx: usize,
    to_idx: usize,
    active_from: Option<&ValidatedFrameState>,
    active_to: Option<&ValidatedFrameState>,
) -> Option<ResolvedMorphFrame> {
    if topology.pairs.is_empty()
        || topology.from_matched.is_empty()
        || topology.to_matched.is_empty()
    {
        return None;
    }

    let (Some(from_page), Some(to_page)) = (doc.pages.get(from_idx), doc.pages.get(to_idx)) else {
        return None;
    };
    let same_page_size = from_page.size == to_page.size;
    let same_page_idx = from_idx == to_idx;

    let (from_states, from_clip_arena) =
        propagate_endpoint_states(doc, layout, from_page.root, active_from);
    let (to_states, to_clip_arena) =
        propagate_endpoint_states(doc, layout, to_page.root, active_to);

    let classify_ctx = ClassifyActorCtx {
        doc,
        layout,
        same_page_size,
        active_from,
        active_to,
    };

    let mut candidate_from = IndexSet::new();
    let mut candidate_to = IndexSet::new();
    let mut candidate_pairs: Vec<(TopologyPair, EndpointNodeState, EndpointNodeState)> = Vec::new();
    let mut active_vector_diagrams: IndexSet<(NodeId, NodeId)> = IndexSet::new();

    // Pass A: activate `ExplicitPair` / `ExplicitId` pairs and identify active `Diagram` scopes.
    for &pair in &topology.pairs {
        match pair.origin {
            MorphPairOrigin::ExplicitPair | MorphPairOrigin::ExplicitId => {}
            MorphPairOrigin::DiagramScoped { .. } => continue,
        }
        let (Some(&from_st), Some(&to_st)) = (
            from_states.get(&pair.from_node),
            to_states.get(&pair.to_node),
        ) else {
            continue;
        };
        if is_endpoint_hidden(from_st) || is_endpoint_hidden(to_st) {
            continue;
        }
        candidate_from.insert(pair.from_node);
        candidate_to.insert(pair.to_node);
        candidate_pairs.push((pair, from_st, to_st));
        if classify_vector_actor_mode(&classify_ctx, pair, from_st, to_st)
            == MorphActorMode::Diagram
        {
            active_vector_diagrams.insert((pair.from_node, pair.to_node));
        }
    }

    // Pass B: activate `DiagramScoped` pairs strictly when their owning `Diagram` is an active
    // `MorphActorMode::Diagram` and both endpoints are visible.
    if !active_vector_diagrams.is_empty() {
        for &pair in &topology.pairs {
            let (from_diagram, to_diagram) = match pair.origin {
                MorphPairOrigin::DiagramScoped {
                    from_diagram,
                    to_diagram,
                } => (from_diagram, to_diagram),
                MorphPairOrigin::ExplicitPair | MorphPairOrigin::ExplicitId => continue,
            };
            if !active_vector_diagrams.contains(&(from_diagram, to_diagram)) {
                continue;
            }
            let (Some(&from_st), Some(&to_st)) = (
                from_states.get(&pair.from_node),
                to_states.get(&pair.to_node),
            ) else {
                continue;
            };
            if is_endpoint_hidden(from_st) || is_endpoint_hidden(to_st) {
                continue;
            }
            candidate_from.insert(pair.from_node);
            candidate_to.insert(pair.to_node);
            candidate_pairs.push((pair, from_st, to_st));
        }
        candidate_pairs.sort_by_key(|(pair, _, _)| pair.to_node);
    }

    if candidate_pairs.is_empty() {
        return None;
    }

    let mut preliminary: Vec<(
        TopologyPair,
        EndpointNodeState,
        EndpointNodeState,
        MorphActorMode,
    )> = Vec::with_capacity(candidate_pairs.len());
    let mut active_excluded_from = IndexSet::new();
    let mut active_excluded_to = IndexSet::new();

    for (pair, from_st, to_st) in candidate_pairs {
        let mode = if is_layout_wrapper(doc, pair.from_node)
            && is_layout_wrapper(doc, pair.to_node)
            && !has_unmatched_painted_descendant(
                doc,
                layout,
                pair.from_node,
                &from_states,
                &candidate_from,
            )
            && !has_unmatched_painted_descendant(
                doc,
                layout,
                pair.to_node,
                &to_states,
                &candidate_to,
            ) {
            MorphActorMode::ElidedWrapper
        } else {
            classify_vector_actor_mode(&classify_ctx, pair, from_st, to_st)
        };

        if mode != MorphActorMode::ElidedWrapper {
            active_excluded_from.insert(pair.from_node);
            active_excluded_to.insert(pair.to_node);
        }
        preliminary.push((pair, from_st, to_st, mode));
    }

    if active_excluded_to.is_empty() {
        return None;
    }

    let exclusions_differ = same_page_idx && active_excluded_from != active_excluded_to;
    let mut actors_by_to_node = IndexMap::with_capacity(preliminary.len());
    let mut diagram_plans: IndexMap<NodeId, DiagramActorPlan> = IndexMap::new();
    for (pair, from_state, to_state, mode) in preliminary {
        let split_box_around_descendants = mode != MorphActorMode::ElidedWrapper
            && has_strict_descendant_in(doc, layout, pair.to_node, &active_excluded_to)
            && (is_stroked_box(doc, pair.from_node) || is_stroked_box(doc, pair.to_node));
        let (has_unmatched_interior_from, has_unmatched_interior_to) =
            if mode == MorphActorMode::VectorBox {
                (
                    has_unmatched_painted_descendant(
                        doc,
                        layout,
                        pair.from_node,
                        &from_states,
                        &active_excluded_from,
                    ),
                    has_unmatched_painted_descendant(
                        doc,
                        layout,
                        pair.to_node,
                        &to_states,
                        &active_excluded_to,
                    ),
                )
            } else {
                (false, false)
            };

        if mode == MorphActorMode::Diagram
            && let (Some(bn_a), Some(bn_b), Some(lo_a), Some(lo_b)) = (
                doc.node(pair.from_node),
                doc.node(pair.to_node),
                layout.node(pair.from_node),
                layout.node(pair.to_node),
            )
            && let (
                BoundNode::Diagram(diag_a),
                BoundNode::Diagram(diag_b),
                LaidOutNodeKind::Diagram(laid_a),
                LaidOutNodeKind::Diagram(laid_b),
            ) = (&bn_a.kind, &bn_b.kind, &lo_a.kind, &lo_b.kind)
        {
            let same_diag_node = same_page_idx && pair.from_node == pair.to_node;
            let child_plan_from = classify_unmatched_layers(
                doc,
                layout,
                Some(diag_a.child),
                &from_states,
                &active_excluded_from,
            );
            let child_plan_to = classify_unmatched_layers(
                doc,
                layout,
                Some(diag_b.child),
                &to_states,
                &active_excluded_to,
            );
            let child_has_unmatched_ov = same_diag_node
                && (subtree_has_unmatched_overrides(
                    doc,
                    layout,
                    diag_a.child,
                    active_from,
                    &active_excluded_from,
                ) || subtree_has_unmatched_overrides(
                    doc,
                    layout,
                    diag_b.child,
                    active_to,
                    &active_excluded_to,
                ) || (exclusions_differ
                    && subtree_exclusions_differ(
                        doc,
                        layout,
                        diag_a.child,
                        &active_excluded_from,
                        &active_excluded_to,
                    )));

            let mut label_plans_from = IndexMap::new();
            let mut label_plans_to = IndexMap::new();
            let mut labels_have_unmatched_ov = false;

            for lbl_id in collect_diagram_label_roots(laid_a) {
                if same_diag_node
                    && !labels_have_unmatched_ov
                    && exclusions_differ
                    && subtree_exclusions_differ(
                        doc,
                        layout,
                        lbl_id,
                        &active_excluded_from,
                        &active_excluded_to,
                    )
                {
                    labels_have_unmatched_ov = true;
                }
                if active_excluded_from.contains(&lbl_id) {
                    continue;
                }
                if same_diag_node
                    && !labels_have_unmatched_ov
                    && subtree_has_unmatched_overrides(
                        doc,
                        layout,
                        lbl_id,
                        active_from,
                        &active_excluded_from,
                    )
                {
                    labels_have_unmatched_ov = true;
                }
                label_plans_from.insert(
                    lbl_id,
                    classify_unmatched_layers(
                        doc,
                        layout,
                        Some(lbl_id),
                        &from_states,
                        &active_excluded_from,
                    ),
                );
            }
            for lbl_id in collect_diagram_label_roots(laid_b) {
                if active_excluded_to.contains(&lbl_id) {
                    continue;
                }
                if same_diag_node
                    && !labels_have_unmatched_ov
                    && subtree_has_unmatched_overrides(
                        doc,
                        layout,
                        lbl_id,
                        active_to,
                        &active_excluded_to,
                    )
                {
                    labels_have_unmatched_ov = true;
                }
                label_plans_to.insert(
                    lbl_id,
                    classify_unmatched_layers(
                        doc,
                        layout,
                        Some(lbl_id),
                        &to_states,
                        &active_excluded_to,
                    ),
                );
            }

            diagram_plans.insert(
                pair.to_node,
                DiagramActorPlan {
                    child_plan_from,
                    child_plan_to,
                    child_has_unmatched_ov,
                    label_plans_from,
                    label_plans_to,
                    labels_have_unmatched_ov,
                },
            );
        }

        actors_by_to_node.insert(
            pair.to_node,
            ResolvedMorphActor {
                from_node: pair.from_node,
                to_node: pair.to_node,
                from_state,
                to_state,
                mode,
                split_box_around_descendants,
                has_unmatched_interior_from,
                has_unmatched_interior_to,
            },
        );
    }

    let plan_from = classify_unmatched_layers(
        doc,
        layout,
        from_page.root,
        &from_states,
        &active_excluded_from,
    );
    let plan_to =
        classify_unmatched_layers(doc, layout, to_page.root, &to_states, &active_excluded_to);

    Some(ResolvedMorphFrame {
        actors_by_to_node,
        active_excluded_from,
        active_excluded_to,
        from_clip_arena,
        to_clip_arena,
        plan_from,
        plan_to,
        diagram_plans,
    })
}

/// Interpolates endpoint cameras for same-size pages using the exact `f64` reciprocal-zoom
/// optical dolly formula matching `ts/src/video/timeline/camera.ts`.
fn interpolate_camera(
    page_size: Size,
    viewport_px: (f64, f64),
    from_cam: Option<&ValidatedCamera>,
    to_cam: Option<&ValidatedCamera>,
    progress: f32,
) -> Result<Option<ValidatedCamera>, F10Error> {
    let from_active = from_cam.filter(|cam| !cam.is_identity_view);
    let to_active = to_cam.filter(|cam| !cam.is_identity_view);
    if from_active.is_none() && to_active.is_none() {
        return Ok(None);
    }

    let metrics = CameraViewportMetrics::from_page_and_viewport(page_size, viewport_px)?;
    let (ax, ay, az) = from_active.map_or((metrics.rest_x0, metrics.rest_y0, 1.0_f64), |c| {
        (c.view_x, c.view_y, c.zoom)
    });
    let (bx, by, bz) = to_active.map_or((metrics.rest_x0, metrics.rest_y0, 1.0_f64), |c| {
        (c.view_x, c.view_y, c.zoom)
    });

    let p = f64::from(progress);
    let (zoom, alpha) = if (bz - az).abs() <= 1e-12 * az.max(bz) {
        (az, p)
    } else {
        let log_ratio = (bz / az).ln();
        let zoom = az * (p * log_ratio).exp();
        let alpha = if log_ratio.abs() <= 1e-7 {
            p
        } else {
            (-p * log_ratio).exp_m1() / (-log_ratio).exp_m1()
        };
        (zoom, alpha)
    };

    if !zoom.is_finite() || zoom <= 1.0 + 1e-9 {
        return Ok(None);
    }

    let eff_scale = metrics.rest_scale * zoom;
    let vw = metrics.vw_rest / zoom;
    let vh = metrics.vh_rest / zoom;
    let max_vx = (metrics.rest_x1 - vw).max(metrics.rest_x0);
    let max_vy = (metrics.rest_y1 - vh).max(metrics.rest_y0);
    let view_x = normalize_f64_zero((ax + (bx - ax) * alpha).clamp(metrics.rest_x0, max_vx));
    let view_y = normalize_f64_zero((ay + (by - ay) * alpha).clamp(metrics.rest_y0, max_vy));

    Ok(Some(ValidatedCamera {
        view_x,
        view_y,
        zoom: normalize_f64_zero(zoom),
        eff_scale,
        is_identity_view: false,
    }))
}

/// Interpolates optional MediaBox clip rects across differing-size `Canvas` pages in `f64`.
pub(super) fn interpolate_mediabox_clip(
    clip_a: Option<[f32; 4]>,
    clip_b: Option<[f32; 4]>,
    canvas_w: f32,
    canvas_h: f32,
    progress: f32,
) -> Option<[f32; 4]> {
    if clip_a.is_none() && clip_b.is_none() {
        return None;
    }
    let cw = f64::from(canvas_w);
    let ch = f64::from(canvas_h);
    let to_xyxy = |rect: Option<[f32; 4]>| -> [f64; 4] {
        match rect {
            None => [0.0, 0.0, cw, ch],
            Some([x, y, w, h]) => [
                f64::from(x),
                f64::from(y),
                f64::from(x) + f64::from(w),
                f64::from(y) + f64::from(h),
            ],
        }
    };
    let [ax0, ay0, ax1, ay1] = to_xyxy(clip_a);
    let [bx0, by0, bx1, by1] = to_xyxy(clip_b);
    let p = f64::from(progress);
    let x0 = ax0 + (bx0 - ax0) * p;
    let y0 = ay0 + (by0 - ay0) * p;
    let x1 = ax1 + (bx1 - ax1) * p;
    let y1 = ay1 + (by1 - ay1) * p;

    if x0 <= 1e-6 && y0 <= 1e-6 && x1 >= cw - 1e-6 && y1 >= ch - 1e-6 {
        return None;
    }
    Some([
        x0 as f32,
        y0 as f32,
        (x1 - x0).max(0.0) as f32,
        (y1 - y0).max(0.0) as f32,
    ])
}

fn solid_page_fill_over_white(fill: Option<&BoundFill>) -> Option<Rgba> {
    match fill {
        None => Some(Rgba {
            r: 255,
            g: 255,
            b: 255,
            a: 255,
        }),
        Some(BoundFill::Solid(rgba)) => Some(preblend_rgba_over_white(*rgba)),
        Some(BoundFill::LinearGradient { .. }) => None,
    }
}

fn has_unmatched_overrides(
    frame: Option<&ValidatedFrameState>,
    active_excluded: &IndexSet<NodeId>,
) -> bool {
    let Some(fs) = frame else {
        return false;
    };
    if fs
        .node_overrides
        .iter()
        .any(|(nid, ov)| !active_excluded.contains(nid) && !ov.is_resting_identity())
    {
        return true;
    }
    if fs
        .chart_overrides
        .iter()
        .any(|(nid, ov)| !active_excluded.contains(nid) && ov.has_active)
    {
        return true;
    }
    if fs
        .table_overrides
        .iter()
        .any(|(nid, ov)| !active_excluded.contains(nid) && ov.has_active)
    {
        return true;
    }
    if fs.list_overrides.iter().any(|(nid, items)| {
        !active_excluded.contains(nid) && items.values().any(|ov| !ov.is_resting_identity())
    }) {
        return true;
    }
    if fs
        .diagram_overrides
        .iter()
        .any(|(nid, ov)| !active_excluded.contains(nid) && ov.has_active)
    {
        return true;
    }
    #[cfg(feature = "svg")]
    if fs
        .svg_overrides
        .iter()
        .any(|(nid, ov)| !active_excluded.contains(nid) && ov.has_active)
    {
        return true;
    }
    false
}

fn blit_pixmap_clipped(
    dst: &mut Pixmap,
    mask_pool: &mut MaskPool,
    src: &Pixmap,
    opacity: f32,
    mediabox_clip_rect: Option<[f32; 4]>,
) -> Result<(), F10Error> {
    let paint = PixmapPaint {
        opacity,
        blend_mode: BlendMode::SourceOver,
        quality: FilterQuality::Nearest,
    };
    if let Some([cx, cy, cw, ch]) = mediabox_clip_rect {
        let Some(clip_path) = rounded_rect_path(cx, cy, cw, ch, 0.0) else {
            return Ok(());
        };
        let mut mask = mask_pool.acquire(dst.width(), dst.height())?;
        mask.fill_path(&clip_path, FillRule::Winding, true, Transform::identity());
        dst.draw_pixmap(
            0,
            0,
            src.as_ref(),
            &paint,
            Transform::identity(),
            Some(&mask),
        );
        mask_pool.release(mask);
    } else {
        dst.draw_pixmap(0, 0, src.as_ref(), &paint, Transform::identity(), None);
    }
    Ok(())
}

struct UnmatchedPassDrawParams<'a> {
    inner: &'a CompiledInner,
    page_idx: usize,
    root_id: NodeId,
    frame: Option<&'a ValidatedFrameState>,
    vp: ResolvedPageViewport,
    proj: &'a ResolvedCameraProjection,
    pass: UnmatchedPass,
    excluded: &'a IndexSet<NodeId>,
    plan: &'a UnmatchedLayerPlan,
}

fn paint_unmatched_pass_onto_pixmap(
    caches: &mut RasterCaches,
    pixmap: &mut Pixmap,
    apply_mediabox_clip: bool,
    params: &UnmatchedPassDrawParams<'_>,
) -> Result<(), F10Error> {
    let mut target = RenderTarget::with_transform(
        pixmap,
        &mut caches.mask_pool,
        params.vp.scale,
        params.proj.pass1_ts,
        !params.proj.has_camera_zoom,
    );
    let paint_result = {
        let mut ctx = RasterContext {
            inner: params.inner,
            page_idx: params.page_idx,
            glyph_cache: &mut caches.glyph_cache,
            raster_images: &mut caches.raster_images,
            chart_texts: &mut caches.chart_texts,
            dashed_paths: &mut caches.dashed_paths,
            frame: params.frame,
            morph_paint: Some(MorphPaintMode::Unmatched(UnmatchedPassFilter {
                pass: params.pass,
                excluded: params.excluded,
                foreground_roots: &params.plan.foreground_roots,
                foreground_ancestors: &params.plan.foreground_ancestors,
                foreground_diagram_connectors: &params.plan.foreground_diagram_connectors,
            })),
            morph_in_foreground: false,
        };

        if apply_mediabox_clip && let Some([cx, cy, cw, ch]) = params.proj.mediabox_clip_rect {
            if let Some(clip_path) = rounded_rect_path(cx, cy, cw, ch, 0.0) {
                target.with_clip_path(&clip_path, FillRule::Winding, Transform::identity(), |t| {
                    ctx.paint_node(t, params.root_id)
                })
            } else {
                Ok(())
            }
        } else {
            ctx.paint_node(&mut target, params.root_id)
        }
    };
    target.finish();
    paint_result
}

struct UnmatchedLayerPassParams<'a> {
    pass: UnmatchedPass,
    same_page_idx: bool,
    unmatched_ov: bool,
    from_idx: usize,
    to_idx: usize,
    from_root: Option<NodeId>,
    to_root: Option<NodeId>,
    active_from: Option<&'a ValidatedFrameState>,
    active_to: Option<&'a ValidatedFrameState>,
    vp_from: ResolvedPageViewport,
    vp_to: ResolvedPageViewport,
    proj_a: &'a ResolvedCameraProjection,
    proj_b: &'a ResolvedCameraProjection,
    resolved: &'a ResolvedMorphFrame,
    alpha_a: f32,
    alpha_b: f32,
    progress: f32,
    target_w: u32,
    target_h: u32,
}

fn paint_unmatched_layer_pass(
    inner: &CompiledInner,
    caches: &mut RasterCaches,
    dst: &mut Pixmap,
    transition_from_pixmap: &mut Option<Pixmap>,
    transition_to_pixmap: &mut Option<Pixmap>,
    params: &UnmatchedLayerPassParams<'_>,
) -> Result<(), F10Error> {
    let has_a = match params.pass {
        UnmatchedPass::Behind => params.resolved.plan_from.has_behind_content,
        UnmatchedPass::Foreground => params.resolved.plan_from.has_foreground_content,
    };
    let has_b = match params.pass {
        UnmatchedPass::Behind => params.resolved.plan_to.has_behind_content,
        UnmatchedPass::Foreground => params.resolved.plan_to.has_foreground_content,
    };

    if params.same_page_idx {
        if !has_a && !has_b {
            return Ok(());
        }
        let Some(root_id) = params.from_root else {
            return Ok(());
        };
        if !params.unmatched_ov {
            let draw_params = UnmatchedPassDrawParams {
                inner,
                page_idx: params.from_idx,
                root_id,
                frame: None,
                vp: params.vp_from,
                proj: params.proj_a,
                pass: params.pass,
                excluded: &params.resolved.active_excluded_from,
                plan: &params.resolved.plan_from,
            };
            return paint_unmatched_pass_onto_pixmap(caches, dst, true, &draw_params);
        }

        ensure_pixmap_size(
            transition_from_pixmap,
            params.target_w,
            params.target_h,
            "morph same-page from scratch",
        )?;
        ensure_pixmap_size(
            transition_to_pixmap,
            params.target_w,
            params.target_h,
            "morph same-page to scratch",
        )?;
        let (Some(from_pm), Some(to_pm)) = (
            transition_from_pixmap.as_mut(),
            transition_to_pixmap.as_mut(),
        ) else {
            return Err(F10Error::RasterEmitFailed {
                reason: "missing morph same-page unmatched scratch pixmaps".to_owned(),
            });
        };

        from_pm.fill(Color::TRANSPARENT);
        let draw_a = UnmatchedPassDrawParams {
            inner,
            page_idx: params.from_idx,
            root_id,
            frame: params.active_from,
            vp: params.vp_from,
            proj: params.proj_a,
            pass: params.pass,
            excluded: &params.resolved.active_excluded_from,
            plan: &params.resolved.plan_from,
        };
        paint_unmatched_pass_onto_pixmap(caches, from_pm, false, &draw_a)?;

        to_pm.fill(Color::TRANSPARENT);
        let draw_b = UnmatchedPassDrawParams {
            inner,
            page_idx: params.to_idx,
            root_id,
            frame: params.active_to,
            vp: params.vp_to,
            proj: params.proj_b,
            pass: params.pass,
            excluded: &params.resolved.active_excluded_to,
            plan: &params.resolved.plan_to,
        };
        paint_unmatched_pass_onto_pixmap(caches, to_pm, false, &draw_b)?;

        blend_pixmaps_premultiplied_in_place(from_pm, to_pm, params.progress);
        return blit_pixmap_clipped(
            dst,
            &mut caches.mask_pool,
            from_pm,
            1.0,
            params.proj_a.mediabox_clip_rect,
        );
    }

    if params.alpha_a > 0.0
        && has_a
        && let Some(root_id) = params.from_root
    {
        ensure_pixmap_size(
            transition_from_pixmap,
            params.target_w,
            params.target_h,
            "morph unmatched scratch",
        )?;
        let Some(scratch_pm) = transition_from_pixmap.as_mut() else {
            return Err(F10Error::RasterEmitFailed {
                reason: "missing morph unmatched scratch pixmap".to_owned(),
            });
        };
        scratch_pm.fill(Color::TRANSPARENT);
        let draw_a = UnmatchedPassDrawParams {
            inner,
            page_idx: params.from_idx,
            root_id,
            frame: params.active_from,
            vp: params.vp_from,
            proj: params.proj_a,
            pass: params.pass,
            excluded: &params.resolved.active_excluded_from,
            plan: &params.resolved.plan_from,
        };
        paint_unmatched_pass_onto_pixmap(caches, scratch_pm, false, &draw_a)?;
        blit_pixmap_clipped(
            dst,
            &mut caches.mask_pool,
            scratch_pm,
            params.alpha_a,
            params.proj_a.mediabox_clip_rect,
        )?;
    }

    if params.alpha_b > 0.0
        && has_b
        && let Some(root_id) = params.to_root
    {
        ensure_pixmap_size(
            transition_from_pixmap,
            params.target_w,
            params.target_h,
            "morph unmatched scratch",
        )?;
        let Some(scratch_pm) = transition_from_pixmap.as_mut() else {
            return Err(F10Error::RasterEmitFailed {
                reason: "missing morph unmatched scratch pixmap".to_owned(),
            });
        };
        scratch_pm.fill(Color::TRANSPARENT);
        let draw_b = UnmatchedPassDrawParams {
            inner,
            page_idx: params.to_idx,
            root_id,
            frame: params.active_to,
            vp: params.vp_to,
            proj: params.proj_b,
            pass: params.pass,
            excluded: &params.resolved.active_excluded_to,
            plan: &params.resolved.plan_to,
        };
        paint_unmatched_pass_onto_pixmap(caches, scratch_pm, false, &draw_b)?;
        blit_pixmap_clipped(
            dst,
            &mut caches.mask_pool,
            scratch_pm,
            params.alpha_b,
            params.proj_b.mediabox_clip_rect,
        )?;
    }

    Ok(())
}

fn render_view_transition_actor(
    dst_target: &mut RenderTarget<'_>,
    env: &mut MorphActorDrawEnv<'_>,
    actor: ResolvedMorphActor,
    root_box_part: BoxPaintPart,
) -> Result<(), F10Error> {
    let (Some(laid_out_a), Some(laid_out_b)) = (
        env.inner.layout.node(actor.from_node),
        env.inner.layout.node(actor.to_node),
    ) else {
        return Ok(());
    };

    let rect_a = rect_to_bbox(laid_out_a.rect);
    let rect_b = rect_to_bbox(laid_out_b.rect);

    let full_ts_a = env.endpoint_ts_a.pre_concat(actor.from_state.effective_ts);
    let full_ts_b = env.endpoint_ts_b.pre_concat(actor.to_state.effective_ts);
    let (Some([ax0, ay0, ax1, ay1]), Some([bx0, by0, bx1, by1])) = (
        transform_bbox_corners(full_ts_a, rect_a),
        transform_bbox_corners(full_ts_b, rect_b),
    ) else {
        return Ok(());
    };

    let aw = ax1 - ax0;
    let ah = ay1 - ay0;
    let bw = bx1 - bx0;
    let bh = by1 - by0;
    if !aw.is_finite()
        || !ah.is_finite()
        || !bw.is_finite()
        || !bh.is_finite()
        || aw <= 0.0
        || ah <= 0.0
        || bw <= 0.0
        || bh <= 0.0
    {
        return Ok(());
    }

    let p = f64::from(env.progress);
    let rx0 = f64::from(ax0) + (f64::from(bx0) - f64::from(ax0)) * p;
    let ry0 = f64::from(ay0) + (f64::from(by0) - f64::from(ay0)) * p;
    let rx1 = f64::from(ax1) + (f64::from(bx1) - f64::from(ax1)) * p;
    let ry1 = f64::from(ay1) + (f64::from(by1) - f64::from(ay1)) * p;
    let rw = rx1 - rx0;
    let rh = ry1 - ry0;
    if !rx0.is_finite()
        || !ry0.is_finite()
        || !rw.is_finite()
        || !rh.is_finite()
        || rw <= 0.0
        || rh <= 0.0
    {
        return Ok(());
    }

    let map_a = Transform::from_translate(rx0 as f32, ry0 as f32)
        .pre_scale((rw / f64::from(aw)) as f32, (rh / f64::from(ah)) as f32)
        .pre_translate(-ax0, -ay0);
    let map_b = Transform::from_translate(rx0 as f32, ry0 as f32)
        .pre_scale((rw / f64::from(bw)) as f32, (rh / f64::from(bh)) as f32)
        .pre_translate(-bx0, -by0);
    if !map_a.is_finite() || !map_b.is_finite() {
        return Ok(());
    }

    let subtree_bbox_a = if root_box_part == BoxPaintPart::StrokeOnly {
        rect_a
    } else {
        compute_subtree_bounds_excluding(
            &env.inner.doc,
            &env.inner.layout,
            actor.from_node,
            env.active_from,
            Some(env.active_excluded_from),
        )
        .unwrap_or(rect_a)
    };
    let subtree_bbox_b = if root_box_part == BoxPaintPart::StrokeOnly {
        rect_b
    } else {
        compute_subtree_bounds_excluding(
            &env.inner.doc,
            &env.inner.layout,
            actor.to_node,
            env.active_to,
            Some(env.active_excluded_to),
        )
        .unwrap_or(rect_b)
    };

    let bounds_ts_a = map_a.pre_concat(full_ts_a);
    let bounds_ts_b = map_b.pre_concat(full_ts_b);
    let (Some(px_a), Some(px_b)) = (
        transform_bbox_corners(bounds_ts_a, subtree_bbox_a),
        transform_bbox_corners(bounds_ts_b, subtree_bbox_b),
    ) else {
        return Ok(());
    };

    let px_min_x = px_a[0].min(px_b[0]);
    let px_min_y = px_a[1].min(px_b[1]);
    let px_max_x = px_a[2].max(px_b[2]);
    let px_max_y = px_a[3].max(px_b[3]);

    let Some((lx0, ly0, lw, lh)) =
        allocate_tight_actor_rect(dst_target, [px_min_x, px_min_y, px_max_x, px_max_y])?
    else {
        return Ok(());
    };

    let mut pm_a = Pixmap::new(lw, lh).ok_or_else(|| F10Error::RasterEmitFailed {
        reason: format!("failed to allocate morph actor layer A ({lw}x{lh})"),
    })?;
    let mut pm_b = Pixmap::new(lw, lh).ok_or_else(|| F10Error::RasterEmitFailed {
        reason: format!("failed to allocate morph actor layer B ({lw}x{lh})"),
    })?;

    // Render `from_node` into transparent `pm_a` without outer MediaBox clip.
    let child_ts_a = Transform::from_translate(-(lx0 as f32), -(ly0 as f32))
        .pre_concat(map_a)
        .pre_concat(env.endpoint_ts_a)
        .pre_concat(actor.from_state.ancestor_ts);
    {
        let mut target_a = RenderTarget::with_transform(
            &mut pm_a,
            dst_target.mask_pool,
            env.vp_from.scale,
            child_ts_a,
            false,
        );
        let res = {
            let mut ctx_a = RasterContext {
                inner: env.inner,
                page_idx: env.from_idx,
                glyph_cache: env.glyph_cache,
                raster_images: env.raster_images,
                chart_texts: env.chart_texts,
                dashed_paths: env.dashed_paths,
                frame: env.active_from,
                morph_paint: Some(MorphPaintMode::Actor(ActorRenderFilter {
                    actor_root: actor.from_node,
                    excluded: env.active_excluded_from,
                    root_box_part,
                })),
                morph_in_foreground: false,
            };
            ctx_a.paint_node(&mut target_a, actor.from_node)
        };
        target_a.finish();
        res?;
    }
    if actor.from_state.ancestor_opacity < 1.0 {
        scale_pixmap_premultiplied(&mut pm_a, actor.from_state.ancestor_opacity);
    }

    // Render `to_node` into transparent `pm_b` without outer MediaBox clip.
    let child_ts_b = Transform::from_translate(-(lx0 as f32), -(ly0 as f32))
        .pre_concat(map_b)
        .pre_concat(env.endpoint_ts_b)
        .pre_concat(actor.to_state.ancestor_ts);
    {
        let mut target_b = RenderTarget::with_transform(
            &mut pm_b,
            dst_target.mask_pool,
            env.vp_to.scale,
            child_ts_b,
            false,
        );
        let res = {
            let mut ctx_b = RasterContext {
                inner: env.inner,
                page_idx: env.to_idx,
                glyph_cache: env.glyph_cache,
                raster_images: env.raster_images,
                chart_texts: env.chart_texts,
                dashed_paths: env.dashed_paths,
                frame: env.active_to,
                morph_paint: Some(MorphPaintMode::Actor(ActorRenderFilter {
                    actor_root: actor.to_node,
                    excluded: env.active_excluded_to,
                    root_box_part,
                })),
                morph_in_foreground: false,
            };
            ctx_b.paint_node(&mut target_b, actor.to_node)
        };
        target_b.finish();
        res?;
    }
    if actor.to_state.ancestor_opacity < 1.0 {
        scale_pixmap_premultiplied(&mut pm_b, actor.to_state.ancestor_opacity);
    }

    blend_pixmaps_premultiplied_in_place(&mut pm_a, &pm_b, env.progress);

    let blit_paint = PixmapPaint {
        opacity: 1.0,
        blend_mode: BlendMode::SourceOver,
        quality: FilterQuality::Nearest,
    };
    dst_target.pixmap.draw_pixmap(
        lx0,
        ly0,
        pm_a.as_ref(),
        &blit_paint,
        Transform::identity(),
        dst_target.clips.active(),
    );
    Ok(())
}

fn shifted_rule_segment(
    rule: &BoundRule,
    rect: Rect,
    ts: Transform,
) -> Option<((f64, f64), (f64, f64))> {
    let x = f64::from(rect.x().get()) + f64::from(ts.tx);
    let y = f64::from(rect.y().get()) + f64::from(ts.ty);
    let w = f64::from(rect.width().get());
    let h = f64::from(rect.height().get());
    match rule.direction {
        Direction::Horizontal => {
            if w <= 0.0 {
                return None;
            }
            let y_mid = y + h * 0.5;
            Some(((x, y_mid), (x + w, y_mid)))
        }
        Direction::Vertical => {
            if h <= 0.0 {
                return None;
            }
            let x_mid = x + w * 0.5;
            Some(((x_mid, y), (x_mid, y + h)))
        }
    }
}

fn text_tight_resting_bbox(bound_text: &BoundText, para: &ShapedParagraph, rect: Rect) -> [f32; 4] {
    let ox = rect.x().get();
    let oy = rect.y().get();
    let mut bbox: Option<[f32; 4]> = compute_text_ink_metrics(ox, oy, para).map(|m| {
        [
            m.min_x as f32,
            m.min_y as f32,
            m.max_x as f32,
            m.max_y as f32,
        ]
    });

    for line in &para.lines {
        for run in &line.glyph_runs {
            if run.glyphs.is_empty()
                || !run.font_size.is_positive()
                || !run.underline_thickness.is_positive()
            {
                continue;
            }
            let Some(run_idx) = usize::try_from(run.run_index).ok() else {
                continue;
            };
            let Some(br) = bound_text.runs.get(run_idx) else {
                continue;
            };
            if !br.style.underline {
                continue;
            }
            let ul_y = oy + run.baseline_y.get() + run.underline_offset.get();
            let half_t = run.underline_thickness.get() * 0.5;
            for (seg_start, seg_end) in collect_run_underline_segments(line, run, br.link_index) {
                let seg_bbox = [ox + seg_start, ul_y - half_t, ox + seg_end, ul_y + half_t];
                bbox = Some(match bbox {
                    Some(prev) => union_bbox(prev, seg_bbox),
                    None => seg_bbox,
                });
            }
        }
    }

    bbox.unwrap_or_else(|| rect_to_bbox(rect))
}

fn actor_tight_endpoint_bbox(
    doc: &BoundDocument,
    layout: &LaidOutDocument,
    node_id: NodeId,
    frame: Option<&ValidatedFrameState>,
    excluded: &IndexSet<NodeId>,
    effective_ts: Transform,
) -> Option<[f32; 4]> {
    let (Some(bound_node), Some(laid_out)) = (doc.node(node_id), layout.node(node_id)) else {
        return None;
    };
    let resting = match &bound_node.kind {
        BoundNode::Text(bound_text) => match &laid_out.kind {
            LaidOutNodeKind::Text(para) => text_tight_resting_bbox(bound_text, para, laid_out.rect),
            LaidOutNodeKind::Box { .. }
            | LaidOutNodeKind::Stack
            | LaidOutNodeKind::Row
            | LaidOutNodeKind::Grid(_)
            | LaidOutNodeKind::Layer
            | LaidOutNodeKind::Diagram(_)
            | LaidOutNodeKind::List(_)
            | LaidOutNodeKind::Table(_)
            | LaidOutNodeKind::Image { .. }
            | LaidOutNodeKind::Chart(_)
            | LaidOutNodeKind::Rule => rect_to_bbox(laid_out.rect),
        },
        BoundNode::Rule(rule) => {
            if let Some(((x1, y1), (x2, y2))) =
                shifted_rule_segment(rule, laid_out.rect, Transform::identity())
            {
                let pad = rule_arrow_pad(rule.weight.get(), rule.start_arrow, rule.end_arrow);
                [
                    (x1.min(x2) as f32) - pad,
                    (y1.min(y2) as f32) - pad,
                    (x1.max(x2) as f32) + pad,
                    (y1.max(y2) as f32) + pad,
                ]
            } else {
                rect_to_bbox(laid_out.rect)
            }
        }
        BoundNode::Image(bound_image) => match bound_image.fit {
            ImageFit::Cover => rect_to_bbox(laid_out.rect),
            ImageFit::Contain | ImageFit::Fill => match &laid_out.kind {
                LaidOutNodeKind::Image { draw_rect } => rect_to_bbox(*draw_rect),
                LaidOutNodeKind::Box { .. }
                | LaidOutNodeKind::Stack
                | LaidOutNodeKind::Row
                | LaidOutNodeKind::Grid(_)
                | LaidOutNodeKind::Layer
                | LaidOutNodeKind::Diagram(_)
                | LaidOutNodeKind::Text(_)
                | LaidOutNodeKind::List(_)
                | LaidOutNodeKind::Table(_)
                | LaidOutNodeKind::Chart(_)
                | LaidOutNodeKind::Rule => rect_to_bbox(laid_out.rect),
            },
        },
        BoundNode::Diagram(_) => {
            compute_subtree_bounds_excluding(doc, layout, node_id, frame, Some(excluded))
                .unwrap_or_else(|| rect_to_bbox(laid_out.rect))
        }
        BoundNode::Box(_)
        | BoundNode::Stack(_)
        | BoundNode::Row(_)
        | BoundNode::Grid(_)
        | BoundNode::Layer(_)
        | BoundNode::List(_)
        | BoundNode::Table(_)
        | BoundNode::Chart(_) => rect_to_bbox(laid_out.rect),
    };
    transform_bbox_corners(effective_ts, resting)
}

fn actor_unclipped_target_rect(
    doc: &BoundDocument,
    layout: &LaidOutDocument,
    node_id: NodeId,
    frame: Option<&ValidatedFrameState>,
    excluded: &IndexSet<NodeId>,
    effective_ts: Transform,
    tight_bbox: Option<[f32; 4]>,
) -> Option<[f32; 4]> {
    let sub_bbox = compute_subtree_bounds_excluding(doc, layout, node_id, frame, Some(excluded))
        .and_then(|b| transform_bbox_corners(effective_ts, b));
    let combined = match (tight_bbox, sub_bbox) {
        (Some(a), Some(b)) => Some(union_bbox(a, b)),
        (Some(a), None) => Some(a),
        (None, Some(b)) => Some(b),
        (None, None) => None,
    }?;
    Some(bbox_to_xywh(combined))
}

#[derive(Debug, Clone, PartialEq)]
pub(super) enum ActorClipResolution {
    Unclipped,
    ClippedOut,
    Clips(Vec<([f32; 4], f32)>),
}

struct ActorClipResolveCtx<'a> {
    doc: &'a BoundDocument,
    layout: &'a LaidOutDocument,
    active_from: Option<&'a ValidatedFrameState>,
    active_to: Option<&'a ValidatedFrameState>,
    active_excluded_from: &'a IndexSet<NodeId>,
    active_excluded_to: &'a IndexSet<NodeId>,
    actors_by_to_node: &'a IndexMap<NodeId, ResolvedMorphActor>,
    from_clip_arena: &'a ClipAncestorArena,
    to_clip_arena: &'a ClipAncestorArena,
    progress: f32,
}

#[cfg(test)]
pub(super) fn resolve_actor_clips_for_test(
    doc: &BoundDocument,
    layout: &LaidOutDocument,
    resolved: &ResolvedMorphFrame,
    to_node: NodeId,
    active_from: Option<&ValidatedFrameState>,
    active_to: Option<&ValidatedFrameState>,
    progress: f32,
) -> Option<ActorClipResolution> {
    let actor = *resolved.actors_by_to_node.get(&to_node)?;
    let ctx = ActorClipResolveCtx {
        doc,
        layout,
        active_from,
        active_to,
        active_excluded_from: &resolved.active_excluded_from,
        active_excluded_to: &resolved.active_excluded_to,
        actors_by_to_node: &resolved.actors_by_to_node,
        from_clip_arena: &resolved.from_clip_arena,
        to_clip_arena: &resolved.to_clip_arena,
        progress,
    };
    Some(resolve_actor_clips_inner(&ctx, actor))
}

fn resolve_actor_clips_inner(
    ctx: &ActorClipResolveCtx<'_>,
    actor: ResolvedMorphActor,
) -> ActorClipResolution {
    let chain_a = ctx
        .from_clip_arena
        .collect_outermost_to_innermost(actor.from_state.clip_chain);
    let chain_b = ctx
        .to_clip_arena
        .collect_outermost_to_innermost(actor.to_state.clip_chain);
    if chain_a.is_empty() && chain_b.is_empty() {
        return ActorClipResolution::Unclipped;
    }

    let p = f64::from(ctx.progress);
    let mut matched_a = vec![false; chain_a.len()];
    let mut matched_b = vec![false; chain_b.len()];
    let mut resolved_clips: Vec<([f32; 4], f32)> = Vec::new();

    let interpolate_clip = |rect_a: [f32; 4], radius_a: f32, rect_b: [f32; 4], radius_b: f32| {
        let rect_p = lerp_rect_edges_f64(rect_a, rect_b, p);
        if !rect_p[0].is_finite()
            || !rect_p[1].is_finite()
            || !rect_p[2].is_finite()
            || !rect_p[3].is_finite()
            || rect_p[2] <= 0.0
            || rect_p[3] <= 0.0
        {
            return None;
        }
        let r_p = clamp_radius(
            lerp_f64(f64::from(radius_a), f64::from(radius_b), p) as f32,
            rect_p[2],
            rect_p[3],
        );
        Some((rect_p, r_p))
    };

    // 1. Matched clipping ancestors (always retained in deterministic outermost-to-innermost order).
    for (cb, mb) in chain_b.iter().copied().zip(matched_b.iter_mut()) {
        let Some(&anc_actor) = ctx.actors_by_to_node.get(&cb.box_node) else {
            continue;
        };
        if anc_actor.mode == MorphActorMode::ElidedWrapper {
            continue;
        }
        if let Some((ca, ma)) = chain_a
            .iter()
            .copied()
            .zip(matched_a.iter_mut())
            .find(|(ca, ma)| !**ma && ca.box_node == anc_actor.from_node)
        {
            *ma = true;
            *mb = true;
            let Some(clip) = interpolate_clip(ca.rect, ca.radius, cb.rect, cb.radius) else {
                return ActorClipResolution::ClippedOut;
            };
            resolved_clips.push(clip);
        }
    }

    // 2. Unmatched or one-sided clipping ancestors: promote contained clips directly to page space.
    let has_unpaired_a = matched_a.iter().any(|&m| !m);
    let has_unpaired_b = matched_b.iter().any(|&m| !m);
    let tight_a = if has_unpaired_a || has_unpaired_b {
        actor_tight_endpoint_bbox(
            ctx.doc,
            ctx.layout,
            actor.from_node,
            ctx.active_from,
            ctx.active_excluded_from,
            actor.from_state.effective_ts,
        )
    } else {
        None
    };
    let tight_b = if has_unpaired_a || has_unpaired_b {
        actor_tight_endpoint_bbox(
            ctx.doc,
            ctx.layout,
            actor.to_node,
            ctx.active_to,
            ctx.active_excluded_to,
            actor.to_state.effective_ts,
        )
    } else {
        None
    };

    let unpaired_crop_a: Vec<ClipAncestorNode> = chain_a
        .iter()
        .copied()
        .zip(matched_a.iter().copied())
        .filter_map(|(ca, is_matched)| {
            if is_matched
                || tight_a
                    .is_some_and(|tb| is_bbox_contained_in_rounded_rect(tb, ca.rect, ca.radius))
            {
                return None;
            }
            Some(ca)
        })
        .collect();

    let unpaired_crop_b: Vec<ClipAncestorNode> = chain_b
        .iter()
        .copied()
        .zip(matched_b.iter().copied())
        .filter_map(|(cb, is_matched)| {
            if is_matched
                || tight_b
                    .is_some_and(|tb| is_bbox_contained_in_rounded_rect(tb, cb.rect, cb.radius))
            {
                return None;
            }
            Some(cb)
        })
        .collect();

    // 3. Pair opposing unpaired cropping clips 1:1 outermost-to-innermost.
    let paired_count = unpaired_crop_a.len().min(unpaired_crop_b.len());
    for (&ca, &cb) in unpaired_crop_a.iter().zip(unpaired_crop_b.iter()) {
        let Some(clip) = interpolate_clip(ca.rect, ca.radius, cb.rect, cb.radius) else {
            return ActorClipResolution::ClippedOut;
        };
        resolved_clips.push(clip);
    }

    // 4. Excess one-sided cropping clips interpolate smoothly to conservative unclipped bounds.
    if unpaired_crop_a.len() > paired_count
        && let Some(target_rect_b) = actor_unclipped_target_rect(
            ctx.doc,
            ctx.layout,
            actor.to_node,
            ctx.active_to,
            ctx.active_excluded_to,
            actor.to_state.effective_ts,
            tight_b,
        )
    {
        for &ca in unpaired_crop_a.iter().skip(paired_count) {
            let Some(clip) = interpolate_clip(ca.rect, ca.radius, target_rect_b, 0.0) else {
                return ActorClipResolution::ClippedOut;
            };
            resolved_clips.push(clip);
        }
    }

    if unpaired_crop_b.len() > paired_count
        && let Some(target_rect_a) = actor_unclipped_target_rect(
            ctx.doc,
            ctx.layout,
            actor.from_node,
            ctx.active_from,
            ctx.active_excluded_from,
            actor.from_state.effective_ts,
            tight_a,
        )
    {
        for &cb in unpaired_crop_b.iter().skip(paired_count) {
            let Some(clip) = interpolate_clip(target_rect_a, 0.0, cb.rect, cb.radius) else {
                return ActorClipResolution::ClippedOut;
            };
            resolved_clips.push(clip);
        }
    }

    if resolved_clips.is_empty() {
        ActorClipResolution::Unclipped
    } else {
        ActorClipResolution::Clips(resolved_clips)
    }
}

fn resolve_actor_clips(
    env: &MorphActorDrawEnv<'_>,
    actor: ResolvedMorphActor,
) -> ActorClipResolution {
    if !env.same_page_size {
        return ActorClipResolution::Unclipped;
    }
    let ctx = ActorClipResolveCtx {
        doc: &env.inner.doc,
        layout: &env.inner.layout,
        active_from: env.active_from,
        active_to: env.active_to,
        active_excluded_from: env.active_excluded_from,
        active_excluded_to: env.active_excluded_to,
        actors_by_to_node: env.actors_by_to_node,
        from_clip_arena: env.from_clip_arena,
        to_clip_arena: env.to_clip_arena,
        progress: env.progress,
    };
    resolve_actor_clips_inner(&ctx, actor)
}

/// Pushes resolved interpolated actor clips onto `dst_target` and guarantees unwinding every pushed
/// `Mask` back to `dst_target.mask_pool` on both `Ok` and `Err`.
fn with_actor_clips<F>(
    dst_target: &mut RenderTarget<'_>,
    resolution: &ActorClipResolution,
    draw: F,
) -> Result<(), F10Error>
where
    F: FnOnce(&mut RenderTarget<'_>) -> Result<(), F10Error>,
{
    match resolution {
        ActorClipResolution::Unclipped => draw(dst_target),
        ActorClipResolution::ClippedOut => Ok(()),
        ActorClipResolution::Clips(clips) => {
            let width = dst_target.pixmap.width();
            let height = dst_target.pixmap.height();
            let page_ts = dst_target.page_transform();
            let mut pushed_count = 0_usize;

            for &([x, y, w, h], radius) in clips {
                let Some(path) = rounded_rect_path(x, y, w, h, radius) else {
                    for _ in 0..pushed_count {
                        dst_target.clips.pop(dst_target.mask_pool);
                    }
                    return Ok(());
                };
                if let Err(err) = dst_target.clips.push_path(
                    dst_target.mask_pool,
                    width,
                    height,
                    &path,
                    FillRule::Winding,
                    page_ts,
                ) {
                    for _ in 0..pushed_count {
                        dst_target.clips.pop(dst_target.mask_pool);
                    }
                    return Err(err);
                }
                pushed_count += 1;
            }

            let result = draw(dst_target);
            for _ in 0..pushed_count {
                dst_target.clips.pop(dst_target.mask_pool);
            }
            result
        }
    }
}

enum BoxFillPlan<'a> {
    None,
    DirectSolid(Rgba, Rgba),
    CrossFade(Option<&'a BoundFill>, Option<&'a BoundFill>),
}

enum BoxStrokePlan {
    None,
    DirectUniform(Option<BoundStrokeSide>, Option<BoundStrokeSide>),
    DirectPerSide(BoundBoxStrokeSides, BoundBoxStrokeSides),
    CrossFade(BoundBoxStroke, BoundBoxStroke),
}

fn normalize_box_stroke(stroke: Option<BoundBoxStroke>) -> Option<BoundBoxStroke> {
    match stroke? {
        BoundBoxStroke::Uniform(side) => side
            .weight
            .is_positive()
            .then_some(BoundBoxStroke::Uniform(side)),
        BoundBoxStroke::PerSide(sides) => {
            let norm = |s: Option<BoundStrokeSide>| s.filter(|side| side.weight.is_positive());
            let top = norm(sides.top);
            let right = norm(sides.right);
            let bottom = norm(sides.bottom);
            let left = norm(sides.left);
            if top.is_none() && right.is_none() && bottom.is_none() && left.is_none() {
                None
            } else {
                Some(BoundBoxStroke::PerSide(BoundBoxStrokeSides {
                    top,
                    right,
                    bottom,
                    left,
                }))
            }
        }
    }
}

fn per_side_styles_compatible(sa: BoundBoxStrokeSides, sb: BoundBoxStrokeSides) -> bool {
    let pair_ok = |a: Option<BoundStrokeSide>, b: Option<BoundStrokeSide>| match (a, b) {
        (Some(x), Some(y)) => x.style == y.style,
        (Some(_), None) | (None, Some(_)) | (None, None) => true,
    };
    pair_ok(sa.top, sb.top)
        && pair_ok(sa.right, sb.right)
        && pair_ok(sa.bottom, sb.bottom)
        && pair_ok(sa.left, sb.left)
}

fn can_promote_uniform_to_per_side(
    u: BoundStrokeSide,
    w_u: f32,
    h_u: f32,
    ps: BoundBoxStrokeSides,
    r_a: f32,
    r_b: f32,
) -> bool {
    r_a == 0.0
        && r_b == 0.0
        && !is_degenerate_uniform_stroke(u.weight.get(), w_u, h_u)
        && u.style == StrokeStyle::Solid
        && u.color.a == 255
        && [ps.top, ps.right, ps.bottom, ps.left]
            .into_iter()
            .flatten()
            .all(|s| s.style == StrokeStyle::Solid)
}

const fn promote_uniform_sides(u: BoundStrokeSide) -> BoundBoxStrokeSides {
    BoundBoxStrokeSides {
        top: Some(u),
        right: Some(u),
        bottom: Some(u),
        left: Some(u),
    }
}

fn resolve_box_fill_plan<'a>(
    box_a: &'a BoundBox,
    box_b: &'a BoundBox,
    w_p: f32,
    h_p: f32,
) -> BoxFillPlan<'a> {
    let class_a = box_a
        .fill
        .as_ref()
        .map_or(ClassifiedFill::None, |f| classify_fill(f, w_p, h_p));
    let class_b = box_b
        .fill
        .as_ref()
        .map_or(ClassifiedFill::None, |f| classify_fill(f, w_p, h_p));

    match (class_a, class_b) {
        (ClassifiedFill::None, ClassifiedFill::None) => BoxFillPlan::None,
        (ClassifiedFill::Solid(ca), ClassifiedFill::None) => {
            if ca.a == 0 {
                BoxFillPlan::None
            } else {
                BoxFillPlan::DirectSolid(ca, TRANSPARENT_RGBA)
            }
        }
        (ClassifiedFill::None, ClassifiedFill::Solid(cb)) => {
            if cb.a == 0 {
                BoxFillPlan::None
            } else {
                BoxFillPlan::DirectSolid(TRANSPARENT_RGBA, cb)
            }
        }
        (ClassifiedFill::Solid(ca), ClassifiedFill::Solid(cb)) => {
            if ca.a == 0 && cb.a == 0 {
                BoxFillPlan::None
            } else {
                BoxFillPlan::DirectSolid(ca, cb)
            }
        }
        (ClassifiedFill::LinearGradient { .. }, ClassifiedFill::None)
        | (ClassifiedFill::LinearGradient { .. }, ClassifiedFill::Solid(_))
        | (ClassifiedFill::LinearGradient { .. }, ClassifiedFill::LinearGradient { .. })
        | (ClassifiedFill::None, ClassifiedFill::LinearGradient { .. })
        | (ClassifiedFill::Solid(_), ClassifiedFill::LinearGradient { .. }) => {
            let fa = match class_a {
                ClassifiedFill::None => None,
                ClassifiedFill::Solid(c) if c.a == 0 => None,
                ClassifiedFill::Solid(_) | ClassifiedFill::LinearGradient { .. } => {
                    box_a.fill.as_ref()
                }
            };
            let fb = match class_b {
                ClassifiedFill::None => None,
                ClassifiedFill::Solid(c) if c.a == 0 => None,
                ClassifiedFill::Solid(_) | ClassifiedFill::LinearGradient { .. } => {
                    box_b.fill.as_ref()
                }
            };
            BoxFillPlan::CrossFade(fa, fb)
        }
    }
}

fn resolve_box_stroke_plan(
    norm_a: Option<BoundBoxStroke>,
    norm_b: Option<BoundBoxStroke>,
    rect_a: [f32; 4],
    rect_b: [f32; 4],
    r_a: f32,
    r_b: f32,
) -> BoxStrokePlan {
    match (norm_a, norm_b) {
        (None, None) => BoxStrokePlan::None,
        (Some(BoundBoxStroke::Uniform(ua)), None) => BoxStrokePlan::DirectUniform(Some(ua), None),
        (None, Some(BoundBoxStroke::Uniform(ub))) => BoxStrokePlan::DirectUniform(None, Some(ub)),
        (Some(BoundBoxStroke::Uniform(ua)), Some(BoundBoxStroke::Uniform(ub))) => {
            let degen_a = is_degenerate_uniform_stroke(ua.weight.get(), rect_a[2], rect_a[3]);
            let degen_b = is_degenerate_uniform_stroke(ub.weight.get(), rect_b[2], rect_b[3]);
            let degen_ok =
                (r_a == 0.0 && r_b == 0.0 && ua.style == StrokeStyle::Solid) || degen_a == degen_b;
            if ua.style == ub.style && degen_ok {
                BoxStrokePlan::DirectUniform(Some(ua), Some(ub))
            } else {
                BoxStrokePlan::CrossFade(BoundBoxStroke::Uniform(ua), BoundBoxStroke::Uniform(ub))
            }
        }
        (Some(BoundBoxStroke::PerSide(sa)), None) => {
            BoxStrokePlan::DirectPerSide(sa, EMPTY_STROKE_SIDES)
        }
        (None, Some(BoundBoxStroke::PerSide(sb))) => {
            BoxStrokePlan::DirectPerSide(EMPTY_STROKE_SIDES, sb)
        }
        (Some(BoundBoxStroke::PerSide(sa)), Some(BoundBoxStroke::PerSide(sb))) => {
            if per_side_styles_compatible(sa, sb) {
                BoxStrokePlan::DirectPerSide(sa, sb)
            } else {
                BoxStrokePlan::CrossFade(BoundBoxStroke::PerSide(sa), BoundBoxStroke::PerSide(sb))
            }
        }
        (Some(BoundBoxStroke::Uniform(ua)), Some(BoundBoxStroke::PerSide(sb))) => {
            if can_promote_uniform_to_per_side(ua, rect_a[2], rect_a[3], sb, r_a, r_b) {
                BoxStrokePlan::DirectPerSide(promote_uniform_sides(ua), sb)
            } else {
                BoxStrokePlan::CrossFade(BoundBoxStroke::Uniform(ua), BoundBoxStroke::PerSide(sb))
            }
        }
        (Some(BoundBoxStroke::PerSide(sa)), Some(BoundBoxStroke::Uniform(ub))) => {
            if can_promote_uniform_to_per_side(ub, rect_b[2], rect_b[3], sa, r_a, r_b) {
                BoxStrokePlan::DirectPerSide(sa, promote_uniform_sides(ub))
            } else {
                BoxStrokePlan::CrossFade(BoundBoxStroke::PerSide(sa), BoundBoxStroke::Uniform(ub))
            }
        }
    }
}

fn box_stroke_bbox(
    rect_p: [f32; 4],
    stroke_a: Option<BoundBoxStroke>,
    stroke_b: Option<BoundBoxStroke>,
) -> [f32; 4] {
    let [x_p, y_p, w_p, h_p] = rect_p;
    let mut bbox = xywh_to_bbox(rect_p);
    for stroke in [stroke_a, stroke_b].into_iter().flatten() {
        match stroke {
            BoundBoxStroke::Uniform(_) => {}
            BoundBoxStroke::PerSide(sides) => {
                if let Some(t) = sides.top {
                    bbox[3] = bbox[3].max(y_p + t.weight.get());
                }
                if let Some(b) = sides.bottom {
                    bbox[1] = bbox[1].min(y_p + h_p - b.weight.get());
                }
                if let Some(l) = sides.left {
                    bbox[2] = bbox[2].max(x_p + l.weight.get());
                }
                if let Some(r) = sides.right {
                    bbox[0] = bbox[0].min(x_p + w_p - r.weight.get());
                }
            }
        }
    }
    bbox
}

fn interp_stroke_side(
    side_a: Option<BoundStrokeSide>,
    side_b: Option<BoundStrokeSide>,
    wa_scale: f64,
    wb_scale: f64,
    p: f64,
) -> Option<BoundStrokeSide> {
    let style = side_a.or(side_b)?.style;
    let wa = side_a.map_or(0.0, |s| f64::from(s.weight.get()));
    let wb = side_b.map_or(0.0, |s| f64::from(s.weight.get()));
    let w_p = lerp_f64(wa, wb, p) as f32;
    if !is_stroke_weight_drawable(style, w_p) {
        return None;
    }
    let ca = side_a.map_or(TRANSPARENT_RGBA, |s| s.color);
    let cb = side_b.map_or(TRANSPARENT_RGBA, |s| s.color);
    let color_p = lerp_premul_rgba_weighted(ca, wa_scale, cb, wb_scale, p);
    if color_p.a == 0 {
        return None;
    }
    let weight = Pt::positive("morph_stroke_weight", w_p).ok()?;
    Some(BoundStrokeSide {
        weight,
        color: color_p,
        style,
    })
}

fn map_rect_transform(from_rect: [f32; 4], to_rect: [f32; 4]) -> Option<Transform> {
    let [fx, fy, fw, fh] = from_rect;
    let [tx, ty, tw, th] = to_rect;
    if !fw.is_finite()
        || !fh.is_finite()
        || !tw.is_finite()
        || !th.is_finite()
        || fw <= 0.0
        || fh <= 0.0
        || tw <= 0.0
        || th <= 0.0
    {
        return None;
    }
    let ts = if fw == tw && fh == th {
        Transform::from_translate(tx - fx, ty - fy)
    } else {
        Transform::from_translate(tx, ty)
            .pre_scale(
                (f64::from(tw) / f64::from(fw)) as f32,
                (f64::from(th) / f64::from(fh)) as f32,
            )
            .pre_translate(-fx, -fy)
    };
    ts.is_finite().then_some(ts)
}

fn render_vector_box_fill_crossfade(
    target: &mut RenderTarget<'_>,
    base_scale: f32,
    rect_p: [f32; 4],
    r_p: f32,
    fill_a: Option<&BoundFill>,
    fill_b: Option<&BoundFill>,
    t_eff: f64,
) -> Result<(), F10Error> {
    let Some(px_bounds) = transform_bbox_corners(target.page_transform(), xywh_to_bbox(rect_p))
    else {
        return Ok(());
    };
    let Some((lx0, ly0, lw, lh)) = allocate_tight_actor_rect(target, px_bounds)? else {
        return Ok(());
    };
    let off_ts =
        Transform::from_translate(-(lx0 as f32), -(ly0 as f32)).pre_concat(target.page_transform());
    let [x_p, y_p, w_p, h_p] = rect_p;

    let w_b = (t_eff.clamp(0.0, 1.0) * 256.0).round() as u32;
    let w_a = 256_u32.saturating_sub(w_b);

    let blit_paint = PixmapPaint {
        opacity: 1.0,
        blend_mode: BlendMode::SourceOver,
        quality: FilterQuality::Nearest,
    };

    match (fill_a, fill_b) {
        (Some(fa), Some(fb)) => {
            let mut pm_a = Pixmap::new(lw, lh).ok_or_else(|| F10Error::RasterEmitFailed {
                reason: format!("failed to allocate morph box fill A ({lw}x{lh})"),
            })?;
            let mut pm_b = Pixmap::new(lw, lh).ok_or_else(|| F10Error::RasterEmitFailed {
                reason: format!("failed to allocate morph box fill B ({lw}x{lh})"),
            })?;
            {
                let mut ta = RenderTarget::with_transform(
                    &mut pm_a,
                    target.mask_pool,
                    base_scale,
                    off_ts,
                    false,
                );
                paint_rect_fill(&mut ta, x_p, y_p, w_p, h_p, r_p, fa);
                ta.finish();
            }
            {
                let mut tb = RenderTarget::with_transform(
                    &mut pm_b,
                    target.mask_pool,
                    base_scale,
                    off_ts,
                    false,
                );
                paint_rect_fill(&mut tb, x_p, y_p, w_p, h_p, r_p, fb);
                tb.finish();
            }
            blend_pixmaps_premultiplied_in_place(&mut pm_a, &pm_b, t_eff as f32);
            target.pixmap.draw_pixmap(
                lx0,
                ly0,
                pm_a.as_ref(),
                &blit_paint,
                Transform::identity(),
                target.clips.active(),
            );
        }
        (Some(fa), None) => {
            let mut pm_a = Pixmap::new(lw, lh).ok_or_else(|| F10Error::RasterEmitFailed {
                reason: format!("failed to allocate morph box fill A ({lw}x{lh})"),
            })?;
            {
                let mut ta = RenderTarget::with_transform(
                    &mut pm_a,
                    target.mask_pool,
                    base_scale,
                    off_ts,
                    false,
                );
                paint_rect_fill(&mut ta, x_p, y_p, w_p, h_p, r_p, fa);
                ta.finish();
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
        }
        (None, Some(fb)) => {
            let mut pm_b = Pixmap::new(lw, lh).ok_or_else(|| F10Error::RasterEmitFailed {
                reason: format!("failed to allocate morph box fill B ({lw}x{lh})"),
            })?;
            {
                let mut tb = RenderTarget::with_transform(
                    &mut pm_b,
                    target.mask_pool,
                    base_scale,
                    off_ts,
                    false,
                );
                paint_rect_fill(&mut tb, x_p, y_p, w_p, h_p, r_p, fb);
                tb.finish();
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
        }
        (None, None) => {}
    }

    Ok(())
}

struct BoxInteriorEndpoint<'a> {
    page_idx: usize,
    box_id: NodeId,
    child_id: NodeId,
    box_clip: bool,
    frame: Option<&'a ValidatedFrameState>,
    excluded: &'a IndexSet<NodeId>,
    map_ep: Transform,
    effective_ts: Transform,
}

fn paint_box_interior_endpoint(
    pm: &mut Pixmap,
    mask_pool: &mut MaskPool,
    env: &mut MorphActorDrawEnv<'_>,
    ep: &BoxInteriorEndpoint<'_>,
    rect_p: [f32; 4],
    r_p: f32,
    clip_ts: Transform,
) -> Result<(), F10Error> {
    let child_ts = clip_ts.pre_concat(ep.map_ep).pre_concat(ep.effective_ts);
    let mut target_ep =
        RenderTarget::with_transform(pm, mask_pool, env.vp_from.scale, child_ts, false);
    let res = {
        let mut ctx = RasterContext {
            inner: env.inner,
            page_idx: ep.page_idx,
            glyph_cache: env.glyph_cache,
            raster_images: env.raster_images,
            chart_texts: env.chart_texts,
            dashed_paths: env.dashed_paths,
            frame: ep.frame,
            morph_paint: Some(MorphPaintMode::Actor(ActorRenderFilter {
                actor_root: ep.box_id,
                excluded: ep.excluded,
                root_box_part: BoxPaintPart::Full,
            })),
            morph_in_foreground: false,
        };
        if ep.box_clip {
            if let Some(clip_path) =
                rounded_rect_path(rect_p[0], rect_p[1], rect_p[2], rect_p[3], r_p)
            {
                target_ep.with_clip_path(&clip_path, FillRule::Winding, clip_ts, |t| {
                    ctx.paint_node(t, ep.child_id)
                })
            } else {
                Ok(())
            }
        } else {
            ctx.paint_node(&mut target_ep, ep.child_id)
        }
    };
    target_ep.finish();
    res
}

struct VectorBoxInteriorArgs<'a> {
    actor: ResolvedMorphActor,
    box_a: &'a BoundBox,
    box_b: &'a BoundBox,
    rect_p: [f32; 4],
    r_p: f32,
    map_a: Option<Transform>,
    map_b: Option<Transform>,
    interior_page_bbox: [f32; 4],
    t_eff: f64,
}

fn render_vector_box_interior(
    target: &mut RenderTarget<'_>,
    env: &mut MorphActorDrawEnv<'_>,
    args: &VectorBoxInteriorArgs<'_>,
) -> Result<(), F10Error> {
    let VectorBoxInteriorArgs {
        actor,
        box_a,
        box_b,
        rect_p,
        r_p,
        map_a,
        map_b,
        interior_page_bbox,
        t_eff,
    } = *args;
    let ep_a = if actor.has_unmatched_interior_from {
        box_a
            .child
            .zip(map_a)
            .map(|(child_id, map_ep)| BoxInteriorEndpoint {
                page_idx: env.from_idx,
                box_id: actor.from_node,
                child_id,
                box_clip: box_a.clip,
                frame: env.active_from,
                excluded: env.active_excluded_from,
                map_ep,
                effective_ts: actor.from_state.effective_ts,
            })
    } else {
        None
    };
    let ep_b = if actor.has_unmatched_interior_to {
        box_b
            .child
            .zip(map_b)
            .map(|(child_id, map_ep)| BoxInteriorEndpoint {
                page_idx: env.to_idx,
                box_id: actor.to_node,
                child_id,
                box_clip: box_b.clip,
                frame: env.active_to,
                excluded: env.active_excluded_to,
                map_ep,
                effective_ts: actor.to_state.effective_ts,
            })
    } else {
        None
    };

    if ep_a.is_none() && ep_b.is_none() {
        return Ok(());
    }

    let Some(px_bounds) = transform_bbox_corners(target.page_transform(), interior_page_bbox)
    else {
        return Ok(());
    };
    let Some((lx0, ly0, lw, lh)) = allocate_tight_actor_rect(target, px_bounds)? else {
        return Ok(());
    };
    let clip_ts =
        Transform::from_translate(-(lx0 as f32), -(ly0 as f32)).pre_concat(target.page_transform());

    let w_b = (t_eff.clamp(0.0, 1.0) * 256.0).round() as u32;
    let w_a = 256_u32.saturating_sub(w_b);
    let blit_paint = PixmapPaint {
        opacity: 1.0,
        blend_mode: BlendMode::SourceOver,
        quality: FilterQuality::Nearest,
    };

    match (ep_a, ep_b) {
        (Some(ea), Some(eb)) => {
            let mut pm_a = Pixmap::new(lw, lh).ok_or_else(|| F10Error::RasterEmitFailed {
                reason: format!("failed to allocate morph box interior A ({lw}x{lh})"),
            })?;
            let mut pm_b = Pixmap::new(lw, lh).ok_or_else(|| F10Error::RasterEmitFailed {
                reason: format!("failed to allocate morph box interior B ({lw}x{lh})"),
            })?;
            paint_box_interior_endpoint(
                &mut pm_a,
                target.mask_pool,
                env,
                &ea,
                rect_p,
                r_p,
                clip_ts,
            )?;
            paint_box_interior_endpoint(
                &mut pm_b,
                target.mask_pool,
                env,
                &eb,
                rect_p,
                r_p,
                clip_ts,
            )?;
            blend_pixmaps_premultiplied_in_place(&mut pm_a, &pm_b, t_eff as f32);
            target.pixmap.draw_pixmap(
                lx0,
                ly0,
                pm_a.as_ref(),
                &blit_paint,
                Transform::identity(),
                target.clips.active(),
            );
        }
        (Some(ea), None) => {
            let mut pm_a = Pixmap::new(lw, lh).ok_or_else(|| F10Error::RasterEmitFailed {
                reason: format!("failed to allocate morph box interior A ({lw}x{lh})"),
            })?;
            paint_box_interior_endpoint(
                &mut pm_a,
                target.mask_pool,
                env,
                &ea,
                rect_p,
                r_p,
                clip_ts,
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
        }
        (None, Some(eb)) => {
            let mut pm_b = Pixmap::new(lw, lh).ok_or_else(|| F10Error::RasterEmitFailed {
                reason: format!("failed to allocate morph box interior B ({lw}x{lh})"),
            })?;
            paint_box_interior_endpoint(
                &mut pm_b,
                target.mask_pool,
                env,
                &eb,
                rect_p,
                r_p,
                clip_ts,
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
        }
        (None, None) => {}
    }

    Ok(())
}

fn render_vector_box_stroke_crossfade(
    target: &mut RenderTarget<'_>,
    base_scale: f32,
    rect_p: [f32; 4],
    r_p: f32,
    stroke_a: BoundBoxStroke,
    stroke_b: BoundBoxStroke,
    t_eff: f64,
) -> Result<(), F10Error> {
    let stroke_bbox = box_stroke_bbox(rect_p, Some(stroke_a), Some(stroke_b));
    let Some(px_bounds) = transform_bbox_corners(target.page_transform(), stroke_bbox) else {
        return Ok(());
    };
    let Some((lx0, ly0, lw, lh)) = allocate_tight_actor_rect(target, px_bounds)? else {
        return Ok(());
    };
    let off_ts =
        Transform::from_translate(-(lx0 as f32), -(ly0 as f32)).pre_concat(target.page_transform());
    let [x_p, y_p, w_p, h_p] = rect_p;

    let mut pm_a = Pixmap::new(lw, lh).ok_or_else(|| F10Error::RasterEmitFailed {
        reason: format!("failed to allocate morph box stroke A ({lw}x{lh})"),
    })?;
    let mut pm_b = Pixmap::new(lw, lh).ok_or_else(|| F10Error::RasterEmitFailed {
        reason: format!("failed to allocate morph box stroke B ({lw}x{lh})"),
    })?;

    {
        let mut ta =
            RenderTarget::with_transform(&mut pm_a, target.mask_pool, base_scale, off_ts, false);
        let res = paint_box_stroke(&mut ta, x_p, y_p, w_p, h_p, r_p, &stroke_a);
        ta.finish();
        res?;
    }
    {
        let mut tb =
            RenderTarget::with_transform(&mut pm_b, target.mask_pool, base_scale, off_ts, false);
        let res = paint_box_stroke(&mut tb, x_p, y_p, w_p, h_p, r_p, &stroke_b);
        tb.finish();
        res?;
    }

    blend_pixmaps_premultiplied_in_place(&mut pm_a, &pm_b, t_eff as f32);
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

fn render_vector_box_actor(
    dst_target: &mut RenderTarget<'_>,
    env: &mut MorphActorDrawEnv<'_>,
    actor: ResolvedMorphActor,
    root_box_part: BoxPaintPart,
) -> Result<(), F10Error> {
    let (Some(bn_a), Some(bn_b), Some(lo_a), Some(lo_b)) = (
        env.inner.doc.node(actor.from_node),
        env.inner.doc.node(actor.to_node),
        env.inner.layout.node(actor.from_node),
        env.inner.layout.node(actor.to_node),
    ) else {
        return Ok(());
    };
    let (BoundNode::Box(box_a), BoundNode::Box(box_b)) = (&bn_a.kind, &bn_b.kind) else {
        return Ok(());
    };

    let p = f64::from(env.progress);
    let eff_op_a = f64::from(actor.from_state.effective_opacity);
    let eff_op_b = f64::from(actor.to_state.effective_opacity);
    let op_p_f64 = lerp_f64(eff_op_a, eff_op_b, p);
    if !op_p_f64.is_finite() || op_p_f64 <= 0.0 {
        return Ok(());
    }
    let op_p = op_p_f64.clamp(0.0, 1.0) as f32;
    let t_eff = if op_p_f64 >= 1.0 {
        p
    } else {
        ((p * eff_op_b) / op_p_f64).clamp(0.0, 1.0)
    };

    let rect_a = [
        lo_a.rect.x().get() + actor.from_state.effective_ts.tx,
        lo_a.rect.y().get() + actor.from_state.effective_ts.ty,
        lo_a.rect.width().get(),
        lo_a.rect.height().get(),
    ];
    let rect_b = [
        lo_b.rect.x().get() + actor.to_state.effective_ts.tx,
        lo_b.rect.y().get() + actor.to_state.effective_ts.ty,
        lo_b.rect.width().get(),
        lo_b.rect.height().get(),
    ];
    let rect_p = lerp_rect_edges_f64(rect_a, rect_b, p);
    let [x_p, y_p, w_p, h_p] = rect_p;
    if !x_p.is_finite()
        || !y_p.is_finite()
        || !w_p.is_finite()
        || !h_p.is_finite()
        || w_p <= 0.0
        || h_p <= 0.0
    {
        return Ok(());
    }

    let r_a = clamp_radius(box_a.radius.get(), rect_a[2], rect_a[3]);
    let r_b = clamp_radius(box_b.radius.get(), rect_b[2], rect_b[3]);
    let r_p = clamp_radius(lerp_f64(f64::from(r_a), f64::from(r_b), p) as f32, w_p, h_p);

    let (want_fill, want_interior, want_stroke) = match root_box_part {
        BoxPaintPart::Full => (true, true, true),
        BoxPaintPart::PreDescendant => (true, true, false),
        BoxPaintPart::StrokeOnly => (false, false, true),
    };

    let fill_plan = if want_fill {
        resolve_box_fill_plan(box_a, box_b, w_p, h_p)
    } else {
        BoxFillPlan::None
    };

    let has_interior =
        want_interior && (actor.has_unmatched_interior_from || actor.has_unmatched_interior_to);

    let norm_stroke_a = if want_stroke {
        normalize_box_stroke(box_a.stroke)
    } else {
        None
    };
    let norm_stroke_b = if want_stroke {
        normalize_box_stroke(box_b.stroke)
    } else {
        None
    };
    let stroke_plan = if want_stroke {
        resolve_box_stroke_plan(norm_stroke_a, norm_stroke_b, rect_a, rect_b, r_a, r_b)
    } else {
        BoxStrokePlan::None
    };

    let has_fill = !matches!(fill_plan, BoxFillPlan::None);
    let has_stroke = !matches!(stroke_plan, BoxStrokePlan::None);
    if !has_fill && !has_interior && !has_stroke {
        return Ok(());
    }

    let map_a = if has_interior && actor.has_unmatched_interior_from {
        map_rect_transform(rect_a, rect_p)
    } else {
        None
    };
    let map_b = if has_interior && actor.has_unmatched_interior_to {
        map_rect_transform(rect_b, rect_p)
    } else {
        None
    };

    let mut interior_page_bbox = xywh_to_bbox(rect_p);
    if has_interior {
        if actor.has_unmatched_interior_from
            && !box_a.clip
            && let Some(ma) = map_a
            && let Some(sub_a) = compute_subtree_bounds_excluding(
                &env.inner.doc,
                &env.inner.layout,
                actor.from_node,
                env.active_from,
                Some(env.active_excluded_from),
            )
            && let Some(mapped_a) =
                transform_bbox_corners(ma.pre_concat(actor.from_state.effective_ts), sub_a)
        {
            interior_page_bbox = union_bbox(interior_page_bbox, mapped_a);
        }
        if actor.has_unmatched_interior_to
            && !box_b.clip
            && let Some(mb) = map_b
            && let Some(sub_b) = compute_subtree_bounds_excluding(
                &env.inner.doc,
                &env.inner.layout,
                actor.to_node,
                env.active_to,
                Some(env.active_excluded_to),
            )
            && let Some(mapped_b) =
                transform_bbox_corners(mb.pre_concat(actor.to_state.effective_ts), sub_b)
        {
            interior_page_bbox = union_bbox(interior_page_bbox, mapped_b);
        }
    }

    let single_direct_solid = !has_interior
        && ((matches!(fill_plan, BoxFillPlan::DirectSolid(..)) && !has_stroke)
            || (!has_fill && matches!(stroke_plan, BoxStrokePlan::DirectUniform(..))));

    let base_scale = env.vp_from.scale;
    let draw_surfaces = |t: &mut RenderTarget<'_>,
                         env: &mut MorphActorDrawEnv<'_>,
                         wa_scale: f64,
                         wb_scale: f64|
     -> Result<(), F10Error> {
        // 1. Fill
        match fill_plan {
            BoxFillPlan::None => {}
            BoxFillPlan::DirectSolid(ca, cb) => {
                let color_p = lerp_premul_rgba_weighted(ca, wa_scale, cb, wb_scale, p);
                if color_p.a > 0
                    && let Some(path) = rounded_rect_path(x_p, y_p, w_p, h_p, r_p)
                {
                    let paint = solid_paint(color_p);
                    t.fill_path_in_page(&path, &paint, FillRule::Winding);
                }
            }
            BoxFillPlan::CrossFade(fa, fb) => {
                render_vector_box_fill_crossfade(t, base_scale, rect_p, r_p, fa, fb, t_eff)?;
            }
        }

        // 2. Unmatched interior
        if has_interior {
            render_vector_box_interior(
                t,
                env,
                &VectorBoxInteriorArgs {
                    actor,
                    box_a,
                    box_b,
                    rect_p,
                    r_p,
                    map_a,
                    map_b,
                    interior_page_bbox,
                    t_eff,
                },
            )?;
        }

        // 3. Stroke
        match stroke_plan {
            BoxStrokePlan::None => {}
            BoxStrokePlan::DirectUniform(ua, ub) => {
                if let Some(side_p) = interp_stroke_side(ua, ub, wa_scale, wb_scale, p) {
                    paint_box_stroke(t, x_p, y_p, w_p, h_p, r_p, &BoundBoxStroke::Uniform(side_p))?;
                }
            }
            BoxStrokePlan::DirectPerSide(sa, sb) => {
                let sides_p = BoundBoxStrokeSides {
                    top: interp_stroke_side(sa.top, sb.top, wa_scale, wb_scale, p),
                    right: interp_stroke_side(sa.right, sb.right, wa_scale, wb_scale, p),
                    bottom: interp_stroke_side(sa.bottom, sb.bottom, wa_scale, wb_scale, p),
                    left: interp_stroke_side(sa.left, sb.left, wa_scale, wb_scale, p),
                };
                if sides_p.top.is_some()
                    || sides_p.right.is_some()
                    || sides_p.bottom.is_some()
                    || sides_p.left.is_some()
                {
                    paint_box_stroke(
                        t,
                        x_p,
                        y_p,
                        w_p,
                        h_p,
                        r_p,
                        &BoundBoxStroke::PerSide(sides_p),
                    )?;
                }
            }
            BoxStrokePlan::CrossFade(sa, sb) => {
                render_vector_box_stroke_crossfade(t, base_scale, rect_p, r_p, sa, sb, t_eff)?;
            }
        }

        Ok(())
    };

    if op_p < 1.0 && !single_direct_solid {
        let mut layer_bbox = if root_box_part == BoxPaintPart::StrokeOnly {
            xywh_to_bbox(rect_p)
        } else {
            interior_page_bbox
        };
        if has_stroke {
            layer_bbox = union_bbox(
                layer_bbox,
                box_stroke_bbox(rect_p, norm_stroke_a, norm_stroke_b),
            );
        }
        let wa_in_layer = eff_op_a / op_p_f64;
        let wb_in_layer = eff_op_b / op_p_f64;
        dst_target.with_opacity_layer(op_p, layer_bbox, |t| {
            draw_surfaces(t, env, wa_in_layer, wb_in_layer)
        })
    } else if single_direct_solid && op_p < 1.0 {
        draw_surfaces(dst_target, env, eff_op_a, eff_op_b)
    } else {
        draw_surfaces(dst_target, env, 1.0, 1.0)
    }
}

fn render_vector_image_actor(
    dst_target: &mut RenderTarget<'_>,
    env: &mut MorphActorDrawEnv<'_>,
    actor: ResolvedMorphActor,
) -> Result<(), F10Error> {
    let (Some(bn_a), Some(bn_b), Some(lo_a), Some(lo_b)) = (
        env.inner.doc.node(actor.from_node),
        env.inner.doc.node(actor.to_node),
        env.inner.layout.node(actor.from_node),
        env.inner.layout.node(actor.to_node),
    ) else {
        return Ok(());
    };
    let (BoundNode::Image(img_a), BoundNode::Image(img_b)) = (&bn_a.kind, &bn_b.kind) else {
        return Ok(());
    };
    let (
        LaidOutNodeKind::Image { draw_rect: draw_a },
        LaidOutNodeKind::Image { draw_rect: draw_b },
    ) = (&lo_a.kind, &lo_b.kind)
    else {
        return Ok(());
    };
    let Some(asset) = env.inner.doc.image(img_a.asset_id) else {
        return Ok(());
    };

    let p = f64::from(env.progress);
    let op_p_f64 = lerp_f64(
        f64::from(actor.from_state.effective_opacity),
        f64::from(actor.to_state.effective_opacity),
        p,
    );
    if !op_p_f64.is_finite() || op_p_f64 <= 0.0 {
        return Ok(());
    }
    let op_p = op_p_f64.clamp(0.0, 1.0) as f32;

    let tx_a = actor.from_state.effective_ts.tx;
    let ty_a = actor.from_state.effective_ts.ty;
    let tx_b = actor.to_state.effective_ts.tx;
    let ty_b = actor.to_state.effective_ts.ty;

    let draw_a_xywh = [
        draw_a.x().get() + tx_a,
        draw_a.y().get() + ty_a,
        draw_a.width().get(),
        draw_a.height().get(),
    ];
    let draw_b_xywh = [
        draw_b.x().get() + tx_b,
        draw_b.y().get() + ty_b,
        draw_b.width().get(),
        draw_b.height().get(),
    ];
    let vis_a_xywh = match img_a.fit {
        ImageFit::Cover => [
            lo_a.rect.x().get() + tx_a,
            lo_a.rect.y().get() + ty_a,
            lo_a.rect.width().get(),
            lo_a.rect.height().get(),
        ],
        ImageFit::Contain | ImageFit::Fill => draw_a_xywh,
    };
    let vis_b_xywh = match img_b.fit {
        ImageFit::Cover => [
            lo_b.rect.x().get() + tx_b,
            lo_b.rect.y().get() + ty_b,
            lo_b.rect.width().get(),
            lo_b.rect.height().get(),
        ],
        ImageFit::Contain | ImageFit::Fill => draw_b_xywh,
    };

    let draw_p = lerp_rect_edges_f64(draw_a_xywh, draw_b_xywh, p);
    let vis_p = lerp_rect_edges_f64(vis_a_xywh, vis_b_xywh, p);
    if !draw_p[0].is_finite()
        || !draw_p[1].is_finite()
        || !draw_p[2].is_finite()
        || !draw_p[3].is_finite()
        || !vis_p[0].is_finite()
        || !vis_p[1].is_finite()
        || !vis_p[2].is_finite()
        || !vis_p[3].is_finite()
        || draw_p[2] <= 0.0
        || draw_p[3] <= 0.0
        || vis_p[2] <= 0.0
        || vis_p[3] <= 0.0
    {
        return Ok(());
    }

    let fit = match (img_a.fit, img_b.fit) {
        (ImageFit::Cover, ImageFit::Cover)
        | (ImageFit::Cover, ImageFit::Contain)
        | (ImageFit::Contain, ImageFit::Cover)
        | (ImageFit::Cover, ImageFit::Fill)
        | (ImageFit::Fill, ImageFit::Cover) => ImageFit::Cover,
        (ImageFit::Contain, ImageFit::Contain) => ImageFit::Contain,
        (ImageFit::Fill, ImageFit::Fill) => ImageFit::Fill,
        (ImageFit::Contain, ImageFit::Fill) | (ImageFit::Fill, ImageFit::Contain) => img_a.fit,
    };

    let mut draw = |t: &mut RenderTarget<'_>| -> Result<(), F10Error> {
        match &asset.payload {
            DecodedImagePayload::Raster { orientation, .. } => paint_raster_image(
                t,
                env.raster_images,
                RasterImageDrawRequest {
                    asset_id: img_a.asset_id,
                    asset,
                    orientation: *orientation,
                    fit,
                    slot_rect: vis_p,
                    draw_rect: draw_p,
                },
            ),
            #[cfg(feature = "svg")]
            DecodedImagePayload::Svg {
                tree,
                has_visible_content,
                ..
            } => paint_svg_image(
                t,
                SvgImageDrawRequest {
                    asset_key: asset.key.as_str(),
                    tree,
                    has_visible_content: *has_visible_content,
                    fit,
                    slot_rect: vis_p,
                    draw_rect: draw_p,
                },
            ),
        }
    };

    if op_p < 1.0 {
        dst_target.with_opacity_layer(op_p, xywh_to_bbox(vis_p), draw)
    } else {
        draw(dst_target)
    }
}

fn render_vector_text_direct_actor(
    dst_target: &mut RenderTarget<'_>,
    env: &mut MorphActorDrawEnv<'_>,
    actor: ResolvedMorphActor,
) -> Result<(), F10Error> {
    let (Some(bn_a), Some(bn_b), Some(lo_a), Some(lo_b)) = (
        env.inner.doc.node(actor.from_node),
        env.inner.doc.node(actor.to_node),
        env.inner.layout.node(actor.from_node),
        env.inner.layout.node(actor.to_node),
    ) else {
        return Ok(());
    };
    let (BoundNode::Text(text_a), BoundNode::Text(text_b)) = (&bn_a.kind, &bn_b.kind) else {
        return Ok(());
    };
    let (LaidOutNodeKind::Text(para_a), LaidOutNodeKind::Text(para_b)) = (&lo_a.kind, &lo_b.kind)
    else {
        return Ok(());
    };

    let p = f64::from(env.progress);
    let eff_op_a = f64::from(actor.from_state.effective_opacity);
    let eff_op_b = f64::from(actor.to_state.effective_opacity);
    let op_p_f64 = lerp_f64(eff_op_a, eff_op_b, p);
    if !op_p_f64.is_finite() || op_p_f64 <= 0.0 {
        return Ok(());
    }
    let op_p = op_p_f64.clamp(0.0, 1.0) as f32;
    let (wa_scale, wb_scale) = if op_p < 1.0 {
        (eff_op_a / op_p_f64, eff_op_b / op_p_f64)
    } else {
        (1.0, 1.0)
    };

    let ox_a = f64::from(lo_a.rect.x().get()) + f64::from(actor.from_state.effective_ts.tx);
    let oy_a = f64::from(lo_a.rect.y().get()) + f64::from(actor.from_state.effective_ts.ty);
    let ox_b = f64::from(lo_b.rect.x().get()) + f64::from(actor.to_state.effective_ts.tx);
    let oy_b = f64::from(lo_b.rect.y().get()) + f64::from(actor.to_state.effective_ts.ty);

    let mut interp_bounds: Option<[f32; 4]> = None;
    for (line_a, line_b) in para_a.lines.iter().zip(&para_b.lines) {
        for (run_a, run_b) in line_a.glyph_runs.iter().zip(&line_b.glyph_runs) {
            if run_a.glyphs.is_empty() || !run_a.font_size.is_positive() {
                continue;
            }
            let rx_p = lerp_f64(
                ox_a + f64::from(run_a.x.get()),
                ox_b + f64::from(run_b.x.get()),
                p,
            ) as f32;
            let by_p = lerp_f64(
                oy_a + f64::from(run_a.baseline_y.get()),
                oy_b + f64::from(run_b.baseline_y.get()),
                p,
            ) as f32;
            let sz = run_a.font_size.get().max(1.0);
            let adv = run_a.advance.get().max(0.0);
            let ul_ext = run_a.underline_offset.get().abs() + run_a.underline_thickness.get();
            let run_bbox = [
                rx_p - sz * 0.5,
                by_p - sz * 1.25,
                rx_p + adv + sz * 0.5,
                by_p + sz * 0.5 + ul_ext,
            ];
            interp_bounds = Some(match interp_bounds {
                Some(prev) => union_bbox(prev, run_bbox),
                None => run_bbox,
            });

            if let (Some(idx_a), Some(idx_b)) = (
                usize::try_from(run_a.run_index).ok(),
                usize::try_from(run_b.run_index).ok(),
            ) && let (Some(br_a), Some(br_b)) = (text_a.runs.get(idx_a), text_b.runs.get(idx_b))
                && br_a.style.underline
                && run_a.underline_thickness.is_positive()
            {
                let segs_a = collect_run_underline_segments(line_a, run_a, br_a.link_index);
                let segs_b = collect_run_underline_segments(line_b, run_b, br_b.link_index);
                let ul_y = by_p + run_a.underline_offset.get();
                let half_t = run_a.underline_thickness.get() * 0.5;
                for ((sa0, sa1), (sb0, sb1)) in segs_a.into_iter().zip(segs_b) {
                    let x1_p = lerp_f64(ox_a + f64::from(sa0), ox_b + f64::from(sb0), p) as f32;
                    let x2_p = lerp_f64(ox_a + f64::from(sa1), ox_b + f64::from(sb1), p) as f32;
                    let ul_bbox = [x1_p, ul_y - half_t, x2_p, ul_y + half_t];
                    interp_bounds = Some(match interp_bounds {
                        Some(prev) => union_bbox(prev, ul_bbox),
                        None => ul_bbox,
                    });
                }
            }
        }
    }

    let Some(bounds) = interp_bounds else {
        return Ok(());
    };

    let mut draw_runs = |t: &mut RenderTarget<'_>| -> Result<(), F10Error> {
        for (line_a, line_b) in para_a.lines.iter().zip(&para_b.lines) {
            for (run_a, run_b) in line_a.glyph_runs.iter().zip(&line_b.glyph_runs) {
                if run_a.glyphs.is_empty() || !run_a.font_size.is_positive() {
                    continue;
                }
                let (Some(idx_a), Some(idx_b)) = (
                    usize::try_from(run_a.run_index).ok(),
                    usize::try_from(run_b.run_index).ok(),
                ) else {
                    return Err(F10Error::RasterEmitFailed {
                        reason: format!(
                            "glyph run index ({}, {}) exceeds usize",
                            run_a.run_index, run_b.run_index
                        ),
                    });
                };
                let (Some(br_a), Some(br_b)) = (text_a.runs.get(idx_a), text_b.runs.get(idx_b))
                else {
                    return Err(F10Error::RasterEmitFailed {
                        reason: format!("missing bound text run ({idx_a}, {idx_b})"),
                    });
                };
                let color_p = lerp_premul_rgba_weighted(
                    br_a.style.color,
                    wa_scale,
                    br_b.style.color,
                    wb_scale,
                    p,
                );
                if color_p.a == 0 {
                    continue;
                }

                let run_x_p = lerp_f64(
                    ox_a + f64::from(run_a.x.get()),
                    ox_b + f64::from(run_b.x.get()),
                    p,
                ) as f32;
                let run_y_p = lerp_f64(
                    oy_a + f64::from(run_a.baseline_y.get()),
                    oy_b + f64::from(run_b.baseline_y.get()),
                    p,
                ) as f32;

                let fast_base_y_px = draw_shaped_glyph_run(
                    t,
                    &env.inner.fonts,
                    env.glyph_cache,
                    run_a,
                    run_x_p,
                    run_y_p,
                    color_p,
                )?;

                if br_a.style.underline && run_a.underline_thickness.is_positive() {
                    let segs_a = collect_run_underline_segments(line_a, run_a, br_a.link_index);
                    let segs_b = collect_run_underline_segments(line_b, run_b, br_b.link_index);
                    for ((sa0, sa1), (sb0, sb1)) in segs_a.into_iter().zip(segs_b) {
                        let seg_x1_p =
                            lerp_f64(ox_a + f64::from(sa0), ox_b + f64::from(sb0), p) as f32;
                        let seg_x2_p =
                            lerp_f64(ox_a + f64::from(sa1), ox_b + f64::from(sb1), p) as f32;
                        draw_text_underline_segment(
                            t,
                            UnderlineDrawArgs {
                                fast_base_y_px,
                                node_x: 0.0,
                                seg_start: seg_x1_p,
                                seg_end: seg_x2_p,
                                origin_y: run_y_p,
                                glyph_run: run_a,
                                color: color_p,
                            },
                        );
                    }
                }
            }
        }
        Ok(())
    };

    if op_p < 1.0 {
        dst_target.with_opacity_layer(op_p, bounds, draw_runs)
    } else {
        draw_runs(dst_target)
    }
}

fn render_vector_text_crossfade_actor(
    dst_target: &mut RenderTarget<'_>,
    env: &mut MorphActorDrawEnv<'_>,
    actor: ResolvedMorphActor,
) -> Result<(), F10Error> {
    let (Some(bn_a), Some(bn_b), Some(lo_a), Some(lo_b)) = (
        env.inner.doc.node(actor.from_node),
        env.inner.doc.node(actor.to_node),
        env.inner.layout.node(actor.from_node),
        env.inner.layout.node(actor.to_node),
    ) else {
        return Ok(());
    };
    let (BoundNode::Text(text_a), BoundNode::Text(text_b)) = (&bn_a.kind, &bn_b.kind) else {
        return Ok(());
    };
    let (LaidOutNodeKind::Text(para_a), LaidOutNodeKind::Text(para_b)) = (&lo_a.kind, &lo_b.kind)
    else {
        return Ok(());
    };

    let ox_a = lo_a.rect.x().get() + actor.from_state.effective_ts.tx;
    let oy_a = lo_a.rect.y().get() + actor.from_state.effective_ts.ty;
    let ox_b = lo_b.rect.x().get() + actor.to_state.effective_ts.tx;
    let oy_b = lo_b.rect.y().get() + actor.to_state.effective_ts.ty;

    let ink_a = compute_text_ink_metrics(ox_a, oy_a, para_a);
    let ink_b = compute_text_ink_metrics(ox_b, oy_b, para_b);

    let anchor_from_ink = |m: TextInkMetrics, align, is_rtl: bool| -> (f64, f64, f64) {
        let ax = match resolve_physical_align(align, is_rtl) {
            PhysicalTextAlign::Left => m.min_x,
            PhysicalTextAlign::Center => (m.min_x + m.max_x) * 0.5,
            PhysicalTextAlign::Right => m.max_x,
        };
        (ax, m.min_y, m.first_line_h)
    };
    let anchor_from_empty_rect =
        |rx: f32, ry: f32, rw: f32, align, other_rtl: bool, other_h: f64| -> (f64, f64, f64) {
            let ax = match resolve_physical_align(align, other_rtl) {
                PhysicalTextAlign::Left => f64::from(rx),
                PhysicalTextAlign::Center => f64::from(rx) + f64::from(rw) * 0.5,
                PhysicalTextAlign::Right => f64::from(rx) + f64::from(rw),
            };
            (ax, f64::from(ry), other_h)
        };

    let ((ax_a, ay_a, ref_h_a), (ax_b, ay_b, ref_h_b)) = match (ink_a, ink_b) {
        (None, None) => return Ok(()),
        (Some(ma), Some(mb)) => (
            anchor_from_ink(ma, text_a.align, para_a.is_rtl),
            anchor_from_ink(mb, text_b.align, para_b.is_rtl),
        ),
        (None, Some(mb)) => (
            anchor_from_empty_rect(
                ox_a,
                oy_a,
                lo_a.rect.width().get(),
                text_a.align,
                para_b.is_rtl,
                mb.first_line_h,
            ),
            anchor_from_ink(mb, text_b.align, para_b.is_rtl),
        ),
        (Some(ma), None) => (
            anchor_from_ink(ma, text_a.align, para_a.is_rtl),
            anchor_from_empty_rect(
                ox_b,
                oy_b,
                lo_b.rect.width().get(),
                text_b.align,
                para_a.is_rtl,
                ma.first_line_h,
            ),
        ),
    };

    let p = f64::from(env.progress);
    let ax_p = lerp_f64(ax_a, ax_b, p);
    let ay_p = lerp_f64(ay_a, ay_b, p);
    let ref_h_p = lerp_f64(ref_h_a, ref_h_b, p);
    if !ax_p.is_finite()
        || !ay_p.is_finite()
        || !ref_h_p.is_finite()
        || ref_h_a <= 0.0
        || ref_h_b <= 0.0
        || ref_h_p <= 0.0
    {
        return Ok(());
    }

    let same_h = ref_h_a == ref_h_b;
    let s_a = if same_h {
        1.0_f32
    } else {
        (ref_h_p / ref_h_a) as f32
    };
    let s_b = if same_h {
        1.0_f32
    } else {
        (ref_h_p / ref_h_b) as f32
    };

    let build_anchor_map = |ax: f64, ay: f64, s: f32| -> Transform {
        if s == 1.0 {
            Transform::from_translate((ax_p - ax) as f32, (ay_p - ay) as f32)
        } else {
            Transform::from_translate(ax_p as f32, ay_p as f32)
                .pre_scale(s, s)
                .pre_translate(-(ax as f32), -(ay as f32))
        }
    };
    let map_a = build_anchor_map(ax_a, ay_a, s_a);
    let map_b = build_anchor_map(ax_b, ay_b, s_b);
    if !map_a.is_finite() || !map_b.is_finite() {
        return Ok(());
    }

    let bounds_ts_a = dst_target.page_transform().pre_concat(map_a);
    let bounds_ts_b = dst_target.page_transform().pre_concat(map_b);

    let px_a = ink_a
        .and_then(|_| paragraph_paint_bounds(ox_a, oy_a, para_a))
        .and_then(|b| transform_bbox_corners(bounds_ts_a, b));
    let px_b = ink_b
        .and_then(|_| paragraph_paint_bounds(ox_b, oy_b, para_b))
        .and_then(|b| transform_bbox_corners(bounds_ts_b, b));
    let px_bounds = match (px_a, px_b) {
        (Some(a), Some(b)) => union_bbox(a, b),
        (Some(a), None) => a,
        (None, Some(b)) => b,
        (None, None) => return Ok(()),
    };

    let Some((lx0, ly0, lw, lh)) = allocate_tight_actor_rect(dst_target, px_bounds)? else {
        return Ok(());
    };

    let shift_to_pm = Transform::from_translate(-(lx0 as f32), -(ly0 as f32));
    let w_b = (p.clamp(0.0, 1.0) * 256.0).round() as u32;
    let w_a = 256_u32.saturating_sub(w_b);
    let blit_paint = PixmapPaint {
        opacity: 1.0,
        blend_mode: BlendMode::SourceOver,
        quality: FilterQuality::Nearest,
    };

    let render_ep = |pm: &mut Pixmap,
                     mask_pool: &mut MaskPool,
                     glyph_cache: &mut super::text::GlyphOutlineCache,
                     bound_text: &BoundText,
                     para: &ShapedParagraph,
                     ox: f32,
                     oy: f32,
                     ts: Transform,
                     eff_op: f32|
     -> Result<(), F10Error> {
        let mut t = RenderTarget::with_transform(pm, mask_pool, env.vp_from.scale, ts, false);
        let res = paint_paragraph(&mut t, &env.inner.fonts, glyph_cache, para, ox, oy, |idx| {
            bound_text
                .runs
                .get(idx)
                .map(|r| (r.style, r.link_index))
                .ok_or_else(|| F10Error::RasterEmitFailed {
                    reason: format!(
                        "glyph run index {idx} out of bounds for {} bound text runs",
                        bound_text.runs.len()
                    ),
                })
        });
        t.finish();
        res?;
        if eff_op < 1.0 {
            scale_pixmap_premultiplied(pm, eff_op);
        }
        Ok(())
    };

    match (ink_a.is_some(), ink_b.is_some()) {
        (true, true) => {
            let mut pm_a = Pixmap::new(lw, lh).ok_or_else(|| F10Error::RasterEmitFailed {
                reason: format!("failed to allocate morph text A ({lw}x{lh})"),
            })?;
            let mut pm_b = Pixmap::new(lw, lh).ok_or_else(|| F10Error::RasterEmitFailed {
                reason: format!("failed to allocate morph text B ({lw}x{lh})"),
            })?;
            render_ep(
                &mut pm_a,
                dst_target.mask_pool,
                env.glyph_cache,
                text_a,
                para_a,
                ox_a,
                oy_a,
                shift_to_pm.pre_concat(bounds_ts_a),
                actor.from_state.effective_opacity,
            )?;
            render_ep(
                &mut pm_b,
                dst_target.mask_pool,
                env.glyph_cache,
                text_b,
                para_b,
                ox_b,
                oy_b,
                shift_to_pm.pre_concat(bounds_ts_b),
                actor.to_state.effective_opacity,
            )?;
            blend_pixmaps_premultiplied_in_place(&mut pm_a, &pm_b, env.progress);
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
                reason: format!("failed to allocate morph text A ({lw}x{lh})"),
            })?;
            render_ep(
                &mut pm_a,
                dst_target.mask_pool,
                env.glyph_cache,
                text_a,
                para_a,
                ox_a,
                oy_a,
                shift_to_pm.pre_concat(bounds_ts_a),
                actor.from_state.effective_opacity,
            )?;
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
                reason: format!("failed to allocate morph text B ({lw}x{lh})"),
            })?;
            render_ep(
                &mut pm_b,
                dst_target.mask_pool,
                env.glyph_cache,
                text_b,
                para_b,
                ox_b,
                oy_b,
                shift_to_pm.pre_concat(bounds_ts_b),
                actor.to_state.effective_opacity,
            )?;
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

fn render_vector_rule_actor(
    dst_target: &mut RenderTarget<'_>,
    env: &mut MorphActorDrawEnv<'_>,
    actor: ResolvedMorphActor,
) -> Result<(), F10Error> {
    let (Some(bn_a), Some(bn_b), Some(lo_a), Some(lo_b)) = (
        env.inner.doc.node(actor.from_node),
        env.inner.doc.node(actor.to_node),
        env.inner.layout.node(actor.from_node),
        env.inner.layout.node(actor.to_node),
    ) else {
        return Ok(());
    };
    let (BoundNode::Rule(rule_a), BoundNode::Rule(rule_b)) = (&bn_a.kind, &bn_b.kind) else {
        return Ok(());
    };

    let (Some((sa, ea)), Some((sb, eb))) = (
        shifted_rule_segment(rule_a, lo_a.rect, actor.from_state.effective_ts),
        shifted_rule_segment(rule_b, lo_b.rect, actor.to_state.effective_ts),
    ) else {
        return Ok(());
    };

    let p = f64::from(env.progress);
    let start_p = (
        lerp_f64(sa.0, sb.0, p) as f32,
        lerp_f64(sa.1, sb.1, p) as f32,
    );
    let end_p = (
        lerp_f64(ea.0, eb.0, p) as f32,
        lerp_f64(ea.1, eb.1, p) as f32,
    );
    if !start_p.0.is_finite()
        || !start_p.1.is_finite()
        || !end_p.0.is_finite()
        || !end_p.1.is_finite()
        || start_p == end_p
    {
        return Ok(());
    }

    let wa_f64 = if rule_a.weight.is_positive() {
        f64::from(rule_a.weight.get())
    } else {
        0.0
    };
    let wb_f64 = if rule_b.weight.is_positive() {
        f64::from(rule_b.weight.get())
    } else {
        0.0
    };
    let weight_p = lerp_f64(wa_f64, wb_f64, p) as f32;
    let ca = if rule_a.weight.is_positive() {
        rule_a.color
    } else {
        TRANSPARENT_RGBA
    };
    let cb = if rule_b.weight.is_positive() {
        rule_b.color
    } else {
        TRANSPARENT_RGBA
    };

    if rule_a.style == rule_b.style
        && rule_a.start_arrow == rule_b.start_arrow
        && rule_a.end_arrow == rule_b.end_arrow
    {
        if !is_stroke_weight_drawable(rule_a.style, weight_p) {
            return Ok(());
        }
        let Ok(weight_pt) = Pt::positive("morph_rule_weight", weight_p) else {
            return Ok(());
        };
        let eff_op_a = f64::from(actor.from_state.effective_opacity);
        let eff_op_b = f64::from(actor.to_state.effective_opacity);
        let op_p_f64 = lerp_f64(eff_op_a, eff_op_b, p);
        if !op_p_f64.is_finite() || op_p_f64 <= 0.0 {
            return Ok(());
        }
        let op_p = op_p_f64.clamp(0.0, 1.0) as f32;
        let (wa_scale, wb_scale) = if op_p < 1.0 {
            (eff_op_a / op_p_f64, eff_op_b / op_p_f64)
        } else {
            (1.0, 1.0)
        };
        let color_p = lerp_premul_rgba_weighted(ca, wa_scale, cb, wb_scale, p);
        if color_p.a == 0 {
            return Ok(());
        }
        let side = BoundStrokeSide {
            weight: weight_pt,
            color: color_p,
            style: rule_a.style,
        };
        let pad = rule_arrow_pad(weight_p, rule_a.start_arrow, rule_a.end_arrow);
        let rule_bbox = [
            start_p.0.min(end_p.0) - pad,
            start_p.1.min(end_p.1) - pad,
            start_p.0.max(end_p.0) + pad,
            start_p.1.max(end_p.1) + pad,
        ];
        if op_p < 1.0 {
            dst_target.with_opacity_layer(op_p, rule_bbox, |t| {
                draw_arrowed_segment(
                    t,
                    start_p,
                    end_p,
                    side,
                    rule_a.start_arrow,
                    rule_a.end_arrow,
                )
            })
        } else {
            draw_arrowed_segment(
                dst_target,
                start_p,
                end_p,
                side,
                rule_a.start_arrow,
                rule_a.end_arrow,
            )
        }
    } else {
        let draw_a = ca.a > 0 && is_stroke_weight_drawable(rule_a.style, weight_p);
        let draw_b = cb.a > 0 && is_stroke_weight_drawable(rule_b.style, weight_p);
        if !draw_a && !draw_b {
            return Ok(());
        }
        let Ok(weight_pt) = Pt::positive("morph_rule_weight", weight_p) else {
            return Ok(());
        };
        let pad_a = if draw_a {
            rule_arrow_pad(weight_p, rule_a.start_arrow, rule_a.end_arrow)
        } else {
            0.0
        };
        let pad_b = if draw_b {
            rule_arrow_pad(weight_p, rule_b.start_arrow, rule_b.end_arrow)
        } else {
            0.0
        };
        let pad = pad_a.max(pad_b);
        let rule_bbox = [
            start_p.0.min(end_p.0) - pad,
            start_p.1.min(end_p.1) - pad,
            start_p.0.max(end_p.0) + pad,
            start_p.1.max(end_p.1) + pad,
        ];
        let Some(px_bounds) = transform_bbox_corners(dst_target.page_transform(), rule_bbox) else {
            return Ok(());
        };
        let Some((lx0, ly0, lw, lh)) = allocate_tight_actor_rect(dst_target, px_bounds)? else {
            return Ok(());
        };
        let off_ts = Transform::from_translate(-(lx0 as f32), -(ly0 as f32))
            .pre_concat(dst_target.page_transform());

        let w_b = (p.clamp(0.0, 1.0) * 256.0).round() as u32;
        let w_a = 256_u32.saturating_sub(w_b);
        let blit_paint = PixmapPaint {
            opacity: 1.0,
            blend_mode: BlendMode::SourceOver,
            quality: FilterQuality::Nearest,
        };

        let paint_side = |pm: &mut Pixmap,
                          mask_pool: &mut MaskPool,
                          color: Rgba,
                          style: StrokeStyle,
                          start_arrow: ArrowHead,
                          end_arrow: ArrowHead,
                          eff_op: f32|
         -> Result<(), F10Error> {
            let side = BoundStrokeSide {
                weight: weight_pt,
                color,
                style,
            };
            let mut t =
                RenderTarget::with_transform(pm, mask_pool, env.vp_from.scale, off_ts, false);
            let res = draw_arrowed_segment(&mut t, start_p, end_p, side, start_arrow, end_arrow);
            t.finish();
            res?;
            if eff_op < 1.0 {
                scale_pixmap_premultiplied(pm, eff_op);
            }
            Ok(())
        };

        match (draw_a, draw_b) {
            (true, true) => {
                let mut pm_a = Pixmap::new(lw, lh).ok_or_else(|| F10Error::RasterEmitFailed {
                    reason: format!("failed to allocate morph rule A ({lw}x{lh})"),
                })?;
                let mut pm_b = Pixmap::new(lw, lh).ok_or_else(|| F10Error::RasterEmitFailed {
                    reason: format!("failed to allocate morph rule B ({lw}x{lh})"),
                })?;
                paint_side(
                    &mut pm_a,
                    dst_target.mask_pool,
                    ca,
                    rule_a.style,
                    rule_a.start_arrow,
                    rule_a.end_arrow,
                    actor.from_state.effective_opacity,
                )?;
                paint_side(
                    &mut pm_b,
                    dst_target.mask_pool,
                    cb,
                    rule_b.style,
                    rule_b.start_arrow,
                    rule_b.end_arrow,
                    actor.to_state.effective_opacity,
                )?;
                blend_pixmaps_premultiplied_in_place(&mut pm_a, &pm_b, env.progress);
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
                    reason: format!("failed to allocate morph rule A ({lw}x{lh})"),
                })?;
                paint_side(
                    &mut pm_a,
                    dst_target.mask_pool,
                    ca,
                    rule_a.style,
                    rule_a.start_arrow,
                    rule_a.end_arrow,
                    actor.from_state.effective_opacity,
                )?;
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
                    reason: format!("failed to allocate morph rule B ({lw}x{lh})"),
                })?;
                paint_side(
                    &mut pm_b,
                    dst_target.mask_pool,
                    cb,
                    rule_b.style,
                    rule_b.start_arrow,
                    rule_b.end_arrow,
                    actor.to_state.effective_opacity,
                )?;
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
}

fn render_chart_actor_dispatch(
    dst_target: &mut RenderTarget<'_>,
    env: &mut MorphActorDrawEnv<'_>,
    actor: ResolvedMorphActor,
) -> Result<(), F10Error> {
    let (Some(bn_a), Some(bn_b), Some(lo_a), Some(lo_b)) = (
        env.inner.doc.node(actor.from_node),
        env.inner.doc.node(actor.to_node),
        env.inner.layout.node(actor.from_node),
        env.inner.layout.node(actor.to_node),
    ) else {
        return Ok(());
    };
    let (BoundNode::Chart(chart_a), BoundNode::Chart(chart_b)) = (&bn_a.kind, &bn_b.kind) else {
        return Ok(());
    };
    let (LaidOutNodeKind::Chart(scene_a), LaidOutNodeKind::Chart(scene_b)) =
        (&lo_a.kind, &lo_b.kind)
    else {
        return Ok(());
    };

    let origin_a = (
        f64::from(lo_a.rect.x().get()) + f64::from(actor.from_state.effective_ts.tx),
        f64::from(lo_a.rect.y().get()) + f64::from(actor.from_state.effective_ts.ty),
    );
    let origin_b = (
        f64::from(lo_b.rect.x().get()) + f64::from(actor.to_state.effective_ts.tx),
        f64::from(lo_b.rect.y().get()) + f64::from(actor.to_state.effective_ts.ty),
    );
    let ov_a = env
        .active_from
        .and_then(|fs| fs.chart_overrides.get(&actor.from_node))
        .filter(|ov| ov.has_active);
    let ov_b = env
        .active_to
        .and_then(|fs| fs.chart_overrides.get(&actor.to_node))
        .filter(|ov| ov.has_active);

    super::morph_chart::render_chart_actor(
        dst_target,
        super::morph_chart::ChartMorphArgs {
            fonts: &env.inner.fonts,
            glyph_cache: env.glyph_cache,
            chart_texts: env.chart_texts,
            tick_shaper: env.tick_shaper,
            tick_texts: env.tick_texts,
            base_scale: env.vp_from.scale,
            from_node: actor.from_node,
            to_node: actor.to_node,
            chart_a,
            chart_b,
            scene_a,
            scene_b,
            origin_a,
            origin_b,
            eff_op_a: actor.from_state.effective_opacity,
            eff_op_b: actor.to_state.effective_opacity,
            resting_snap_baseline_y: env.resting_snap_baseline_y
                && actor.from_state.effective_ts.ty == 0.0
                && actor.to_state.effective_ts.ty == 0.0,
            ov_a,
            ov_b,
            progress: env.progress,
        },
    )
}

fn unmatched_root_bounds(
    doc: &BoundDocument,
    layout: &LaidOutDocument,
    root_id: NodeId,
    frame: Option<&ValidatedFrameState>,
    excluded: &IndexSet<NodeId>,
) -> Option<[f32; 4]> {
    if excluded.contains(&root_id) {
        return None;
    }
    let mut bbox = compute_subtree_bounds_excluding(doc, layout, root_id, frame, Some(excluded))?;
    if let Some(tr) = frame
        .and_then(|fs| fs.node_overrides.get(&root_id))
        .and_then(|ov| ov.transform)
        .filter(|tr| !tr.is_identity() && !tr.is_singular())
        && let Some(lo) = layout.node(root_id)
    {
        bbox = expand_bbox_by_transform(bbox, rect_to_bbox(lo.rect), tr);
    }
    Some(bbox)
}

fn plan_has_content_for_pass(plan: &UnmatchedLayerPlan, pass: UnmatchedPass) -> bool {
    match pass {
        UnmatchedPass::Behind => plan.has_behind_content,
        UnmatchedPass::Foreground => plan.has_foreground_content,
    }
}

fn paint_diagram_unmatched_root_list(
    target: &mut RenderTarget<'_>,
    env: &mut MorphActorDrawEnv<'_>,
    page_idx: usize,
    frame: Option<&ValidatedFrameState>,
    excluded: &IndexSet<NodeId>,
    pass: UnmatchedPass,
    roots: &[(NodeId, &UnmatchedLayerPlan)],
) -> Result<(), F10Error> {
    for &(root_id, plan) in roots {
        let mut ctx = RasterContext {
            inner: env.inner,
            page_idx,
            glyph_cache: env.glyph_cache,
            raster_images: env.raster_images,
            chart_texts: env.chart_texts,
            dashed_paths: env.dashed_paths,
            frame,
            morph_paint: Some(MorphPaintMode::Unmatched(UnmatchedPassFilter {
                pass,
                excluded,
                foreground_roots: &plan.foreground_roots,
                foreground_ancestors: &plan.foreground_ancestors,
                foreground_diagram_connectors: &plan.foreground_diagram_connectors,
            })),
            morph_in_foreground: false,
        };
        ctx.paint_node(target, root_id)?;
    }
    Ok(())
}

struct DiagramUnmatchedPassArgs<'a> {
    actor: ResolvedMorphActor,
    pass: UnmatchedPass,
    roots_a: &'a [(NodeId, &'a UnmatchedLayerPlan)],
    roots_b: &'a [(NodeId, &'a UnmatchedLayerPlan)],
    has_unmatched_ov: bool,
}

fn render_diagram_unmatched_roots(
    target: &mut RenderTarget<'_>,
    env: &mut MorphActorDrawEnv<'_>,
    args: DiagramUnmatchedPassArgs<'_>,
) -> Result<(), F10Error> {
    let active_a: Vec<(NodeId, &UnmatchedLayerPlan)> = args
        .roots_a
        .iter()
        .copied()
        .filter(|&(root_id, plan)| {
            !env.active_excluded_from.contains(&root_id)
                && plan_has_content_for_pass(plan, args.pass)
        })
        .collect();
    let active_b: Vec<(NodeId, &UnmatchedLayerPlan)> = args
        .roots_b
        .iter()
        .copied()
        .filter(|&(root_id, plan)| {
            !env.active_excluded_to.contains(&root_id) && plan_has_content_for_pass(plan, args.pass)
        })
        .collect();

    if active_a.is_empty() && active_b.is_empty() {
        return Ok(());
    }

    let ts_a = args.actor.from_state.effective_ts;
    let ts_b = args.actor.to_state.effective_ts;
    let op_a = args.actor.from_state.effective_opacity;
    let op_b = args.actor.to_state.effective_opacity;
    let p = f64::from(env.progress);
    let same_diag_node = env.same_page_idx && args.actor.from_node == args.actor.to_node;

    let collect_union_bbox = |roots: &[(NodeId, &UnmatchedLayerPlan)],
                              frame: Option<&ValidatedFrameState>,
                              excluded: &IndexSet<NodeId>|
     -> Option<[f32; 4]> {
        let mut out: Option<[f32; 4]> = None;
        for &(root_id, _) in roots {
            if let Some(b) =
                unmatched_root_bounds(&env.inner.doc, &env.inner.layout, root_id, frame, excluded)
            {
                out = Some(match out {
                    Some(prev) => union_bbox(prev, b),
                    None => b,
                });
            }
        }
        out
    };

    if same_diag_node {
        let ts_p = Transform::from_translate(
            lerp_f64(f64::from(ts_a.tx), f64::from(ts_b.tx), p) as f32,
            lerp_f64(f64::from(ts_a.ty), f64::from(ts_b.ty), p) as f32,
        );
        if !args.has_unmatched_ov {
            let op_p = lerp_f64(f64::from(op_a), f64::from(op_b), p).clamp(0.0, 1.0) as f32;
            if op_p <= 0.0 || active_a.is_empty() {
                return Ok(());
            }
            let union_bbox_a = collect_union_bbox(&active_a, None, env.active_excluded_from);
            let stationary_snap = env.resting_snap_baseline_y && ts_a == ts_b && ts_p.ty == 0.0;
            let prev_snap = target.snap_baseline_y;
            target.snap_baseline_y = stationary_snap;
            let res = target.with_page_transform(ts_p, !stationary_snap, |st| {
                if op_p < 1.0 {
                    if let Some(bbox) = union_bbox_a {
                        st.with_opacity_layer(op_p, bbox, |lt| {
                            paint_diagram_unmatched_root_list(
                                lt,
                                env,
                                env.from_idx,
                                None,
                                env.active_excluded_from,
                                args.pass,
                                &active_a,
                            )
                        })
                    } else {
                        Ok(())
                    }
                } else {
                    paint_diagram_unmatched_root_list(
                        st,
                        env,
                        env.from_idx,
                        None,
                        env.active_excluded_from,
                        args.pass,
                        &active_a,
                    )
                }
            });
            target.snap_baseline_y = prev_snap;
            return res;
        }

        // Same-page diagram with unmatched overrides inside this subtree: render A and B shifted
        // by `ts_p` at `op_a`/`op_b` into tight-bbox pixmaps and `/ 256`-blend at `progress`.
        let bbox_a = if op_a > 0.0 && !active_a.is_empty() {
            collect_union_bbox(&active_a, env.active_from, env.active_excluded_from)
        } else {
            None
        };
        let bbox_b = if op_b > 0.0 && !active_b.is_empty() {
            collect_union_bbox(&active_b, env.active_to, env.active_excluded_to)
        } else {
            None
        };
        let page_bbox = match (bbox_a, bbox_b) {
            (Some(a), Some(b)) => union_bbox(a, b),
            (Some(a), None) => a,
            (None, Some(b)) => b,
            (None, None) => return Ok(()),
        };
        let shifted_page_ts = target.page_transform().pre_concat(ts_p);
        let Some(px_bounds) = transform_bbox_corners(shifted_page_ts, page_bbox) else {
            return Ok(());
        };
        let Some((lx0, ly0, lw, lh)) = allocate_tight_actor_rect(target, px_bounds)? else {
            return Ok(());
        };
        let off_ts =
            Transform::from_translate(-(lx0 as f32), -(ly0 as f32)).pre_concat(shifted_page_ts);

        let w_b = (p.clamp(0.0, 1.0) * 256.0).round() as u32;
        let w_a = 256_u32.saturating_sub(w_b);
        let blit_paint = PixmapPaint {
            opacity: 1.0,
            blend_mode: BlendMode::SourceOver,
            quality: FilterQuality::Nearest,
        };

        let paint_ep = |pm: &mut Pixmap,
                        mask_pool: &mut MaskPool,
                        env: &mut MorphActorDrawEnv<'_>,
                        page_idx: usize,
                        frame: Option<&ValidatedFrameState>,
                        excluded: &IndexSet<NodeId>,
                        roots: &[(NodeId, &UnmatchedLayerPlan)],
                        op: f32|
         -> Result<(), F10Error> {
            let mut t =
                RenderTarget::with_transform(pm, mask_pool, env.vp_from.scale, off_ts, false);
            let res = paint_diagram_unmatched_root_list(
                &mut t, env, page_idx, frame, excluded, args.pass, roots,
            );
            t.finish();
            res?;
            if op < 1.0 {
                scale_pixmap_premultiplied(pm, op);
            }
            Ok(())
        };

        match (bbox_a.is_some(), bbox_b.is_some()) {
            (true, true) => {
                let mut pm_a = Pixmap::new(lw, lh).ok_or_else(|| F10Error::RasterEmitFailed {
                    reason: format!("failed to allocate diagram unmatched A ({lw}x{lh})"),
                })?;
                let mut pm_b = Pixmap::new(lw, lh).ok_or_else(|| F10Error::RasterEmitFailed {
                    reason: format!("failed to allocate diagram unmatched B ({lw}x{lh})"),
                })?;
                paint_ep(
                    &mut pm_a,
                    target.mask_pool,
                    env,
                    env.from_idx,
                    env.active_from,
                    env.active_excluded_from,
                    &active_a,
                    op_a,
                )?;
                paint_ep(
                    &mut pm_b,
                    target.mask_pool,
                    env,
                    env.to_idx,
                    env.active_to,
                    env.active_excluded_to,
                    &active_b,
                    op_b,
                )?;
                blend_pixmaps_premultiplied_in_place(&mut pm_a, &pm_b, env.progress);
                target.pixmap.draw_pixmap(
                    lx0,
                    ly0,
                    pm_a.as_ref(),
                    &blit_paint,
                    Transform::identity(),
                    target.clips.active(),
                );
            }
            (true, false) => {
                let mut pm_a = Pixmap::new(lw, lh).ok_or_else(|| F10Error::RasterEmitFailed {
                    reason: format!("failed to allocate diagram unmatched A ({lw}x{lh})"),
                })?;
                paint_ep(
                    &mut pm_a,
                    target.mask_pool,
                    env,
                    env.from_idx,
                    env.active_from,
                    env.active_excluded_from,
                    &active_a,
                    op_a,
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
            }
            (false, true) => {
                let mut pm_b = Pixmap::new(lw, lh).ok_or_else(|| F10Error::RasterEmitFailed {
                    reason: format!("failed to allocate diagram unmatched B ({lw}x{lh})"),
                })?;
                paint_ep(
                    &mut pm_b,
                    target.mask_pool,
                    env,
                    env.to_idx,
                    env.active_to,
                    env.active_excluded_to,
                    &active_b,
                    op_b,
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
            }
            (false, false) => {}
        }
        return Ok(());
    }

    // Distinct pages: paint outgoing A shifted by `ts_a` at `op_a * alpha_a`, then incoming B
    // shifted by `ts_b` at `op_b * alpha_b`.
    let layer_op_a = (f64::from(op_a) * f64::from(env.alpha_a)).clamp(0.0, 1.0) as f32;
    if layer_op_a > 0.0
        && !active_a.is_empty()
        && let Some(union_bbox_a) =
            collect_union_bbox(&active_a, env.active_from, env.active_excluded_from)
    {
        target.with_page_transform(ts_a, true, |st| {
            if layer_op_a < 1.0 {
                st.with_opacity_layer(layer_op_a, union_bbox_a, |lt| {
                    paint_diagram_unmatched_root_list(
                        lt,
                        env,
                        env.from_idx,
                        env.active_from,
                        env.active_excluded_from,
                        args.pass,
                        &active_a,
                    )
                })
            } else {
                paint_diagram_unmatched_root_list(
                    st,
                    env,
                    env.from_idx,
                    env.active_from,
                    env.active_excluded_from,
                    args.pass,
                    &active_a,
                )
            }
        })?;
    }

    let layer_op_b = (f64::from(op_b) * f64::from(env.alpha_b)).clamp(0.0, 1.0) as f32;
    if layer_op_b > 0.0
        && !active_b.is_empty()
        && let Some(union_bbox_b) =
            collect_union_bbox(&active_b, env.active_to, env.active_excluded_to)
    {
        target.with_page_transform(ts_b, true, |st| {
            if layer_op_b < 1.0 {
                st.with_opacity_layer(layer_op_b, union_bbox_b, |lt| {
                    paint_diagram_unmatched_root_list(
                        lt,
                        env,
                        env.to_idx,
                        env.active_to,
                        env.active_excluded_to,
                        args.pass,
                        &active_b,
                    )
                })
            } else {
                paint_diagram_unmatched_root_list(
                    st,
                    env,
                    env.to_idx,
                    env.active_to,
                    env.active_excluded_to,
                    args.pass,
                    &active_b,
                )
            }
        })?;
    }

    Ok(())
}

fn render_diagram_actor_3stage(
    dst_target: &mut RenderTarget<'_>,
    env: &mut MorphActorDrawEnv<'_>,
    actor: ResolvedMorphActor,
) -> Result<(), F10Error> {
    let (Some(bn_a), Some(bn_b), Some(lo_a), Some(lo_b), Some(plan)) = (
        env.inner.doc.node(actor.from_node),
        env.inner.doc.node(actor.to_node),
        env.inner.layout.node(actor.from_node),
        env.inner.layout.node(actor.to_node),
        env.diagram_plans.get(&actor.to_node),
    ) else {
        return Ok(());
    };
    let (
        BoundNode::Diagram(bound_a),
        BoundNode::Diagram(bound_b),
        LaidOutNodeKind::Diagram(laid_a),
        LaidOutNodeKind::Diagram(laid_b),
    ) = (&bn_a.kind, &bn_b.kind, &lo_a.kind, &lo_b.kind)
    else {
        return Ok(());
    };

    let clips = resolve_actor_clips(env, actor);

    // Stage 1: `diagram.child` (unmatched Behind -> matched child actors -> unmatched Foreground).
    let child_roots_a = [(bound_a.child, &plan.child_plan_from)];
    let child_roots_b = [(bound_b.child, &plan.child_plan_to)];
    with_actor_clips(dst_target, &clips, |t| {
        render_diagram_unmatched_roots(
            t,
            env,
            DiagramUnmatchedPassArgs {
                actor,
                pass: UnmatchedPass::Behind,
                roots_a: &child_roots_a,
                roots_b: &child_roots_b,
                has_unmatched_ov: plan.child_has_unmatched_ov,
            },
        )
    })?;

    schedule_actors_in_subtree(dst_target, env, bound_b.child)?;

    with_actor_clips(dst_target, &clips, |t| {
        render_diagram_unmatched_roots(
            t,
            env,
            DiagramUnmatchedPassArgs {
                actor,
                pass: UnmatchedPass::Foreground,
                roots_a: &child_roots_a,
                roots_b: &child_roots_b,
                has_unmatched_ov: plan.child_has_unmatched_ov,
            },
        )
    })?;

    // Stage 2: `diagram.connectors` (strictly above Stage 1 and strictly below Stage 3).
    let ov_a = env
        .active_from
        .and_then(|fs| fs.diagram_overrides.get(&actor.from_node))
        .filter(|ov| ov.has_active);
    let ov_b = env
        .active_to
        .and_then(|fs| fs.diagram_overrides.get(&actor.to_node))
        .filter(|ov| ov.has_active);
    with_actor_clips(dst_target, &clips, |t| {
        super::morph_diagram::render_diagram_connectors(
            t,
            super::morph_diagram::DiagramConnectorsMorphArgs {
                dashed_paths: env.dashed_paths,
                base_scale: env.vp_from.scale,
                from_node: actor.from_node,
                to_node: actor.to_node,
                bound_a,
                bound_b,
                laid_a,
                laid_b,
                ts_a: actor.from_state.effective_ts,
                ts_b: actor.to_state.effective_ts,
                op_a: actor.from_state.effective_opacity,
                op_b: actor.to_state.effective_opacity,
                alpha_a: env.alpha_a,
                alpha_b: env.alpha_b,
                ov_a,
                ov_b,
                progress: env.progress,
            },
        )
    })?;

    // Stage 3: connector `label_nodes` (unmatched Behind -> matched label actors -> unmatched Foreground).
    let label_roots_a: Vec<(NodeId, &UnmatchedLayerPlan)> = plan
        .label_plans_from
        .iter()
        .map(|(&lbl_id, lbl_plan)| (lbl_id, lbl_plan))
        .collect();
    let label_roots_b: Vec<(NodeId, &UnmatchedLayerPlan)> = plan
        .label_plans_to
        .iter()
        .map(|(&lbl_id, lbl_plan)| (lbl_id, lbl_plan))
        .collect();

    with_actor_clips(dst_target, &clips, |t| {
        render_diagram_unmatched_roots(
            t,
            env,
            DiagramUnmatchedPassArgs {
                actor,
                pass: UnmatchedPass::Behind,
                roots_a: &label_roots_a,
                roots_b: &label_roots_b,
                has_unmatched_ov: plan.labels_have_unmatched_ov,
            },
        )
    })?;

    for lbl_id in collect_diagram_label_roots(laid_b) {
        schedule_actors_in_subtree(dst_target, env, lbl_id)?;
    }

    with_actor_clips(dst_target, &clips, |t| {
        render_diagram_unmatched_roots(
            t,
            env,
            DiagramUnmatchedPassArgs {
                actor,
                pass: UnmatchedPass::Foreground,
                roots_a: &label_roots_a,
                roots_b: &label_roots_b,
                has_unmatched_ov: plan.labels_have_unmatched_ov,
            },
        )
    })?;

    Ok(())
}

fn schedule_actors_in_subtree(
    dst_target: &mut RenderTarget<'_>,
    env: &mut MorphActorDrawEnv<'_>,
    node_id: NodeId,
) -> Result<(), F10Error> {
    let mut children = Vec::new();
    for_each_child_node(&env.inner.doc, &env.inner.layout, node_id, |child_id| {
        children.push(child_id);
    });

    if let Some(&actor) = env.actors_by_to_node.get(&node_id) {
        match actor.mode {
            MorphActorMode::ElidedWrapper => {
                for child_id in children {
                    schedule_actors_in_subtree(dst_target, env, child_id)?;
                }
            }
            MorphActorMode::VectorBox => {
                let clips = resolve_actor_clips(env, actor);
                if actor.split_box_around_descendants {
                    with_actor_clips(dst_target, &clips, |t| {
                        render_vector_box_actor(t, env, actor, BoxPaintPart::PreDescendant)
                    })?;
                    for child_id in children {
                        schedule_actors_in_subtree(dst_target, env, child_id)?;
                    }
                    with_actor_clips(dst_target, &clips, |t| {
                        render_vector_box_actor(t, env, actor, BoxPaintPart::StrokeOnly)
                    })?;
                } else {
                    with_actor_clips(dst_target, &clips, |t| {
                        render_vector_box_actor(t, env, actor, BoxPaintPart::Full)
                    })?;
                    for child_id in children {
                        schedule_actors_in_subtree(dst_target, env, child_id)?;
                    }
                }
            }
            MorphActorMode::VectorImage => {
                let clips = resolve_actor_clips(env, actor);
                with_actor_clips(dst_target, &clips, |t| {
                    render_vector_image_actor(t, env, actor)
                })?;
            }
            MorphActorMode::VectorTextDirect => {
                let clips = resolve_actor_clips(env, actor);
                with_actor_clips(dst_target, &clips, |t| {
                    render_vector_text_direct_actor(t, env, actor)
                })?;
            }
            MorphActorMode::VectorTextCrossFade => {
                let clips = resolve_actor_clips(env, actor);
                with_actor_clips(dst_target, &clips, |t| {
                    render_vector_text_crossfade_actor(t, env, actor)
                })?;
            }
            MorphActorMode::VectorRule => {
                let clips = resolve_actor_clips(env, actor);
                with_actor_clips(dst_target, &clips, |t| {
                    render_vector_rule_actor(t, env, actor)
                })?;
            }
            MorphActorMode::Chart => {
                let clips = resolve_actor_clips(env, actor);
                with_actor_clips(dst_target, &clips, |t| {
                    render_chart_actor_dispatch(t, env, actor)
                })?;
            }
            MorphActorMode::Diagram => {
                render_diagram_actor_3stage(dst_target, env, actor)?;
            }
            MorphActorMode::ViewTransition => {
                let clips = resolve_actor_clips(env, actor);
                if actor.split_box_around_descendants {
                    with_actor_clips(dst_target, &clips, |t| {
                        render_view_transition_actor(t, env, actor, BoxPaintPart::PreDescendant)
                    })?;
                    for child_id in children {
                        schedule_actors_in_subtree(dst_target, env, child_id)?;
                    }
                    with_actor_clips(dst_target, &clips, |t| {
                        render_view_transition_actor(t, env, actor, BoxPaintPart::StrokeOnly)
                    })?;
                } else {
                    with_actor_clips(dst_target, &clips, |t| {
                        render_view_transition_actor(t, env, actor, BoxPaintPart::Full)
                    })?;
                    for child_id in children {
                        schedule_actors_in_subtree(dst_target, env, child_id)?;
                    }
                }
            }
        }
    } else {
        for child_id in children {
            schedule_actors_in_subtree(dst_target, env, child_id)?;
        }
    }
    Ok(())
}

struct OverlayEndpoint<'a> {
    page_idx: usize,
    frame: Option<&'a ValidatedFrameState>,
    page_fill: Option<&'a BoundFill>,
    vp: ResolvedPageViewport,
    proj: &'a ResolvedCameraProjection,
}

fn paint_endpoint_overlay<F>(
    inner: &CompiledInner,
    caches: &mut RasterCaches,
    dst: &mut Pixmap,
    ep: &OverlayEndpoint<'_>,
    draw: F,
) -> Result<(), F10Error>
where
    F: FnOnce(&mut RasterContext<'_>, &mut RenderTarget<'_>) -> Result<(), F10Error>,
{
    let mut target = RenderTarget::with_transform(
        dst,
        &mut caches.mask_pool,
        ep.vp.scale,
        ep.proj.pass1_ts,
        !ep.proj.has_camera_zoom,
    );
    let paint_result = {
        let mut ctx = RasterContext {
            inner,
            page_idx: ep.page_idx,
            glyph_cache: &mut caches.glyph_cache,
            raster_images: &mut caches.raster_images,
            chart_texts: &mut caches.chart_texts,
            dashed_paths: &mut caches.dashed_paths,
            frame: ep.frame,
            morph_paint: None,
            morph_in_foreground: false,
        };
        if let Some([cx, cy, cw, ch]) = ep.proj.mediabox_clip_rect {
            if let Some(clip_path) = rounded_rect_path(cx, cy, cw, ch, 0.0) {
                target.with_clip_path(&clip_path, FillRule::Winding, Transform::identity(), |t| {
                    draw(&mut ctx, t)
                })
            } else {
                Ok(())
            }
        } else {
            draw(&mut ctx, &mut target)
        }
    };
    target.finish();
    paint_result
}

/// Renders an intermediate (`0 < progress < 1`) slide-to-slide morph transition into `scratch_pixmap`.
pub(super) fn paint_morph_transition(ctx: MorphTransitionCtx<'_>) -> Result<(), F10Error> {
    let MorphTransitionCtx {
        inner,
        caches,
        scratch_pixmap,
        transition_from_pixmap,
        transition_to_pixmap,
        topology,
        from_idx,
        to_idx,
        size_mode,
        active_from,
        active_to,
        progress,
        target_w,
        target_h,
    } = ctx;

    let Some(resolved) = resolve_morph_frame(
        &inner.doc,
        &inner.layout,
        topology,
        from_idx,
        to_idx,
        active_from,
        active_to,
    ) else {
        return paint_full_canvas_transition(
            inner,
            caches,
            scratch_pixmap,
            transition_from_pixmap,
            transition_to_pixmap,
            FullCanvasTransitionParams {
                from_idx,
                to_idx,
                size_mode,
                active_from,
                active_to,
                mode: FullCanvasTransition::Fade,
                progress,
                target_w,
                target_h,
            },
        );
    };

    let (Some(from_page), Some(to_page)) =
        (inner.doc.pages.get(from_idx), inner.doc.pages.get(to_idx))
    else {
        return Err(F10Error::RasterEmitFailed {
            reason: format!("missing bound page for morph ({from_idx} -> {to_idx})"),
        });
    };
    let (Some(laid_out_from), Some(laid_out_to)) = (
        inner.layout.pages.get(from_idx),
        inner.layout.pages.get(to_idx),
    ) else {
        return Err(F10Error::RasterEmitFailed {
            reason: format!("missing laid-out page for morph ({from_idx} -> {to_idx})"),
        });
    };

    let pixmap_size = (target_w, target_h);
    let Some(dest_rect) = SkiaRect::from_xywh(0.0, 0.0, target_w as f32, target_h as f32) else {
        return Err(F10Error::RasterEmitFailed {
            reason: format!("invalid canvas rect ({target_w}x{target_h})"),
        });
    };

    let vp_from = resolve_page_viewport(laid_out_from.size, pixmap_size, size_mode)?;
    let vp_to = resolve_page_viewport(laid_out_to.size, pixmap_size, size_mode)?;

    let same_page_size = laid_out_from.size == laid_out_to.size;
    let same_page_idx = from_idx == to_idx;

    let (proj_a, proj_b, actor_mediabox_clip) = if same_page_size {
        let viewport_px = camera_viewport_px_for_page(laid_out_from.size, size_mode);
        let interp_cam = interpolate_camera(
            laid_out_from.size,
            viewport_px,
            active_from.and_then(|fs| fs.camera.as_ref()),
            active_to.and_then(|fs| fs.camera.as_ref()),
            progress,
        )?;
        let proj_shared = resolve_camera_projection(
            laid_out_from.size,
            vp_from,
            pixmap_size,
            size_mode,
            interp_cam.as_ref(),
        )?;
        let clip = proj_shared.mediabox_clip_rect;
        (proj_shared, proj_shared, clip)
    } else {
        let pa = resolve_camera_projection(
            laid_out_from.size,
            vp_from,
            pixmap_size,
            size_mode,
            active_from.and_then(|fs| fs.camera.as_ref()),
        )?;
        let pb = resolve_camera_projection(
            laid_out_to.size,
            vp_to,
            pixmap_size,
            size_mode,
            active_to.and_then(|fs| fs.camera.as_ref()),
        )?;
        let actor_clip = interpolate_mediabox_clip(
            pa.mediabox_clip_rect,
            pb.mediabox_clip_rect,
            target_w as f32,
            target_h as f32,
            progress,
        );
        (pa, pb, actor_clip)
    };

    ensure_pixmap_size(scratch_pixmap, target_w, target_h, "raster canvas")?;
    let Some(dst) = scratch_pixmap.as_mut() else {
        return Err(F10Error::RasterEmitFailed {
            reason: "missing raster scratch pixmap".to_owned(),
        });
    };

    // 1. Page.fill shell interpolation / cross-fade (guaranteed opaque alpha == 255).
    match (
        solid_page_fill_over_white(from_page.fill.as_ref()),
        solid_page_fill_over_white(to_page.fill.as_ref()),
    ) {
        (Some(ca), Some(cb)) => {
            let w_b = (f64::from(progress).clamp(0.0, 1.0) * 256.0).round() as u32;
            let w_a = 256_u32.saturating_sub(w_b);
            let r = blend_u8_fixed(ca.r, cb.r, w_a, w_b);
            let g = blend_u8_fixed(ca.g, cb.g, w_a, w_b);
            let b = blend_u8_fixed(ca.b, cb.b, w_a, w_b);
            dst.fill(Color::from_rgba8(r, g, b, 255));
        }
        (Some(_), None) | (None, Some(_)) | (None, None) if same_page_idx => {
            paint_page_shell(
                dst,
                &mut caches.mask_pool,
                dest_rect,
                from_page.fill.as_ref(),
                &proj_a,
            )?;
        }
        (Some(_), None) | (None, Some(_)) | (None, None) => {
            paint_page_shell(
                dst,
                &mut caches.mask_pool,
                dest_rect,
                from_page.fill.as_ref(),
                &proj_a,
            )?;
            ensure_pixmap_size(
                transition_from_pixmap,
                target_w,
                target_h,
                "morph shell scratch",
            )?;
            let Some(shell_b_pm) = transition_from_pixmap.as_mut() else {
                return Err(F10Error::RasterEmitFailed {
                    reason: "missing morph shell scratch pixmap".to_owned(),
                });
            };
            paint_page_shell(
                shell_b_pm,
                &mut caches.mask_pool,
                dest_rect,
                to_page.fill.as_ref(),
                &proj_b,
            )?;
            blend_pixmaps_premultiplied_in_place(dst, shell_b_pm, progress);
        }
    }

    let p_f64 = f64::from(progress);
    let alpha_a = (1.0 - (p_f64 / 0.65).clamp(0.0, 1.0)) as f32;
    let alpha_b = ((p_f64 - 0.35) / 0.65).clamp(0.0, 1.0) as f32;
    let same_page_asymmetric_exclusions = same_page_idx
        && resolved.active_excluded_from != resolved.active_excluded_to
        && laid_out_from.root.is_some_and(|root_id| {
            subtree_exclusions_differ(
                &inner.doc,
                &inner.layout,
                root_id,
                &resolved.active_excluded_from,
                &resolved.active_excluded_to,
            )
        });
    let unmatched_ov = same_page_idx
        && (same_page_asymmetric_exclusions
            || has_unmatched_overrides(active_from, &resolved.active_excluded_from)
            || has_unmatched_overrides(active_to, &resolved.active_excluded_to));

    // 2. Unmatched Behind pass.
    let mut unmatched_params = UnmatchedLayerPassParams {
        pass: UnmatchedPass::Behind,
        same_page_idx,
        unmatched_ov,
        from_idx,
        to_idx,
        from_root: laid_out_from.root,
        to_root: laid_out_to.root,
        active_from,
        active_to,
        vp_from,
        vp_to,
        proj_a: &proj_a,
        proj_b: &proj_b,
        resolved: &resolved,
        alpha_a,
        alpha_b,
        progress,
        target_w,
        target_h,
    };
    paint_unmatched_layer_pass(
        inner,
        caches,
        dst,
        transition_from_pixmap,
        transition_to_pixmap,
        &unmatched_params,
    )?;

    // 3. Matched Actors in recursive `to_page` AST pre-order (split `Box` + elided wrappers).
    if let Some(to_root) = laid_out_to.root {
        let mut dst_target = RenderTarget::with_transform(
            dst,
            &mut caches.mask_pool,
            vp_to.scale,
            proj_b.pass1_ts,
            false,
        );
        let actor_res = {
            let mut env = MorphActorDrawEnv {
                inner,
                glyph_cache: &mut caches.glyph_cache,
                raster_images: &mut caches.raster_images,
                chart_texts: &mut caches.chart_texts,
                dashed_paths: &mut caches.dashed_paths,
                tick_shaper: &mut caches.tick_shaper,
                tick_texts: &mut caches.tick_texts,
                from_idx,
                to_idx,
                same_page_idx,
                same_page_size,
                active_from,
                active_to,
                vp_from,
                vp_to,
                endpoint_ts_a: proj_a.pass1_ts,
                endpoint_ts_b: proj_b.pass1_ts,
                resting_snap_baseline_y: !proj_b.has_camera_zoom,
                alpha_a,
                alpha_b,
                active_excluded_from: &resolved.active_excluded_from,
                active_excluded_to: &resolved.active_excluded_to,
                actors_by_to_node: &resolved.actors_by_to_node,
                from_clip_arena: &resolved.from_clip_arena,
                to_clip_arena: &resolved.to_clip_arena,
                diagram_plans: &resolved.diagram_plans,
                progress,
            };

            if let Some([cx, cy, cw, ch]) = actor_mediabox_clip {
                if let Some(clip_path) = rounded_rect_path(cx, cy, cw, ch, 0.0) {
                    dst_target.with_clip_path(
                        &clip_path,
                        FillRule::Winding,
                        Transform::identity(),
                        |t| schedule_actors_in_subtree(t, &mut env, to_root),
                    )
                } else {
                    Ok(())
                }
            } else {
                schedule_actors_in_subtree(&mut dst_target, &mut env, to_root)
            }
        };
        dst_target.finish();
        actor_res?;
    }

    // 4. Unmatched Foreground pass.
    unmatched_params.pass = UnmatchedPass::Foreground;
    paint_unmatched_layer_pass(
        inner,
        caches,
        dst,
        transition_from_pixmap,
        transition_to_pixmap,
        &unmatched_params,
    )?;

    // 5. Overlays: outgoing Spotlight -> incoming Spotlight -> outgoing EmphasisBox -> incoming EmphasisBox.
    let ep_a = OverlayEndpoint {
        page_idx: from_idx,
        frame: active_from,
        page_fill: from_page.fill.as_ref(),
        vp: vp_from,
        proj: &proj_a,
    };
    let ep_b = OverlayEndpoint {
        page_idx: to_idx,
        frame: active_to,
        page_fill: to_page.fill.as_ref(),
        vp: vp_to,
        proj: &proj_b,
    };

    let from_spot = active_from
        .and_then(|fs| fs.spotlight.as_ref())
        .filter(|s| !s.is_resting_identity());
    let to_spot = active_to
        .and_then(|fs| fs.spotlight.as_ref())
        .filter(|s| !s.is_resting_identity());

    if same_page_idx && from_spot == to_spot {
        if let Some(spot) = from_spot {
            paint_endpoint_overlay(inner, caches, dst, &ep_a, |ctx, t| {
                ctx.paint_spotlight(
                    t,
                    spot,
                    ep_a.page_fill,
                    dest_rect,
                    ep_a.proj.wash_placed_rect,
                    1.0,
                )
            })?;
        }
    } else {
        if alpha_a > 0.0
            && let Some(spot) = from_spot
        {
            paint_endpoint_overlay(inner, caches, dst, &ep_a, |ctx, t| {
                ctx.paint_spotlight(
                    t,
                    spot,
                    ep_a.page_fill,
                    dest_rect,
                    ep_a.proj.wash_placed_rect,
                    alpha_a,
                )
            })?;
        }
        if alpha_b > 0.0
            && let Some(spot) = to_spot
        {
            paint_endpoint_overlay(inner, caches, dst, &ep_b, |ctx, t| {
                ctx.paint_spotlight(
                    t,
                    spot,
                    ep_b.page_fill,
                    dest_rect,
                    ep_b.proj.wash_placed_rect,
                    alpha_b,
                )
            })?;
        }
    }

    let from_emph = active_from.map_or(&[][..], |fs| fs.emphasis_boxes.as_slice());
    let to_emph = active_to.map_or(&[][..], |fs| fs.emphasis_boxes.as_slice());

    if same_page_idx && from_emph == to_emph {
        if !from_emph.is_empty() {
            paint_endpoint_overlay(inner, caches, dst, &ep_a, |ctx, t| {
                ctx.paint_emphasis_boxes(t, from_emph, ep_a.page_fill, 1.0)
            })?;
        }
    } else {
        if alpha_a > 0.0 && !from_emph.is_empty() {
            paint_endpoint_overlay(inner, caches, dst, &ep_a, |ctx, t| {
                ctx.paint_emphasis_boxes(t, from_emph, ep_a.page_fill, alpha_a)
            })?;
        }
        if alpha_b > 0.0 && !to_emph.is_empty() {
            paint_endpoint_overlay(inner, caches, dst, &ep_b, |ctx, t| {
                ctx.paint_emphasis_boxes(t, to_emph, ep_b.page_fill, alpha_b)
            })?;
        }
    }

    Ok(())
}
