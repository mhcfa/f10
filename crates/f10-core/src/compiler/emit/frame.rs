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
#[cfg(any(feature = "raster", test))]
use crate::compiler::inspect::chart::sankey_node_stage_map;
#[cfg(any(feature = "raster", test))]
use crate::error::F10Error;
#[cfg(any(feature = "raster", test))]
use crate::geometry::Size;
#[cfg(any(feature = "raster", test))]
use crate::id::NodeId;
#[cfg(all(any(feature = "raster", test), feature = "svg"))]
use crate::images::{DecodedImagePayload, index_svg_elements};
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
pub(crate) const CAMERA_ZOOM_EPS: f64 = 1e-4;

#[cfg(any(feature = "raster", test))]
pub(crate) const CAMERA_BOUNDS_EPS_PT: f64 = 1e-3;

/// Table row section targeted by `FrameTarget::TableCell`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TableSection {
    Header,
    #[default]
    Body,
}

/// Canonical 14-variant semantic target addressing nodes, inline spans, and composite sub-targets matching `CompiledDocument::targets()` 1:1.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
pub enum FrameTarget {
    Node {
        id: String,
    },
    Span {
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
    #[serde(rename_all = "camelCase")]
    TableCell {
        id: String,
        #[serde(default)]
        section: TableSection,
        row_index: usize,
        col_index: usize,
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
    #[serde(rename_all = "camelCase")]
    DiagramAnchor {
        id: String,
        anchor: String,
    },
    #[serde(rename_all = "camelCase")]
    SvgElement {
        id: String,
        element_id: String,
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

/// Fill reveal behavior during SVG `StrokeReveal` (`TraceThenFill` default, `Fade`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SvgDrawFillMode {
    #[default]
    TraceThenFill,
    Fade,
}

/// Multi-path reveal ordering during SVG `StrokeReveal` (`Sequential` default, `Parallel`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SvgDrawOrder {
    #[default]
    Sequential,
    Parallel,
}

/// Progressive geometric arc-length reveal (`0.0..=1.0`) with fixed opinionated defaults:
/// `LateFade` arrowheads, `AlongStroke` line markers, `Sequential` strokes, `PerSubpath` bus fan-out,
/// and optional SVG-only `fill_mode` / `order` overrides.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct StrokeReveal {
    pub progress: f32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fill_mode: Option<SvgDrawFillMode>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub order: Option<SvgDrawOrder>,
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

/// Visual cue style for a post-page `EmphasisBox` overlay.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum EmphasisStyle {
    #[default]
    Box,
    Underline,
    Wash,
}

/// Blend mode applied to `EmphasisBox.fill_color` against opaque page pixels.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum EmphasisFillBlend {
    #[default]
    Auto,
    Multiply,
    Screen,
    SourceOver,
}

/// Post-page highlight box, underline, or highlighter wash overlay painted above page content (inside MediaBox clip).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EmphasisBox {
    pub region: EmphasisBoxRegion,
    #[serde(default)]
    pub style: EmphasisStyle,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stroke_color: Option<String>,
    #[serde(default = "default_emphasis_stroke_width")]
    pub stroke_width: f32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fill_color: Option<String>,
    #[serde(default)]
    pub fill_blend: EmphasisFillBlend,
    #[serde(default = "default_emphasis_padding")]
    pub padding: f32,
    #[serde(default = "default_emphasis_radius")]
    pub radius: f32,
    #[serde(default = "default_one")]
    pub progress: f32,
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

/// Single-slide 2D vector camera framing specification.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CameraSpec {
    pub rect: CameraRect,
}

/// Single cutout region inside a page-level `SpotlightSpec` wash.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SpotlightCutout {
    pub region: EmphasisBoxRegion,
    #[serde(default = "default_emphasis_padding")]
    pub padding: f32,
    #[serde(default = "default_emphasis_radius")]
    pub radius: f32,
    #[serde(default = "default_one")]
    pub weight: f32,
}

/// Page-level spotlight dimming wash painted in Pass 1 camera space below `EmphasisBox`es.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SpotlightSpec {
    pub cutouts: Vec<SpotlightCutout>,
    pub dim_opacity: f32,
    #[serde(default = "default_one")]
    pub opacity: f32,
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
    pub spotlight: Option<SpotlightSpec>,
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

/// Explicit 1:1 node pairing between `from_page` and `to_page` inside `TransitionKind::Morph`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MorphPair {
    pub from: String,
    pub to: String,
}

/// Cross-page transition mode supported by `RasterSession::render_transition`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
pub enum TransitionKind {
    Fade {},
    Slide {
        direction: SlideDirection,
    },
    Morph {
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        exclude: Vec<String>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        pairs: Vec<MorphPair>,
    },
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

#[cfg(all(feature = "raster", feature = "svg"))]
pub(crate) use validated::ValidatedSvgOverrides;
#[cfg(feature = "raster")]
pub(crate) use validated::{
    CameraViewportMetrics, ResolvedTarget, ValidatedCamera, ValidatedChartOverrides,
    ValidatedDiagramOverrides, ValidatedEmphasisBox, ValidatedEmphasisRegion, ValidatedFrameState,
    ValidatedSpotlight, ValidatedTableOverrides, ValidatedTargetOverride,
};
#[cfg(any(feature = "raster", test))]
pub(crate) use validated::{
    ValidatedMorphOverrides, validate_frame_state, validate_morph_overrides,
};

#[cfg(any(feature = "raster", test))]
mod validated {
    use super::{
        BoundConnector, BoundDocument, BoundListItem, BoundNode, BoundTableRowKind,
        CAMERA_BOUNDS_EPS_PT, CAMERA_ZOOM_EPS, CameraSpec, ChartPart, ChartRenderSpec, ChartRole,
        ChartTarget, EmphasisBox, EmphasisBoxRegion, EmphasisFillBlend, EmphasisStyle, F10Error,
        FrameState, FrameTarget, IndexMap, IndexSet, MAX_CAMERA_ZOOM, MorphPair, NodeId, Rgba,
        Size, SpotlightCutout, SpotlightSpec, StrokeReveal, TableSection, TargetOverride,
        Transform2D, WipeReveal, parse_hex_rgba, sankey_node_stage_map,
    };
    #[cfg(feature = "svg")]
    use super::{DecodedImagePayload, index_svg_elements};

    #[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
    pub(crate) struct ValidatedMorphOverrides {
        pub excluded_from: Vec<NodeId>,
        pub excluded_to: Vec<NodeId>,
        pub explicit_pairs: Vec<(NodeId, NodeId)>,
    }

    impl ValidatedMorphOverrides {
        pub(crate) fn is_excluded_from(&self, node_id: NodeId) -> bool {
            self.excluded_from.binary_search(&node_id).is_ok()
        }

        pub(crate) fn is_excluded_to(&self, node_id: NodeId) -> bool {
            self.excluded_to.binary_search(&node_id).is_ok()
        }
    }

    fn validate_morph_id(raw: &str, field_path: &str) -> Result<(), F10Error> {
        if raw.is_empty() {
            return Err(F10Error::InvalidFrameState {
                reason: format!("{field_path} must not be empty"),
            });
        }
        if raw.trim().is_empty() {
            return Err(F10Error::InvalidFrameState {
                reason: format!("{field_path} must not be whitespace-only"),
            });
        }
        if raw.chars().any(char::is_control) {
            return Err(F10Error::InvalidFrameState {
                reason: format!("{field_path} contains forbidden control character"),
            });
        }
        Ok(())
    }

    /// Validates and canonicalizes `TransitionKind::Morph` `exclude` / `pairs` overrides upfront.
    pub(crate) fn validate_morph_overrides(
        doc: &BoundDocument,
        from_idx: usize,
        to_idx: usize,
        exclude: &[String],
        pairs: &[MorphPair],
    ) -> Result<ValidatedMorphOverrides, F10Error> {
        // 1. Empty fast path: zero heap allocations on plain morph.
        if exclude.is_empty() && pairs.is_empty() {
            return Ok(ValidatedMorphOverrides::default());
        }

        // 2. Stage A (structural invariants).
        let mut exclude_seen: IndexSet<&str> = IndexSet::with_capacity(exclude.len());
        for (idx, raw) in exclude.iter().enumerate() {
            validate_morph_id(raw, &format!("transition.kind.exclude[{idx}]"))?;
            if !exclude_seen.insert(raw.as_str()) {
                return Err(F10Error::InvalidFrameState {
                    reason: format!(
                        "duplicate morph exclude id `{raw}` at transition.kind.exclude[{idx}]"
                    ),
                });
            }
        }

        let mut from_seen: IndexSet<&str> = IndexSet::with_capacity(pairs.len());
        let mut to_seen: IndexSet<&str> = IndexSet::with_capacity(pairs.len());
        for (idx, pair) in pairs.iter().enumerate() {
            validate_morph_id(&pair.from, &format!("transition.kind.pairs[{idx}].from"))?;
            validate_morph_id(&pair.to, &format!("transition.kind.pairs[{idx}].to"))?;
            if exclude_seen.contains(pair.from.as_str()) {
                return Err(F10Error::InvalidFrameState {
                    reason: format!(
                        "morph pair `from` id `{}` at transition.kind.pairs[{idx}].from cannot also appear in `exclude`",
                        pair.from
                    ),
                });
            }
            if exclude_seen.contains(pair.to.as_str()) {
                return Err(F10Error::InvalidFrameState {
                    reason: format!(
                        "morph pair `to` id `{}` at transition.kind.pairs[{idx}].to cannot also appear in `exclude`",
                        pair.to
                    ),
                });
            }
            if !from_seen.insert(pair.from.as_str()) {
                return Err(F10Error::InvalidFrameState {
                    reason: format!(
                        "duplicate morph pair `from` id `{}` at transition.kind.pairs[{idx}].from",
                        pair.from
                    ),
                });
            }
            if !to_seen.insert(pair.to.as_str()) {
                return Err(F10Error::InvalidFrameState {
                    reason: format!(
                        "duplicate morph pair `to` id `{}` at transition.kind.pairs[{idx}].to",
                        pair.to
                    ),
                });
            }
        }

        // 3. Stage B (page resolution & canonical `NodeId` sorting).
        let Some(from_page) = doc.pages.get(from_idx) else {
            return Err(F10Error::InvalidFrameState {
                reason: format!("from page index {from_idx} out of bounds"),
            });
        };
        let Some(to_page) = doc.pages.get(to_idx) else {
            return Err(F10Error::InvalidFrameState {
                reason: format!("to page index {to_idx} out of bounds"),
            });
        };

        let mut excluded_from = Vec::new();
        let mut excluded_to = Vec::new();
        for (idx, raw) in exclude.iter().enumerate() {
            let from_node = from_page.node_by_element_id.get(raw.as_str()).copied();
            let to_node = to_page.node_by_element_id.get(raw.as_str()).copied();
            if from_node.is_none() && to_node.is_none() {
                return Err(F10Error::InvalidFrameState {
                    reason: format!(
                        "unknown morph exclude id `{raw}` at transition.kind.exclude[{idx}]: not found on page {} or page {}",
                        from_idx + 1,
                        to_idx + 1
                    ),
                });
            }
            if let Some(nid) = from_node {
                excluded_from.push(nid);
            }
            if let Some(nid) = to_node {
                excluded_to.push(nid);
            }
        }

        let mut explicit_pairs = Vec::with_capacity(pairs.len());
        for (idx, pair) in pairs.iter().enumerate() {
            let Some(&from_node) = from_page.node_by_element_id.get(pair.from.as_str()) else {
                return Err(F10Error::InvalidFrameState {
                    reason: format!(
                        "unknown morph pair `from` id `{}` on page {} at transition.kind.pairs[{idx}].from",
                        pair.from,
                        from_idx + 1
                    ),
                });
            };
            let Some(&to_node) = to_page.node_by_element_id.get(pair.to.as_str()) else {
                return Err(F10Error::InvalidFrameState {
                    reason: format!(
                        "unknown morph pair `to` id `{}` on page {} at transition.kind.pairs[{idx}].to",
                        pair.to,
                        to_idx + 1
                    ),
                });
            };
            explicit_pairs.push((from_node, to_node));
        }

        excluded_from.sort_unstable();
        excluded_to.sort_unstable();
        explicit_pairs.sort_unstable();

        Ok(ValidatedMorphOverrides {
            excluded_from,
            excluded_to,
            explicit_pairs,
        })
    }

    #[derive(Debug, Clone, Default, PartialEq)]
    pub(crate) struct ValidatedTargetOverride {
        pub opacity: Option<f32>,
        pub transform: Option<Transform2D>,
        pub wipe: Option<WipeReveal>,
        pub stroke_reveal: Option<StrokeReveal>,
    }

    impl ValidatedTargetOverride {
        /// Returns `true` when every present override field is an exact resting-state no-op.
        pub(crate) fn is_resting_identity(&self) -> bool {
            self.opacity.is_none_or(|op| op == 1.0)
                && self.transform.is_none_or(|t| t.is_identity())
                && self.wipe.is_none_or(|w| w.is_identity())
                && self.stroke_reveal.is_none_or(|sr| sr.is_resting_identity())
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
        /// Keyed by `(raw_row_index, physical_cell_index)` inside `BoundTable.rows[raw_row_index].cells`.
        pub cell_overrides: IndexMap<(usize, usize), ValidatedTargetOverride>,
        pub has_active: bool,
    }

    #[derive(Debug, Clone, Default)]
    pub(crate) struct ValidatedDiagramOverrides {
        pub connector_overrides: IndexMap<usize, ValidatedTargetOverride>,
        pub bus_branch_overrides: IndexMap<(usize, usize), ValidatedTargetOverride>,
        pub has_active: bool,
    }

    #[cfg(feature = "svg")]
    #[derive(Debug, Clone, Default)]
    pub(crate) struct ValidatedSvgOverrides {
        pub element_overrides: IndexMap<String, ValidatedTargetOverride>,
        pub has_active: bool,
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    pub(crate) enum ResolvedTarget {
        Node(NodeId),
        Span {
            span_index: usize,
        },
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
        TableCell {
            node_id: NodeId,
            raw_row_index: usize,
            cell_index: usize,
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
        #[cfg(feature = "svg")]
        SvgElement {
            node_id: NodeId,
            element_id: String,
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
        pub style: EmphasisStyle,
        pub stroke_color: Option<Rgba>,
        pub stroke_width: f32,
        pub fill_color: Option<Rgba>,
        pub fill_blend: EmphasisFillBlend,
        pub padding: f32,
        pub radius: f32,
        pub progress: f32,
        pub opacity: f32,
    }

    #[derive(Debug, Clone, PartialEq)]
    pub(crate) struct ValidatedSpotlightCutout {
        pub region: ValidatedEmphasisRegion,
        pub padding: f32,
        pub radius: f32,
        pub weight: f32,
    }

    #[derive(Debug, Clone, PartialEq)]
    pub(crate) struct ValidatedSpotlight {
        pub cutouts: Vec<ValidatedSpotlightCutout>,
        pub dim_opacity: f32,
        pub opacity: f32,
    }

    impl ValidatedSpotlight {
        pub(crate) fn is_resting_identity(&self) -> bool {
            self.opacity == 0.0 || self.dim_opacity == 1.0
        }
    }

    #[derive(Debug, Clone, Copy, PartialEq)]
    pub(crate) struct CameraViewportMetrics {
        pub page_w: f64,
        pub page_h: f64,
        pub vp_w: f64,
        pub vp_h: f64,
        pub rest_scale: f64,
        pub vw_rest: f64,
        pub vh_rest: f64,
        pub rest_x0: f64,
        pub rest_y0: f64,
        pub rest_x1: f64,
        pub rest_y1: f64,
    }

    impl CameraViewportMetrics {
        pub(crate) fn from_page_and_viewport(
            page_size: Size,
            viewport_px: (f64, f64),
        ) -> Result<Self, F10Error> {
            let page_w = f64::from(page_size.width().get());
            let page_h = f64::from(page_size.height().get());
            if !page_w.is_finite() || !page_h.is_finite() || page_w <= 0.0 || page_h <= 0.0 {
                return Err(F10Error::InvalidFrameState {
                    reason: format!("invalid page dimensions ({page_w}pt x {page_h}pt) for camera"),
                });
            }

            let (vp_w, vp_h) = viewport_px;
            if !vp_w.is_finite() || !vp_h.is_finite() || vp_w <= 0.0 || vp_h <= 0.0 {
                return Err(F10Error::InvalidFrameState {
                    reason: format!("invalid camera viewport dimensions ({vp_w}px x {vp_h}px)"),
                });
            }

            let scale_x = vp_w / page_w;
            let scale_y = vp_h / page_h;
            let rest_scale = scale_x.min(scale_y);
            if !rest_scale.is_finite() || rest_scale <= 0.0 {
                return Err(F10Error::InvalidFrameState {
                    reason: format!(
                        "invalid camera scale derived from page ({page_w}pt x {page_h}pt) and viewport ({vp_w}px x {vp_h}px)"
                    ),
                });
            }
            let vw_rest = if scale_x <= scale_y {
                page_w
            } else {
                vp_w / rest_scale
            };
            let vh_rest = if scale_y <= scale_x {
                page_h
            } else {
                vp_h / rest_scale
            };
            let rest_x0 = if scale_x <= scale_y {
                0.0
            } else {
                normalize_f64_zero((page_w - vw_rest).min(0.0) * 0.5)
            };
            let rest_y0 = if scale_y <= scale_x {
                0.0
            } else {
                normalize_f64_zero((page_h - vh_rest).min(0.0) * 0.5)
            };
            let rest_x1 = if scale_x <= scale_y {
                page_w
            } else {
                page_w - rest_x0
            };
            let rest_y1 = if scale_y <= scale_x {
                page_h
            } else {
                page_h - rest_y0
            };

            Ok(Self {
                page_w,
                page_h,
                vp_w,
                vp_h,
                rest_scale,
                vw_rest,
                vh_rest,
                rest_x0,
                rest_y0,
                rest_x1,
                rest_y1,
            })
        }
    }

    #[derive(Debug, Clone, Copy, PartialEq)]
    pub(crate) struct ValidatedCamera {
        pub view_x: f64,
        pub view_y: f64,
        pub zoom: f64,
        pub eff_scale: f64,
        pub is_identity_view: bool,
    }

    impl ValidatedCamera {
        pub(crate) fn is_resting_identity(&self) -> bool {
            self.is_identity_view
        }
    }

    #[derive(Debug, Clone, Default)]
    pub(crate) struct ValidatedFrameState {
        pub node_overrides: IndexMap<NodeId, ValidatedTargetOverride>,
        pub chart_overrides: IndexMap<NodeId, ValidatedChartOverrides>,
        pub table_overrides: IndexMap<NodeId, ValidatedTableOverrides>,
        pub list_overrides: IndexMap<NodeId, IndexMap<usize, ValidatedTargetOverride>>,
        pub diagram_overrides: IndexMap<NodeId, ValidatedDiagramOverrides>,
        #[cfg(feature = "svg")]
        pub svg_overrides: IndexMap<NodeId, ValidatedSvgOverrides>,
        pub emphasis_boxes: Vec<ValidatedEmphasisBox>,
        pub spotlight: Option<ValidatedSpotlight>,
        pub camera: Option<ValidatedCamera>,
        pub has_active_overrides: bool,
    }

    impl ValidatedFrameState {
        /// Returns `true` when zero active overrides, zero emphasis boxes, no active spotlight
        /// wash, and no active camera framing exist (resting fast path).
        #[cfg(feature = "raster")]
        pub(crate) fn is_resting_fast_path(&self) -> bool {
            !self.has_active_overrides
                && self.emphasis_boxes.is_empty()
                && self
                    .spotlight
                    .as_ref()
                    .is_none_or(ValidatedSpotlight::is_resting_identity)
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

    /// Validates and lowers `FrameState` against `doc.pages[page_idx]` and target `viewport_px`
    /// before any raster mutation occurs.
    pub(crate) fn validate_frame_state(
        doc: &BoundDocument,
        page_idx: usize,
        viewport_px: (f64, f64),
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
                ResolvedTarget::Span { .. } => {
                    return Err(F10Error::InvalidFrameState {
                        reason: format!(
                            "span target `{}` at overrides[{ov_idx}] is not supported in overrides",
                            describe_target(&raw_ov.target)
                        ),
                    });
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
                    {
                        entry.sankey_node_stage = sankey_node_stage_map(&chart.spec);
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
                ResolvedTarget::TableCell {
                    node_id,
                    raw_row_index,
                    cell_index,
                } => {
                    let entry = out.table_overrides.entry(node_id).or_default();
                    let key = (raw_row_index, cell_index);
                    if entry.cell_overrides.contains_key(&key) {
                        return Err(F10Error::InvalidFrameState {
                            reason: format!(
                                "duplicate target override for table cell `{}` at overrides[{ov_idx}]",
                                describe_target(&raw_ov.target)
                            ),
                        });
                    }
                    entry.cell_overrides.insert(key, validated_ov);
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
                #[cfg(feature = "svg")]
                ResolvedTarget::SvgElement {
                    node_id,
                    element_id,
                } => {
                    let entry = out.svg_overrides.entry(node_id).or_default();
                    if entry.element_overrides.contains_key(&element_id) {
                        return Err(F10Error::InvalidFrameState {
                            reason: format!(
                                "duplicate target override for SVG element `{}` at overrides[{ov_idx}]",
                                describe_target(&raw_ov.target)
                            ),
                        });
                    }
                    entry.element_overrides.insert(element_id, validated_ov);
                    if is_active {
                        entry.has_active = true;
                    }
                }
            }
        }

        #[cfg(feature = "svg")]
        validate_nested_svg_stroke_reveals(doc, &out)?;

        for (eb_idx, eb) in state.emphasis_boxes.iter().enumerate() {
            out.emphasis_boxes
                .push(validate_emphasis_box(doc, page_idx, eb, eb_idx)?);
        }

        if let Some(spotlight) = &state.spotlight {
            out.spotlight = Some(validate_spotlight(doc, page_idx, spotlight)?);
        }

        if let Some(camera) = &state.camera {
            out.camera = Some(validate_camera(doc, page_idx, viewport_px, *camera)?);
        }

        Ok(out)
    }

    fn validate_camera(
        doc: &BoundDocument,
        page_idx: usize,
        viewport_px: (f64, f64),
        camera: CameraSpec,
    ) -> Result<ValidatedCamera, F10Error> {
        let Some(bound_page) = doc.pages.get(page_idx) else {
            return Err(F10Error::InvalidFrameState {
                reason: format!("page index {page_idx} out of bounds"),
            });
        };

        let metrics = CameraViewportMetrics::from_page_and_viewport(bound_page.size, viewport_px)?;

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

        if raw_w <= 0.0
            || raw_h <= 0.0
            || rx < metrics.rest_x0 - CAMERA_BOUNDS_EPS_PT
            || ry < metrics.rest_y0 - CAMERA_BOUNDS_EPS_PT
            || rx + raw_w > metrics.rest_x1 + CAMERA_BOUNDS_EPS_PT
            || ry + raw_h > metrics.rest_y1 + CAMERA_BOUNDS_EPS_PT
            || rx >= metrics.page_w
            || rx + raw_w <= 0.0
            || ry >= metrics.page_h
            || ry + raw_h <= 0.0
        {
            return Err(F10Error::InvalidFrameState {
                reason: format!(
                    "camera.rect ({rx}, {ry}, {raw_w}x{raw_h}) out of camera bounds ([{}, {}] x [{}, {}]) or disjoint from page ({}x{})",
                    metrics.rest_x0,
                    metrics.rest_x1,
                    metrics.rest_y0,
                    metrics.rest_y1,
                    metrics.page_w,
                    metrics.page_h
                ),
            });
        }

        let rw = raw_w.min(metrics.vw_rest);
        let rh = raw_h.min(metrics.vh_rest);
        let eff_scale_raw = (metrics.vp_w / rw).min(metrics.vp_h / rh);
        let zoom_raw = eff_scale_raw / metrics.rest_scale;
        if !zoom_raw.is_finite() || zoom_raw > MAX_CAMERA_ZOOM + CAMERA_ZOOM_EPS {
            return Err(F10Error::InvalidFrameState {
                reason: format!("camera zoom ({zoom_raw}) must be finite and <= {MAX_CAMERA_ZOOM}"),
            });
        }

        let zoom = zoom_raw.clamp(1.0, MAX_CAMERA_ZOOM);
        let eff_scale = metrics.rest_scale * zoom;
        let is_identity_view = zoom == 1.0;
        let vw = metrics.vp_w / eff_scale;
        let vh = metrics.vp_h / eff_scale;
        let cx = rx + raw_w * 0.5;
        let cy = ry + raw_h * 0.5;
        let (view_x, view_y) = if is_identity_view {
            (metrics.rest_x0, metrics.rest_y0)
        } else {
            let max_vx = (metrics.rest_x1 - vw).max(metrics.rest_x0);
            let max_vy = (metrics.rest_y1 - vh).max(metrics.rest_y0);
            let vx = normalize_f64_zero((cx - vw * 0.5).clamp(metrics.rest_x0, max_vx));
            let vy = normalize_f64_zero((cy - vh * 0.5).clamp(metrics.rest_y0, max_vy));
            (vx, vy)
        };

        Ok(ValidatedCamera {
            view_x,
            view_y,
            zoom,
            eff_scale,
            is_identity_view,
        })
    }

    #[derive(Clone, Copy)]
    struct TargetFieldCompatibility {
        allow_wipe: bool,
        allow_stroke_reveal: bool,
        allow_svg_draw_options: bool,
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
        if let Some(sr) = ov.stroke_reveal
            && (sr.fill_mode.is_some() || sr.order.is_some())
            && !compat.allow_svg_draw_options
        {
            return Err(F10Error::InvalidFrameState {
                reason: format!(
                    "overrides[{ov_idx}].strokeReveal fillMode/order options are supported only for SVG image and svgElement targets"
                ),
            });
        }
        Ok(())
    }

    #[cfg(feature = "svg")]
    fn validate_nested_svg_stroke_reveals(
        doc: &BoundDocument,
        state: &ValidatedFrameState,
    ) -> Result<(), F10Error> {
        for (&node_id, svg_ov) in &state.svg_overrides {
            let active_sr_elements: IndexSet<&str> = svg_ov
                .element_overrides
                .iter()
                .filter(|(_, ov)| ov.stroke_reveal.is_some_and(|sr| !sr.is_resting_identity()))
                .map(|(elem_id, _)| elem_id.as_str())
                .collect();
            if active_sr_elements.is_empty() {
                continue;
            }

            let node_has_active_sr = state
                .node_overrides
                .get(&node_id)
                .and_then(|ov| ov.stroke_reveal)
                .is_some_and(|sr| !sr.is_resting_identity());
            if node_has_active_sr && let Some(&first_elem) = active_sr_elements.first() {
                return Err(F10Error::InvalidFrameState {
                    reason: format!(
                        "nested active strokeReveal on SVG image node and descendant element `{first_elem}`"
                    ),
                });
            }

            if active_sr_elements.len() < 2 {
                continue;
            }

            let Some(bound_node) = doc.node(node_id) else {
                continue;
            };
            let BoundNode::Image(img) = &bound_node.kind else {
                continue;
            };
            let Some(asset) = doc.image(img.asset_id) else {
                continue;
            };
            let DecodedImagePayload::Svg { tree, .. } = &asset.payload else {
                continue;
            };
            let indexed = index_svg_elements(tree);
            let parent_by_id: IndexMap<&str, Option<&str>> = indexed
                .elements
                .iter()
                .map(|elem| (elem.id, elem.parent_id))
                .collect();

            for &elem_id in &active_sr_elements {
                let mut cur = parent_by_id.get(elem_id).copied().flatten();
                while let Some(ancestor) = cur {
                    if active_sr_elements.contains(ancestor) {
                        return Err(F10Error::InvalidFrameState {
                            reason: format!(
                                "nested active strokeReveal on SVG ancestor `{ancestor}` and descendant `{elem_id}`"
                            ),
                        });
                    }
                    cur = parent_by_id.get(ancestor).copied().flatten();
                }
            }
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
                    fill_mode: sr.fill_mode,
                    order: sr.order,
                })
            }
            None => None,
        };

        Ok(ValidatedTargetOverride {
            opacity,
            transform,
            wipe,
            stroke_reveal,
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

    fn validate_emphasis_region(
        doc: &BoundDocument,
        page_idx: usize,
        region: &EmphasisBoxRegion,
        context_path: &str,
        entry_idx: usize,
    ) -> Result<ValidatedEmphasisRegion, F10Error> {
        match region {
            EmphasisBoxRegion::Target { target } => {
                let (resolved, _) = resolve_frame_target(doc, page_idx, target, entry_idx)?;
                Ok(ValidatedEmphasisRegion::Target(resolved))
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
                            "{context_path}.region rect ({x}, {y}, {width}x{height}) must be finite with width/height > 0"
                        ),
                    });
                }
                Ok(ValidatedEmphasisRegion::Rect([
                    normalize_f32_zero(*x),
                    normalize_f32_zero(*y),
                    normalize_f32_zero(*width),
                    normalize_f32_zero(*height),
                ]))
            }
        }
    }

    fn validate_emphasis_box(
        doc: &BoundDocument,
        page_idx: usize,
        eb: &EmphasisBox,
        eb_idx: usize,
    ) -> Result<ValidatedEmphasisBox, F10Error> {
        let region = validate_emphasis_region(
            doc,
            page_idx,
            &eb.region,
            &format!("emphasisBoxes[{eb_idx}]"),
            eb_idx,
        )?;

        let stroke_color = match eb.stroke_color.as_deref() {
            Some(raw) => Some(parse_hex_rgba(raw).ok_or_else(|| {
                F10Error::InvalidFrameState {
                    reason: format!(
                        "emphasisBoxes[{eb_idx}].strokeColor `{raw}` is not a valid #RRGGBB or #RRGGBBAA hex color"
                    ),
                }
            })?),
            None => None,
        };
        let fill_color = match eb.fill_color.as_deref() {
            Some(raw) => Some(parse_hex_rgba(raw).ok_or_else(|| {
                F10Error::InvalidFrameState {
                    reason: format!(
                        "emphasisBoxes[{eb_idx}].fillColor `{raw}` is not a valid #RRGGBB or #RRGGBBAA hex color"
                    ),
                }
            })?),
            None => None,
        };

        match eb.style {
            EmphasisStyle::Box => {
                if stroke_color.is_none() {
                    return Err(F10Error::InvalidFrameState {
                        reason: format!(
                            "emphasisBoxes[{eb_idx}] with style `box` requires `strokeColor`"
                        ),
                    });
                }
                if !eb.stroke_width.is_finite() || eb.stroke_width <= 0.0 {
                    return Err(F10Error::InvalidFrameState {
                        reason: format!(
                            "emphasisBoxes[{eb_idx}].strokeWidth ({}) must be finite and > 0.0",
                            eb.stroke_width
                        ),
                    });
                }
            }
            EmphasisStyle::Underline => {
                if stroke_color.is_none() {
                    return Err(F10Error::InvalidFrameState {
                        reason: format!(
                            "emphasisBoxes[{eb_idx}] with style `underline` requires `strokeColor`"
                        ),
                    });
                }
                if !eb.stroke_width.is_finite() || eb.stroke_width <= 0.0 {
                    return Err(F10Error::InvalidFrameState {
                        reason: format!(
                            "emphasisBoxes[{eb_idx}].strokeWidth ({}) must be finite and > 0.0",
                            eb.stroke_width
                        ),
                    });
                }
                if fill_color.is_some() {
                    return Err(F10Error::InvalidFrameState {
                        reason: format!(
                            "emphasisBoxes[{eb_idx}] with style `underline` forbids `fillColor`"
                        ),
                    });
                }
            }
            EmphasisStyle::Wash => {
                if fill_color.is_none() {
                    return Err(F10Error::InvalidFrameState {
                        reason: format!(
                            "emphasisBoxes[{eb_idx}] with style `wash` requires `fillColor`"
                        ),
                    });
                }
                if stroke_color.is_some() {
                    return Err(F10Error::InvalidFrameState {
                        reason: format!(
                            "emphasisBoxes[{eb_idx}] with style `wash` forbids `strokeColor`"
                        ),
                    });
                }
                if !eb.stroke_width.is_finite() || eb.stroke_width < 0.0 {
                    return Err(F10Error::InvalidFrameState {
                        reason: format!(
                            "emphasisBoxes[{eb_idx}].strokeWidth ({}) must be finite and >= 0.0",
                            eb.stroke_width
                        ),
                    });
                }
            }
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
        if !eb.progress.is_finite() || !(0.0..=1.0).contains(&eb.progress) {
            return Err(F10Error::InvalidFrameState {
                reason: format!(
                    "emphasisBoxes[{eb_idx}].progress ({}) must be finite and within [0.0, 1.0]",
                    eb.progress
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
            style: eb.style,
            stroke_color,
            stroke_width: normalize_f32_zero(eb.stroke_width),
            fill_color,
            fill_blend: eb.fill_blend,
            padding: normalize_f32_zero(eb.padding),
            radius: normalize_f32_zero(eb.radius),
            progress: normalize_f32_zero(eb.progress),
            opacity: normalize_f32_zero(eb.opacity),
        })
    }

    fn validate_spotlight_cutout(
        doc: &BoundDocument,
        page_idx: usize,
        cutout: &SpotlightCutout,
        cutout_idx: usize,
    ) -> Result<ValidatedSpotlightCutout, F10Error> {
        let region = validate_emphasis_region(
            doc,
            page_idx,
            &cutout.region,
            &format!("spotlight.cutouts[{cutout_idx}]"),
            cutout_idx,
        )?;
        if !cutout.padding.is_finite() || cutout.padding < 0.0 {
            return Err(F10Error::InvalidFrameState {
                reason: format!(
                    "spotlight.cutouts[{cutout_idx}].padding ({}) must be finite and >= 0.0",
                    cutout.padding
                ),
            });
        }
        if !cutout.radius.is_finite() || cutout.radius < 0.0 {
            return Err(F10Error::InvalidFrameState {
                reason: format!(
                    "spotlight.cutouts[{cutout_idx}].radius ({}) must be finite and >= 0.0",
                    cutout.radius
                ),
            });
        }
        if !cutout.weight.is_finite() || !(0.0..=1.0).contains(&cutout.weight) {
            return Err(F10Error::InvalidFrameState {
                reason: format!(
                    "spotlight.cutouts[{cutout_idx}].weight ({}) must be finite and within [0.0, 1.0]",
                    cutout.weight
                ),
            });
        }

        Ok(ValidatedSpotlightCutout {
            region,
            padding: normalize_f32_zero(cutout.padding),
            radius: normalize_f32_zero(cutout.radius),
            weight: normalize_f32_zero(cutout.weight),
        })
    }

    fn validate_spotlight(
        doc: &BoundDocument,
        page_idx: usize,
        spotlight: &SpotlightSpec,
    ) -> Result<ValidatedSpotlight, F10Error> {
        if !spotlight.dim_opacity.is_finite() || !(0.0..=1.0).contains(&spotlight.dim_opacity) {
            return Err(F10Error::InvalidFrameState {
                reason: format!(
                    "spotlight.dimOpacity ({}) must be finite and within [0.0, 1.0]",
                    spotlight.dim_opacity
                ),
            });
        }
        if !spotlight.opacity.is_finite() || !(0.0..=1.0).contains(&spotlight.opacity) {
            return Err(F10Error::InvalidFrameState {
                reason: format!(
                    "spotlight.opacity ({}) must be finite and within [0.0, 1.0]",
                    spotlight.opacity
                ),
            });
        }
        if spotlight.cutouts.is_empty() {
            return Err(F10Error::InvalidFrameState {
                reason: "spotlight.cutouts must be non-empty".to_owned(),
            });
        }

        let mut cutouts = Vec::with_capacity(spotlight.cutouts.len());
        for (idx, cutout) in spotlight.cutouts.iter().enumerate() {
            cutouts.push(validate_spotlight_cutout(doc, page_idx, cutout, idx)?);
        }

        Ok(ValidatedSpotlight {
            cutouts,
            dim_opacity: normalize_f32_zero(spotlight.dim_opacity),
            opacity: normalize_f32_zero(spotlight.opacity),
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

        if let FrameTarget::Span { id } = target {
            let Some(&span_index) = bound_page.span_by_id.get(id.as_str()) else {
                return Err(F10Error::InvalidFrameState {
                    reason: format!(
                        "unknown span id `{id}` on page {} (entry {ctx_idx})",
                        page_idx + 1
                    ),
                });
            };
            return Ok((
                ResolvedTarget::Span { span_index },
                TargetFieldCompatibility {
                    allow_wipe: false,
                    allow_stroke_reveal: false,
                    allow_svg_draw_options: false,
                },
            ));
        }

        let Some(elem_id) = target_element_id(target) else {
            return Err(F10Error::InvalidFrameState {
                reason: format!(
                    "missing element id for target `{}`",
                    describe_target(target)
                ),
            });
        };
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
            FrameTarget::Span { .. } => Err(F10Error::InvalidFrameState {
                reason: format!(
                    "unexpected span target `{}` in element resolution",
                    describe_target(target)
                ),
            }),
            FrameTarget::Node { .. } => {
                let (allow_stroke_reveal, allow_svg_draw_options) = match &bound_node.kind {
                    BoundNode::Rule(_) => (true, false),
                    BoundNode::Image(img) => {
                        #[cfg(feature = "svg")]
                        {
                            let is_svg = doc.image(img.asset_id).is_some_and(|asset| {
                                matches!(asset.payload, DecodedImagePayload::Svg { .. })
                            });
                            (is_svg, is_svg)
                        }
                        #[cfg(not(feature = "svg"))]
                        {
                            let _ = img;
                            (false, false)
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
                    | BoundNode::Chart(_) => (false, false),
                };
                let compat = TargetFieldCompatibility {
                    allow_wipe: false,
                    allow_stroke_reveal,
                    allow_svg_draw_options,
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
                        allow_svg_draw_options: false,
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
                        allow_svg_draw_options: false,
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
                        allow_svg_draw_options: false,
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
                        allow_svg_draw_options: false,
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
                        allow_svg_draw_options: false,
                    },
                ))
            }
            FrameTarget::TableCell {
                section,
                row_index,
                col_index,
                ..
            } => {
                let BoundNode::Table(table) = &bound_node.kind else {
                    return Err(F10Error::InvalidFrameState {
                        reason: format!(
                            "tableCell target `{elem_id}` references a `{}` node, expected `table`",
                            bound_node.kind.kind_str()
                        ),
                    });
                };
                let raw_row_index = match section {
                    TableSection::Header => table
                        .rows
                        .iter()
                        .enumerate()
                        .filter(|(_, row)| row.kind == BoundTableRowKind::Header)
                        .nth(*row_index)
                        .map(|(raw_idx, _)| raw_idx)
                        .ok_or_else(|| F10Error::InvalidFrameState {
                            reason: format!(
                                "tableCell header rowIndex {row_index} out of bounds for table `{elem_id}`"
                            ),
                        })?,
                    TableSection::Body => table
                        .rows
                        .iter()
                        .enumerate()
                        .filter(|(_, row)| row.kind != BoundTableRowKind::Header)
                        .nth(*row_index)
                        .map(|(raw_idx, _)| raw_idx)
                        .ok_or_else(|| F10Error::InvalidFrameState {
                            reason: format!(
                                "tableCell body rowIndex {row_index} out of bounds for table `{elem_id}`"
                            ),
                        })?,
                };
                if *col_index >= table.columns.len() {
                    return Err(F10Error::InvalidFrameState {
                        reason: format!(
                            "tableCell colIndex {col_index} out of bounds for table `{elem_id}` ({} columns)",
                            table.columns.len()
                        ),
                    });
                }
                let Some(row) = table.rows.get(raw_row_index) else {
                    return Err(F10Error::InvalidFrameState {
                        reason: format!("missing raw row {raw_row_index} for table `{elem_id}`"),
                    });
                };
                let Some(cell_index) = row.cells.iter().position(|cell| {
                    let span = usize::try_from(cell.col_span.get()).unwrap_or(1).max(1);
                    cell.col_start <= *col_index && *col_index < cell.col_start.saturating_add(span)
                }) else {
                    return Err(F10Error::InvalidFrameState {
                        reason: format!(
                            "tableCell ({section:?}, rowIndex={row_index}, colIndex={col_index}) has no owning cell in table `{elem_id}`"
                        ),
                    });
                };
                Ok((
                    ResolvedTarget::TableCell {
                        node_id,
                        raw_row_index,
                        cell_index,
                    },
                    TargetFieldCompatibility {
                        allow_wipe: false,
                        allow_stroke_reveal: false,
                        allow_svg_draw_options: false,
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
                        allow_svg_draw_options: false,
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
                        allow_svg_draw_options: false,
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
                                allow_svg_draw_options: false,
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
                    allow_svg_draw_options: false,
                };
                // Lowers directly to the resolved label root `NodeId` so duplicate detection with
                // `FrameTarget::Node` on the same `NodeId` is automatic and z-order is preserved.
                Ok((ResolvedTarget::Node(label_node_id), compat))
            }
            FrameTarget::DiagramAnchor { anchor, .. } => {
                let BoundNode::Diagram(diagram) = &bound_node.kind else {
                    return Err(F10Error::InvalidFrameState {
                        reason: format!(
                            "diagramAnchor target `{elem_id}` references a `{}` node, expected `diagram`",
                            bound_node.kind.kind_str()
                        ),
                    });
                };
                let Some(&box_node_id) = diagram.anchors.get(anchor.as_str()) else {
                    return Err(F10Error::InvalidFrameState {
                        reason: format!("unknown anchor `{anchor}` on diagram `{elem_id}`"),
                    });
                };
                if doc.node(box_node_id).is_none() {
                    return Err(F10Error::InvalidFrameState {
                        reason: format!(
                            "missing anchor node {box_node_id} for anchor `{anchor}` on diagram `{elem_id}`"
                        ),
                    });
                }
                let compat = TargetFieldCompatibility {
                    allow_wipe: false,
                    allow_stroke_reveal: false,
                    allow_svg_draw_options: false,
                };
                // Lowers directly to the anchored box `NodeId` so duplicate detection with
                // `FrameTarget::Node` on dual-tagged (`id` + `anchor`) boxes is automatic.
                Ok((ResolvedTarget::Node(box_node_id), compat))
            }
            FrameTarget::SvgElement { element_id, .. } => {
                let BoundNode::Image(img) = &bound_node.kind else {
                    return Err(F10Error::InvalidFrameState {
                        reason: format!(
                            "svgElement target `{elem_id}` references a `{}` node, expected `image`",
                            bound_node.kind.kind_str()
                        ),
                    });
                };
                #[cfg(not(feature = "svg"))]
                {
                    let _ = (img, element_id);
                    Err(F10Error::InvalidFrameState {
                        reason: format!(
                            "svgElement target `{elem_id}` is unsupported because the `svg` feature is disabled"
                        ),
                    })
                }
                #[cfg(feature = "svg")]
                {
                    if element_id.is_empty() {
                        return Err(F10Error::InvalidFrameState {
                            reason: format!(
                                "svgElement target `{elem_id}` requires non-empty `elementId`"
                            ),
                        });
                    }
                    let Some(asset) = doc.image(img.asset_id) else {
                        return Err(F10Error::InvalidFrameState {
                            reason: format!("missing bound image asset for `{elem_id}`"),
                        });
                    };
                    let DecodedImagePayload::Svg { tree, .. } = &asset.payload else {
                        return Err(F10Error::InvalidFrameState {
                            reason: format!(
                                "svgElement target `{elem_id}` references a non-SVG `{:?}` image",
                                asset.format
                            ),
                        });
                    };
                    let indexed = index_svg_elements(tree);
                    if indexed.duplicate_ids.iter().any(|&dup| dup == element_id) {
                        return Err(F10Error::InvalidFrameState {
                            reason: format!(
                                "duplicate SVG element id `{element_id}` in SVG image `{elem_id}`"
                            ),
                        });
                    }
                    if !indexed.elements.iter().any(|el| el.id == element_id) {
                        return Err(F10Error::InvalidFrameState {
                            reason: format!(
                                "unknown SVG element id `{element_id}` in SVG image `{elem_id}`"
                            ),
                        });
                    }
                    Ok((
                        ResolvedTarget::SvgElement {
                            node_id,
                            element_id: element_id.clone(),
                        },
                        TargetFieldCompatibility {
                            allow_wipe: false,
                            allow_stroke_reveal: true,
                            allow_svg_draw_options: true,
                        },
                    ))
                }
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
            (ChartRenderSpec::XyLines(s), ChartTarget::Mark { mark_index }) => {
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
            (ChartRenderSpec::XyLines(s), ChartTarget::Series { series_index }) => {
                *series_index < s.series.len()
            }

            // Football field
            (ChartRenderSpec::FootballField(s), ChartTarget::Range { range_index }) => {
                *range_index < s.range_count()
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
                ChartRenderSpec::MultiScenarioLines(_)
                | ChartRenderSpec::StackedArea(_)
                | ChartRenderSpec::XyLines(_),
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

    fn target_element_id(target: &FrameTarget) -> Option<&str> {
        match target {
            FrameTarget::Span { .. } => None,
            FrameTarget::Node { id }
            | FrameTarget::ChartRole { id, .. }
            | FrameTarget::Chart { id, .. }
            | FrameTarget::TableHeaderRow { id, .. }
            | FrameTarget::TableBodyRow { id, .. }
            | FrameTarget::TableColumn { id, .. }
            | FrameTarget::TableCell { id, .. }
            | FrameTarget::ListItem { id, .. }
            | FrameTarget::DiagramConnector { id, .. }
            | FrameTarget::DiagramBusBranch { id, .. }
            | FrameTarget::DiagramConnectorLabel { id, .. }
            | FrameTarget::DiagramAnchor { id, .. }
            | FrameTarget::SvgElement { id, .. } => Some(id.as_str()),
        }
    }

    fn describe_target(target: &FrameTarget) -> String {
        match target {
            FrameTarget::Node { id } => format!("node({id})"),
            FrameTarget::Span { id } => format!("span({id})"),
            FrameTarget::ChartRole { id, role } => format!("chartRole({id}, {role:?})"),
            FrameTarget::Chart { id, target, part } => format!("chart({id}, {target:?}, {part:?})"),
            FrameTarget::TableHeaderRow { id, index } => format!("tableHeaderRow({id}, {index})"),
            FrameTarget::TableBodyRow { id, index } => format!("tableBodyRow({id}, {index})"),
            FrameTarget::TableColumn { id, index } => format!("tableColumn({id}, {index})"),
            FrameTarget::TableCell {
                id,
                section,
                row_index,
                col_index,
            } => format!("tableCell({id}, {section:?}, {row_index}, {col_index})"),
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
            FrameTarget::DiagramAnchor { id, anchor } => format!("diagramAnchor({id}, {anchor})"),
            FrameTarget::SvgElement { id, element_id } => {
                format!("svgElement({id}, {element_id})")
            }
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
        CameraRect, CameraSpec, EmphasisBox, EmphasisBoxRegion, EmphasisFillBlend, EmphasisStyle,
        FrameState, FrameTarget, MorphPair, SlideDirection, SpotlightCutout, SpotlightSpec,
        StrokeReveal, SvgDrawFillMode, SvgDrawOrder, TableSection, TargetOverride, Transform2D,
        TransformAnchor, TransitionKind, TransitionSpec, ValidatedMorphOverrides, WipeBounds,
        WipeReveal, validate_frame_state, validate_morph_overrides,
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
                FrameTarget::Span {
                    id: "kpi-rev".to_owned(),
                },
                json!({ "type": "span", "id": "kpi-rev" }),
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
                FrameTarget::TableCell {
                    id: "tbl".to_owned(),
                    section: TableSection::Body,
                    row_index: 1,
                    col_index: 2,
                },
                json!({
                    "type": "tableCell",
                    "id": "tbl",
                    "section": "body",
                    "rowIndex": 1,
                    "colIndex": 2
                }),
            ),
            (
                FrameTarget::TableCell {
                    id: "tbl".to_owned(),
                    section: TableSection::Header,
                    row_index: 0,
                    col_index: 1,
                },
                json!({
                    "type": "tableCell",
                    "id": "tbl",
                    "section": "header",
                    "rowIndex": 0,
                    "colIndex": 1
                }),
            ),
            (
                FrameTarget::DiagramAnchor {
                    id: "arch".to_owned(),
                    anchor: "stage-1".to_owned(),
                },
                json!({
                    "type": "diagramAnchor",
                    "id": "arch",
                    "anchor": "stage-1"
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
            (
                FrameTarget::SvgElement {
                    id: "cover-svg".to_owned(),
                    element_id: "beacon-a".to_owned(),
                },
                json!({
                    "type": "svgElement",
                    "id": "cover-svg",
                    "elementId": "beacon-a"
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
                stroke_reveal: Some(StrokeReveal {
                    progress: 0.75,
                    fill_mode: Some(SvgDrawFillMode::Fade),
                    order: Some(SvgDrawOrder::Parallel),
                }),
            }],
            emphasis_boxes: vec![EmphasisBox {
                region: EmphasisBoxRegion::Rect {
                    x: 10.0,
                    y: 20.0,
                    width: 100.0,
                    height: 50.0,
                },
                style: EmphasisStyle::Box,
                stroke_color: Some("#2563EB".to_owned()),
                stroke_width: 2.0,
                fill_color: Some("#2563EB22".to_owned()),
                fill_blend: EmphasisFillBlend::Auto,
                padding: 4.0,
                radius: 6.0,
                progress: 0.75,
                opacity: 0.9,
            }],
            spotlight: Some(SpotlightSpec {
                cutouts: vec![SpotlightCutout {
                    region: EmphasisBoxRegion::Target {
                        target: FrameTarget::Node {
                            id: "card-1".to_owned(),
                        },
                    },
                    padding: 6.0,
                    radius: 8.0,
                    weight: 0.75,
                }],
                dim_opacity: 0.25,
                opacity: 0.9,
            }),
            camera: Some(CameraSpec {
                rect: CameraRect {
                    x: 40.0,
                    y: 20.0,
                    width: 320.0,
                    height: 180.0,
                },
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

        let morph_tr = TransitionSpec {
            kind: TransitionKind::Morph {
                exclude: Vec::new(),
                pairs: Vec::new(),
            },
            progress: 0.5,
            from_state: Some(FrameState::default()),
            to_state: None,
        };
        let morph_json = serde_json::to_string(&morph_tr).unwrap();
        assert!(morph_json.contains(r#""kind":{"type":"morph"}"#));
        let morph_rt: TransitionSpec = serde_json::from_str(&morph_json).unwrap();
        assert_eq!(morph_rt, morph_tr);

        // Empty exclude/pairs JSON arrays deserialize cleanly to empty vecs and re-serialize compactly.
        let morph_empty_arrays: TransitionKind =
            serde_json::from_str(r#"{"type":"morph","exclude":[],"pairs":[]}"#).unwrap();
        assert_eq!(
            morph_empty_arrays,
            TransitionKind::Morph {
                exclude: Vec::new(),
                pairs: Vec::new(),
            }
        );
        assert_eq!(
            serde_json::to_string(&morph_empty_arrays).unwrap(),
            r#"{"type":"morph"}"#
        );

        // Non-empty exclude and pairs round-trip cleanly in camelCase.
        let morph_with_overrides = TransitionKind::Morph {
            exclude: vec!["hdr".to_owned()],
            pairs: vec![
                MorphPair {
                    from: "card-a".to_owned(),
                    to: "card-b".to_owned(),
                },
                MorphPair {
                    from: "rev-2024".to_owned(),
                    to: "rev-2030".to_owned(),
                },
            ],
        };
        let overrides_json = serde_json::to_string(&morph_with_overrides).unwrap();
        assert_eq!(
            overrides_json,
            r#"{"type":"morph","exclude":["hdr"],"pairs":[{"from":"card-a","to":"card-b"},{"from":"rev-2024","to":"rev-2030"}]}"#
        );
        assert_eq!(
            serde_json::from_str::<TransitionKind>(&overrides_json).unwrap(),
            morph_with_overrides
        );
        assert!(
            serde_json::from_value::<MorphPair>(json!({ "from": "a", "to": "b", "extra": 1 }))
                .is_err()
        );
        assert!(
            serde_json::from_value::<TransitionKind>(json!({
                "type": "morph",
                "pairs": [{ "from": "a", "to": "b", "extra": true }]
            }))
            .is_err()
        );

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
        assert!(
            serde_json::from_value::<TransitionKind>(json!({ "type": "morph", "extra": 1 }))
                .is_err()
        );
        assert!(serde_json::from_value::<FrameState>(json!({ "extra": 1 })).is_err());
        assert!(serde_json::from_value::<Transform2D>(json!({ "extra": 1 })).is_err());
        assert!(
            serde_json::from_value::<TargetOverride>(json!({
                "target": { "type": "node", "id": "headline" },
                "textFill": { "text": "removed" }
            }))
            .is_err()
        );
        assert!(
            serde_json::from_value::<CameraSpec>(json!({
                "rect": { "x": 0.0, "y": 0.0, "width": 100.0, "height": 100.0 },
                "pinnedNodes": ["headline"]
            }))
            .is_err()
        );
        // Spotlight defaults and deny_unknown_fields
        let default_spot: SpotlightSpec = serde_json::from_value(json!({
            "cutouts": [{ "region": { "type": "rect", "x": 1.0, "y": 2.0, "width": 10.0, "height": 20.0 } }],
            "dimOpacity": 0.25
        }))
        .unwrap();
        assert_eq!(default_spot.opacity, 1.0);
        assert_eq!(default_spot.cutouts[0].padding, 4.0);
        assert_eq!(default_spot.cutouts[0].radius, 4.0);
        assert_eq!(default_spot.cutouts[0].weight, 1.0);
        assert!(
            serde_json::from_value::<SpotlightSpec>(json!({
                "cutouts": [{ "region": { "type": "rect", "x": 1.0, "y": 2.0, "width": 10.0, "height": 20.0 }, "extra": 1 }],
                "dimOpacity": 0.25
            }))
            .is_err()
        );
        assert!(
            serde_json::from_value::<SpotlightSpec>(json!({
                "cutouts": [{ "region": { "type": "rect", "x": 1.0, "y": 2.0, "width": 10.0, "height": 20.0 } }],
                "dimOpacity": 0.25,
                "extra": true
            }))
            .is_err()
        );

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
                    stroke_reveal: Some(StrokeReveal {
                        progress: -0.0,
                        fill_mode: None,
                        order: None,
                    }),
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
            spotlight: None,
            camera: None,
        };
        let vp = (
            f64::from(doc.pages[0].size.width().get()),
            f64::from(doc.pages[0].size.height().get()),
        );
        let validated = validate_frame_state(doc, 0, vp, &valid).unwrap();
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
                    stroke_reveal: Some(StrokeReveal {
                        progress: 0.5,
                        fill_mode: None,
                        order: None,
                    }),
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
                    style: EmphasisStyle::Box,
                    stroke_color: Some("#2563EB".to_owned()),
                    stroke_width: 2.0,
                    fill_color: None,
                    fill_blend: EmphasisFillBlend::Auto,
                    padding: 4.0,
                    radius: 4.0,
                    progress: 1.0,
                    opacity: 1.0,
                }],
                ..FrameState::default()
            },
        ];

        for (idx, bad) in invalid_states.into_iter().enumerate() {
            let err = validate_frame_state(doc, 0, vp, &bad)
                .expect_err(&format!("expected InvalidFrameState for case {idx}"));
            assert_eq!(err.code(), ErrorCode::InvalidFrameState);
            assert_eq!(err.ast_path(), None);
        }
    }

    #[test]
    fn camera_and_spotlight_spec_validation() {
        // 1. Serde round-trip and deny_unknown_fields on CameraSpec / CameraRect.
        let cam: CameraSpec = serde_json::from_value(json!({
            "rect": { "x": 10.0, "y": 20.0, "width": 320.0, "height": 180.0 }
        }))
        .unwrap();
        let cam_val = serde_json::to_value(cam).unwrap();
        assert_eq!(
            cam_val,
            json!({ "rect": { "x": 10.0, "y": 20.0, "width": 320.0, "height": 180.0 } })
        );
        for bad_cam in [
            json!({ "rect": { "x": 0.0, "y": 0.0, "width": 100.0, "height": 100.0, "extra": 1 } }),
            json!({ "rect": { "x": 0.0, "y": 0.0, "width": 100.0, "height": 100.0 }, "pinnedNodes": [] }),
            json!({ "rect": { "x": 0.0, "y": 0.0, "width": 100.0, "height": 100.0 }, "extra": true }),
            json!({ "rect": { "x": 0.0, "y": 0.0, "width": 100.0 } }),
        ] {
            assert!(
                serde_json::from_value::<CameraSpec>(bad_cam.clone()).is_err(),
                "expected serde error for {bad_cam}"
            );
        }

        // 2. Build a 960x540pt page.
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
                    "type": "box",
                    "id": "card",
                    "width": 400.0,
                    "height": 200.0,
                    "child": {
                        "type": "text",
                        "id": "label",
                        "textStyle": "body",
                        "runs": [{ "type": "text", "text": "Card" }]
                    }
                }
            }]
        });
        let compiled = compile(&spec.to_string(), &fonts, &ImageAssets::new()).unwrap();
        let doc = compiled.doc();

        let vp = (960.0, 540.0);
        // 3. Valid resting full-page identity camera (with -0.0 normalization).
        let full_identity = FrameState {
            camera: Some(CameraSpec {
                rect: CameraRect {
                    x: -0.0,
                    y: -0.0,
                    width: 960.0,
                    height: 540.0,
                },
            }),
            ..FrameState::default()
        };
        let v_id = validate_frame_state(doc, 0, vp, &full_identity).unwrap();
        let cam_id = v_id.camera.as_ref().expect("validated camera");
        assert!(cam_id.is_identity_view);
        assert!(cam_id.is_resting_identity());
        assert_eq!(cam_id.zoom, 1.0);
        assert_eq!(cam_id.eff_scale, 1.0);
        assert_eq!(cam_id.view_x.to_bits(), 0.0_f64.to_bits());
        assert_eq!(cam_id.view_y.to_bits(), 0.0_f64.to_bits());

        // 4. Right/bottom-edge maxZoom = 64 frame within 1e-3 pt f32 ULP slop succeeds cleanly.
        let max_zoom_edge = FrameState {
            camera: Some(CameraSpec {
                rect: CameraRect {
                    x: 945.0005,
                    y: 531.563,
                    width: 15.0,
                    height: 8.4375,
                },
            }),
            ..FrameState::default()
        };
        let v_edge = validate_frame_state(doc, 0, vp, &max_zoom_edge).unwrap();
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
            }),
            ..FrameState::default()
        };
        let v_na = validate_frame_state(doc, 0, vp, &non_aspect).unwrap();
        let cam_na = v_na.camera.as_ref().expect("validated non-aspect camera");
        assert_eq!(cam_na.zoom, 2.0);
        assert_eq!(cam_na.view_x, 0.0);
        assert_eq!(cam_na.view_y, 50.0);

        // 6. Valid SpotlightSpec (resting fast path checks & -0.0 normalization).
        let resting_spot_zero_op = FrameState {
            spotlight: Some(SpotlightSpec {
                cutouts: vec![SpotlightCutout {
                    region: EmphasisBoxRegion::Target {
                        target: FrameTarget::Node {
                            id: "card".to_owned(),
                        },
                    },
                    padding: -0.0,
                    radius: -0.0,
                    weight: -0.0,
                }],
                dim_opacity: 0.25,
                opacity: -0.0,
            }),
            ..FrameState::default()
        };
        let v_spot0 = validate_frame_state(doc, 0, vp, &resting_spot_zero_op).unwrap();
        let sp0 = v_spot0.spotlight.as_ref().expect("spotlight");
        assert!(sp0.is_resting_identity());
        assert_eq!(sp0.opacity.to_bits(), 0.0_f32.to_bits());
        assert_eq!(sp0.cutouts[0].padding.to_bits(), 0.0_f32.to_bits());
        assert_eq!(sp0.cutouts[0].radius.to_bits(), 0.0_f32.to_bits());
        assert_eq!(sp0.cutouts[0].weight.to_bits(), 0.0_f32.to_bits());

        let resting_spot_dim1 = FrameState {
            spotlight: Some(SpotlightSpec {
                cutouts: vec![SpotlightCutout {
                    region: EmphasisBoxRegion::Rect {
                        x: -0.0,
                        y: 10.0,
                        width: 100.0,
                        height: 50.0,
                    },
                    padding: 4.0,
                    radius: 4.0,
                    weight: 1.0,
                }],
                dim_opacity: 1.0,
                opacity: 1.0,
            }),
            ..FrameState::default()
        };
        let v_spot1 = validate_frame_state(doc, 0, vp, &resting_spot_dim1).unwrap();
        assert!(v_spot1.spotlight.as_ref().unwrap().is_resting_identity());

        // 7. Invalid camera bounds, zoom > 64, and invalid spotlight states.
        let valid_cutout = SpotlightCutout {
            region: EmphasisBoxRegion::Target {
                target: FrameTarget::Node {
                    id: "card".to_owned(),
                },
            },
            padding: 4.0,
            radius: 4.0,
            weight: 1.0,
        };
        let invalid_cases = vec![
            // Camera invalid cases
            FrameState {
                camera: Some(CameraSpec {
                    rect: CameraRect {
                        x: f32::NAN,
                        y: 0.0,
                        width: 480.0,
                        height: 270.0,
                    },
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
                }),
                ..FrameState::default()
            },
            FrameState {
                camera: Some(CameraSpec {
                    rect: CameraRect {
                        x: -0.01,
                        y: 0.0,
                        width: 480.0,
                        height: 270.0,
                    },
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
                }),
                ..FrameState::default()
            },
            FrameState {
                camera: Some(CameraSpec {
                    rect: CameraRect {
                        x: 960.0,
                        y: 0.0,
                        width: 0.0005,
                        height: 270.0,
                    },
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
                }),
                ..FrameState::default()
            },
            FrameState {
                camera: Some(CameraSpec {
                    rect: CameraRect {
                        x: 0.0,
                        y: 0.0,
                        width: 0.0,
                        height: 270.0,
                    },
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
                }),
                ..FrameState::default()
            },
            FrameState {
                camera: Some(CameraSpec {
                    rect: CameraRect {
                        x: 500.0,
                        y: 0.0,
                        width: 460.01,
                        height: 270.0,
                    },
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
                }),
                ..FrameState::default()
            },
            FrameState {
                camera: Some(CameraSpec {
                    rect: CameraRect {
                        x: 100.0,
                        y: 100.0,
                        width: 14.0,
                        height: 8.0,
                    },
                }),
                ..FrameState::default()
            },
            // Spotlight invalid cases: empty cutouts, bad dimOpacity/opacity/weight/padding/radius/region
            FrameState {
                spotlight: Some(SpotlightSpec {
                    cutouts: vec![],
                    dim_opacity: 0.25,
                    opacity: 1.0,
                }),
                ..FrameState::default()
            },
            FrameState {
                spotlight: Some(SpotlightSpec {
                    cutouts: vec![valid_cutout.clone()],
                    dim_opacity: -0.01,
                    opacity: 1.0,
                }),
                ..FrameState::default()
            },
            FrameState {
                spotlight: Some(SpotlightSpec {
                    cutouts: vec![valid_cutout.clone()],
                    dim_opacity: 1.01,
                    opacity: 1.0,
                }),
                ..FrameState::default()
            },
            FrameState {
                spotlight: Some(SpotlightSpec {
                    cutouts: vec![valid_cutout.clone()],
                    dim_opacity: f32::NAN,
                    opacity: 1.0,
                }),
                ..FrameState::default()
            },
            FrameState {
                spotlight: Some(SpotlightSpec {
                    cutouts: vec![valid_cutout.clone()],
                    dim_opacity: 0.25,
                    opacity: -0.1,
                }),
                ..FrameState::default()
            },
            FrameState {
                spotlight: Some(SpotlightSpec {
                    cutouts: vec![valid_cutout.clone()],
                    dim_opacity: 0.25,
                    opacity: 1.2,
                }),
                ..FrameState::default()
            },
            FrameState {
                spotlight: Some(SpotlightSpec {
                    cutouts: vec![SpotlightCutout {
                        padding: -1.0,
                        ..valid_cutout.clone()
                    }],
                    dim_opacity: 0.25,
                    opacity: 1.0,
                }),
                ..FrameState::default()
            },
            FrameState {
                spotlight: Some(SpotlightSpec {
                    cutouts: vec![SpotlightCutout {
                        radius: f32::INFINITY,
                        ..valid_cutout.clone()
                    }],
                    dim_opacity: 0.25,
                    opacity: 1.0,
                }),
                ..FrameState::default()
            },
            FrameState {
                spotlight: Some(SpotlightSpec {
                    cutouts: vec![SpotlightCutout {
                        weight: 1.05,
                        ..valid_cutout.clone()
                    }],
                    dim_opacity: 0.25,
                    opacity: 1.0,
                }),
                ..FrameState::default()
            },
            FrameState {
                spotlight: Some(SpotlightSpec {
                    cutouts: vec![SpotlightCutout {
                        weight: -0.05,
                        ..valid_cutout
                    }],
                    dim_opacity: 0.25,
                    opacity: 1.0,
                }),
                ..FrameState::default()
            },
            FrameState {
                spotlight: Some(SpotlightSpec {
                    cutouts: vec![SpotlightCutout {
                        region: EmphasisBoxRegion::Target {
                            target: FrameTarget::Node {
                                id: "missing-node".to_owned(),
                            },
                        },
                        padding: 4.0,
                        radius: 4.0,
                        weight: 1.0,
                    }],
                    dim_opacity: 0.25,
                    opacity: 1.0,
                }),
                ..FrameState::default()
            },
            FrameState {
                spotlight: Some(SpotlightSpec {
                    cutouts: vec![SpotlightCutout {
                        region: EmphasisBoxRegion::Rect {
                            x: 0.0,
                            y: 0.0,
                            width: 0.0,
                            height: 20.0,
                        },
                        padding: 4.0,
                        radius: 4.0,
                        weight: 1.0,
                    }],
                    dim_opacity: 0.25,
                    opacity: 1.0,
                }),
                ..FrameState::default()
            },
        ];

        for (idx, bad) in invalid_cases.into_iter().enumerate() {
            let err = validate_frame_state(doc, 0, vp, &bad)
                .expect_err(&format!("expected InvalidFrameState for case {idx}"));
            assert_eq!(err.code(), ErrorCode::InvalidFrameState);
            assert_eq!(err.ast_path(), None);
        }
    }

    #[test]
    fn canvas_aspect_camera_validation_centering_clamping_and_max_zoom_ulp() {
        let fonts = bundled_fonts();
        let spec = json!({
            "defaultPageSize": { "width": 612.0, "height": 792.0 },
            "themes": {
                "light": {
                    "colors": { "ink": "#111827" },
                    "fonts": { "sans": ["Instrument Sans"] },
                    "textStyles": {
                        "body": { "fontRole": "sans", "size": 12.0, "weight": 400, "leading": 16.0, "color": "ink" }
                    },
                    "tableStyles": {}
                }
            },
            "defaultTheme": "light",
            "pages": [{ "type": "page", "id": "p1" }]
        });
        let compiled = compile(&spec.to_string(), &fonts, &ImageAssets::new()).unwrap();
        let doc = compiled.doc();

        // 1. Resting identity on mismatched 16:9 canvas (612x792 on 1920x1080).
        let vp_16_9 = (1920.0, 1080.0);
        let rest_state = FrameState {
            camera: Some(CameraSpec {
                rect: CameraRect {
                    x: 0.0,
                    y: 0.0,
                    width: 612.0,
                    height: 792.0,
                },
            }),
            ..FrameState::default()
        };
        let v_rest = validate_frame_state(doc, 0, vp_16_9, &rest_state).unwrap();
        let c_rest = v_rest.camera.as_ref().expect("rest camera");
        assert!(c_rest.is_identity_view);
        assert!(c_rest.is_resting_identity());
        assert_eq!(c_rest.zoom, 1.0);
        assert!((c_rest.eff_scale - 1080.0 / 792.0).abs() < 1e-12);

        // 2. Full-width padded exhibit (~596x300pt) zooms > 2.3x full-bleed on 1920x1080.
        let exhibit_state = FrameState {
            camera: Some(CameraSpec {
                rect: CameraRect {
                    x: 8.0,
                    y: 200.0,
                    width: 596.0,
                    height: 300.0,
                },
            }),
            ..FrameState::default()
        };
        let v_ex = validate_frame_state(doc, 0, vp_16_9, &exhibit_state).unwrap();
        let c_ex = v_ex.camera.as_ref().expect("exhibit camera");
        assert!(!c_ex.is_identity_view);
        let expected_eff = 1920.0 / 596.0;
        let expected_zoom = expected_eff / (1080.0 / 792.0);
        assert!((c_ex.eff_scale - expected_eff).abs() < 1e-9);
        assert!((c_ex.zoom - expected_zoom).abs() < 1e-9);
        assert!(c_ex.zoom > 2.3);
        assert!((c_ex.view_x - 8.0).abs() < 1e-9);

        // 3. Mid-zoom (1.5x) on 1920x1080 centers X with negative view_x (`vw > 612`).
        let mid_state = FrameState {
            camera: Some(CameraSpec {
                rect: CameraRect {
                    x: 0.0,
                    y: 132.0,
                    width: 612.0,
                    height: 528.0,
                },
            }),
            ..FrameState::default()
        };
        let v_mid = validate_frame_state(doc, 0, vp_16_9, &mid_state).unwrap();
        let c_mid = v_mid.camera.as_ref().expect("mid camera");
        assert!((c_mid.zoom - 1.5).abs() < 1e-9);
        assert!(c_mid.view_x < 0.0);
        let vw_mid = 1920.0 / c_mid.eff_scale;
        assert!((c_mid.view_x - (612.0 - vw_mid) * 0.5).abs() < 1e-9);
        assert!((c_mid.view_y - 132.0).abs() < 1e-9);

        // 4. Lossless recovery of (eff_scale, view_x, view_y) from in-page CameraRect across all 4 quadrants.
        let rest_scale = (1920.0_f64 / 612.0).min(1080.0 / 792.0);
        for (cx, cy, zoom) in [
            (100.0_f64, 100.0_f64, 3.0_f64),
            (550.0, 100.0, 3.0),
            (100.0, 720.0, 3.0),
            (550.0, 720.0, 3.0),
            (306.0, 396.0, 1.5),
        ] {
            let eff = rest_scale * zoom;
            let vw = 1920.0 / eff;
            let vh = 1080.0 / eff;
            let exp_vx = if vw >= 612.0 {
                (612.0 - vw) * 0.5
            } else {
                (cx - vw * 0.5).clamp(0.0, 612.0 - vw)
            };
            let exp_vy = if vh >= 792.0 {
                (792.0 - vh) * 0.5
            } else {
                (cy - vh * 0.5).clamp(0.0, 792.0 - vh)
            };
            let wire_rect = CameraRect {
                x: (if vw >= 612.0 { 0.0 } else { exp_vx }) as f32,
                y: (if vh >= 792.0 { 0.0 } else { exp_vy }) as f32,
                width: 612.0_f64.min(vw) as f32,
                height: 792.0_f64.min(vh) as f32,
            };
            let v_q = validate_frame_state(
                doc,
                0,
                vp_16_9,
                &FrameState {
                    camera: Some(CameraSpec { rect: wire_rect }),
                    ..FrameState::default()
                },
            )
            .unwrap();
            let c_q = v_q.camera.as_ref().expect("quadrant camera");
            assert!(
                (c_q.zoom - zoom).abs() < 1e-4,
                "zoom mismatch for ({cx},{cy},{zoom})"
            );
            assert!(
                (c_q.view_x - exp_vx).abs() < 1e-3,
                "view_x mismatch for ({cx},{cy},{zoom}): {} vs {exp_vx}",
                c_q.view_x
            );
            assert!(
                (c_q.view_y - exp_vy).abs() < 1e-3,
                "view_y mismatch for ({cx},{cy},{zoom}): {} vs {exp_vy}",
                c_q.view_y
            );
        }

        // 5. Scenario 3: 612x792pt page on 1000x777 canvas at maxZoom = 64 across f32 serialization.
        let vp_odd = (1000.0, 777.0);
        let rest_odd = (1000.0_f64 / 612.0).min(777.0 / 792.0);
        let eff_64 = rest_odd * 64.0;
        let vw_64 = (1000.0 / eff_64) as f32;
        let vh_64 = (777.0 / eff_64) as f32;
        let v_64 = validate_frame_state(
            doc,
            0,
            vp_odd,
            &FrameState {
                camera: Some(CameraSpec {
                    rect: CameraRect {
                        x: 100.0,
                        y: 100.0,
                        width: vw_64,
                        height: vh_64,
                    },
                }),
                ..FrameState::default()
            },
        )
        .expect("maxZoom = 64 f32 round-trip must succeed within CAMERA_ZOOM_EPS");
        assert_eq!(v_64.camera.as_ref().unwrap().zoom, 64.0);

        // Exceeding MAX_CAMERA_ZOOM + CAMERA_ZOOM_EPS fails with InvalidFrameState.
        let eff_too_high = rest_odd * 64.001;
        let err_too_high = validate_frame_state(
            doc,
            0,
            vp_odd,
            &FrameState {
                camera: Some(CameraSpec {
                    rect: CameraRect {
                        x: 100.0,
                        y: 100.0,
                        width: (1000.0 / eff_too_high) as f32,
                        height: (777.0 / eff_too_high) as f32,
                    },
                }),
                ..FrameState::default()
            },
        )
        .expect_err("zoom > 64 + 1e-4 must fail");
        assert_eq!(err_too_high.code(), ErrorCode::InvalidFrameState);
    }

    #[test]
    fn track2_frame_state_validates_table_cell_diagram_anchor_and_emphasis_styles() {
        let fonts = bundled_fonts();
        let spec = json!({
            "defaultPageSize": { "width": 600.0, "height": 400.0 },
            "themes": {
                "light": {
                    "colors": { "ink": "#111827", "bg": "#ffffff", "accent": "#2563eb" },
                    "fonts": { "sans": ["Instrument Sans"] },
                    "textStyles": {
                        "body": { "fontRole": "sans", "size": 10.0, "weight": 400, "leading": 14.0, "color": "ink" }
                    },
                    "tableStyles": {
                        "basic": {
                            "cellPadding": { "top": 2.0, "right": 4.0, "bottom": 2.0, "left": 4.0 },
                            "headerPadding": { "top": 2.0, "right": 4.0, "bottom": 2.0, "left": 4.0 },
                            "valign": "center",
                            "textStyle": "body",
                            "headerTextStyle": "body",
                            "sectionTextStyle": "body",
                            "subtotalTextStyle": "body",
                            "totalTextStyle": "body"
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
                    "gap": 10.0,
                    "children": [
                        {
                            "node": {
                                "type": "table",
                                "id": "tbl",
                                "tableStyle": "basic",
                                "columns": [
                                    { "width": { "type": "pt", "value": 80.0 } },
                                    { "width": { "type": "pt", "value": 80.0 } },
                                    { "width": { "type": "pt", "value": 80.0 } }
                                ],
                                "headers": [{
                                    "cells": [
                                        { "runs": [{ "type": "text", "text": "H0" }] },
                                        { "colSpan": 2, "runs": [{ "type": "text", "text": "H12" }] }
                                    ]
                                }],
                                "rows": [
                                    {
                                        "kind": "section",
                                        "cells": [{ "colSpan": 3, "runs": [{ "type": "text", "text": "Sec" }] }]
                                    },
                                    {
                                        "kind": "data",
                                        "cells": [
                                            { "runs": [{ "type": "text", "text": "A" }] },
                                            { "runs": [{ "type": "text", "text": "B" }] },
                                            { "runs": [{ "type": "text", "text": "C" }] }
                                        ]
                                    }
                                ]
                            }
                        },
                        {
                            "node": {
                                "type": "diagram",
                                "id": "diag",
                                "child": {
                                    "type": "row",
                                    "gap": 12.0,
                                    "children": [
                                        {
                                            "node": {
                                                "type": "box",
                                                "id": "dual-box",
                                                "anchor": "a1",
                                                "width": 60.0,
                                                "height": 30.0
                                            }
                                        },
                                        {
                                            "node": {
                                                "type": "box",
                                                "anchor": "a2",
                                                "width": 60.0,
                                                "height": 30.0
                                            }
                                        }
                                    ]
                                },
                                "connectors": []
                            }
                        }
                    ]
                }
            }]
        });
        let compiled = compile(&spec.to_string(), &fonts, &ImageAssets::new()).unwrap();
        let doc = compiled.doc();

        // Valid TableCell (body & header, spanned colIndex), DiagramAnchor, and all 3 EmphasisStyle variants.
        let valid = FrameState {
            overrides: vec![
                TargetOverride {
                    target: FrameTarget::TableCell {
                        id: "tbl".to_owned(),
                        section: TableSection::Header,
                        row_index: 0,
                        col_index: 2,
                    },
                    opacity: Some(0.5),
                    transform: None,
                    wipe: None,
                    stroke_reveal: None,
                },
                TargetOverride {
                    target: FrameTarget::TableCell {
                        id: "tbl".to_owned(),
                        section: TableSection::Body,
                        row_index: 1,
                        col_index: 1,
                    },
                    opacity: Some(0.3),
                    transform: None,
                    wipe: None,
                    stroke_reveal: None,
                },
                TargetOverride {
                    target: FrameTarget::DiagramAnchor {
                        id: "diag".to_owned(),
                        anchor: "a2".to_owned(),
                    },
                    opacity: Some(0.4),
                    transform: None,
                    wipe: None,
                    stroke_reveal: None,
                },
            ],
            emphasis_boxes: vec![
                EmphasisBox {
                    region: EmphasisBoxRegion::Target {
                        target: FrameTarget::TableCell {
                            id: "tbl".to_owned(),
                            section: TableSection::Body,
                            row_index: 1,
                            col_index: 2,
                        },
                    },
                    style: EmphasisStyle::Box,
                    stroke_color: Some("#2563EB".to_owned()),
                    stroke_width: 2.0,
                    fill_color: Some("#F5C54259".to_owned()),
                    fill_blend: EmphasisFillBlend::Auto,
                    padding: 2.0,
                    radius: 4.0,
                    progress: 0.5,
                    opacity: 1.0,
                },
                EmphasisBox {
                    region: EmphasisBoxRegion::Target {
                        target: FrameTarget::DiagramAnchor {
                            id: "diag".to_owned(),
                            anchor: "a1".to_owned(),
                        },
                    },
                    style: EmphasisStyle::Underline,
                    stroke_color: Some("#DC2626".to_owned()),
                    stroke_width: 2.0,
                    fill_color: None,
                    fill_blend: EmphasisFillBlend::Auto,
                    padding: 0.0,
                    radius: 0.0,
                    progress: 0.8,
                    opacity: 0.9,
                },
                EmphasisBox {
                    region: EmphasisBoxRegion::Rect {
                        x: 10.0,
                        y: 10.0,
                        width: 50.0,
                        height: 20.0,
                    },
                    style: EmphasisStyle::Wash,
                    stroke_color: None,
                    stroke_width: 2.0,
                    fill_color: Some("#F5C54259".to_owned()),
                    fill_blend: EmphasisFillBlend::Multiply,
                    padding: 0.0,
                    radius: 2.0,
                    progress: 0.7,
                    opacity: 0.6,
                },
            ],
            ..FrameState::default()
        };
        let vp = (600.0, 400.0);
        let lowered = validate_frame_state(doc, 0, vp, &valid).unwrap();
        assert!(lowered.has_active_overrides);
        assert_eq!(lowered.emphasis_boxes.len(), 3);

        // Reject: colSpan duplicate on merged section row, dual-tagged Node+DiagramAnchor duplicate,
        // unknown anchor, out-of-bounds tableCell row/col, wrong node kind, and invalid EmphasisBox combinations.
        let invalid = vec![
            // Duplicate merged section row cell (col 0 & col 2 own same cell)
            FrameState {
                overrides: vec![
                    TargetOverride {
                        target: FrameTarget::TableCell {
                            id: "tbl".to_owned(),
                            section: TableSection::Body,
                            row_index: 0,
                            col_index: 0,
                        },
                        opacity: Some(0.4),
                        transform: None,
                        wipe: None,
                        stroke_reveal: None,
                    },
                    TargetOverride {
                        target: FrameTarget::TableCell {
                            id: "tbl".to_owned(),
                            section: TableSection::Body,
                            row_index: 0,
                            col_index: 2,
                        },
                        opacity: Some(0.6),
                        transform: None,
                        wipe: None,
                        stroke_reveal: None,
                    },
                ],
                ..FrameState::default()
            },
            // Dual-tagged Node + DiagramAnchor duplicate
            FrameState {
                overrides: vec![
                    TargetOverride {
                        target: FrameTarget::Node {
                            id: "dual-box".to_owned(),
                        },
                        opacity: Some(0.5),
                        transform: None,
                        wipe: None,
                        stroke_reveal: None,
                    },
                    TargetOverride {
                        target: FrameTarget::DiagramAnchor {
                            id: "diag".to_owned(),
                            anchor: "a1".to_owned(),
                        },
                        opacity: Some(0.5),
                        transform: None,
                        wipe: None,
                        stroke_reveal: None,
                    },
                ],
                ..FrameState::default()
            },
            // Unknown diagram anchor
            FrameState {
                overrides: vec![TargetOverride {
                    target: FrameTarget::DiagramAnchor {
                        id: "diag".to_owned(),
                        anchor: "missing".to_owned(),
                    },
                    opacity: Some(0.5),
                    transform: None,
                    wipe: None,
                    stroke_reveal: None,
                }],
                ..FrameState::default()
            },
            // TableCell col out of bounds
            FrameState {
                overrides: vec![TargetOverride {
                    target: FrameTarget::TableCell {
                        id: "tbl".to_owned(),
                        section: TableSection::Body,
                        row_index: 1,
                        col_index: 3,
                    },
                    opacity: Some(0.5),
                    transform: None,
                    wipe: None,
                    stroke_reveal: None,
                }],
                ..FrameState::default()
            },
            // TableCell header row out of bounds
            FrameState {
                overrides: vec![TargetOverride {
                    target: FrameTarget::TableCell {
                        id: "tbl".to_owned(),
                        section: TableSection::Header,
                        row_index: 1,
                        col_index: 0,
                    },
                    opacity: Some(0.5),
                    transform: None,
                    wipe: None,
                    stroke_reveal: None,
                }],
                ..FrameState::default()
            },
            // TableCell on non-table node
            FrameState {
                overrides: vec![TargetOverride {
                    target: FrameTarget::TableCell {
                        id: "diag".to_owned(),
                        section: TableSection::Body,
                        row_index: 0,
                        col_index: 0,
                    },
                    opacity: Some(0.5),
                    transform: None,
                    wipe: None,
                    stroke_reveal: None,
                }],
                ..FrameState::default()
            },
            // DiagramAnchor on non-diagram node
            FrameState {
                overrides: vec![TargetOverride {
                    target: FrameTarget::DiagramAnchor {
                        id: "tbl".to_owned(),
                        anchor: "a1".to_owned(),
                    },
                    opacity: Some(0.5),
                    transform: None,
                    wipe: None,
                    stroke_reveal: None,
                }],
                ..FrameState::default()
            },
        ];
        for (idx, bad) in invalid.into_iter().enumerate() {
            let err = validate_frame_state(doc, 0, vp, &bad).expect_err(&format!(
                "expected InvalidFrameState for Track 2 case {idx}"
            ));
            assert_eq!(err.code(), ErrorCode::InvalidFrameState);
        }
    }

    #[test]
    fn frame_target_span_allowed_in_emphasis_and_spotlight_rejected_in_overrides() {
        let fonts = bundled_fonts();
        let images = ImageAssets::new();
        let spec = json!({
            "defaultPageSize": { "width": 400.0, "height": 300.0 },
            "defaultTheme": "light",
            "themes": {
                "light": {
                    "colors": { "ink": "#111827", "bg": "#ffffff" },
                    "fonts": { "sans": ["Instrument Sans"] },
                    "textStyles": {
                        "body": { "fontRole": "sans", "size": 12.0, "weight": 400, "leading": 16.0, "color": "ink" }
                    },
                    "tableStyles": {}
                }
            },
            "pages": [{
                "type": "page",
                "id": "p1",
                "root": {
                    "type": "text",
                    "id": "para",
                    "textStyle": "body",
                    "runs": [
                        { "type": "text", "text": "Revenue " },
                        {
                            "type": "span",
                            "id": "rev-span",
                            "runs": [{ "type": "text", "text": "crossed $1B" }]
                        }
                    ]
                }
            }]
        });
        let compiled = compile(&spec.to_string(), &fonts, &images).unwrap();
        let doc = compiled.doc();
        let vp = (400.0, 300.0);

        // Accepted in both EmphasisBox and SpotlightCutout.
        let valid = FrameState {
            emphasis_boxes: vec![EmphasisBox {
                region: EmphasisBoxRegion::Target {
                    target: FrameTarget::Span {
                        id: "rev-span".to_owned(),
                    },
                },
                style: EmphasisStyle::Wash,
                stroke_color: None,
                stroke_width: 2.0,
                fill_color: Some("#F5C54259".to_owned()),
                fill_blend: EmphasisFillBlend::Multiply,
                padding: 1.5,
                radius: 2.0,
                progress: 0.75,
                opacity: 1.0,
            }],
            spotlight: Some(SpotlightSpec {
                cutouts: vec![SpotlightCutout {
                    region: EmphasisBoxRegion::Target {
                        target: FrameTarget::Span {
                            id: "rev-span".to_owned(),
                        },
                    },
                    padding: 1.5,
                    radius: 2.0,
                    weight: 0.5,
                }],
                dim_opacity: 0.25,
                opacity: 1.0,
            }),
            ..FrameState::default()
        };
        let validated = validate_frame_state(doc, 0, vp, &valid).unwrap();
        assert_eq!(validated.emphasis_boxes.len(), 1);
        assert!(validated.spotlight.is_some());

        // Rejected in FrameState.overrides with InvalidFrameState.
        let bad_override = FrameState {
            overrides: vec![TargetOverride {
                target: FrameTarget::Span {
                    id: "rev-span".to_owned(),
                },
                opacity: Some(0.5),
                transform: None,
                wipe: None,
                stroke_reveal: None,
            }],
            ..FrameState::default()
        };
        let err = validate_frame_state(doc, 0, vp, &bad_override).unwrap_err();
        assert_eq!(err.code(), ErrorCode::InvalidFrameState);

        // Unknown span ID rejected in both EmphasisBox and SpotlightCutout.
        let bad_emphasis = FrameState {
            emphasis_boxes: vec![EmphasisBox {
                region: EmphasisBoxRegion::Target {
                    target: FrameTarget::Span {
                        id: "missing-span".to_owned(),
                    },
                },
                style: EmphasisStyle::Wash,
                stroke_color: None,
                stroke_width: 2.0,
                fill_color: Some("#F5C54259".to_owned()),
                fill_blend: EmphasisFillBlend::Auto,
                padding: 1.5,
                radius: 2.0,
                progress: 1.0,
                opacity: 1.0,
            }],
            ..FrameState::default()
        };
        assert_eq!(
            validate_frame_state(doc, 0, vp, &bad_emphasis)
                .unwrap_err()
                .code(),
            ErrorCode::InvalidFrameState
        );

        let bad_spotlight = FrameState {
            spotlight: Some(SpotlightSpec {
                cutouts: vec![SpotlightCutout {
                    region: EmphasisBoxRegion::Target {
                        target: FrameTarget::Span {
                            id: "missing-span".to_owned(),
                        },
                    },
                    padding: 1.5,
                    radius: 2.0,
                    weight: 1.0,
                }],
                dim_opacity: 0.25,
                opacity: 1.0,
            }),
            ..FrameState::default()
        };
        assert_eq!(
            validate_frame_state(doc, 0, vp, &bad_spotlight)
                .unwrap_err()
                .code(),
            ErrorCode::InvalidFrameState
        );
    }

    #[test]
    fn matte_aware_camera_envelope_validation_and_bounds() {
        let fonts = bundled_fonts();
        let spec = json!({
            "defaultPageSize": { "width": 612.0, "height": 792.0 },
            "themes": {
                "light": {
                    "colors": { "ink": "#111827" },
                    "fonts": { "sans": ["Instrument Sans"] },
                    "textStyles": {
                        "body": { "fontRole": "sans", "size": 12.0, "weight": 400, "leading": 16.0, "color": "ink" }
                    },
                    "tableStyles": {}
                }
            },
            "defaultTheme": "light",
            "pages": [
                { "type": "page", "id": "portrait" },
                { "type": "page", "id": "landscape", "size": { "width": 792.0, "height": 612.0 } }
            ]
        });
        let compiled = compile(&spec.to_string(), &fonts, &ImageAssets::new()).unwrap();
        let doc = compiled.doc();

        // 1. Pillarboxed 612x792 Letter on 1920x1080: vw_rest = 1408, rest_x0 = -398, rest_x1 = 1010.
        let vp_16_9 = (1920.0, 1080.0);
        let resting_vp_rect = FrameState {
            camera: Some(CameraSpec {
                rect: CameraRect {
                    x: -398.0,
                    y: 0.0,
                    width: 1408.0,
                    height: 792.0,
                },
            }),
            ..FrameState::default()
        };
        let v_rest = validate_frame_state(doc, 0, vp_16_9, &resting_vp_rect).unwrap();
        let c_rest = v_rest.camera.as_ref().expect("resting viewport camera");
        assert!(c_rest.is_identity_view);
        assert!(c_rest.is_resting_identity());
        assert_eq!(c_rest.zoom, 1.0);
        assert!((c_rest.view_x - (-398.0)).abs() < 1e-9);
        assert_eq!(c_rest.view_y.to_bits(), 0.0_f64.to_bits());

        // 2. Asymmetric two-sided matte mid-flight (`vw > page_w`, off-center `view_x`).
        let asym_two_sided = FrameState {
            camera: Some(CameraSpec {
                rect: CameraRect {
                    x: -152.875,
                    y: 8.0,
                    width: 878.0,
                    height: 493.875,
                },
            }),
            ..FrameState::default()
        };
        let v_asym = validate_frame_state(doc, 0, vp_16_9, &asym_two_sided).unwrap();
        let c_asym = v_asym.camera.as_ref().expect("asymmetric two-sided camera");
        assert!(!c_asym.is_identity_view);
        assert!((c_asym.view_x - (-152.875)).abs() < 1e-3);
        assert!((c_asym.view_y - 8.0).abs() < 1e-3);

        // 3. One-sided left matte when `vw < page_w` (e.g., `p5-stack` late corner approach):
        //    must preserve negative `view_x` instead of clamping to `0.0`.
        let left_matte_zoom = FrameState {
            camera: Some(CameraSpec {
                rect: CameraRect {
                    x: -32.5,
                    y: 13.9,
                    width: 484.3,
                    height: 272.41876,
                },
            }),
            ..FrameState::default()
        };
        let v_left = validate_frame_state(doc, 0, vp_16_9, &left_matte_zoom).unwrap();
        let c_left = v_left.camera.as_ref().expect("left matte camera");
        assert!((c_left.view_x - (-32.5)).abs() < 1e-3);
        assert!((c_left.view_y - 13.9).abs() < 1e-3);

        // 4. One-sided right matte when `vw < page_w` (`rx + rw > page_w`, `<= rest_x1`).
        let right_matte_zoom = FrameState {
            camera: Some(CameraSpec {
                rect: CameraRect {
                    x: 240.0,
                    y: 100.0,
                    width: 484.3,
                    height: 272.41876,
                },
            }),
            ..FrameState::default()
        };
        let v_right = validate_frame_state(doc, 0, vp_16_9, &right_matte_zoom).unwrap();
        let c_right = v_right.camera.as_ref().expect("right matte camera");
        assert!((c_right.view_x - 240.0).abs() < 1e-3);
        assert!((c_right.view_y - 100.0).abs() < 1e-3);

        // 5. Vertical letterboxing (`792x612` landscape on `1080x1920` portrait -> `rest_y0 = -398, rest_y1 = 1010`).
        let vp_9_16 = (1080.0, 1920.0);
        let top_matte_zoom = FrameState {
            camera: Some(CameraSpec {
                rect: CameraRect {
                    x: 16.0,
                    y: -40.0,
                    width: 270.0,
                    height: 480.0,
                },
            }),
            ..FrameState::default()
        };
        let v_top = validate_frame_state(doc, 1, vp_9_16, &top_matte_zoom).unwrap();
        let c_top = v_top.camera.as_ref().expect("vertical top matte camera");
        assert!((c_top.view_x - 16.0).abs() < 1e-3);
        assert!((c_top.view_y - (-40.0)).abs() < 1e-3);
        // Tight X axis on vertical letterbox rejects negative X.
        let bad_tight_x = FrameState {
            camera: Some(CameraSpec {
                rect: CameraRect {
                    x: -1.0,
                    y: 0.0,
                    width: 270.0,
                    height: 480.0,
                },
            }),
            ..FrameState::default()
        };
        assert_eq!(
            validate_frame_state(doc, 1, vp_9_16, &bad_tight_x)
                .unwrap_err()
                .code(),
            ErrorCode::InvalidFrameState
        );

        // 6. Odd viewport (`612x792` on `1000x777`) f32 envelope edge round-trip succeeds as resting identity.
        let vp_odd = (1000.0, 777.0);
        let rest_odd = (1000.0_f64 / 612.0).min(777.0 / 792.0);
        let vw_odd = 1000.0 / rest_odd;
        let rest_x0_odd = (612.0 - vw_odd) * 0.5;
        let v_odd = validate_frame_state(
            doc,
            0,
            vp_odd,
            &FrameState {
                camera: Some(CameraSpec {
                    rect: CameraRect {
                        x: rest_x0_odd as f32,
                        y: 0.0,
                        width: vw_odd as f32,
                        height: 792.0,
                    },
                }),
                ..FrameState::default()
            },
        )
        .expect("f32 resting matte envelope round-trip on odd viewport must succeed");
        assert!(v_odd.camera.as_ref().unwrap().is_identity_view);

        // 7. Invalid matte-envelope and non-intersecting cases reject with InvalidFrameState.
        let invalid_cases = [
            // Completely inside left matte
            CameraRect {
                x: -350.0,
                y: 100.0,
                width: 100.0,
                height: 100.0,
            },
            // Touching left edge with zero overlap
            CameraRect {
                x: -100.0,
                y: 100.0,
                width: 100.0,
                height: 100.0,
            },
            // Completely inside right matte
            CameraRect {
                x: 612.0,
                y: 100.0,
                width: 100.0,
                height: 100.0,
            },
            // Past left resting matte envelope
            CameraRect {
                x: -400.0,
                y: 0.0,
                width: 800.0,
                height: 450.0,
            },
            // Past right resting matte envelope
            CameraRect {
                x: 300.0,
                y: 0.0,
                width: 715.0,
                height: 450.0,
            },
            // Past tight top edge
            CameraRect {
                x: 0.0,
                y: -1.0,
                width: 612.0,
                height: 400.0,
            },
            // Past tight bottom edge
            CameraRect {
                x: 0.0,
                y: 400.0,
                width: 612.0,
                height: 393.0,
            },
            // Zoom < 1.0 (wider than vw_rest)
            CameraRect {
                x: -450.0,
                y: 0.0,
                width: 1500.0,
                height: 844.0,
            },
        ];
        for (idx, rect) in invalid_cases.into_iter().enumerate() {
            let err = validate_frame_state(
                doc,
                0,
                vp_16_9,
                &FrameState {
                    camera: Some(CameraSpec { rect }),
                    ..FrameState::default()
                },
            )
            .expect_err(&format!("expected InvalidFrameState for matte case {idx}"));
            assert_eq!(err.code(), ErrorCode::InvalidFrameState);
        }
    }

    #[test]
    fn scenario_6_validate_frame_state_enforces_svg_element_and_stroke_reveal_rules() {
        use crate::test_support::image_fixtures::make_png_rgb;

        let fonts = bundled_fonts();
        let mut images = ImageAssets::new();
        images.insert("photo", make_png_rgb(16, 16));
        #[cfg(feature = "svg")]
        images.insert(
            "hero-svg",
            br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100" width="100" height="100">
                <g id="a">
                    <path id="b" d="M 10 10 L 90 10" stroke="#111827" stroke-width="2"/>
                </g>
                <path id="sib" d="M 10 50 L 90 50" stroke="#111827" stroke-width="2"/>
                <rect id="dup" x="0" y="0" width="10" height="10" fill="#000000"/>
                <rect id="dup" x="20" y="0" width="10" height="10" fill="#000000"/>
            </svg>"##
                .to_vec(),
        );

        let children = {
            #[cfg(feature = "svg")]
            let mut items = vec![
                json!({
                    "node": {
                        "type": "box",
                        "width": 40.0,
                        "height": 40.0,
                        "child": {
                            "type": "image",
                            "id": "png-img",
                            "key": "photo",
                            "fit": "contain"
                        }
                    }
                }),
                json!({
                    "node": {
                        "type": "rule",
                        "id": "divider",
                        "direction": "horizontal",
                        "weight": 1.0,
                        "color": "ink"
                    }
                }),
            ];
            #[cfg(not(feature = "svg"))]
            let items = vec![
                json!({
                    "node": {
                        "type": "box",
                        "width": 40.0,
                        "height": 40.0,
                        "child": {
                            "type": "image",
                            "id": "png-img",
                            "key": "photo",
                            "fit": "contain"
                        }
                    }
                }),
                json!({
                    "node": {
                        "type": "rule",
                        "id": "divider",
                        "direction": "horizontal",
                        "weight": 1.0,
                        "color": "ink"
                    }
                }),
            ];
            #[cfg(feature = "svg")]
            items.push(json!({
                "node": {
                    "type": "box",
                    "width": 100.0,
                    "height": 100.0,
                    "child": {
                        "type": "image",
                        "id": "svg-img",
                        "key": "hero-svg",
                        "fit": "contain"
                    }
                }
            }));
            items
        };

        let spec = json!({
            "defaultPageSize": { "width": 300.0, "height": 200.0 },
            "defaultTheme": "light",
            "themes": {
                "light": {
                    "colors": { "ink": "#111827" },
                    "fonts": { "sans": ["Instrument Sans"] },
                    "textStyles": {
                        "body": {
                            "fontRole": "sans",
                            "size": 10.0,
                            "weight": 400,
                            "leading": 14.0,
                            "color": "ink"
                        }
                    },
                    "tableStyles": {}
                }
            },
            "pages": [{
                "type": "page",
                "id": "p1",
                "root": {
                    "type": "stack",
                    "gap": 8.0,
                    "children": children
                }
            }]
        });

        let compiled = compile(&spec.to_string(), &fonts, &images).unwrap();
        let doc = compiled.doc();
        let vp = (600.0, 400.0);

        let assert_invalid = |label: &str, state: FrameState| {
            let err = validate_frame_state(doc, 0, vp, &state)
                .expect_err(&format!("expected InvalidFrameState for {label}"));
            assert_eq!(err.code(), ErrorCode::InvalidFrameState, "{label}: {err}");
        };

        // 1. SvgElement targeting PNG image rejected (and without `svg` feature, rejected cleanly).
        assert_invalid(
            "SvgElement on PNG image",
            FrameState {
                overrides: vec![TargetOverride {
                    target: FrameTarget::SvgElement {
                        id: "png-img".to_owned(),
                        element_id: "a".to_owned(),
                    },
                    opacity: Some(0.5),
                    transform: None,
                    wipe: None,
                    stroke_reveal: None,
                }],
                ..FrameState::default()
            },
        );

        // 2. SvgElement targeting non-image node (`rule`) rejected.
        assert_invalid(
            "SvgElement on rule",
            FrameState {
                overrides: vec![TargetOverride {
                    target: FrameTarget::SvgElement {
                        id: "divider".to_owned(),
                        element_id: "a".to_owned(),
                    },
                    opacity: Some(0.5),
                    transform: None,
                    wipe: None,
                    stroke_reveal: None,
                }],
                ..FrameState::default()
            },
        );

        // 3. strokeReveal on PNG image rejected.
        assert_invalid(
            "strokeReveal on PNG image",
            FrameState {
                overrides: vec![TargetOverride {
                    target: FrameTarget::Node {
                        id: "png-img".to_owned(),
                    },
                    opacity: None,
                    transform: None,
                    wipe: None,
                    stroke_reveal: Some(StrokeReveal {
                        progress: 0.5,
                        fill_mode: None,
                        order: None,
                    }),
                }],
                ..FrameState::default()
            },
        );

        // 4. strokeReveal with fillMode or order on non-SVG `rule` rejected.
        assert_invalid(
            "fillMode on rule",
            FrameState {
                overrides: vec![TargetOverride {
                    target: FrameTarget::Node {
                        id: "divider".to_owned(),
                    },
                    opacity: None,
                    transform: None,
                    wipe: None,
                    stroke_reveal: Some(StrokeReveal {
                        progress: 0.5,
                        fill_mode: Some(SvgDrawFillMode::Fade),
                        order: None,
                    }),
                }],
                ..FrameState::default()
            },
        );
        assert_invalid(
            "order on rule",
            FrameState {
                overrides: vec![TargetOverride {
                    target: FrameTarget::Node {
                        id: "divider".to_owned(),
                    },
                    opacity: None,
                    transform: None,
                    wipe: None,
                    stroke_reveal: Some(StrokeReveal {
                        progress: 0.5,
                        fill_mode: None,
                        order: Some(SvgDrawOrder::Parallel),
                    }),
                }],
                ..FrameState::default()
            },
        );

        #[cfg(feature = "svg")]
        {
            // 5. Unknown elementId rejected.
            assert_invalid(
                "unknown elementId",
                FrameState {
                    overrides: vec![TargetOverride {
                        target: FrameTarget::SvgElement {
                            id: "svg-img".to_owned(),
                            element_id: "missing".to_owned(),
                        },
                        opacity: Some(0.5),
                        transform: None,
                        wipe: None,
                        stroke_reveal: None,
                    }],
                    ..FrameState::default()
                },
            );

            // 6. Duplicate SVG id `"dup"` rejected (in overrides and in Spotlight/EmphasisBox).
            assert_invalid(
                "duplicate SVG id in override",
                FrameState {
                    overrides: vec![TargetOverride {
                        target: FrameTarget::SvgElement {
                            id: "svg-img".to_owned(),
                            element_id: "dup".to_owned(),
                        },
                        opacity: Some(0.5),
                        transform: None,
                        wipe: None,
                        stroke_reveal: None,
                    }],
                    ..FrameState::default()
                },
            );
            assert_invalid(
                "duplicate SVG id in EmphasisBox",
                FrameState {
                    emphasis_boxes: vec![EmphasisBox {
                        region: EmphasisBoxRegion::Target {
                            target: FrameTarget::SvgElement {
                                id: "svg-img".to_owned(),
                                element_id: "dup".to_owned(),
                            },
                        },
                        style: EmphasisStyle::Box,
                        stroke_color: Some("#0F766E".to_owned()),
                        stroke_width: 2.0,
                        fill_color: None,
                        fill_blend: EmphasisFillBlend::Auto,
                        padding: 4.0,
                        radius: 4.0,
                        progress: 1.0,
                        opacity: 1.0,
                    }],
                    ..FrameState::default()
                },
            );

            // 7. wipe on SvgElement rejected.
            assert_invalid(
                "wipe on SvgElement",
                FrameState {
                    overrides: vec![TargetOverride {
                        target: FrameTarget::SvgElement {
                            id: "svg-img".to_owned(),
                            element_id: "a".to_owned(),
                        },
                        opacity: None,
                        transform: None,
                        wipe: Some(WipeReveal {
                            progress: 0.5,
                            bounds: WipeBounds::Target,
                        }),
                        stroke_reveal: None,
                    }],
                    ..FrameState::default()
                },
            );

            // 8. Duplicate override on same SvgElement rejected.
            assert_invalid(
                "duplicate override on same SvgElement",
                FrameState {
                    overrides: vec![
                        TargetOverride {
                            target: FrameTarget::SvgElement {
                                id: "svg-img".to_owned(),
                                element_id: "a".to_owned(),
                            },
                            opacity: Some(0.5),
                            transform: None,
                            wipe: None,
                            stroke_reveal: None,
                        },
                        TargetOverride {
                            target: FrameTarget::SvgElement {
                                id: "svg-img".to_owned(),
                                element_id: "a".to_owned(),
                            },
                            opacity: Some(0.8),
                            transform: None,
                            wipe: None,
                            stroke_reveal: None,
                        },
                    ],
                    ..FrameState::default()
                },
            );

            // 9. Nested active (progress < 1.0) strokeReveal on SVG Node + child `"a"` rejected.
            assert_invalid(
                "nested active strokeReveal on Node + a",
                FrameState {
                    overrides: vec![
                        TargetOverride {
                            target: FrameTarget::Node {
                                id: "svg-img".to_owned(),
                            },
                            opacity: None,
                            transform: None,
                            wipe: None,
                            stroke_reveal: Some(StrokeReveal {
                                progress: 0.5,
                                fill_mode: None,
                                order: None,
                            }),
                        },
                        TargetOverride {
                            target: FrameTarget::SvgElement {
                                id: "svg-img".to_owned(),
                                element_id: "a".to_owned(),
                            },
                            opacity: None,
                            transform: None,
                            wipe: None,
                            stroke_reveal: Some(StrokeReveal {
                                progress: 0.5,
                                fill_mode: None,
                                order: None,
                            }),
                        },
                    ],
                    ..FrameState::default()
                },
            );

            // 10. Nested active (progress < 1.0) strokeReveal on ancestor `"a"` + child `"b"` rejected.
            assert_invalid(
                "nested active strokeReveal on a + b",
                FrameState {
                    overrides: vec![
                        TargetOverride {
                            target: FrameTarget::SvgElement {
                                id: "svg-img".to_owned(),
                                element_id: "a".to_owned(),
                            },
                            opacity: None,
                            transform: None,
                            wipe: None,
                            stroke_reveal: Some(StrokeReveal {
                                progress: 0.4,
                                fill_mode: Some(SvgDrawFillMode::Fade),
                                order: Some(SvgDrawOrder::Parallel),
                            }),
                        },
                        TargetOverride {
                            target: FrameTarget::SvgElement {
                                id: "svg-img".to_owned(),
                                element_id: "b".to_owned(),
                            },
                            opacity: None,
                            transform: None,
                            wipe: None,
                            stroke_reveal: Some(StrokeReveal {
                                progress: 0.0,
                                fill_mode: None,
                                order: None,
                            }),
                        },
                    ],
                    ..FrameState::default()
                },
            );

            // 11. Valid cases pass: sibling active strokeReveals (`a` + `sib`), resting parent `progress == 1.0` + active child `b`, and SVG node strokeReveal + options.
            let valid_siblings = validate_frame_state(
                doc,
                0,
                vp,
                &FrameState {
                    overrides: vec![
                        TargetOverride {
                            target: FrameTarget::SvgElement {
                                id: "svg-img".to_owned(),
                                element_id: "a".to_owned(),
                            },
                            opacity: None,
                            transform: None,
                            wipe: None,
                            stroke_reveal: Some(StrokeReveal {
                                progress: 0.5,
                                fill_mode: Some(SvgDrawFillMode::TraceThenFill),
                                order: Some(SvgDrawOrder::Sequential),
                            }),
                        },
                        TargetOverride {
                            target: FrameTarget::SvgElement {
                                id: "svg-img".to_owned(),
                                element_id: "sib".to_owned(),
                            },
                            opacity: None,
                            transform: None,
                            wipe: None,
                            stroke_reveal: Some(StrokeReveal {
                                progress: 0.3,
                                fill_mode: Some(SvgDrawFillMode::Fade),
                                order: Some(SvgDrawOrder::Parallel),
                            }),
                        },
                    ],
                    ..FrameState::default()
                },
            )
            .expect("sibling active strokeReveals must be accepted");
            assert!(valid_siblings.has_active_overrides);

            let valid_resting_parent = validate_frame_state(
                doc,
                0,
                vp,
                &FrameState {
                    overrides: vec![
                        TargetOverride {
                            target: FrameTarget::SvgElement {
                                id: "svg-img".to_owned(),
                                element_id: "a".to_owned(),
                            },
                            opacity: Some(0.8),
                            transform: None,
                            wipe: None,
                            stroke_reveal: Some(StrokeReveal {
                                progress: 1.0,
                                fill_mode: None,
                                order: None,
                            }),
                        },
                        TargetOverride {
                            target: FrameTarget::SvgElement {
                                id: "svg-img".to_owned(),
                                element_id: "b".to_owned(),
                            },
                            opacity: None,
                            transform: None,
                            wipe: None,
                            stroke_reveal: Some(StrokeReveal {
                                progress: 0.4,
                                fill_mode: None,
                                order: None,
                            }),
                        },
                    ],
                    ..FrameState::default()
                },
            )
            .expect("resting parent strokeReveal (progress=1.0) + active child must be accepted");
            assert!(valid_resting_parent.has_active_overrides);
        }
    }

    #[test]
    fn validate_morph_overrides_enforces_structural_resolution_and_canonical_order() {
        let fonts = bundled_fonts();
        let images = ImageAssets::new();
        let spec = json!({
            "defaultPageSize": { "width": 300.0, "height": 200.0 },
            "themes": {
                "light": {
                    "colors": { "ink": "#111827" },
                    "fonts": { "sans": ["Instrument Sans"] },
                    "textStyles": {
                        "body": {
                            "fontRole": "sans",
                            "size": 10.0,
                            "weight": 400,
                            "leading": 14.0,
                            "color": "ink"
                        }
                    },
                    "tableStyles": {}
                }
            },
            "defaultTheme": "light",
            "pages": [
                {
                    "type": "page",
                    "id": "p1",
                    "root": {
                        "type": "stack",
                        "children": [
                            { "node": { "type": "box", "id": "hdr", "width": 40.0, "height": 20.0 } },
                            { "node": { "type": "box", "id": "a", "width": 40.0, "height": 20.0 } },
                            { "node": { "type": "box", "id": "b", "width": 40.0, "height": 20.0 } },
                            { "node": { "type": "box", "id": "only-from", "width": 40.0, "height": 20.0 } }
                        ]
                    }
                },
                {
                    "type": "page",
                    "id": "p2",
                    "root": {
                        "type": "stack",
                        "children": [
                            { "node": { "type": "box", "id": "hdr", "width": 40.0, "height": 20.0 } },
                            { "node": { "type": "box", "id": "b", "width": 40.0, "height": 20.0 } },
                            { "node": { "type": "box", "id": "a", "width": 40.0, "height": 20.0 } },
                            { "node": { "type": "box", "id": "only-to", "width": 40.0, "height": 20.0 } }
                        ]
                    }
                }
            ]
        });

        let compiled = compile(&spec.to_string(), &fonts, &images).unwrap();
        let doc = compiled.doc();

        // 1. Empty fast path returns zero-capacity default.
        let empty = validate_morph_overrides(doc, 0, 1, &[], &[]).unwrap();
        assert_eq!(empty, ValidatedMorphOverrides::default());
        assert_eq!(empty.excluded_from.capacity(), 0);
        assert_eq!(empty.excluded_to.capacity(), 0);
        assert_eq!(empty.explicit_pairs.capacity(), 0);

        // 2. Valid one-sided and two-sided excludes + cross-ID / swap / self pairs canonicalize cleanly.
        let valid_a = validate_morph_overrides(
            doc,
            0,
            1,
            &[
                "only-to".to_owned(),
                "hdr".to_owned(),
                "only-from".to_owned(),
            ],
            &[
                MorphPair {
                    from: "b".to_owned(),
                    to: "a".to_owned(),
                },
                MorphPair {
                    from: "a".to_owned(),
                    to: "b".to_owned(),
                },
            ],
        )
        .unwrap();
        let valid_b = validate_morph_overrides(
            doc,
            0,
            1,
            &[
                "hdr".to_owned(),
                "only-from".to_owned(),
                "only-to".to_owned(),
            ],
            &[
                MorphPair {
                    from: "a".to_owned(),
                    to: "b".to_owned(),
                },
                MorphPair {
                    from: "b".to_owned(),
                    to: "a".to_owned(),
                },
            ],
        )
        .unwrap();
        assert_eq!(valid_a, valid_b);
        assert_eq!(valid_a.excluded_from.len(), 2);
        assert_eq!(valid_a.excluded_to.len(), 2);
        assert_eq!(valid_a.explicit_pairs.len(), 2);

        let hdr_from = doc.pages[0].node_by_element_id["hdr"];
        let only_from = doc.pages[0].node_by_element_id["only-from"];
        let a_from = doc.pages[0].node_by_element_id["a"];
        let hdr_to = doc.pages[1].node_by_element_id["hdr"];
        let only_to = doc.pages[1].node_by_element_id["only-to"];
        let b_to = doc.pages[1].node_by_element_id["b"];
        assert!(valid_a.is_excluded_from(hdr_from));
        assert!(valid_a.is_excluded_from(only_from));
        assert!(!valid_a.is_excluded_from(a_from));
        assert!(valid_a.is_excluded_to(hdr_to));
        assert!(valid_a.is_excluded_to(only_to));
        assert!(!valid_a.is_excluded_to(b_to));

        // Idempotent self-pair and chain are valid.
        let self_pair = validate_morph_overrides(
            doc,
            0,
            1,
            &[],
            &[MorphPair {
                from: "a".to_owned(),
                to: "a".to_owned(),
            }],
        )
        .unwrap();
        assert_eq!(self_pair.explicit_pairs.len(), 1);

        let chain = validate_morph_overrides(
            doc,
            0,
            1,
            &[],
            &[
                MorphPair {
                    from: "a".to_owned(),
                    to: "b".to_owned(),
                },
                MorphPair {
                    from: "b".to_owned(),
                    to: "only-to".to_owned(),
                },
            ],
        )
        .unwrap();
        assert_eq!(chain.explicit_pairs.len(), 2);

        // 3. Stage A & Stage B rejections all fail with InvalidFrameState.
        let assert_invalid = |label: &str, f: usize, t: usize, ex: &[String], pr: &[MorphPair]| {
            let err = validate_morph_overrides(doc, f, t, ex, pr)
                .expect_err(&format!("expected InvalidFrameState for {label}"));
            assert_eq!(err.code(), ErrorCode::InvalidFrameState, "{label}: {err}");
        };

        assert_invalid("empty exclude", 0, 1, &[String::new()], &[]);
        assert_invalid("whitespace exclude", 0, 1, &["  \t ".to_owned()], &[]);
        assert_invalid("control char exclude", 0, 1, &["a\nb".to_owned()], &[]);
        assert_invalid(
            "C1 control char exclude",
            0,
            1,
            &["a\u{0085}b".to_owned()],
            &[],
        );
        assert_invalid(
            "duplicate exclude",
            0,
            1,
            &["hdr".to_owned(), "hdr".to_owned()],
            &[],
        );
        assert_invalid(
            "empty pair.from",
            0,
            1,
            &[],
            &[MorphPair {
                from: String::new(),
                to: "a".to_owned(),
            }],
        );
        assert_invalid(
            "whitespace pair.to",
            0,
            1,
            &[],
            &[MorphPair {
                from: "a".to_owned(),
                to: "   ".to_owned(),
            }],
        );
        assert_invalid(
            "control char pair.from",
            0,
            1,
            &[],
            &[MorphPair {
                from: "a\0".to_owned(),
                to: "b".to_owned(),
            }],
        );
        assert_invalid(
            "exclude intersects pair.from",
            0,
            1,
            &["a".to_owned()],
            &[MorphPair {
                from: "a".to_owned(),
                to: "b".to_owned(),
            }],
        );
        assert_invalid(
            "exclude intersects pair.to",
            0,
            1,
            &["b".to_owned()],
            &[MorphPair {
                from: "a".to_owned(),
                to: "b".to_owned(),
            }],
        );
        assert_invalid(
            "duplicate pair.from",
            0,
            1,
            &[],
            &[
                MorphPair {
                    from: "a".to_owned(),
                    to: "b".to_owned(),
                },
                MorphPair {
                    from: "a".to_owned(),
                    to: "only-to".to_owned(),
                },
            ],
        );
        assert_invalid(
            "duplicate pair.to",
            0,
            1,
            &[],
            &[
                MorphPair {
                    from: "a".to_owned(),
                    to: "b".to_owned(),
                },
                MorphPair {
                    from: "only-from".to_owned(),
                    to: "b".to_owned(),
                },
            ],
        );
        assert_invalid(
            "exclude missing on both pages",
            0,
            1,
            &["missing".to_owned()],
            &[],
        );
        assert_invalid(
            "pair.from missing on from_page",
            0,
            1,
            &[],
            &[MorphPair {
                from: "only-to".to_owned(),
                to: "b".to_owned(),
            }],
        );
        assert_invalid(
            "pair.to missing on to_page",
            0,
            1,
            &[],
            &[MorphPair {
                from: "a".to_owned(),
                to: "only-from".to_owned(),
            }],
        );
        assert_invalid("from_idx out of bounds", 9, 1, &["hdr".to_owned()], &[]);
        assert_invalid("to_idx out of bounds", 0, 9, &["hdr".to_owned()], &[]);
    }
}
