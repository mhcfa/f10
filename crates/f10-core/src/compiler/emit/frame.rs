//! Unconditional canonical animation, transition, and emphasis-box DTOs plus upfront
//! single-pass `FrameState` validation & lowering into dense lookup tables.

#[cfg(any(feature = "raster", test))]
use indexmap::{IndexMap, IndexSet};
use serde::{Deserialize, Serialize};

#[cfg(any(feature = "raster", test))]
use crate::charts::ChartRenderSpec;
use crate::charts::{ChartPart, ChartRole, ChartTarget};
#[cfg(any(feature = "raster", test))]
use crate::compiler::bind::table::BoundTableRowKind;
#[cfg(any(feature = "raster", test))]
use crate::compiler::bind::{BoundConnector, BoundDocument, BoundListItem, BoundNode};
use crate::compiler::text_fill::TextFill;
#[cfg(any(feature = "raster", test))]
use crate::compiler::text_fill::{resolve_bound_text_fill_slot, validate_text_fill_text};
#[cfg(any(feature = "raster", test))]
use crate::error::F10Error;
#[cfg(any(feature = "raster", test))]
use crate::id::NodeId;
#[cfg(any(feature = "raster", test))]
use crate::spec::{Rgba, parse_hex_rgba};

const fn default_one() -> f32 {
    1.0
}

const fn default_emphasis_stroke_width() -> f32 {
    2.0
}

const fn default_emphasis_padding() -> f32 {
    4.0
}

const fn default_emphasis_radius() -> f32 {
    4.0
}

#[cfg(any(feature = "raster", test))]
pub(crate) const MAX_CAMERA_ZOOM: f64 = 64.0;

#[cfg(any(feature = "raster", test))]
pub(crate) const CAMERA_BOUNDS_EPS_PT: f64 = 1e-3;

/// Canonical 10-variant semantic target addressing nodes and composite sub-targets matching `CompiledDocument::targets()` 1:1.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
pub enum FrameTarget {
    Node {
        id: String,
    },
    ChartRole {
        id: String,
        role: ChartRole,
    },
    Chart {
        id: String,
        target: ChartTarget,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        part: Option<ChartPart>,
    },
    TableHeaderRow {
        id: String,
        index: usize,
    },
    TableBodyRow {
        id: String,
        index: usize,
    },
    TableColumn {
        id: String,
        index: usize,
    },
    ListItem {
        id: String,
        index: usize,
    },
    DiagramConnector {
        id: String,
        index: usize,
    },
    #[serde(rename_all = "camelCase")]
    DiagramBusBranch {
        id: String,
        connector_index: usize,
        branch_index: usize,
    },
    #[serde(rename_all = "camelCase")]
    DiagramConnectorLabel {
        id: String,
        connector_index: usize,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        branch_index: Option<usize>,
        label_index: usize,
    },
}

/// Origin point around which `Transform2D` scale pivots.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
pub enum TransformAnchor {
    Center {},
    Baseline {},
}

impl Default for TransformAnchor {
    fn default() -> Self {
        Self::Center {}
    }
}

/// Axis-aligned page-space 2D affine override composed as `T(tx + ax, ty + ay) * S(sx, sy) * T(-ax, -ay)`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Transform2D {
    #[serde(default)]
    pub translate_x: f32,
    #[serde(default)]
    pub translate_y: f32,
    #[serde(default = "default_one")]
    pub scale_x: f32,
    #[serde(default = "default_one")]
    pub scale_y: f32,
    #[serde(default)]
    pub anchor: TransformAnchor,
}

impl Default for Transform2D {
    fn default() -> Self {
        Self {
            translate_x: 0.0,
            translate_y: 0.0,
            scale_x: 1.0,
            scale_y: 1.0,
            anchor: TransformAnchor::Center {},
        }
    }
}

#[cfg(any(feature = "raster", test))]
impl Transform2D {
    /// Returns `true` when this transform is the exact mathematical identity.
    pub(crate) fn is_identity(&self) -> bool {
        self.translate_x == 0.0
            && self.translate_y == 0.0
            && self.scale_x == 1.0
            && self.scale_y == 1.0
    }

    /// Returns `true` when this transform scales to zero area along either axis.
    #[cfg(feature = "raster")]
    pub(crate) fn is_singular(&self) -> bool {
        self.scale_x == 0.0 || self.scale_y == 0.0
    }

    /// Returns `true` when this transform disables resting baseline-Y pixel snapping.
    #[cfg(feature = "raster")]
    pub(crate) fn unsnaps_baseline_y(&self) -> bool {
        self.translate_y != 0.0 || self.scale_x != 1.0 || self.scale_y != 1.0
    }
}

/// Horizontal coordinate domain for left-to-right `WipeReveal` clipping.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum WipeBounds {
    #[default]
    Target,
    PlotBox,
}

/// Chart-only left-to-right clip reveal (`0.0..=1.0`, valid on `ChartRole` and `Chart` targets only).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WipeReveal {
    pub progress: f32,
    #[serde(default)]
    pub bounds: WipeBounds,
}

#[cfg(any(feature = "raster", test))]
impl WipeReveal {
    pub(crate) fn is_identity(&self) -> bool {
        self.progress == 1.0
    }
}

/// Progressive geometric arc-length reveal (`0.0..=1.0`) with fixed opinionated defaults:
/// `LateFade` arrowheads, `AlongStroke` line markers, `Sequential` strokes, `PerSubpath` bus fan-out.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct StrokeReveal {
    pub progress: f32,
}

#[cfg(any(feature = "raster", test))]
impl StrokeReveal {
    pub(crate) fn is_resting_identity(&self) -> bool {
        self.progress == 1.0
    }
}

/// Single per-target animation override inside `FrameState.overrides`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TargetOverride {
    pub target: FrameTarget,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opacity: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transform: Option<Transform2D>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wipe: Option<WipeReveal>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stroke_reveal: Option<StrokeReveal>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text_fill: Option<TextFill>,
}

/// Region specification for a post-page `EmphasisBox` overlay.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
pub enum EmphasisBoxRegion {
    Target {
        target: FrameTarget,
    },
    Rect {
        x: f32,
        y: f32,
        width: f32,
        height: f32,
    },
}

/// Post-page highlight box overlay painted above page content (inside MediaBox clip).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EmphasisBox {
    pub region: EmphasisBoxRegion,
    pub stroke_color: String,
    #[serde(default = "default_emphasis_stroke_width")]
    pub stroke_width: f32,
    #[serde(default = "default_emphasis_padding")]
    pub padding: f32,
    #[serde(default = "default_emphasis_radius")]
    pub radius: f32,
    #[serde(default = "default_one")]
    pub opacity: f32,
}

/// Page-space camera framing rectangle in PostScript points (`1pt = 1/72in`).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CameraRect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

/// Single-slide 2D vector camera framing and pinned HUD overlay specification.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CameraSpec {
    pub rect: CameraRect,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pinned_nodes: Vec<String>,
}

/// Complete per-frame animation state passed to `RasterSession::render_frame` / `render_png`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FrameState {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub overrides: Vec<TargetOverride>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub emphasis_boxes: Vec<EmphasisBox>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub camera: Option<CameraSpec>,
}

/// Slide direction for `TransitionKind::Slide`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SlideDirection {
    Left,
    Right,
    Up,
    Down,
}

/// Cross-page transition mode supported by `RasterSession::render_transition`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
pub enum TransitionKind {
    Fade {},
    Slide { direction: SlideDirection },
}

/// Cross-page transition specification passed to `RasterSession::render_transition` / `render_transition_png`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TransitionSpec {
    pub kind: TransitionKind,
    pub progress: f32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from_state: Option<FrameState>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to_state: Option<FrameState>,
}

// ============================================================================
// Validated / lowered internal representation
// ============================================================================

#[cfg(any(feature = "raster", test))]
pub(crate) use validated::validate_frame_state;
#[cfg(feature = "raster")]
pub(crate) use validated::{
    ResolvedTarget, ValidatedChartOverrides, ValidatedEmphasisBox, ValidatedEmphasisRegion,
    ValidatedFrameState, ValidatedTableOverrides, ValidatedTargetOverride,
};

#[cfg(any(feature = "raster", test))]
mod validated {
    use super::{
        BoundConnector, BoundDocument, BoundListItem, BoundNode, BoundTableRowKind,
        CAMERA_BOUNDS_EPS_PT, CameraSpec, ChartPart, ChartRenderSpec, ChartRole, ChartTarget,
        EmphasisBox, EmphasisBoxRegion, F10Error, FrameState, FrameTarget, IndexMap, IndexSet,
        MAX_CAMERA_ZOOM, NodeId, Rgba, StrokeReveal, TargetOverride, TextFill, Transform2D,
        WipeReveal, parse_hex_rgba, resolve_bound_text_fill_slot, validate_text_fill_text,
    };

    #[derive(Debug, Clone, Default, PartialEq)]
    pub(crate) struct ValidatedTargetOverride {
        pub opacity: Option<f32>,
        pub transform: Option<Transform2D>,
        pub wipe: Option<WipeReveal>,
        pub stroke_reveal: Option<StrokeReveal>,
        pub text_fill: Option<TextFill>,
    }

    impl ValidatedTargetOverride {
        /// Returns `true` when every present override field is an exact resting-state no-op.
        pub(crate) fn is_resting_identity(&self) -> bool {
            self.opacity.is_none_or(|op| op == 1.0)
                && self.transform.is_none_or(|t| t.is_identity())
                && self.wipe.is_none_or(|w| w.is_identity())
                && self.stroke_reveal.is_none_or(|sr| sr.is_resting_identity())
                && self.text_fill.is_none()
        }
    }

    #[derive(Debug, Clone, Default)]
    pub(crate) struct ValidatedChartOverrides {
        pub role_overrides: [Option<ValidatedTargetOverride>; 3],
        pub target_overrides: IndexMap<(ChartTarget, Option<ChartPart>), ValidatedTargetOverride>,
        pub sankey_node_stage: IndexMap<String, usize>,
        pub has_active: bool,
    }

    impl ValidatedChartOverrides {
        #[cfg(feature = "raster")]
        pub(crate) fn role_override(&self, role: ChartRole) -> Option<&ValidatedTargetOverride> {
            self.role_overrides[chart_role_index(role)].as_ref()
        }
    }

    #[derive(Debug, Clone, Default)]
    pub(crate) struct ValidatedTableOverrides {
        /// Keyed by raw row index inside `BoundTable.rows` / `LaidOutTable.rows`.
        pub row_overrides: IndexMap<usize, ValidatedTargetOverride>,
        /// Keyed by column index `0..table.columns.len()`.
        pub col_overrides: IndexMap<usize, ValidatedTargetOverride>,
        pub has_active: bool,
    }

    #[derive(Debug, Clone, Default)]
    pub(crate) struct ValidatedDiagramOverrides {
        pub connector_overrides: IndexMap<usize, ValidatedTargetOverride>,
        pub bus_branch_overrides: IndexMap<(usize, usize), ValidatedTargetOverride>,
        pub has_active: bool,
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    pub(crate) enum ResolvedTarget {
        Node(NodeId),
        ChartRole {
            node_id: NodeId,
            role: ChartRole,
        },
        Chart {
            node_id: NodeId,
            target: ChartTarget,
            part: Option<ChartPart>,
        },
        TableRow {
            node_id: NodeId,
            raw_row_index: usize,
        },
        TableColumn {
            node_id: NodeId,
            col_index: usize,
        },
        ListItem {
            node_id: NodeId,
            item_index: usize,
        },
        DiagramConnector {
            node_id: NodeId,
            connector_index: usize,
        },
        DiagramBusBranch {
            node_id: NodeId,
            connector_index: usize,
            branch_index: usize,
        },
    }

    #[derive(Debug, Clone, PartialEq)]
    pub(crate) enum ValidatedEmphasisRegion {
        Target(ResolvedTarget),
        Rect([f32; 4]),
    }

    #[derive(Debug, Clone, PartialEq)]
    pub(crate) struct ValidatedEmphasisBox {
        pub region: ValidatedEmphasisRegion,
        pub stroke_color: Rgba,
        pub stroke_width: f32,
        pub padding: f32,
        pub radius: f32,
        pub opacity: f32,
    }

    #[derive(Debug, Clone, PartialEq)]
    pub(crate) struct ValidatedCamera {
        pub view_x: f64,
        pub view_y: f64,
        pub zoom: f64,
        pub is_identity_view: bool,
        pub pinned_nodes: Vec<NodeId>,
        pub pinned_set: IndexSet<NodeId>,
    }

    impl ValidatedCamera {
        pub(crate) fn is_resting_identity(&self) -> bool {
            self.is_identity_view && self.pinned_nodes.is_empty()
        }
    }

    #[derive(Debug, Clone, Default)]
    pub(crate) struct ValidatedFrameState {
        pub node_overrides: IndexMap<NodeId, ValidatedTargetOverride>,
        pub chart_overrides: IndexMap<NodeId, ValidatedChartOverrides>,
        pub table_overrides: IndexMap<NodeId, ValidatedTableOverrides>,
        pub list_overrides: IndexMap<NodeId, IndexMap<usize, ValidatedTargetOverride>>,
        pub diagram_overrides: IndexMap<NodeId, ValidatedDiagramOverrides>,
        pub emphasis_boxes: Vec<ValidatedEmphasisBox>,
        pub camera: Option<ValidatedCamera>,
        pub has_active_overrides: bool,
    }

    impl ValidatedFrameState {
        /// Returns `true` when zero active overrides, zero emphasis boxes, and no active camera
        /// framing or pinned nodes exist (resting fast path).
        #[cfg(feature = "raster")]
        pub(crate) fn is_resting_fast_path(&self) -> bool {
            !self.has_active_overrides
                && self.emphasis_boxes.is_empty()
                && self
                    .camera
                    .as_ref()
                    .is_none_or(ValidatedCamera::is_resting_identity)
        }
    }

    const fn chart_role_index(role: ChartRole) -> usize {
        match role {
            ChartRole::Chrome => 0,
            ChartRole::Data => 1,
            ChartRole::Mark => 2,
        }
    }

    /// Validates and lowers `FrameState` against `doc.pages[page_idx]` before any raster mutation occurs.
    pub(crate) fn validate_frame_state(
        doc: &BoundDocument,
        page_idx: usize,
        state: &FrameState,
    ) -> Result<ValidatedFrameState, F10Error> {
        let mut out = ValidatedFrameState::default();

        for (ov_idx, raw_ov) in state.overrides.iter().enumerate() {
            let validated_ov = validate_override_values(raw_ov, ov_idx)?;
            let (resolved, compat) = resolve_frame_target(doc, page_idx, &raw_ov.target, ov_idx)?;
            validate_field_compatibility(&validated_ov, compat, ov_idx)?;

            let is_active = !validated_ov.is_resting_identity();
            if is_active {
                out.has_active_overrides = true;
            }

            match resolved {
                ResolvedTarget::Node(node_id) => {
                    if out.node_overrides.contains_key(&node_id) {
                        return Err(F10Error::InvalidFrameState {
                            reason: format!(
                                "duplicate target override for node `{}` at overrides[{ov_idx}]",
                                describe_target(&raw_ov.target)
                            ),
                        });
                    }
                    out.node_overrides.insert(node_id, validated_ov);
                }
                ResolvedTarget::ChartRole { node_id, role } => {
                    let entry = out.chart_overrides.entry(node_id).or_default();
                    let slot = &mut entry.role_overrides[chart_role_index(role)];
                    if slot.is_some() {
                        return Err(F10Error::InvalidFrameState {
                            reason: format!(
                                "duplicate target override for chart role `{}` at overrides[{ov_idx}]",
                                describe_target(&raw_ov.target)
                            ),
                        });
                    }
                    *slot = Some(validated_ov);
                    if is_active {
                        entry.has_active = true;
                    }
                }
                ResolvedTarget::Chart {
                    node_id,
                    target,
                    part,
                } => {
                    let entry = out.chart_overrides.entry(node_id).or_default();
                    let key = (target, part);
                    if entry.target_overrides.contains_key(&key) {
                        return Err(F10Error::InvalidFrameState {
                            reason: format!(
                                "duplicate target override for chart target `{}` at overrides[{ov_idx}]",
                                describe_target(&raw_ov.target)
                            ),
                        });
                    }
                    if entry.sankey_node_stage.is_empty()
                        && let Some(bound_node) = doc.node(node_id)
                        && let BoundNode::Chart(chart) = &bound_node.kind
                        && let ChartRenderSpec::Sankey(sankey) = &chart.spec
                    {
                        for (stage_idx, stage) in sankey.stages.iter().enumerate() {
                            for node in &stage.nodes {
                                entry.sankey_node_stage.insert(node.id.clone(), stage_idx);
                            }
                        }
                    }
                    entry.target_overrides.insert(key, validated_ov);
                    if is_active {
                        entry.has_active = true;
                    }
                }
                ResolvedTarget::TableRow {
                    node_id,
                    raw_row_index,
                } => {
                    let entry = out.table_overrides.entry(node_id).or_default();
                    if entry.row_overrides.contains_key(&raw_row_index) {
                        return Err(F10Error::InvalidFrameState {
                            reason: format!(
                                "duplicate target override for table row `{}` at overrides[{ov_idx}]",
                                describe_target(&raw_ov.target)
                            ),
                        });
                    }
                    entry.row_overrides.insert(raw_row_index, validated_ov);
                    if is_active {
                        entry.has_active = true;
                    }
                }
                ResolvedTarget::TableColumn { node_id, col_index } => {
                    let entry = out.table_overrides.entry(node_id).or_default();
                    if entry.col_overrides.contains_key(&col_index) {
                        return Err(F10Error::InvalidFrameState {
                            reason: format!(
                                "duplicate target override for table column `{}` at overrides[{ov_idx}]",
                                describe_target(&raw_ov.target)
                            ),
                        });
                    }
                    entry.col_overrides.insert(col_index, validated_ov);
                    if is_active {
                        entry.has_active = true;
                    }
                }
                ResolvedTarget::ListItem {
                    node_id,
                    item_index,
                } => {
                    let entry = out.list_overrides.entry(node_id).or_default();
                    if entry.contains_key(&item_index) {
                        return Err(F10Error::InvalidFrameState {
                            reason: format!(
                                "duplicate target override for list item `{}` at overrides[{ov_idx}]",
                                describe_target(&raw_ov.target)
                            ),
                        });
                    }
                    entry.insert(item_index, validated_ov);
                }
                ResolvedTarget::DiagramConnector {
                    node_id,
                    connector_index,
                } => {
                    let entry = out.diagram_overrides.entry(node_id).or_default();
                    if entry.connector_overrides.contains_key(&connector_index) {
                        return Err(F10Error::InvalidFrameState {
                            reason: format!(
                                "duplicate target override for diagram connector `{}` at overrides[{ov_idx}]",
                                describe_target(&raw_ov.target)
                            ),
                        });
                    }
                    entry
                        .connector_overrides
                        .insert(connector_index, validated_ov);
                    if is_active {
                        entry.has_active = true;
                    }
                }
                ResolvedTarget::DiagramBusBranch {
                    node_id,
                    connector_index,
                    branch_index,
                } => {
                    let entry = out.diagram_overrides.entry(node_id).or_default();
                    let key = (connector_index, branch_index);
                    if entry.bus_branch_overrides.contains_key(&key) {
                        return Err(F10Error::InvalidFrameState {
                            reason: format!(
                                "duplicate target override for diagram bus branch `{}` at overrides[{ov_idx}]",
                                describe_target(&raw_ov.target)
                            ),
                        });
                    }
                    entry.bus_branch_overrides.insert(key, validated_ov);
                    if is_active {
                        entry.has_active = true;
                    }
                }
            }
        }

        // Reject combining `textFill` on a `box` slot with any direct `TargetOverride` on its child `text` node.
        for (&box_node_id, ov) in &out.node_overrides {
            if ov.text_fill.is_some()
                && let Some((_, child_id, _)) = resolve_bound_text_fill_slot(doc, box_node_id)
                && out.node_overrides.contains_key(&child_id)
            {
                let box_label = doc
                    .node(box_node_id)
                    .and_then(|n| n.element_id.as_ref())
                    .map_or("box", |id| id.as_str());
                let child_label = doc
                    .node(child_id)
                    .and_then(|n| n.element_id.as_ref())
                    .map_or("text", |id| id.as_str());
                return Err(F10Error::InvalidFrameState {
                    reason: format!(
                        "cannot combine `textFill` on slot `{box_label}` with a direct override on its child text node `{child_label}`"
                    ),
                });
            }
        }

        for (eb_idx, eb) in state.emphasis_boxes.iter().enumerate() {
            out.emphasis_boxes
                .push(validate_emphasis_box(doc, page_idx, eb, eb_idx)?);
        }

        if let Some(camera) = &state.camera {
            out.camera = Some(validate_camera(doc, page_idx, camera, &out.node_overrides)?);
        }

        Ok(out)
    }

    fn validate_camera(
        doc: &BoundDocument,
        page_idx: usize,
        camera: &CameraSpec,
        node_overrides: &IndexMap<NodeId, ValidatedTargetOverride>,
    ) -> Result<ValidatedCamera, F10Error> {
        let Some(bound_page) = doc.pages.get(page_idx) else {
            return Err(F10Error::InvalidFrameState {
                reason: format!("page index {page_idx} out of bounds"),
            });
        };

        let page_w = f64::from(bound_page.size.width().get());
        let page_h = f64::from(bound_page.size.height().get());
        if !page_w.is_finite() || !page_h.is_finite() || page_w <= 0.0 || page_h <= 0.0 {
            return Err(F10Error::InvalidFrameState {
                reason: format!("invalid page dimensions ({page_w}pt x {page_h}pt) for camera"),
            });
        }

        let rect = camera.rect;
        if !rect.x.is_finite()
            || !rect.y.is_finite()
            || !rect.width.is_finite()
            || !rect.height.is_finite()
        {
            return Err(F10Error::InvalidFrameState {
                reason: format!(
                    "camera.rect ({}, {}, {}x{}) must be finite",
                    rect.x, rect.y, rect.width, rect.height
                ),
            });
        }

        let rx = f64::from(normalize_f32_zero(rect.x));
        let ry = f64::from(normalize_f32_zero(rect.y));
        let raw_w = f64::from(normalize_f32_zero(rect.width));
        let raw_h = f64::from(normalize_f32_zero(rect.height));

        if rx < 0.0
            || ry < 0.0
            || rx >= page_w
            || ry >= page_h
            || raw_w <= 0.0
            || raw_h <= 0.0
            || rx + raw_w > page_w + CAMERA_BOUNDS_EPS_PT
            || ry + raw_h > page_h + CAMERA_BOUNDS_EPS_PT
        {
            return Err(F10Error::InvalidFrameState {
                reason: format!(
                    "camera.rect ({rx}, {ry}, {raw_w}x{raw_h}) out of page bounds ({page_w}x{page_h})"
                ),
            });
        }

        let rw = raw_w.min(page_w);
        let rh = raw_h.min(page_h);
        let zoom_raw = (page_w / rw).min(page_h / rh);
        if !zoom_raw.is_finite() || zoom_raw > MAX_CAMERA_ZOOM {
            return Err(F10Error::InvalidFrameState {
                reason: format!("camera zoom ({zoom_raw}) must be finite and <= {MAX_CAMERA_ZOOM}"),
            });
        }

        let zoom = zoom_raw.max(1.0);
        let vw = page_w / zoom;
        let vh = page_h / zoom;
        let cx = rx + raw_w * 0.5;
        let cy = ry + raw_h * 0.5;
        let view_x = normalize_f64_zero((cx - vw * 0.5).clamp(0.0, (page_w - vw).max(0.0)));
        let view_y = normalize_f64_zero((cy - vh * 0.5).clamp(0.0, (page_h - vh).max(0.0)));
        let is_identity_view = zoom == 1.0 && view_x == 0.0 && view_y == 0.0;

        let mut pinned_entries: Vec<(NodeId, &str)> = Vec::with_capacity(camera.pinned_nodes.len());
        let mut pinned_set = IndexSet::with_capacity(camera.pinned_nodes.len());
        for (idx, elem_id) in camera.pinned_nodes.iter().enumerate() {
            let Some(&node_id) = bound_page.node_by_element_id.get(elem_id.as_str()) else {
                return Err(F10Error::InvalidFrameState {
                    reason: format!(
                        "unknown pinned node id `{elem_id}` on page {} at camera.pinnedNodes[{idx}]",
                        page_idx + 1
                    ),
                });
            };
            if doc.node(node_id).is_none() {
                return Err(F10Error::InvalidFrameState {
                    reason: format!("missing bound node for pinned node id `{elem_id}`"),
                });
            }
            if !pinned_set.insert(node_id) {
                return Err(F10Error::InvalidFrameState {
                    reason: format!(
                        "duplicate pinned node id `{elem_id}` at camera.pinnedNodes[{idx}]"
                    ),
                });
            }
            pinned_entries.push((node_id, elem_id.as_str()));
        }

        let max_steps = doc.node_count();
        for &(pinned_id, elem_id) in &pinned_entries {
            let Some(node) = doc.node(pinned_id) else {
                return Err(F10Error::InvalidFrameState {
                    reason: format!("missing bound node for pinned node id `{elem_id}`"),
                });
            };
            let mut maybe_parent = node.parent;
            let mut steps = 0_usize;
            while let Some(ancestor_id) = maybe_parent {
                if ancestor_id == pinned_id || steps >= max_steps {
                    return Err(F10Error::InvalidFrameState {
                        reason: format!(
                            "cycle detected in ancestor chain of pinned node `{elem_id}`"
                        ),
                    });
                }
                steps += 1;

                if pinned_set.contains(&ancestor_id) {
                    return Err(F10Error::InvalidFrameState {
                        reason: format!(
                            "pinned node `{elem_id}` cannot be nested inside another pinned node"
                        ),
                    });
                }

                let Some(ancestor) = doc.node(ancestor_id) else {
                    return Err(F10Error::InvalidFrameState {
                        reason: format!(
                            "missing ancestor node {ancestor_id} for pinned node `{elem_id}`"
                        ),
                    });
                };

                if let BoundNode::Box(bound_box) = &ancestor.kind {
                    if bound_box.clip {
                        return Err(F10Error::InvalidFrameState {
                            reason: format!(
                                "pinned node `{elem_id}` cannot descend from a clipped box (`clip: true`)"
                            ),
                        });
                    }
                    if !bound_box.opacity.is_finite() || bound_box.opacity < 1.0 {
                        return Err(F10Error::InvalidFrameState {
                            reason: format!(
                                "pinned node `{elem_id}` cannot descend from a translucent box (`opacity: {}`)",
                                bound_box.opacity
                            ),
                        });
                    }
                }

                if let Some(ov) = node_overrides.get(&ancestor_id)
                    && (ov.opacity.is_some_and(|op| op < 1.0)
                        || ov.transform.is_some_and(|t| !t.is_identity())
                        || ov.text_fill.is_some())
                {
                    return Err(F10Error::InvalidFrameState {
                        reason: format!(
                            "pinned node `{elem_id}` cannot descend from a node with an active opacity, transform, or textFill override"
                        ),
                    });
                }

                let next = ancestor.parent;
                if next == Some(ancestor_id) {
                    return Err(F10Error::InvalidFrameState {
                        reason: format!(
                            "cycle detected in ancestor chain of pinned node `{elem_id}`"
                        ),
                    });
                }
                maybe_parent = next;
            }
        }

        let mut pinned_nodes: Vec<NodeId> = pinned_entries.into_iter().map(|(id, _)| id).collect();
        pinned_nodes.sort_unstable();

        Ok(ValidatedCamera {
            view_x,
            view_y,
            zoom,
            is_identity_view,
            pinned_nodes,
            pinned_set,
        })
    }

    #[derive(Clone, Copy)]
    struct TargetFieldCompatibility {
        allow_wipe: bool,
        allow_stroke_reveal: bool,
        allow_text_fill: bool,
    }

    fn validate_field_compatibility(
        ov: &ValidatedTargetOverride,
        compat: TargetFieldCompatibility,
        ov_idx: usize,
    ) -> Result<(), F10Error> {
        if ov.wipe.is_some() && !compat.allow_wipe {
            return Err(F10Error::InvalidFrameState {
                reason: format!(
                    "overrides[{ov_idx}].wipe is supported only for chart and chartRole targets"
                ),
            });
        }
        if ov.stroke_reveal.is_some() && !compat.allow_stroke_reveal {
            return Err(F10Error::InvalidFrameState {
                reason: format!(
                    "overrides[{ov_idx}].strokeReveal is not supported for this target"
                ),
            });
        }
        if ov.text_fill.is_some() && !compat.allow_text_fill {
            return Err(F10Error::InvalidFrameState {
                reason: format!(
                    "overrides[{ov_idx}].textFill requires a `box` target whose sole child is a `text` node"
                ),
            });
        }
        Ok(())
    }

    fn validate_override_values(
        ov: &TargetOverride,
        ov_idx: usize,
    ) -> Result<ValidatedTargetOverride, F10Error> {
        let opacity = match ov.opacity {
            Some(op) => {
                if !op.is_finite() || !(0.0..=1.0).contains(&op) {
                    return Err(F10Error::InvalidFrameState {
                        reason: format!(
                            "overrides[{ov_idx}].opacity ({op}) must be finite and within [0.0, 1.0]"
                        ),
                    });
                }
                Some(normalize_f32_zero(op))
            }
            None => None,
        };

        let transform = match ov.transform {
            Some(t) => Some(validate_transform(t, ov_idx)?),
            None => None,
        };

        let wipe = match ov.wipe {
            Some(w) => {
                if !w.progress.is_finite() || !(0.0..=1.0).contains(&w.progress) {
                    return Err(F10Error::InvalidFrameState {
                        reason: format!(
                            "overrides[{ov_idx}].wipe.progress ({}) must be finite and within [0.0, 1.0]",
                            w.progress
                        ),
                    });
                }
                Some(WipeReveal {
                    progress: normalize_f32_zero(w.progress),
                    bounds: w.bounds,
                })
            }
            None => None,
        };

        let stroke_reveal = match ov.stroke_reveal {
            Some(sr) => {
                if !sr.progress.is_finite() || !(0.0..=1.0).contains(&sr.progress) {
                    return Err(F10Error::InvalidFrameState {
                        reason: format!(
                            "overrides[{ov_idx}].strokeReveal.progress ({}) must be finite and within [0.0, 1.0]",
                            sr.progress
                        ),
                    });
                }
                Some(StrokeReveal {
                    progress: normalize_f32_zero(sr.progress),
                })
            }
            None => None,
        };

        let text_fill = match &ov.text_fill {
            Some(tf) => {
                validate_text_fill_text(&tf.text, &format!("overrides[{ov_idx}].textFill.text"))?;
                Some(tf.clone())
            }
            None => None,
        };

        Ok(ValidatedTargetOverride {
            opacity,
            transform,
            wipe,
            stroke_reveal,
            text_fill,
        })
    }

    fn validate_transform(t: Transform2D, ov_idx: usize) -> Result<Transform2D, F10Error> {
        if !t.translate_x.is_finite() || !t.translate_y.is_finite() {
            return Err(F10Error::InvalidFrameState {
                reason: format!(
                    "overrides[{ov_idx}].transform translation ({}, {}) must be finite",
                    t.translate_x, t.translate_y
                ),
            });
        }
        if !t.scale_x.is_finite() || t.scale_x < 0.0 || !t.scale_y.is_finite() || t.scale_y < 0.0 {
            return Err(F10Error::InvalidFrameState {
                reason: format!(
                    "overrides[{ov_idx}].transform scale ({}, {}) must be finite and >= 0.0",
                    t.scale_x, t.scale_y
                ),
            });
        }
        Ok(Transform2D {
            translate_x: normalize_f32_zero(t.translate_x),
            translate_y: normalize_f32_zero(t.translate_y),
            scale_x: normalize_f32_zero(t.scale_x),
            scale_y: normalize_f32_zero(t.scale_y),
            anchor: t.anchor,
        })
    }

    fn validate_emphasis_box(
        doc: &BoundDocument,
        page_idx: usize,
        eb: &EmphasisBox,
        eb_idx: usize,
    ) -> Result<ValidatedEmphasisBox, F10Error> {
        let region = match &eb.region {
            EmphasisBoxRegion::Target { target } => {
                let (resolved, _) = resolve_frame_target(doc, page_idx, target, eb_idx)?;
                ValidatedEmphasisRegion::Target(resolved)
            }
            EmphasisBoxRegion::Rect {
                x,
                y,
                width,
                height,
            } => {
                if !x.is_finite()
                    || !y.is_finite()
                    || !width.is_finite()
                    || !height.is_finite()
                    || *width <= 0.0
                    || *height <= 0.0
                {
                    return Err(F10Error::InvalidFrameState {
                        reason: format!(
                            "emphasisBoxes[{eb_idx}].region rect ({x}, {y}, {width}x{height}) must be finite with width/height > 0"
                        ),
                    });
                }
                ValidatedEmphasisRegion::Rect([
                    normalize_f32_zero(*x),
                    normalize_f32_zero(*y),
                    normalize_f32_zero(*width),
                    normalize_f32_zero(*height),
                ])
            }
        };

        let stroke_color = parse_hex_rgba(&eb.stroke_color).ok_or_else(|| {
            F10Error::InvalidFrameState {
                reason: format!(
                    "emphasisBoxes[{eb_idx}].strokeColor `{}` is not a valid #RRGGBB or #RRGGBBAA hex color",
                    eb.stroke_color
                ),
            }
        })?;
        if !eb.stroke_width.is_finite() || eb.stroke_width <= 0.0 {
            return Err(F10Error::InvalidFrameState {
                reason: format!(
                    "emphasisBoxes[{eb_idx}].strokeWidth ({}) must be finite and > 0.0",
                    eb.stroke_width
                ),
            });
        }
        if !eb.padding.is_finite() || eb.padding < 0.0 {
            return Err(F10Error::InvalidFrameState {
                reason: format!(
                    "emphasisBoxes[{eb_idx}].padding ({}) must be finite and >= 0.0",
                    eb.padding
                ),
            });
        }
        if !eb.radius.is_finite() || eb.radius < 0.0 {
            return Err(F10Error::InvalidFrameState {
                reason: format!(
                    "emphasisBoxes[{eb_idx}].radius ({}) must be finite and >= 0.0",
                    eb.radius
                ),
            });
        }
        if !eb.opacity.is_finite() || !(0.0..=1.0).contains(&eb.opacity) {
            return Err(F10Error::InvalidFrameState {
                reason: format!(
                    "emphasisBoxes[{eb_idx}].opacity ({}) must be finite and within [0.0, 1.0]",
                    eb.opacity
                ),
            });
        }

        Ok(ValidatedEmphasisBox {
            region,
            stroke_color,
            stroke_width: normalize_f32_zero(eb.stroke_width),
            padding: normalize_f32_zero(eb.padding),
            radius: normalize_f32_zero(eb.radius),
            opacity: normalize_f32_zero(eb.opacity),
        })
    }

    fn resolve_frame_target(
        doc: &BoundDocument,
        page_idx: usize,
        target: &FrameTarget,
        ctx_idx: usize,
    ) -> Result<(ResolvedTarget, TargetFieldCompatibility), F10Error> {
        let Some(bound_page) = doc.pages.get(page_idx) else {
            return Err(F10Error::InvalidFrameState {
                reason: format!("page index {page_idx} out of bounds"),
            });
        };

        let elem_id = target_element_id(target);
        let Some(&node_id) = bound_page.node_by_element_id.get(elem_id) else {
            return Err(F10Error::InvalidFrameState {
                reason: format!(
                    "unknown element id `{elem_id}` on page {} (entry {ctx_idx})",
                    page_idx + 1
                ),
            });
        };
        let Some(bound_node) = doc.node(node_id) else {
            return Err(F10Error::InvalidFrameState {
                reason: format!("missing bound node for element id `{elem_id}`"),
            });
        };

        match target {
            FrameTarget::Node { .. } => {
                let compat = TargetFieldCompatibility {
                    allow_wipe: false,
                    allow_stroke_reveal: matches!(bound_node.kind, BoundNode::Rule(_)),
                    allow_text_fill: resolve_bound_text_fill_slot(doc, node_id).is_some(),
                };
                Ok((ResolvedTarget::Node(node_id), compat))
            }
            FrameTarget::ChartRole { role, .. } => {
                if !matches!(bound_node.kind, BoundNode::Chart(_)) {
                    return Err(F10Error::InvalidFrameState {
                        reason: format!(
                            "chartRole target `{elem_id}` references a `{}` node, expected `chart`",
                            bound_node.kind.kind_str()
                        ),
                    });
                }
                Ok((
                    ResolvedTarget::ChartRole {
                        node_id,
                        role: *role,
                    },
                    TargetFieldCompatibility {
                        allow_wipe: true,
                        allow_stroke_reveal: false,
                        allow_text_fill: false,
                    },
                ))
            }
            FrameTarget::Chart {
                target: chart_target,
                part,
                ..
            } => {
                let BoundNode::Chart(chart) = &bound_node.kind else {
                    return Err(F10Error::InvalidFrameState {
                        reason: format!(
                            "chart target `{elem_id}` references a `{}` node, expected `chart`",
                            bound_node.kind.kind_str()
                        ),
                    });
                };
                validate_chart_target_membership(&chart.spec, chart_target, elem_id)?;
                let allow_stroke_reveal = matches!(
                    part,
                    None | Some(ChartPart::Stroke | ChartPart::Connector | ChartPart::Leader)
                );
                Ok((
                    ResolvedTarget::Chart {
                        node_id,
                        target: chart_target.clone(),
                        part: *part,
                    },
                    TargetFieldCompatibility {
                        allow_wipe: true,
                        allow_stroke_reveal,
                        allow_text_fill: false,
                    },
                ))
            }
            FrameTarget::TableHeaderRow { index, .. } => {
                let BoundNode::Table(table) = &bound_node.kind else {
                    return Err(F10Error::InvalidFrameState {
                        reason: format!(
                            "tableHeaderRow target `{elem_id}` references a `{}` node, expected `table`",
                            bound_node.kind.kind_str()
                        ),
                    });
                };
                let raw_row_index = table
                    .rows
                    .iter()
                    .enumerate()
                    .filter(|(_, row)| row.kind == BoundTableRowKind::Header)
                    .nth(*index)
                    .map(|(raw_idx, _)| raw_idx)
                    .ok_or_else(|| F10Error::InvalidFrameState {
                        reason: format!(
                            "tableHeaderRow index {index} out of bounds for table `{elem_id}`"
                        ),
                    })?;
                Ok((
                    ResolvedTarget::TableRow {
                        node_id,
                        raw_row_index,
                    },
                    TargetFieldCompatibility {
                        allow_wipe: false,
                        allow_stroke_reveal: false,
                        allow_text_fill: false,
                    },
                ))
            }
            FrameTarget::TableBodyRow { index, .. } => {
                let BoundNode::Table(table) = &bound_node.kind else {
                    return Err(F10Error::InvalidFrameState {
                        reason: format!(
                            "tableBodyRow target `{elem_id}` references a `{}` node, expected `table`",
                            bound_node.kind.kind_str()
                        ),
                    });
                };
                let raw_row_index = table
                    .rows
                    .iter()
                    .enumerate()
                    .filter(|(_, row)| row.kind != BoundTableRowKind::Header)
                    .nth(*index)
                    .map(|(raw_idx, _)| raw_idx)
                    .ok_or_else(|| F10Error::InvalidFrameState {
                        reason: format!(
                            "tableBodyRow index {index} out of bounds for table `{elem_id}`"
                        ),
                    })?;
                Ok((
                    ResolvedTarget::TableRow {
                        node_id,
                        raw_row_index,
                    },
                    TargetFieldCompatibility {
                        allow_wipe: false,
                        allow_stroke_reveal: false,
                        allow_text_fill: false,
                    },
                ))
            }
            FrameTarget::TableColumn { index, .. } => {
                let BoundNode::Table(table) = &bound_node.kind else {
                    return Err(F10Error::InvalidFrameState {
                        reason: format!(
                            "tableColumn target `{elem_id}` references a `{}` node, expected `table`",
                            bound_node.kind.kind_str()
                        ),
                    });
                };
                if *index >= table.columns.len() {
                    return Err(F10Error::InvalidFrameState {
                        reason: format!(
                            "tableColumn index {index} out of bounds for table `{elem_id}` ({} columns)",
                            table.columns.len()
                        ),
                    });
                }
                Ok((
                    ResolvedTarget::TableColumn {
                        node_id,
                        col_index: *index,
                    },
                    TargetFieldCompatibility {
                        allow_wipe: false,
                        allow_stroke_reveal: false,
                        allow_text_fill: false,
                    },
                ))
            }
            FrameTarget::ListItem { index, .. } => {
                let BoundNode::List(list) = &bound_node.kind else {
                    return Err(F10Error::InvalidFrameState {
                        reason: format!(
                            "listItem target `{elem_id}` references a `{}` node, expected `list`",
                            bound_node.kind.kind_str()
                        ),
                    });
                };
                let count = count_bound_list_items(&list.items);
                if *index >= count {
                    return Err(F10Error::InvalidFrameState {
                        reason: format!(
                            "listItem index {index} out of bounds for list `{elem_id}` ({count} items)"
                        ),
                    });
                }
                Ok((
                    ResolvedTarget::ListItem {
                        node_id,
                        item_index: *index,
                    },
                    TargetFieldCompatibility {
                        allow_wipe: false,
                        allow_stroke_reveal: false,
                        allow_text_fill: false,
                    },
                ))
            }
            FrameTarget::DiagramConnector { index, .. } => {
                let BoundNode::Diagram(diagram) = &bound_node.kind else {
                    return Err(F10Error::InvalidFrameState {
                        reason: format!(
                            "diagramConnector target `{elem_id}` references a `{}` node, expected `diagram`",
                            bound_node.kind.kind_str()
                        ),
                    });
                };
                if *index >= diagram.connectors.len() {
                    return Err(F10Error::InvalidFrameState {
                        reason: format!(
                            "diagramConnector index {index} out of bounds for diagram `{elem_id}` ({} connectors)",
                            diagram.connectors.len()
                        ),
                    });
                }
                Ok((
                    ResolvedTarget::DiagramConnector {
                        node_id,
                        connector_index: *index,
                    },
                    TargetFieldCompatibility {
                        allow_wipe: false,
                        allow_stroke_reveal: true,
                        allow_text_fill: false,
                    },
                ))
            }
            FrameTarget::DiagramBusBranch {
                connector_index,
                branch_index,
                ..
            } => {
                let BoundNode::Diagram(diagram) = &bound_node.kind else {
                    return Err(F10Error::InvalidFrameState {
                        reason: format!(
                            "diagramBusBranch target `{elem_id}` references a `{}` node, expected `diagram`",
                            bound_node.kind.kind_str()
                        ),
                    });
                };
                let Some(conn) = diagram.connectors.get(*connector_index) else {
                    return Err(F10Error::InvalidFrameState {
                        reason: format!(
                            "diagramBusBranch connectorIndex {connector_index} out of bounds for diagram `{elem_id}`"
                        ),
                    });
                };
                match conn {
                    BoundConnector::Edge(_) => Err(F10Error::InvalidFrameState {
                        reason: format!(
                            "diagramBusBranch connectorIndex {connector_index} on diagram `{elem_id}` is an `edge`, expected `bus`"
                        ),
                    }),
                    BoundConnector::Bus(bus) => {
                        if *branch_index >= bus.branches.len() {
                            return Err(F10Error::InvalidFrameState {
                                reason: format!(
                                    "diagramBusBranch branchIndex {branch_index} out of bounds for bus connector {connector_index} on diagram `{elem_id}` ({} branches)",
                                    bus.branches.len()
                                ),
                            });
                        }
                        Ok((
                            ResolvedTarget::DiagramBusBranch {
                                node_id,
                                connector_index: *connector_index,
                                branch_index: *branch_index,
                            },
                            TargetFieldCompatibility {
                                allow_wipe: false,
                                allow_stroke_reveal: true,
                                allow_text_fill: false,
                            },
                        ))
                    }
                }
            }
            FrameTarget::DiagramConnectorLabel {
                connector_index,
                branch_index,
                label_index,
                ..
            } => {
                let BoundNode::Diagram(diagram) = &bound_node.kind else {
                    return Err(F10Error::InvalidFrameState {
                        reason: format!(
                            "diagramConnectorLabel target `{elem_id}` references a `{}` node, expected `diagram`",
                            bound_node.kind.kind_str()
                        ),
                    });
                };
                let Some(conn) = diagram.connectors.get(*connector_index) else {
                    return Err(F10Error::InvalidFrameState {
                        reason: format!(
                            "diagramConnectorLabel connectorIndex {connector_index} out of bounds for diagram `{elem_id}`"
                        ),
                    });
                };
                let label_node_id = match conn {
                BoundConnector::Edge(edge) => {
                    if branch_index.is_some() {
                        return Err(F10Error::InvalidFrameState {
                            reason: format!(
                                "diagramConnectorLabel branchIndex is forbidden on edge connector {connector_index} of diagram `{elem_id}`"
                            ),
                        });
                    }
                    edge.labels
                        .get(*label_index)
                        .map(|lbl| lbl.node)
                        .ok_or_else(|| F10Error::InvalidFrameState {
                            reason: format!(
                                "diagramConnectorLabel labelIndex {label_index} out of bounds for edge connector {connector_index} of diagram `{elem_id}`"
                            ),
                        })?
                }
                BoundConnector::Bus(bus) => match branch_index {
                    None => bus
                        .labels
                        .get(*label_index)
                        .map(|lbl| lbl.node)
                        .ok_or_else(|| F10Error::InvalidFrameState {
                            reason: format!(
                                "diagramConnectorLabel labelIndex {label_index} out of bounds for bus connector {connector_index} of diagram `{elem_id}`"
                            ),
                        })?,
                    Some(b_idx) => {
                        let branch =
                            bus.branches
                                .get(*b_idx)
                                .ok_or_else(|| F10Error::InvalidFrameState {
                                    reason: format!(
                                        "diagramConnectorLabel branchIndex {b_idx} out of bounds for bus connector {connector_index} of diagram `{elem_id}`"
                                    ),
                                })?;
                        branch
                            .labels
                            .get(*label_index)
                            .map(|lbl| lbl.node)
                            .ok_or_else(|| F10Error::InvalidFrameState {
                                reason: format!(
                                    "diagramConnectorLabel labelIndex {label_index} out of bounds for bus connector {connector_index} branch {b_idx} of diagram `{elem_id}`"
                                ),
                            })?
                    }
                },
            };

                if doc.node(label_node_id).is_none() {
                    return Err(F10Error::InvalidFrameState {
                        reason: format!(
                            "missing label node {label_node_id} on diagram `{elem_id}` connector {connector_index}"
                        ),
                    });
                }
                let compat = TargetFieldCompatibility {
                    allow_wipe: false,
                    allow_stroke_reveal: false,
                    allow_text_fill: false,
                };
                // Lowers directly to the resolved label root `NodeId` so duplicate detection with
                // `FrameTarget::Node` on the same `NodeId` is automatic and z-order is preserved.
                Ok((ResolvedTarget::Node(label_node_id), compat))
            }
        }
    }

    /// Validates that `target` is a valid addressable target for `spec`, matching `CompiledDocument::targets()` 1:1.
    fn validate_chart_target_membership(
        spec: &ChartRenderSpec,
        target: &ChartTarget,
        elem_id: &str,
    ) -> Result<(), F10Error> {
        let valid = match (spec, target) {
            // Marks across Cartesian & XY presets
            (ChartRenderSpec::TimelineBars(s), ChartTarget::Mark { mark_index }) => {
                *mark_index < s.marks.len()
            }
            (ChartRenderSpec::HorizontalBars(s), ChartTarget::Mark { mark_index }) => {
                *mark_index < s.marks.len()
            }
            (ChartRenderSpec::GroupedBars(s), ChartTarget::Mark { mark_index }) => {
                *mark_index < s.marks.len()
            }
            (ChartRenderSpec::GroupedHorizontalBars(s), ChartTarget::Mark { mark_index }) => {
                *mark_index < s.marks.len()
            }
            (ChartRenderSpec::StackedTimelineBars(s), ChartTarget::Mark { mark_index }) => {
                *mark_index < s.marks.len()
            }
            (ChartRenderSpec::StackedHorizontalBars(s), ChartTarget::Mark { mark_index }) => {
                *mark_index < s.marks.len()
            }
            (ChartRenderSpec::VarianceBridge(s), ChartTarget::Mark { mark_index }) => {
                *mark_index < s.marks.len()
            }
            (ChartRenderSpec::MultiScenarioLines(s), ChartTarget::Mark { mark_index }) => {
                *mark_index < s.marks.len()
            }
            (ChartRenderSpec::StackedArea(s), ChartTarget::Mark { mark_index }) => {
                *mark_index < s.marks.len()
            }
            (ChartRenderSpec::FootballField(s), ChartTarget::Mark { mark_index }) => {
                *mark_index < s.marks.len()
            }
            (ChartRenderSpec::Scatter(s), ChartTarget::Mark { mark_index }) => {
                *mark_index < s.marks.len()
            }
            (ChartRenderSpec::Bubble(s), ChartTarget::Mark { mark_index }) => {
                *mark_index < s.marks.len()
            }
            (
                ChartRenderSpec::Pie(_)
                | ChartRenderSpec::Donut(_)
                | ChartRenderSpec::Treemap(_)
                | ChartRenderSpec::GroupedTreemap(_)
                | ChartRenderSpec::Sankey(_),
                ChartTarget::Mark { .. },
            ) => false,

            // Single-series bar presets
            (ChartRenderSpec::TimelineBars(s), ChartTarget::Bar { category_index }) => {
                *category_index < s.categories.len()
            }
            (ChartRenderSpec::HorizontalBars(s), ChartTarget::Bar { category_index }) => {
                *category_index < s.categories.len()
            }

            // Grouped bar presets
            (ChartRenderSpec::GroupedBars(s), ChartTarget::Series { series_index }) => {
                *series_index < s.series.len()
            }
            (
                ChartRenderSpec::GroupedBars(s),
                ChartTarget::GroupedBar {
                    category_index,
                    series_index,
                },
            ) => *category_index < s.categories.len() && *series_index < s.series.len(),
            (ChartRenderSpec::GroupedHorizontalBars(s), ChartTarget::Series { series_index }) => {
                *series_index < s.series.len()
            }
            (
                ChartRenderSpec::GroupedHorizontalBars(s),
                ChartTarget::GroupedBar {
                    category_index,
                    series_index,
                },
            ) => *category_index < s.categories.len() && *series_index < s.series.len(),

            // Stacked bar presets
            (ChartRenderSpec::StackedTimelineBars(s), ChartTarget::Series { series_index }) => {
                *series_index < s.series.len()
            }
            (
                ChartRenderSpec::StackedTimelineBars(s),
                ChartTarget::StackCategory { category_index },
            ) => *category_index < s.categories.len(),
            (
                ChartRenderSpec::StackedTimelineBars(s),
                ChartTarget::StackedSegment {
                    category_index,
                    series_index,
                },
            ) => *category_index < s.categories.len() && *series_index < s.series.len(),
            (ChartRenderSpec::StackedHorizontalBars(s), ChartTarget::Series { series_index }) => {
                *series_index < s.series.len()
            }
            (
                ChartRenderSpec::StackedHorizontalBars(s),
                ChartTarget::StackCategory { category_index },
            ) => *category_index < s.categories.len(),
            (
                ChartRenderSpec::StackedHorizontalBars(s),
                ChartTarget::StackedSegment {
                    category_index,
                    series_index,
                },
            ) => *category_index < s.categories.len() && *series_index < s.series.len(),

            // Variance bridge
            (ChartRenderSpec::VarianceBridge(s), ChartTarget::BridgeStep { step_index }) => {
                *step_index < s.steps.len()
            }

            // Lines & stacked area
            (ChartRenderSpec::MultiScenarioLines(s), ChartTarget::Series { series_index }) => {
                *series_index < s.series.len()
            }
            (ChartRenderSpec::StackedArea(s), ChartTarget::Series { series_index }) => {
                *series_index < s.series.len()
            }

            // Football field
            (ChartRenderSpec::FootballField(s), ChartTarget::Range { range_index }) => {
                *range_index < s.ranges.len()
            }

            // XY presets
            (ChartRenderSpec::Scatter(s), ChartTarget::Series { series_index }) => {
                *series_index < s.series.len()
            }
            (
                ChartRenderSpec::Scatter(s),
                ChartTarget::XyPoint {
                    series_index,
                    point_index,
                },
            ) => s
                .series
                .get(*series_index)
                .is_some_and(|ser| *point_index < ser.points.len()),
            (ChartRenderSpec::Bubble(s), ChartTarget::Series { series_index }) => {
                *series_index < s.series.len()
            }
            (
                ChartRenderSpec::Bubble(s),
                ChartTarget::XyPoint {
                    series_index,
                    point_index,
                },
            ) => s
                .series
                .get(*series_index)
                .is_some_and(|ser| *point_index < ser.points.len()),

            // Polar presets
            (ChartRenderSpec::Pie(s), ChartTarget::Slice { slice_index }) => {
                *slice_index < s.slices.len()
            }
            (ChartRenderSpec::Donut(s), ChartTarget::Slice { slice_index }) => {
                *slice_index < s.slices.len()
            }
            (ChartRenderSpec::Donut(s), ChartTarget::DonutCenter {}) => {
                s.center_value.is_some() || s.center_label.is_some()
            }

            // Treemap presets
            (
                ChartRenderSpec::Treemap(s),
                ChartTarget::Tile {
                    group_index: None,
                    item_index,
                },
            ) => *item_index < s.items.len(),
            (ChartRenderSpec::GroupedTreemap(s), ChartTarget::TreemapGroup { group_index }) => {
                *group_index < s.groups.len()
            }
            (
                ChartRenderSpec::GroupedTreemap(s),
                ChartTarget::Tile {
                    group_index: Some(g),
                    item_index,
                },
            ) => s
                .groups
                .get(*g)
                .is_some_and(|grp| *item_index < grp.items.len()),

            // Sankey preset
            (ChartRenderSpec::Sankey(s), ChartTarget::SankeyStage { stage_index }) => {
                *stage_index < s.stages.len()
            }
            (ChartRenderSpec::Sankey(s), ChartTarget::SankeyNode { node_id }) => s
                .stages
                .iter()
                .any(|st| st.nodes.iter().any(|n| n.id == *node_id)),
            (
                ChartRenderSpec::Sankey(s),
                ChartTarget::SankeyLink {
                    source_id,
                    target_id,
                },
            ) => s
                .links
                .iter()
                .any(|l| l.source == *source_id && l.target == *target_id),

            // Exhaustive preset-incompatible combinations (no wildcard so new presets/targets fail to compile)
            (
                ChartRenderSpec::TimelineBars(_) | ChartRenderSpec::HorizontalBars(_),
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
                | ChartTarget::SankeyLink { .. },
            )
            | (
                ChartRenderSpec::GroupedBars(_) | ChartRenderSpec::GroupedHorizontalBars(_),
                ChartTarget::Bar { .. }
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
                | ChartTarget::SankeyLink { .. },
            )
            | (
                ChartRenderSpec::StackedTimelineBars(_) | ChartRenderSpec::StackedHorizontalBars(_),
                ChartTarget::Bar { .. }
                | ChartTarget::GroupedBar { .. }
                | ChartTarget::BridgeStep { .. }
                | ChartTarget::Range { .. }
                | ChartTarget::XyPoint { .. }
                | ChartTarget::Slice { .. }
                | ChartTarget::DonutCenter {}
                | ChartTarget::Tile { .. }
                | ChartTarget::TreemapGroup { .. }
                | ChartTarget::SankeyStage { .. }
                | ChartTarget::SankeyNode { .. }
                | ChartTarget::SankeyLink { .. },
            )
            | (
                ChartRenderSpec::VarianceBridge(_),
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
                | ChartTarget::SankeyLink { .. },
            )
            | (
                ChartRenderSpec::MultiScenarioLines(_) | ChartRenderSpec::StackedArea(_),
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
                | ChartTarget::SankeyLink { .. },
            )
            | (
                ChartRenderSpec::FootballField(_),
                ChartTarget::Bar { .. }
                | ChartTarget::GroupedBar { .. }
                | ChartTarget::StackedSegment { .. }
                | ChartTarget::StackCategory { .. }
                | ChartTarget::BridgeStep { .. }
                | ChartTarget::Series { .. }
                | ChartTarget::XyPoint { .. }
                | ChartTarget::Slice { .. }
                | ChartTarget::DonutCenter {}
                | ChartTarget::Tile { .. }
                | ChartTarget::TreemapGroup { .. }
                | ChartTarget::SankeyStage { .. }
                | ChartTarget::SankeyNode { .. }
                | ChartTarget::SankeyLink { .. },
            )
            | (
                ChartRenderSpec::Scatter(_) | ChartRenderSpec::Bubble(_),
                ChartTarget::Bar { .. }
                | ChartTarget::GroupedBar { .. }
                | ChartTarget::StackedSegment { .. }
                | ChartTarget::StackCategory { .. }
                | ChartTarget::BridgeStep { .. }
                | ChartTarget::Range { .. }
                | ChartTarget::Slice { .. }
                | ChartTarget::DonutCenter {}
                | ChartTarget::Tile { .. }
                | ChartTarget::TreemapGroup { .. }
                | ChartTarget::SankeyStage { .. }
                | ChartTarget::SankeyNode { .. }
                | ChartTarget::SankeyLink { .. },
            )
            | (
                ChartRenderSpec::Pie(_),
                ChartTarget::Bar { .. }
                | ChartTarget::GroupedBar { .. }
                | ChartTarget::StackedSegment { .. }
                | ChartTarget::StackCategory { .. }
                | ChartTarget::BridgeStep { .. }
                | ChartTarget::Series { .. }
                | ChartTarget::Range { .. }
                | ChartTarget::XyPoint { .. }
                | ChartTarget::DonutCenter {}
                | ChartTarget::Tile { .. }
                | ChartTarget::TreemapGroup { .. }
                | ChartTarget::SankeyStage { .. }
                | ChartTarget::SankeyNode { .. }
                | ChartTarget::SankeyLink { .. },
            )
            | (
                ChartRenderSpec::Donut(_),
                ChartTarget::Bar { .. }
                | ChartTarget::GroupedBar { .. }
                | ChartTarget::StackedSegment { .. }
                | ChartTarget::StackCategory { .. }
                | ChartTarget::BridgeStep { .. }
                | ChartTarget::Series { .. }
                | ChartTarget::Range { .. }
                | ChartTarget::XyPoint { .. }
                | ChartTarget::Tile { .. }
                | ChartTarget::TreemapGroup { .. }
                | ChartTarget::SankeyStage { .. }
                | ChartTarget::SankeyNode { .. }
                | ChartTarget::SankeyLink { .. },
            )
            | (
                ChartRenderSpec::Treemap(_),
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
                | ChartTarget::Tile {
                    group_index: Some(_),
                    ..
                }
                | ChartTarget::TreemapGroup { .. }
                | ChartTarget::SankeyStage { .. }
                | ChartTarget::SankeyNode { .. }
                | ChartTarget::SankeyLink { .. },
            )
            | (
                ChartRenderSpec::GroupedTreemap(_),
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
                | ChartTarget::Tile {
                    group_index: None, ..
                }
                | ChartTarget::SankeyStage { .. }
                | ChartTarget::SankeyNode { .. }
                | ChartTarget::SankeyLink { .. },
            )
            | (
                ChartRenderSpec::Sankey(_),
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
                | ChartTarget::TreemapGroup { .. },
            ) => false,
        };

        if valid {
            Ok(())
        } else {
            Err(F10Error::InvalidFrameState {
                reason: format!(
                    "chart target `{target:?}` is invalid or out of bounds for `{}` chart `{elem_id}`",
                    spec.preset_name()
                ),
            })
        }
    }

    fn target_element_id(target: &FrameTarget) -> &str {
        match target {
            FrameTarget::Node { id }
            | FrameTarget::ChartRole { id, .. }
            | FrameTarget::Chart { id, .. }
            | FrameTarget::TableHeaderRow { id, .. }
            | FrameTarget::TableBodyRow { id, .. }
            | FrameTarget::TableColumn { id, .. }
            | FrameTarget::ListItem { id, .. }
            | FrameTarget::DiagramConnector { id, .. }
            | FrameTarget::DiagramBusBranch { id, .. }
            | FrameTarget::DiagramConnectorLabel { id, .. } => id.as_str(),
        }
    }

    fn describe_target(target: &FrameTarget) -> String {
        match target {
            FrameTarget::Node { id } => format!("node({id})"),
            FrameTarget::ChartRole { id, role } => format!("chartRole({id}, {role:?})"),
            FrameTarget::Chart { id, target, part } => format!("chart({id}, {target:?}, {part:?})"),
            FrameTarget::TableHeaderRow { id, index } => format!("tableHeaderRow({id}, {index})"),
            FrameTarget::TableBodyRow { id, index } => format!("tableBodyRow({id}, {index})"),
            FrameTarget::TableColumn { id, index } => format!("tableColumn({id}, {index})"),
            FrameTarget::ListItem { id, index } => format!("listItem({id}, {index})"),
            FrameTarget::DiagramConnector { id, index } => {
                format!("diagramConnector({id}, {index})")
            }
            FrameTarget::DiagramBusBranch {
                id,
                connector_index,
                branch_index,
            } => format!("diagramBusBranch({id}, {connector_index}, {branch_index})"),
            FrameTarget::DiagramConnectorLabel {
                id,
                connector_index,
                branch_index,
                label_index,
            } => format!(
                "diagramConnectorLabel({id}, {connector_index}, {branch_index:?}, {label_index})"
            ),
        }
    }

    fn count_bound_list_items(items: &[BoundListItem]) -> usize {
        let mut count = 0_usize;
        for item in items {
            count += 1;
            count += count_bound_list_items(&item.children);
        }
        count
    }

    fn normalize_f32_zero(v: f32) -> f32 {
        if v == 0.0 { 0.0 } else { v }
    }

    fn normalize_f64_zero(v: f64) -> f64 {
        if v == 0.0 { 0.0 } else { v }
    }
}

#[cfg(test)]
mod tests {
    use f10_fonts::DEFAULT_LATIN_FONTS;
    use serde_json::json;

    use crate::charts::{ChartPart, ChartRole, ChartTarget};
    use crate::compile;
    use crate::compiler::emit::frame::{
        CameraRect, CameraSpec, EmphasisBox, EmphasisBoxRegion, FrameState, FrameTarget,
        SlideDirection, StrokeReveal, TargetOverride, Transform2D, TransformAnchor, TransitionKind,
        TransitionSpec, WipeBounds, WipeReveal, validate_frame_state,
    };
    use crate::error::ErrorCode;
    use crate::fonts::FontSet;
    use crate::images::ImageAssets;

    fn bundled_fonts() -> FontSet {
        let mut fonts = FontSet::new();
        for f in DEFAULT_LATIN_FONTS {
            fonts.register(f.bytes).unwrap();
        }
        fonts
    }

    #[test]
    fn frame_state_and_transition_dtos_round_trip_and_reject_removed_fields() {
        // Manual Defaults must never produce 0.0 scales.
        assert_eq!(Transform2D::default().scale_x, 1.0);
        assert_eq!(Transform2D::default().scale_y, 1.0);
        assert_eq!(Transform2D::default().anchor, TransformAnchor::Center {});

        // Verify camelCase serialization of all FrameTarget variants including multi-word fields.
        let targets = [
            (
                FrameTarget::Node {
                    id: "hero".to_owned(),
                },
                json!({ "type": "node", "id": "hero" }),
            ),
            (
                FrameTarget::ChartRole {
                    id: "rev".to_owned(),
                    role: ChartRole::Data,
                },
                json!({ "type": "chartRole", "id": "rev", "role": "data" }),
            ),
            (
                FrameTarget::Chart {
                    id: "rev".to_owned(),
                    target: ChartTarget::DonutCenter {},
                    part: Some(ChartPart::Label),
                },
                json!({
                    "type": "chart",
                    "id": "rev",
                    "target": { "kind": "donutCenter" },
                    "part": "label"
                }),
            ),
            (
                FrameTarget::DiagramBusBranch {
                    id: "arch".to_owned(),
                    connector_index: 1,
                    branch_index: 2,
                },
                json!({
                    "type": "diagramBusBranch",
                    "id": "arch",
                    "connectorIndex": 1,
                    "branchIndex": 2
                }),
            ),
            (
                FrameTarget::DiagramConnectorLabel {
                    id: "arch".to_owned(),
                    connector_index: 0,
                    branch_index: Some(1),
                    label_index: 0,
                },
                json!({
                    "type": "diagramConnectorLabel",
                    "id": "arch",
                    "connectorIndex": 0,
                    "branchIndex": 1,
                    "labelIndex": 0
                }),
            ),
            (
                FrameTarget::DiagramConnectorLabel {
                    id: "arch".to_owned(),
                    connector_index: 0,
                    branch_index: None,
                    label_index: 0,
                },
                json!({
                    "type": "diagramConnectorLabel",
                    "id": "arch",
                    "connectorIndex": 0,
                    "labelIndex": 0
                }),
            ),
        ];
        for (target, expected) in targets {
            let actual = serde_json::to_value(&target).unwrap();
            assert_eq!(actual, expected);
            let rt: FrameTarget = serde_json::from_value(actual).unwrap();
            assert_eq!(rt, target);
        }

        // Full FrameState and TransitionSpec round-trip
        let state = FrameState {
            overrides: vec![TargetOverride {
                target: FrameTarget::ChartRole {
                    id: "rev".to_owned(),
                    role: ChartRole::Data,
                },
                opacity: Some(0.5),
                transform: Some(Transform2D {
                    translate_x: 4.0,
                    translate_y: -2.0,
                    scale_x: 1.1,
                    scale_y: 0.9,
                    anchor: TransformAnchor::Baseline {},
                }),
                wipe: Some(WipeReveal {
                    progress: 0.6,
                    bounds: WipeBounds::PlotBox,
                }),
                stroke_reveal: Some(StrokeReveal { progress: 0.75 }),
                text_fill: Some(crate::compiler::text_fill::TextFill {
                    text: "Line 1\nLine 2".to_owned(),
                    fit: crate::compiler::text_fill::TextFillFit::Hug,
                }),
            }],
            emphasis_boxes: vec![EmphasisBox {
                region: EmphasisBoxRegion::Rect {
                    x: 10.0,
                    y: 20.0,
                    width: 100.0,
                    height: 50.0,
                },
                stroke_color: "#2563EB".to_owned(),
                stroke_width: 2.0,
                padding: 4.0,
                radius: 6.0,
                opacity: 0.9,
            }],
            camera: Some(CameraSpec {
                rect: CameraRect {
                    x: 40.0,
                    y: 20.0,
                    width: 320.0,
                    height: 180.0,
                },
                pinned_nodes: vec!["caption-slot".to_owned()],
            }),
        };
        let state_json = serde_json::to_string(&state).unwrap();
        let state_rt: FrameState = serde_json::from_str(&state_json).unwrap();
        assert_eq!(state_rt, state);

        let tr = TransitionSpec {
            kind: TransitionKind::Slide {
                direction: SlideDirection::Left,
            },
            progress: 0.5,
            from_state: Some(FrameState::default()),
            to_state: None,
        };
        let tr_json = serde_json::to_string(&tr).unwrap();
        let tr_rt: TransitionSpec = serde_json::from_str(&tr_json).unwrap();
        assert_eq!(tr_rt, tr);

        // `deny_unknown_fields` on empty struct `{}` variants and removed fields (Scenario 1).
        assert!(
            serde_json::from_value::<ChartTarget>(json!({ "kind": "donutCenter", "extra": 1 }))
                .is_err()
        );
        assert!(
            serde_json::from_value::<TransformAnchor>(json!({ "type": "center", "extra": 1 }))
                .is_err()
        );
        assert!(
            serde_json::from_value::<TransformAnchor>(json!({ "type": "baseline", "extra": 1 }))
                .is_err()
        );
        assert!(
            serde_json::from_value::<TransitionKind>(json!({ "type": "fade", "extra": 1 }))
                .is_err()
        );
        assert!(serde_json::from_value::<FrameState>(json!({ "extra": 1 })).is_err());
        assert!(serde_json::from_value::<Transform2D>(json!({ "extra": 1 })).is_err());

        // `WipeReveal` omitted `bounds` defaults to `WipeBounds::Target`; explicit `plotBox` round-trips;
        // unknown `bounds` string and unknown fields fail deserialization.
        let default_wipe: WipeReveal = serde_json::from_value(json!({ "progress": 0.4 })).unwrap();
        assert_eq!(
            default_wipe,
            WipeReveal {
                progress: 0.4,
                bounds: WipeBounds::Target
            }
        );
        let plot_box_wipe: WipeReveal =
            serde_json::from_value(json!({ "progress": 0.4, "bounds": "plotBox" })).unwrap();
        assert_eq!(
            plot_box_wipe,
            WipeReveal {
                progress: 0.4,
                bounds: WipeBounds::PlotBox
            }
        );
        assert!(
            serde_json::from_value::<WipeReveal>(json!({ "progress": 0.4, "bounds": "viewport" }))
                .is_err()
        );
        assert!(
            serde_json::from_value::<WipeReveal>(json!({ "progress": 0.4, "extra": true }))
                .is_err()
        );
        assert!(
            WipeReveal {
                progress: 1.0,
                bounds: WipeBounds::Target
            }
            .is_identity()
        );
        assert!(
            WipeReveal {
                progress: 1.0,
                bounds: WipeBounds::PlotBox
            }
            .is_identity()
        );
        assert!(
            !WipeReveal {
                progress: 0.99,
                bounds: WipeBounds::PlotBox
            }
            .is_identity()
        );

        let removed_frame_states = [
            // Removed `textReveal`
            json!({
                "overrides": [{
                    "target": { "type": "node", "id": "headline" },
                    "textReveal": { "cutoff": { "type": "progress", "progress": 0.5 } }
                }]
            }),
            // Removed `imageTransform`
            json!({
                "overrides": [{
                    "target": { "type": "node", "id": "photo" },
                    "imageTransform": { "scale": 1.1, "panX": 0.0, "panY": 0.0 }
                }]
            }),
            // Removed `clip`
            json!({
                "overrides": [{
                    "target": { "type": "node", "id": "headline" },
                    "clip": { "type": "wipe", "direction": "leftToRight", "progress": 0.5 }
                }]
            }),
            // Removed `transform.rotateDeg`
            json!({
                "overrides": [{
                    "target": { "type": "node", "id": "headline" },
                    "transform": { "rotateDeg": 15.0 }
                }]
            }),
            // Removed `transform.anchor: { type: "topLeft" }`
            json!({
                "overrides": [{
                    "target": { "type": "node", "id": "headline" },
                    "transform": { "anchor": { "type": "topLeft" } }
                }]
            }),
            // Removed `transform.anchor: { type: "point" }`
            json!({
                "overrides": [{
                    "target": { "type": "node", "id": "headline" },
                    "transform": { "anchor": { "type": "point", "x": 10.0, "y": 20.0 } }
                }]
            }),
            // Removed `strokeReveal.mode`
            json!({
                "overrides": [{
                    "target": { "type": "node", "id": "divider" },
                    "strokeReveal": { "progress": 0.5, "mode": "sequential" }
                }]
            }),
            // Removed `strokeReveal.arrowhead`
            json!({
                "overrides": [{
                    "target": { "type": "node", "id": "divider" },
                    "strokeReveal": { "progress": 0.5, "arrowhead": "lateFade" }
                }]
            }),
            // Removed `strokeReveal.markers`
            json!({
                "overrides": [{
                    "target": { "type": "node", "id": "divider" },
                    "strokeReveal": { "progress": 0.5, "markers": "alongStroke" }
                }]
            }),
            // Removed `emphasisBox.scale`
            json!({
                "emphasisBoxes": [{
                    "region": { "type": "rect", "x": 0.0, "y": 0.0, "width": 10.0, "height": 10.0 },
                    "strokeColor": "#2563EB",
                    "scale": 1.05
                }]
            }),
            // Removed `emphasisBox.strokeStyle`
            json!({
                "emphasisBoxes": [{
                    "region": { "type": "rect", "x": 0.0, "y": 0.0, "width": 10.0, "height": 10.0 },
                    "strokeColor": "#2563EB",
                    "strokeStyle": "dashed"
                }]
            }),
            // Removed `emphasisBox.fillColor`
            json!({
                "emphasisBoxes": [{
                    "region": { "type": "rect", "x": 0.0, "y": 0.0, "width": 10.0, "height": 10.0 },
                    "strokeColor": "#2563EB",
                    "fillColor": "#2563EB22"
                }]
            }),
        ];
        for (idx, bad_json) in removed_frame_states.iter().enumerate() {
            assert!(
                serde_json::from_value::<FrameState>(bad_json.clone()).is_err(),
                "expected serde_json error for removed FrameState field case {idx}: {bad_json}"
            );
        }
    }

    #[test]
    fn validate_frame_state_enforces_targets_compatibility_duplicates_and_ranges() {
        let fonts = bundled_fonts();
        let spec = json!({
            "defaultPageSize": { "width": 600.0, "height": 500.0 },
            "themes": {
                "light": {
                    "colors": { "ink": "#111827", "bg": "#ffffff", "accent": "#2563eb", "border": "#d1d5db" },
                    "fonts": { "sans": ["Instrument Sans"] },
                    "textStyles": {
                        "body": { "fontRole": "sans", "size": 10.0, "weight": 400, "leading": 14.0, "color": "ink" }
                    },
                    "tableStyles": {
                        "basic": {
                            "cellPadding": { "top": 2.0, "right": 4.0, "bottom": 2.0, "left": 4.0 },
                            "textStyle": "body",
                            "headerTextStyle": "body"
                        }
                    },
                    "chart": {
                        "fontRole": "sans",
                        "series": ["accent", "#10b981", "#f59e0b"],
                        "actualColor": "accent",
                        "forecastColor": "#93c5fd",
                        "positiveColor": "#166534",
                        "negativeColor": "#991b1b",
                        "mutedBarColor": "#a1a1a1",
                        "axisColor": "border",
                        "gridColor": "#e2e8f0",
                        "labelColor": "ink",
                        "mutedLabelColor": "ink",
                        "forecastZoneFill": "#f1f5f9b4",
                        "legendCardFill": "#ffffffeb",
                        "legendCardBorder": "border",
                        "calloutFill": "bg",
                        "referenceLineColor": "ink",
                        "markerHaloColor": "bg",
                        "compactThresholds": { "narrowWidth": 300.0, "shortHeight": 190.0 },
                        "minPlotSize": { "width": 80.0, "height": 50.0 },
                        "typography": {
                            "regular": { "tickSize": 8.5, "axisLabelSize": 9.0, "valueSize": 8.5, "legendSize": 8.5 },
                            "compact": { "tickSize": 7.0, "axisLabelSize": 7.5, "valueSize": 7.0, "legendSize": 7.0 }
                        }
                    }
                }
            },
            "defaultTheme": "light",
            "pages": [{
                "type": "page",
                "id": "p1",
                "root": {
                    "type": "stack",
                    "gap": 8.0,
                    "children": [
                        {
                            "node": {
                                "type": "text",
                                "id": "headline",
                                "textStyle": "body",
                                "runs": [{ "type": "text", "text": "Hello" }]
                            }
                        },
                        {
                            "node": {
                                "type": "list",
                                "id": "bullets",
                                "textStyle": "body",
                                "marker": { "type": "disc", "size": 4.0 },
                                "indent": 12.0,
                                "subIndent": 12.0,
                                "items": [{ "runs": [{ "type": "text", "text": "Item 1" }] }]
                            }
                        },
                        {
                            "node": {
                                "type": "rule",
                                "id": "divider",
                                "direction": "horizontal",
                                "weight": 1.0,
                                "color": "ink"
                            }
                        },
                        {
                            "node": {
                                "type": "table",
                                "id": "tbl",
                                "tableStyle": "basic",
                                "columns": [{ "width": { "type": "pt", "value": 80.0 } }],
                                "headers": [{ "cells": [{ "runs": [{ "type": "text", "text": "H" }] }] }],
                                "rows": [{ "cells": [{ "runs": [{ "type": "text", "text": "R" }] }] }]
                            }
                        },
                        {
                            "node": {
                                "type": "diagram",
                                "id": "diag",
                                "child": {
                                    "type": "stack",
                                    "gap": 24.0,
                                    "children": [
                                        {
                                            "node": {
                                                "type": "row",
                                                "gap": 40.0,
                                                "children": [
                                                    { "size": { "type": "auto" }, "node": { "type": "box", "width": 40.0, "height": 20.0, "anchor": "a" } },
                                                    { "size": { "type": "auto" }, "node": { "type": "box", "width": 40.0, "height": 20.0, "anchor": "b" } }
                                                ]
                                            }
                                        },
                                        {
                                            "node": {
                                                "type": "row",
                                                "gap": 40.0,
                                                "children": [
                                                    { "size": { "type": "auto" }, "node": { "type": "box", "width": 40.0, "height": 20.0, "anchor": "c" } },
                                                    { "size": { "type": "auto" }, "node": { "type": "box", "width": 40.0, "height": 20.0, "anchor": "d" } }
                                                ]
                                            }
                                        }
                                    ]
                                },
                                "connectors": [
                                    {
                                        "type": "edge",
                                        "from": { "anchor": "a", "side": "right" },
                                        "to": { "anchor": "b", "side": "left" },
                                        "stroke": { "weight": 1.0, "color": "ink" },
                                        "labels": [{
                                            "node": {
                                                "type": "text",
                                                "id": "edge-lbl",
                                                "textStyle": "body",
                                                "runs": [{ "type": "text", "text": "flow" }]
                                            }
                                        }]
                                    },
                                    {
                                        "type": "bus",
                                        "from": { "anchor": "a", "side": "bottom" },
                                        "branches": [
                                            { "to": { "anchor": "c", "side": "top" } },
                                            { "to": { "anchor": "d", "side": "top" } }
                                        ],
                                        "stroke": { "weight": 1.0, "color": "ink" }
                                    }
                                ]
                            }
                        },
                        {
                            "node": {
                                "type": "box",
                                "id": "chart-box",
                                "width": 200.0,
                                "height": 120.0,
                                "child": {
                                    "type": "chart",
                                    "id": "donut-no-center",
                                    "spec": {
                                        "type": "donut",
                                        "slices": [
                                            { "label": "A", "value": 60.0 },
                                            { "label": "B", "value": 40.0 }
                                        ]
                                    }
                                }
                            }
                        }
                    ]
                }
            }]
        });
        let compiled = compile(&spec.to_string(), &fonts, &ImageAssets::new()).unwrap();
        let doc = compiled.doc();

        let mk_ov = |target: FrameTarget| TargetOverride {
            target,
            opacity: Some(0.5),
            transform: None,
            wipe: None,
            stroke_reveal: None,
            text_fill: None,
        };

        // Valid overrides pass (including ChartRole & Chart wipe, plus -0.0 normalization)
        let valid = FrameState {
            overrides: vec![
                mk_ov(FrameTarget::Node {
                    id: "headline".to_owned(),
                }),
                TargetOverride {
                    target: FrameTarget::Node {
                        id: "divider".to_owned(),
                    },
                    stroke_reveal: Some(StrokeReveal { progress: -0.0 }),
                    ..mk_ov(FrameTarget::Node {
                        id: "divider".to_owned(),
                    })
                },
                mk_ov(FrameTarget::TableHeaderRow {
                    id: "tbl".to_owned(),
                    index: 0,
                }),
                mk_ov(FrameTarget::TableBodyRow {
                    id: "tbl".to_owned(),
                    index: 0,
                }),
                mk_ov(FrameTarget::TableColumn {
                    id: "tbl".to_owned(),
                    index: 0,
                }),
                mk_ov(FrameTarget::ListItem {
                    id: "bullets".to_owned(),
                    index: 0,
                }),
                mk_ov(FrameTarget::DiagramConnector {
                    id: "diag".to_owned(),
                    index: 0,
                }),
                mk_ov(FrameTarget::DiagramBusBranch {
                    id: "diag".to_owned(),
                    connector_index: 1,
                    branch_index: 0,
                }),
                mk_ov(FrameTarget::DiagramConnectorLabel {
                    id: "diag".to_owned(),
                    connector_index: 0,
                    branch_index: None,
                    label_index: 0,
                }),
                TargetOverride {
                    wipe: Some(WipeReveal {
                        progress: -0.0,
                        bounds: WipeBounds::PlotBox,
                    }),
                    ..mk_ov(FrameTarget::ChartRole {
                        id: "donut-no-center".to_owned(),
                        role: ChartRole::Data,
                    })
                },
                TargetOverride {
                    wipe: Some(WipeReveal {
                        progress: 0.5,
                        bounds: WipeBounds::Target,
                    }),
                    ..mk_ov(FrameTarget::Chart {
                        id: "donut-no-center".to_owned(),
                        target: ChartTarget::Slice { slice_index: 1 },
                        part: Some(ChartPart::Shape),
                    })
                },
            ],
            emphasis_boxes: vec![],
            camera: None,
        };
        let validated = validate_frame_state(doc, 0, &valid).unwrap();
        // Verify -0.0 normalization on WipeReveal and StrokeReveal
        let chart_ov = validated
            .chart_overrides
            .values()
            .next()
            .expect("chart override");
        let role_wipe = chart_ov.role_overrides[1].as_ref().unwrap().wipe.unwrap();
        assert_eq!(role_wipe.progress.to_bits(), 0.0_f32.to_bits());
        assert_eq!(role_wipe.bounds, WipeBounds::PlotBox);
        let divider_id = doc.pages[0].node_by_element_id["divider"];
        assert_eq!(
            validated.node_overrides[&divider_id]
                .stroke_reveal
                .unwrap()
                .progress
                .to_bits(),
            0.0_f32.to_bits()
        );

        let mk_wipe_ov = |target: FrameTarget| TargetOverride {
            target,
            opacity: None,
            transform: None,
            wipe: Some(WipeReveal {
                progress: 0.5,
                bounds: WipeBounds::Target,
            }),
            stroke_reveal: None,
            text_fill: None,
        };

        let invalid_states = vec![
            // Unknown element_id
            FrameState {
                overrides: vec![mk_ov(FrameTarget::Node {
                    id: "nope".to_owned(),
                })],
                ..FrameState::default()
            },
            // Wrong node kind
            FrameState {
                overrides: vec![mk_ov(FrameTarget::TableBodyRow {
                    id: "headline".to_owned(),
                    index: 0,
                })],
                ..FrameState::default()
            },
            // Out-of-bounds table body row
            FrameState {
                overrides: vec![mk_ov(FrameTarget::TableBodyRow {
                    id: "tbl".to_owned(),
                    index: 1,
                })],
                ..FrameState::default()
            },
            // DonutCenter rejected when donut has no centerValue/centerLabel
            FrameState {
                overrides: vec![mk_ov(FrameTarget::Chart {
                    id: "donut-no-center".to_owned(),
                    target: ChartTarget::DonutCenter {},
                    part: None,
                })],
                ..FrameState::default()
            },
            // DiagramBusBranch rejected on Edge connector
            FrameState {
                overrides: vec![mk_ov(FrameTarget::DiagramBusBranch {
                    id: "diag".to_owned(),
                    connector_index: 0,
                    branch_index: 0,
                })],
                ..FrameState::default()
            },
            // DiagramConnectorLabel branch_index rejected on Edge connector
            FrameState {
                overrides: vec![mk_ov(FrameTarget::DiagramConnectorLabel {
                    id: "diag".to_owned(),
                    connector_index: 0,
                    branch_index: Some(0),
                    label_index: 0,
                })],
                ..FrameState::default()
            },
            // Duplicate resolved NodeId between Node and DiagramConnectorLabel
            FrameState {
                overrides: vec![
                    mk_ov(FrameTarget::Node {
                        id: "edge-lbl".to_owned(),
                    }),
                    mk_ov(FrameTarget::DiagramConnectorLabel {
                        id: "diag".to_owned(),
                        connector_index: 0,
                        branch_index: None,
                        label_index: 0,
                    }),
                ],
                ..FrameState::default()
            },
            // Wipe rejected on all 8 non-chart targets (including chart Node)
            FrameState {
                overrides: vec![mk_wipe_ov(FrameTarget::Node {
                    id: "headline".to_owned(),
                })],
                ..FrameState::default()
            },
            FrameState {
                overrides: vec![mk_wipe_ov(FrameTarget::Node {
                    id: "chart-box".to_owned(),
                })],
                ..FrameState::default()
            },
            FrameState {
                overrides: vec![mk_wipe_ov(FrameTarget::Node {
                    id: "donut-no-center".to_owned(),
                })],
                ..FrameState::default()
            },
            FrameState {
                overrides: vec![mk_wipe_ov(FrameTarget::TableHeaderRow {
                    id: "tbl".to_owned(),
                    index: 0,
                })],
                ..FrameState::default()
            },
            FrameState {
                overrides: vec![mk_wipe_ov(FrameTarget::TableBodyRow {
                    id: "tbl".to_owned(),
                    index: 0,
                })],
                ..FrameState::default()
            },
            FrameState {
                overrides: vec![mk_wipe_ov(FrameTarget::TableColumn {
                    id: "tbl".to_owned(),
                    index: 0,
                })],
                ..FrameState::default()
            },
            FrameState {
                overrides: vec![mk_wipe_ov(FrameTarget::ListItem {
                    id: "bullets".to_owned(),
                    index: 0,
                })],
                ..FrameState::default()
            },
            FrameState {
                overrides: vec![mk_wipe_ov(FrameTarget::DiagramConnector {
                    id: "diag".to_owned(),
                    index: 0,
                })],
                ..FrameState::default()
            },
            FrameState {
                overrides: vec![mk_wipe_ov(FrameTarget::DiagramBusBranch {
                    id: "diag".to_owned(),
                    connector_index: 1,
                    branch_index: 0,
                })],
                ..FrameState::default()
            },
            FrameState {
                overrides: vec![mk_wipe_ov(FrameTarget::DiagramConnectorLabel {
                    id: "diag".to_owned(),
                    connector_index: 0,
                    branch_index: None,
                    label_index: 0,
                })],
                ..FrameState::default()
            },
            // Out-of-range / NaN wipe progress
            FrameState {
                overrides: vec![TargetOverride {
                    wipe: Some(WipeReveal {
                        progress: 1.1,
                        bounds: WipeBounds::Target,
                    }),
                    ..mk_ov(FrameTarget::ChartRole {
                        id: "donut-no-center".to_owned(),
                        role: ChartRole::Data,
                    })
                }],
                ..FrameState::default()
            },
            FrameState {
                overrides: vec![TargetOverride {
                    wipe: Some(WipeReveal {
                        progress: f32::NAN,
                        bounds: WipeBounds::PlotBox,
                    }),
                    ..mk_ov(FrameTarget::ChartRole {
                        id: "donut-no-center".to_owned(),
                        role: ChartRole::Data,
                    })
                }],
                ..FrameState::default()
            },
            // Incompatible stroke_reveal on Chart(Shape)
            FrameState {
                overrides: vec![TargetOverride {
                    stroke_reveal: Some(StrokeReveal { progress: 0.5 }),
                    ..mk_ov(FrameTarget::Chart {
                        id: "donut-no-center".to_owned(),
                        target: ChartTarget::Slice { slice_index: 0 },
                        part: Some(ChartPart::Shape),
                    })
                }],
                ..FrameState::default()
            },
            // NaN opacity
            FrameState {
                overrides: vec![TargetOverride {
                    opacity: Some(f32::NAN),
                    ..mk_ov(FrameTarget::Node {
                        id: "headline".to_owned(),
                    })
                }],
                ..FrameState::default()
            },
            // EmphasisBox rect width == 0 rejected
            FrameState {
                emphasis_boxes: vec![EmphasisBox {
                    region: EmphasisBoxRegion::Rect {
                        x: 0.0,
                        y: 0.0,
                        width: 0.0,
                        height: 10.0,
                    },
                    stroke_color: "#2563EB".to_owned(),
                    stroke_width: 2.0,
                    padding: 4.0,
                    radius: 4.0,
                    opacity: 1.0,
                }],
                ..FrameState::default()
            },
        ];

        for (idx, bad) in invalid_states.into_iter().enumerate() {
            let err = validate_frame_state(doc, 0, &bad)
                .expect_err(&format!("expected InvalidFrameState for case {idx}"));
            assert_eq!(err.code(), ErrorCode::InvalidFrameState);
            assert_eq!(err.ast_path(), None);
        }
    }

    #[test]
    fn camera_spec_serde_bounds_zoom_and_pinned_ancestor_validation() {
        // 1. Serde round-trip and deny_unknown_fields on CameraSpec / CameraRect.
        let cam_default_pinned: CameraSpec = serde_json::from_value(json!({
            "rect": { "x": 10.0, "y": 20.0, "width": 320.0, "height": 180.0 }
        }))
        .unwrap();
        assert!(cam_default_pinned.pinned_nodes.is_empty());
        let cam_val = serde_json::to_value(&cam_default_pinned).unwrap();
        assert_eq!(
            cam_val,
            json!({ "rect": { "x": 10.0, "y": 20.0, "width": 320.0, "height": 180.0 } })
        );
        for bad_cam in [
            json!({ "rect": { "x": 0.0, "y": 0.0, "width": 100.0, "height": 100.0, "extra": 1 } }),
            json!({ "rect": { "x": 0.0, "y": 0.0, "width": 100.0, "height": 100.0 }, "extra": true }),
            json!({ "rect": { "x": 0.0, "y": 0.0, "width": 100.0 } }),
        ] {
            assert!(
                serde_json::from_value::<CameraSpec>(bad_cam.clone()).is_err(),
                "expected serde error for {bad_cam}"
            );
        }

        // 2. Build a 960x540pt page covering unclipped/clipped/translucent/nested/own-styled nodes.
        let fonts = bundled_fonts();
        let spec = json!({
            "defaultPageSize": { "width": 960.0, "height": 540.0 },
            "themes": {
                "light": {
                    "colors": { "ink": "#111827", "bg": "#ffffff", "accent": "#2563eb" },
                    "fonts": { "sans": ["Instrument Sans"] },
                    "textStyles": {
                        "body": { "fontRole": "sans", "size": 12.0, "weight": 400, "leading": 16.0, "color": "ink" }
                    },
                    "tableStyles": {}
                }
            },
            "defaultTheme": "light",
            "pages": [{
                "type": "page",
                "id": "p1",
                "root": {
                    "type": "layer",
                    "children": [
                        {
                            "node": {
                                "type": "box",
                                "id": "ancestor-plain",
                                "width": 400.0,
                                "height": 200.0,
                                "child": {
                                    "type": "box",
                                    "id": "hud-nested-child",
                                    "width": 100.0,
                                    "height": 40.0,
                                    "child": {
                                        "type": "text",
                                        "id": "hud-leaf-text",
                                        "textStyle": "body",
                                        "runs": [{ "type": "text", "text": "Nested" }]
                                    }
                                }
                            }
                        },
                        {
                            "node": {
                                "type": "box",
                                "id": "ancestor-clipped",
                                "width": 200.0,
                                "height": 100.0,
                                "clip": true,
                                "child": {
                                    "type": "box",
                                    "id": "under-clipped",
                                    "width": 100.0,
                                    "height": 40.0
                                }
                            }
                        },
                        {
                            "node": {
                                "type": "box",
                                "id": "ancestor-translucent",
                                "width": 200.0,
                                "height": 100.0,
                                "opacity": 0.5,
                                "child": {
                                    "type": "box",
                                    "id": "under-translucent",
                                    "width": 100.0,
                                    "height": 40.0
                                }
                            }
                        },
                        {
                            "node": {
                                "type": "box",
                                "id": "slot-parent",
                                "width": 300.0,
                                "height": 48.0,
                                "child": {
                                    "type": "text",
                                    "id": "slot-child-text",
                                    "textStyle": "body",
                                    "runs": [{ "type": "text", "text": "Caption" }]
                                }
                            }
                        },
                        {
                            "node": {
                                "type": "box",
                                "id": "hud-self-styled",
                                "width": 320.0,
                                "height": 48.0,
                                "clip": true,
                                "opacity": 0.85,
                                "child": {
                                    "type": "text",
                                    "textStyle": "body",
                                    "runs": [{ "type": "text", "text": "HUD" }]
                                }
                            }
                        }
                    ]
                }
            }]
        });
        let compiled = compile(&spec.to_string(), &fonts, &ImageAssets::new()).unwrap();
        let doc = compiled.doc();

        // 3. Valid resting full-page identity camera (with -0.0 normalization).
        let full_identity = FrameState {
            camera: Some(CameraSpec {
                rect: CameraRect {
                    x: -0.0,
                    y: -0.0,
                    width: 960.0,
                    height: 540.0,
                },
                pinned_nodes: vec![],
            }),
            ..FrameState::default()
        };
        let v_id = validate_frame_state(doc, 0, &full_identity).unwrap();
        let cam_id = v_id.camera.as_ref().expect("validated camera");
        assert!(cam_id.is_identity_view);
        assert!(cam_id.is_resting_identity());
        assert_eq!(cam_id.zoom, 1.0);
        assert_eq!(cam_id.view_x.to_bits(), 0.0_f64.to_bits());
        assert_eq!(cam_id.view_y.to_bits(), 0.0_f64.to_bits());
        assert!(cam_id.pinned_nodes.is_empty());
        assert!(cam_id.pinned_set.is_empty());

        // Full-page rect with pinned nodes is identity view but NOT resting identity.
        let full_with_pin = FrameState {
            camera: Some(CameraSpec {
                rect: CameraRect {
                    x: 0.0,
                    y: 0.0,
                    width: 960.0,
                    height: 540.0,
                },
                pinned_nodes: vec!["hud-self-styled".to_owned(), "slot-parent".to_owned()],
            }),
            ..FrameState::default()
        };
        let v_pin = validate_frame_state(doc, 0, &full_with_pin).unwrap();
        let cam_pin = v_pin.camera.as_ref().expect("validated camera");
        assert!(cam_pin.is_identity_view);
        assert!(!cam_pin.is_resting_identity());
        let slot_id = doc.pages[0].node_by_element_id["slot-parent"];
        let hud_id = doc.pages[0].node_by_element_id["hud-self-styled"];
        assert!(slot_id < hud_id);
        assert_eq!(cam_pin.pinned_nodes, vec![slot_id, hud_id]);
        assert!(cam_pin.pinned_set.contains(&slot_id));
        assert!(cam_pin.pinned_set.contains(&hud_id));

        // 4. Right/bottom-edge maxZoom = 64 frame within 1e-3 pt f32 ULP slop succeeds cleanly.
        let max_zoom_edge = FrameState {
            camera: Some(CameraSpec {
                rect: CameraRect {
                    x: 945.0005,
                    y: 531.563,
                    width: 15.0,
                    height: 8.4375,
                },
                pinned_nodes: vec![],
            }),
            ..FrameState::default()
        };
        let v_edge = validate_frame_state(doc, 0, &max_zoom_edge).unwrap();
        let cam_edge = v_edge.camera.as_ref().expect("validated edge camera");
        assert!(!cam_edge.is_identity_view);
        assert_eq!(cam_edge.zoom, 64.0);
        assert_eq!(cam_edge.view_x, 945.0);
        assert_eq!(cam_edge.view_y, 531.5625);

        // 5. Non-page-aspect sub-rect computes uniform contain zoom and clamps viewport inside page.
        let non_aspect = FrameState {
            camera: Some(CameraSpec {
                rect: CameraRect {
                    x: 100.0,
                    y: 50.0,
                    width: 240.0,
                    height: 270.0,
                },
                pinned_nodes: vec![],
            }),
            ..FrameState::default()
        };
        let v_na = validate_frame_state(doc, 0, &non_aspect).unwrap();
        let cam_na = v_na.camera.as_ref().expect("validated non-aspect camera");
        // zoom = min(960/240 = 4, 540/270 = 2) = 2 -> vw=480, vh=270; cx=220 -> vx=clamp(220-240, 0, 480)=0; cy=185 -> vy=50
        assert_eq!(cam_na.zoom, 2.0);
        assert_eq!(cam_na.view_x, 0.0);
        assert_eq!(cam_na.view_y, 50.0);

        // 6. Pinned node with its OWN clip/opacity/override (opacity, transform, textFill) succeeds,
        //    and an ancestor with explicit identity override (opacity=1, identity transform) also succeeds.
        let own_styled_pinned = FrameState {
            overrides: vec![
                TargetOverride {
                    target: FrameTarget::Node {
                        id: "ancestor-plain".to_owned(),
                    },
                    opacity: Some(1.0),
                    transform: Some(Transform2D::default()),
                    wipe: None,
                    stroke_reveal: None,
                    text_fill: None,
                },
                TargetOverride {
                    target: FrameTarget::Node {
                        id: "hud-self-styled".to_owned(),
                    },
                    opacity: Some(0.5),
                    transform: Some(Transform2D {
                        translate_y: -4.0,
                        ..Transform2D::default()
                    }),
                    wipe: None,
                    stroke_reveal: None,
                    text_fill: Some(crate::compiler::text_fill::TextFill {
                        text: "Pinned caption".to_owned(),
                        fit: crate::compiler::text_fill::TextFillFit::Hug,
                    }),
                },
            ],
            emphasis_boxes: vec![],
            camera: Some(CameraSpec {
                rect: CameraRect {
                    x: 0.0,
                    y: 0.0,
                    width: 480.0,
                    height: 270.0,
                },
                pinned_nodes: vec!["hud-self-styled".to_owned(), "hud-nested-child".to_owned()],
            }),
        };
        assert!(validate_frame_state(doc, 0, &own_styled_pinned).is_ok());

        // 7. Invalid camera bounds, zoom > 64, unknown/duplicate/nested pinned nodes, and forbidden ancestors.
        let invalid_cases = vec![
            // Non-finite coords
            FrameState {
                camera: Some(CameraSpec {
                    rect: CameraRect {
                        x: f32::NAN,
                        y: 0.0,
                        width: 480.0,
                        height: 270.0,
                    },
                    pinned_nodes: vec![],
                }),
                ..FrameState::default()
            },
            FrameState {
                camera: Some(CameraSpec {
                    rect: CameraRect {
                        x: 0.0,
                        y: f32::INFINITY,
                        width: 480.0,
                        height: 270.0,
                    },
                    pinned_nodes: vec![],
                }),
                ..FrameState::default()
            },
            // Negative x / y
            FrameState {
                camera: Some(CameraSpec {
                    rect: CameraRect {
                        x: -0.01,
                        y: 0.0,
                        width: 480.0,
                        height: 270.0,
                    },
                    pinned_nodes: vec![],
                }),
                ..FrameState::default()
            },
            FrameState {
                camera: Some(CameraSpec {
                    rect: CameraRect {
                        x: 0.0,
                        y: -1.0,
                        width: 480.0,
                        height: 270.0,
                    },
                    pinned_nodes: vec![],
                }),
                ..FrameState::default()
            },
            // x >= page_w / y >= page_h
            FrameState {
                camera: Some(CameraSpec {
                    rect: CameraRect {
                        x: 960.0,
                        y: 0.0,
                        width: 0.0005,
                        height: 270.0,
                    },
                    pinned_nodes: vec![],
                }),
                ..FrameState::default()
            },
            FrameState {
                camera: Some(CameraSpec {
                    rect: CameraRect {
                        x: 0.0,
                        y: 540.0,
                        width: 480.0,
                        height: 0.0005,
                    },
                    pinned_nodes: vec![],
                }),
                ..FrameState::default()
            },
            // Non-positive width / height
            FrameState {
                camera: Some(CameraSpec {
                    rect: CameraRect {
                        x: 0.0,
                        y: 0.0,
                        width: 0.0,
                        height: 270.0,
                    },
                    pinned_nodes: vec![],
                }),
                ..FrameState::default()
            },
            FrameState {
                camera: Some(CameraSpec {
                    rect: CameraRect {
                        x: 0.0,
                        y: 0.0,
                        width: 480.0,
                        height: -10.0,
                    },
                    pinned_nodes: vec![],
                }),
                ..FrameState::default()
            },
            // Out of page bounds beyond CAMERA_BOUNDS_EPS_PT (1e-3)
            FrameState {
                camera: Some(CameraSpec {
                    rect: CameraRect {
                        x: 500.0,
                        y: 0.0,
                        width: 460.01,
                        height: 270.0,
                    },
                    pinned_nodes: vec![],
                }),
                ..FrameState::default()
            },
            FrameState {
                camera: Some(CameraSpec {
                    rect: CameraRect {
                        x: 0.0,
                        y: 300.0,
                        width: 480.0,
                        height: 240.01,
                    },
                    pinned_nodes: vec![],
                }),
                ..FrameState::default()
            },
            // Zoom > 64.0 (width=14.0 -> 960/14 = 68.57, height=8.0 -> 540/8 = 67.5)
            FrameState {
                camera: Some(CameraSpec {
                    rect: CameraRect {
                        x: 100.0,
                        y: 100.0,
                        width: 14.0,
                        height: 8.0,
                    },
                    pinned_nodes: vec![],
                }),
                ..FrameState::default()
            },
            // Unknown pinned node ID
            FrameState {
                camera: Some(CameraSpec {
                    rect: CameraRect {
                        x: 0.0,
                        y: 0.0,
                        width: 480.0,
                        height: 270.0,
                    },
                    pinned_nodes: vec!["does-not-exist".to_owned()],
                }),
                ..FrameState::default()
            },
            // Duplicate pinned node ID
            FrameState {
                camera: Some(CameraSpec {
                    rect: CameraRect {
                        x: 0.0,
                        y: 0.0,
                        width: 480.0,
                        height: 270.0,
                    },
                    pinned_nodes: vec!["slot-parent".to_owned(), "slot-parent".to_owned()],
                }),
                ..FrameState::default()
            },
            // Nested pinned nodes (parent before child)
            FrameState {
                camera: Some(CameraSpec {
                    rect: CameraRect {
                        x: 0.0,
                        y: 0.0,
                        width: 480.0,
                        height: 270.0,
                    },
                    pinned_nodes: vec!["ancestor-plain".to_owned(), "hud-nested-child".to_owned()],
                }),
                ..FrameState::default()
            },
            // Nested pinned nodes (child before parent — order-independent)
            FrameState {
                camera: Some(CameraSpec {
                    rect: CameraRect {
                        x: 0.0,
                        y: 0.0,
                        width: 480.0,
                        height: 270.0,
                    },
                    pinned_nodes: vec!["hud-leaf-text".to_owned(), "ancestor-plain".to_owned()],
                }),
                ..FrameState::default()
            },
            // Pinned node under clipped ancestor
            FrameState {
                camera: Some(CameraSpec {
                    rect: CameraRect {
                        x: 0.0,
                        y: 0.0,
                        width: 480.0,
                        height: 270.0,
                    },
                    pinned_nodes: vec!["under-clipped".to_owned()],
                }),
                ..FrameState::default()
            },
            // Pinned node under translucent ancestor
            FrameState {
                camera: Some(CameraSpec {
                    rect: CameraRect {
                        x: 0.0,
                        y: 0.0,
                        width: 480.0,
                        height: 270.0,
                    },
                    pinned_nodes: vec!["under-translucent".to_owned()],
                }),
                ..FrameState::default()
            },
            // Pinned node under ancestor with NodeOverride opacity < 1.0
            FrameState {
                overrides: vec![TargetOverride {
                    target: FrameTarget::Node {
                        id: "ancestor-plain".to_owned(),
                    },
                    opacity: Some(0.5),
                    transform: None,
                    wipe: None,
                    stroke_reveal: None,
                    text_fill: None,
                }],
                camera: Some(CameraSpec {
                    rect: CameraRect {
                        x: 0.0,
                        y: 0.0,
                        width: 480.0,
                        height: 270.0,
                    },
                    pinned_nodes: vec!["hud-nested-child".to_owned()],
                }),
                ..FrameState::default()
            },
            // Pinned node under ancestor with non-identity Transform2D
            FrameState {
                overrides: vec![TargetOverride {
                    target: FrameTarget::Node {
                        id: "ancestor-plain".to_owned(),
                    },
                    opacity: None,
                    transform: Some(Transform2D {
                        translate_x: 10.0,
                        ..Transform2D::default()
                    }),
                    wipe: None,
                    stroke_reveal: None,
                    text_fill: None,
                }],
                camera: Some(CameraSpec {
                    rect: CameraRect {
                        x: 0.0,
                        y: 0.0,
                        width: 480.0,
                        height: 270.0,
                    },
                    pinned_nodes: vec!["hud-leaf-text".to_owned()],
                }),
                ..FrameState::default()
            },
            // Pinned child text under ancestor box with textFill override
            FrameState {
                overrides: vec![TargetOverride {
                    target: FrameTarget::Node {
                        id: "slot-parent".to_owned(),
                    },
                    opacity: None,
                    transform: None,
                    wipe: None,
                    stroke_reveal: None,
                    text_fill: Some(crate::compiler::text_fill::TextFill {
                        text: "Dynamic".to_owned(),
                        fit: crate::compiler::text_fill::TextFillFit::Fixed,
                    }),
                }],
                camera: Some(CameraSpec {
                    rect: CameraRect {
                        x: 0.0,
                        y: 0.0,
                        width: 480.0,
                        height: 270.0,
                    },
                    pinned_nodes: vec!["slot-child-text".to_owned()],
                }),
                ..FrameState::default()
            },
        ];

        for (idx, bad) in invalid_cases.into_iter().enumerate() {
            let err = validate_frame_state(doc, 0, &bad)
                .expect_err(&format!("expected InvalidFrameState for camera case {idx}"));
            assert_eq!(err.code(), ErrorCode::InvalidFrameState);
            assert_eq!(err.ast_path(), None);
        }
    }
}
