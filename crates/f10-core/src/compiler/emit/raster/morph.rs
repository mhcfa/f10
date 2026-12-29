//! Slide-to-slide morph core compositor: cached 1:1 `NodeSpec.id` topology pairing,
//! top-down effective endpoint propagation, `f64` reciprocal-zoom optical dolly camera
//! interpolation, exclusion-filtered behind/foreground layering with zero-blink identical-page
//! static-chrome continuity, split `Box` z-order, wrapper elision, and exact `/ 256` fixed-point
//! premultiplied View-Transition actor blending.

use indexmap::{IndexMap, IndexSet};
use tiny_skia::{
    BlendMode, Color, FillRule, FilterQuality, Pixmap, PixmapPaint, Rect as SkiaRect, Transform,
};

use crate::compiler::CompiledInner;
use crate::compiler::bind::{BoundDocument, BoundFill, BoundNode};
use crate::compiler::emit::frame::{
    CameraViewportMetrics, StrokeReveal, ValidatedCamera, ValidatedFrameState,
};
use crate::compiler::emit::raster::paint::{
    MaskPool, RenderTarget, build_transform_2d, preblend_rgba_over_white, resolve_anchor_point,
    rounded_rect_path, transform_bbox_corners,
};
use crate::compiler::emit::raster::{
    ActorRenderFilter, BoxPaintPart, FullCanvasTransition, FullCanvasTransitionParams,
    MorphPaintMode, RasterCaches, RasterContext, ResolvedCameraProjection, ResolvedPageViewport,
    UnmatchedPass, UnmatchedPassFilter, camera_viewport_px_for_page,
    compute_subtree_bounds_excluding, ensure_pixmap_size, paint_full_canvas_transition,
    paint_page_shell, rect_to_bbox, resolve_camera_projection, resolve_page_viewport,
};
use crate::compiler::emit::{MAX_RASTER_CANVAS_BYTES, MAX_RASTER_EDGE_PX, RasterSize};
use crate::compiler::ingest::ValidatedGridItems;
use crate::compiler::layout::{LaidOutConnector, LaidOutDocument, LaidOutNodeKind};
use crate::error::F10Error;
use crate::geometry::Size;
use crate::id::NodeId;
use crate::spec::Rgba;

/// Maximum cached `(from_idx, to_idx)` static topologies retained per `RasterSession`.
pub(super) const MAX_MORPH_TOPOLOGY_CACHE_ENTRIES: usize = 256;

/// Single strict 1:1 matched node pair between `from_page` and `to_page`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct MorphPair {
    pub from_node: NodeId,
    pub to_node: NodeId,
}

/// Static `(from_idx, to_idx)` node pairing cached once per `RasterSession`.
#[derive(Debug, Clone)]
pub(super) struct MorphTopology {
    pub pairs: Vec<MorphPair>,
    pub from_matched: IndexSet<NodeId>,
    pub to_matched: IndexSet<NodeId>,
}

impl MorphTopology {
    /// Builds a strict 1:1 `(NodeId, NodeId)` bijection on `NodeSpec.id` ordered in `to_page`
    /// AST pre-order.
    pub(super) fn build(doc: &BoundDocument, from_idx: usize, to_idx: usize) -> Self {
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

        for (elem_id, &to_node) in &to_page.node_by_element_id {
            let Some(&from_node) = from_page.node_by_element_id.get(elem_id) else {
                continue;
            };
            if from_matched.contains(&from_node) || to_matched.contains(&to_node) {
                continue;
            }
            from_matched.insert(from_node);
            to_matched.insert(to_node);
            pairs.push(MorphPair { from_node, to_node });
        }

        pairs.sort_by_key(|pair| pair.to_node);

        Self {
            pairs,
            from_matched,
            to_matched,
        }
    }
}

/// Cumulative top-down endpoint opacity, transform, geometry-visibility, and reveal state for a node.
#[derive(Debug, Clone, Copy)]
pub(super) struct EndpointNodeState {
    pub ancestor_opacity: f32,
    pub own_opacity: f32,
    pub effective_opacity: f32,
    pub ancestor_ts: Transform,
    pub effective_ts: Transform,
    pub hidden_by_geometry: bool,
    pub node_stroke_reveal: Option<StrokeReveal>,
}

/// Rendering strategy assigned per candidate-active matched pair.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum MorphActorMode {
    ElidedWrapper,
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

pub(super) struct ResolvedMorphFrame {
    pub(super) actors_by_to_node: IndexMap<NodeId, ResolvedMorphActor>,
    pub(super) active_excluded_from: IndexSet<NodeId>,
    pub(super) active_excluded_to: IndexSet<NodeId>,
    pub(super) plan_from: UnmatchedLayerPlan,
    pub(super) plan_to: UnmatchedLayerPlan,
}

struct MorphActorDrawEnv<'a> {
    inner: &'a CompiledInner,
    glyph_cache: &'a mut super::text::GlyphOutlineCache,
    raster_images: &'a mut IndexMap<crate::compiler::bind::ImageAssetId, Option<Pixmap>>,
    chart_texts:
        &'a mut IndexMap<NodeId, Vec<Option<crate::compiler::inspect::chart::PreShapedChartText>>>,
    dashed_paths: &'a mut super::stroke::DashedPathCache,
    from_idx: usize,
    to_idx: usize,
    active_from: Option<&'a ValidatedFrameState>,
    active_to: Option<&'a ValidatedFrameState>,
    vp_from: ResolvedPageViewport,
    vp_to: ResolvedPageViewport,
    endpoint_ts_a: Transform,
    endpoint_ts_b: Transform,
    active_excluded_from: &'a IndexSet<NodeId>,
    active_excluded_to: &'a IndexSet<NodeId>,
    actors_by_to_node: &'a IndexMap<NodeId, ResolvedMorphActor>,
    progress: f32,
}

#[inline]
fn normalize_f64_zero(v: f64) -> f64 {
    if v == 0.0 { 0.0 } else { v }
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

/// Scales premultiplied RGBA8 bytes in place by `opacity` using exact `/ 256` fixed-point math,
/// preserving `r, g, b <= a` across all inputs.
pub(super) fn scale_pixmap_premultiplied(pixmap: &mut Pixmap, opacity: f32) {
    if opacity >= 1.0 {
        return;
    }
    let w = (f64::from(opacity).clamp(0.0, 1.0) * 256.0).round() as u32;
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
    propagate_endpoint_states(doc, layout, page_root, frame)
}

fn propagate_endpoint_states(
    doc: &BoundDocument,
    layout: &LaidOutDocument,
    page_root: Option<NodeId>,
    frame: Option<&ValidatedFrameState>,
) -> IndexMap<NodeId, EndpointNodeState> {
    struct PropagateCtx<'a> {
        doc: &'a BoundDocument,
        layout: &'a LaidOutDocument,
        frame: Option<&'a ValidatedFrameState>,
        out: IndexMap<NodeId, EndpointNodeState>,
    }

    fn walk(
        pctx: &mut PropagateCtx<'_>,
        node_id: NodeId,
        ancestor_opacity: f32,
        ancestor_ts: Transform,
        ancestor_hidden_by_geometry: bool,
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
            },
        );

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
            );
        }
    }

    let mut pctx = PropagateCtx {
        doc,
        layout,
        frame,
        out: IndexMap::new(),
    };
    if let Some(root_id) = page_root {
        walk(&mut pctx, root_id, 1.0, Transform::identity(), false);
    }
    pctx.out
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

    let from_states = propagate_endpoint_states(doc, layout, from_page.root, active_from);
    let to_states = propagate_endpoint_states(doc, layout, to_page.root, active_to);

    let mut candidate_from = IndexSet::new();
    let mut candidate_to = IndexSet::new();
    let mut candidate_pairs: Vec<(MorphPair, EndpointNodeState, EndpointNodeState)> = Vec::new();

    for &pair in &topology.pairs {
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

    if candidate_pairs.is_empty() {
        return None;
    }

    let mut preliminary: Vec<(
        MorphPair,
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
            MorphActorMode::ViewTransition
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

    let mut actors_by_to_node = IndexMap::with_capacity(preliminary.len());
    for (pair, from_state, to_state, mode) in preliminary {
        let split_box_around_descendants = mode != MorphActorMode::ElidedWrapper
            && has_strict_descendant_in(doc, layout, pair.to_node, &active_excluded_to)
            && (is_stroked_box(doc, pair.from_node) || is_stroked_box(doc, pair.to_node));
        actors_by_to_node.insert(
            pair.to_node,
            ResolvedMorphActor {
                from_node: pair.from_node,
                to_node: pair.to_node,
                from_state,
                to_state,
                mode,
                split_box_around_descendants,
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
        plan_from,
        plan_to,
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

    let dst_w_f32 = dst_target.pixmap.width() as f32;
    let dst_h_f32 = dst_target.pixmap.height() as f32;
    let lx0 = (px_min_x.floor() - 2.0).clamp(0.0, dst_w_f32) as i32;
    let ly0 = (px_min_y.floor() - 2.0).clamp(0.0, dst_h_f32) as i32;
    let lx1 = (px_max_x.ceil() + 2.0).clamp(0.0, dst_w_f32) as i32;
    let ly1 = (px_max_y.ceil() + 2.0).clamp(0.0, dst_h_f32) as i32;
    if lx1 <= lx0 || ly1 <= ly0 {
        return Ok(());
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
            MorphActorMode::ViewTransition => {
                if actor.split_box_around_descendants {
                    render_view_transition_actor(
                        dst_target,
                        env,
                        actor,
                        BoxPaintPart::PreDescendant,
                    )?;
                    for child_id in children {
                        schedule_actors_in_subtree(dst_target, env, child_id)?;
                    }
                    render_view_transition_actor(dst_target, env, actor, BoxPaintPart::StrokeOnly)?;
                } else {
                    render_view_transition_actor(dst_target, env, actor, BoxPaintPart::Full)?;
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
    let unmatched_ov = same_page_idx
        && (has_unmatched_overrides(active_from, &resolved.active_excluded_from)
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
                from_idx,
                to_idx,
                active_from,
                active_to,
                vp_from,
                vp_to,
                endpoint_ts_a: proj_a.pass1_ts,
                endpoint_ts_b: proj_b.pass1_ts,
                active_excluded_from: &resolved.active_excluded_from,
                active_excluded_to: &resolved.active_excluded_to,
                actors_by_to_node: &resolved.actors_by_to_node,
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
