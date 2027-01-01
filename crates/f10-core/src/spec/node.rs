//! Canonical layout node, inline run, and shared alignment/style DTOs.

use serde::{Deserialize, Serialize};

use crate::spec::chart::ChartNodeSpec;
use crate::spec::color::FillSpec;
use crate::spec::table::TableSpec;

/// Cross-axis or box child alignment.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Align {
    #[default]
    Start,
    Center,
    End,
    Stretch,
}

/// Horizontal text alignment (`start | center | end`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TextAlign {
    #[default]
    Start,
    Center,
    End,
}

/// Main-axis distribution inside `stack` and `row`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Justify {
    #[default]
    Start,
    Center,
    End,
    SpaceBetween,
}

/// Explicit axis direction for `rule` leaves.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Direction {
    Horizontal,
    Vertical,
}

/// Line pattern for `box` strokes and `rule` leaves.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum StrokeStyle {
    #[default]
    Solid,
    Dashed,
    Dotted,
}

/// Endpoint arrowhead style for `rule` leaves and diagram connectors.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ArrowHead {
    #[default]
    None,
    Triangle,
}

/// Resolved arrowhead geometry in PostScript points (`pt`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct ArrowDimensions {
    pub length: f64,
    pub width: f64,
}

impl ArrowHead {
    pub(crate) const fn is_none(&self) -> bool {
        match self {
            Self::None => true,
            Self::Triangle => false,
        }
    }

    /// `None => None`; `Triangle => base = stroke_weight_pt.max(2.0), length = 3.0 * base, width = 2.8 * base`.
    pub(crate) fn dimensions(self, stroke_weight_pt: f64) -> Option<ArrowDimensions> {
        match self {
            Self::None => None,
            Self::Triangle => {
                let base = stroke_weight_pt.max(2.0);
                Some(ArrowDimensions {
                    length: 3.0 * base,
                    width: 2.8 * base,
                })
            }
        }
    }
}

/// Canonical 4-side edge insets in PostScript points (`pt`).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EdgesSpec {
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
    pub left: f32,
}

/// Single side stroke definition on a `box`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct StrokeSideSpec {
    pub weight: f32,
    pub color: String,
    #[serde(default)]
    pub style: StrokeStyle,
}

/// Canonical 4-side `box` stroke specification.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BoxStrokeSpec {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub top: Option<StrokeSideSpec>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub right: Option<StrokeSideSpec>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bottom: Option<StrokeSideSpec>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub left: Option<StrokeSideSpec>,
}

/// Parent-slot sizing mode inside `stack` and `row`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
pub enum SlotSizeSpec {
    Auto {},
    Flex { weight: f32 },
}

impl Default for SlotSizeSpec {
    fn default() -> Self {
        Self::Auto {}
    }
}

/// Slot wrapper combining parent-owned sizing with a child layout node.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FlexItemSpec {
    #[serde(default)]
    pub size: SlotSizeSpec,
    pub node: NodeSpec,
}

/// Column track sizing specification inside `grid` (`auto` columns are omitted in v1).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
pub enum GridColumnTrackSpec {
    Pt { value: f32 },
    Fr { weight: f32 },
}

/// Row track sizing specification inside `grid`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
pub enum GridRowTrackSpec {
    Pt { value: f32 },
    Fr { weight: f32 },
    Auto {},
}

const fn default_grid_span() -> u32 {
    1
}

/// Slot wrapper combining parent-owned 2D grid placement with a child layout node.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GridItemSpec {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub col: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub row: Option<u32>,
    #[serde(default = "default_grid_span")]
    pub col_span: u32,
    #[serde(default = "default_grid_span")]
    pub row_span: u32,
    pub node: NodeSpec,
}

/// Slot wrapper combining per-child alignment and edge insets with a child layout node inside `layer`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LayerItemSpec {
    #[serde(default)]
    pub align: Align,
    #[serde(default)]
    pub valign: Align,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub inset: Option<EdgesSpec>,
    pub node: NodeSpec,
}

/// Canonical layout AST node.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum NodeSpec {
    Box(BoxSpec),
    Stack(StackSpec),
    Row(RowSpec),
    Grid(GridSpec),
    Layer(LayerSpec),
    Diagram(DiagramSpec),
    Text(TextSpec),
    List(ListSpec),
    Table(TableSpec),
    Image(ImageSpec),
    Chart(ChartNodeSpec),
    Rule(RuleSpec),
}

const fn default_opacity() -> f32 {
    1.0
}

/// Surface and dimension owner container with optional single child.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BoxSpec {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub width: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub height: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_width: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub aspect: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub padding: Option<EdgesSpec>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fill: Option<FillSpec>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stroke: Option<BoxStrokeSpec>,
    #[serde(default)]
    pub radius: f32,
    #[serde(default)]
    pub clip: bool,
    #[serde(default = "default_opacity")]
    pub opacity: f32,
    #[serde(default)]
    pub align: Align,
    #[serde(default)]
    pub valign: Align,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub theme: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub anchor: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub child: Option<Box<NodeSpec>>,
}

/// Vertical 1D flow container.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct StackSpec {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    #[serde(default)]
    pub gap: f32,
    #[serde(default)]
    pub align: Align,
    #[serde(default)]
    pub justify: Justify,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    pub children: Vec<FlexItemSpec>,
}

/// Horizontal 1D flow container.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RowSpec {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    #[serde(default)]
    pub gap: f32,
    #[serde(default)]
    pub valign: Align,
    #[serde(default)]
    pub justify: Justify,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    pub children: Vec<FlexItemSpec>,
}

/// 2D track grid container.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GridSpec {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    pub columns: Vec<GridColumnTrackSpec>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rows: Option<Vec<GridRowTrackSpec>>,
    #[serde(default)]
    pub col_gap: f32,
    #[serde(default)]
    pub row_gap: f32,
    #[serde(default)]
    pub align: Align,
    #[serde(default)]
    pub valign: Align,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    pub children: Vec<GridItemSpec>,
}

/// Bounded-only Z-stack container.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LayerSpec {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    pub children: Vec<LayerItemSpec>,
}

/// Side of an anchored `box` where a diagram connector attaches.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PortSide {
    Top,
    Right,
    Bottom,
    Left,
}

impl PortSide {
    pub(crate) const fn as_str(self) -> &'static str {
        match self {
            Self::Top => "top",
            Self::Right => "right",
            Self::Bottom => "bottom",
            Self::Left => "left",
        }
    }
}

/// Endpoint port referencing a lexically scoped `box.anchor`, side, and optional `[0, 1]` ratio.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PortSpec {
    pub anchor: String,
    pub side: PortSide,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub at: Option<f32>,
}

/// Bend split specification for opposite-side `elbow` connectors.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
pub enum ElbowBendSpec {
    Ratio { value: f32 },
    Offset { value: f32 },
}

/// Routing mode for a 1-to-1 `edge` connector.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
pub enum EdgeRouteSpec {
    Straight {},
    Elbow {
        #[serde(skip_serializing_if = "Option::is_none")]
        bend: Option<ElbowBendSpec>,
    },
    Corridor {
        clearance: f32,
    },
}

impl Default for EdgeRouteSpec {
    fn default() -> Self {
        Self::Straight {}
    }
}

/// Signed 2D point offset in PostScript points (`pt`) for connector labels.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OffsetSpec {
    pub x: f32,
    pub y: f32,
}

const fn default_connector_label_at() -> f32 {
    0.5
}

/// Composable node label placed along a diagram connector path.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConnectorLabelSpec {
    pub node: NodeSpec,
    #[serde(default = "default_connector_label_at")]
    pub at: f32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub segment: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub offset: Option<OffsetSpec>,
}

/// 1-to-1 directed edge connector between two anchored `box` ports.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EdgeConnectorSpec {
    pub from: PortSpec,
    pub to: PortSpec,
    #[serde(default)]
    pub route: EdgeRouteSpec,
    pub stroke: StrokeSideSpec,
    #[serde(default, skip_serializing_if = "ArrowHead::is_none")]
    pub start_arrow: ArrowHead,
    #[serde(default, skip_serializing_if = "ArrowHead::is_none")]
    pub end_arrow: ArrowHead,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub labels: Vec<ConnectorLabelSpec>,
}

/// Single branch target on a 1-to-N / N-to-1 `bus` connector.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BusBranchSpec {
    pub to: PortSpec,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub labels: Vec<ConnectorLabelSpec>,
}

/// Orthogonal 1-to-N fan-out or N-to-1 fan-in bus connector sharing one trunk and crossbar.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BusConnectorSpec {
    pub from: PortSpec,
    pub branches: Vec<BusBranchSpec>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bend: Option<ElbowBendSpec>,
    pub stroke: StrokeSideSpec,
    #[serde(default, skip_serializing_if = "ArrowHead::is_none")]
    pub start_arrow: ArrowHead,
    #[serde(default, skip_serializing_if = "ArrowHead::is_none")]
    pub end_arrow: ArrowHead,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub labels: Vec<ConnectorLabelSpec>,
}

/// Tagged connector specification inside `DiagramSpec.connectors`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum ConnectorSpec {
    Edge(EdgeConnectorSpec),
    Bus(BusConnectorSpec),
}

/// Identity pass-through layout container owning scoped anchors and post-layout connectors.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DiagramSpec {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    pub child: Box<NodeSpec>,
    pub connectors: Vec<ConnectorSpec>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
}

/// Styled rich-text leaf.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TextSpec {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    pub text_style: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    #[serde(default)]
    pub align: TextAlign,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    pub runs: Vec<InlineSpec>,
}

const fn default_number_start() -> u32 {
    1
}

fn default_number_suffix() -> String {
    ".".to_owned()
}

/// Marker configuration for `list` leaves.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
pub enum ListMarkerSpec {
    Disc {
        size: f32,
    },
    Square {
        size: f32,
    },
    Dash {
        width: f32,
        thickness: f32,
    },
    Number {
        #[serde(default = "default_number_start")]
        start: u32,
        #[serde(default = "default_number_suffix")]
        suffix: String,
    },
}

/// Recursive item entry inside a `list` leaf.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ListItemSpec {
    pub runs: Vec<InlineSpec>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub children: Vec<ListItemSpec>,
}

/// Structured bulleted or numbered list leaf.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ListSpec {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    pub text_style: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    pub marker: ListMarkerSpec,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub marker_color: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub marker_text_style: Option<String>,
    pub indent: f32,
    pub sub_indent: f32,
    #[serde(default)]
    pub item_gap: f32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    pub items: Vec<ListItemSpec>,
}

/// Fit mode for `image` leaves inside their resolved slot.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ImageFit {
    #[default]
    Contain,
    Cover,
    Fill,
}

/// Raster (`png`, `jpg`, `webp`) or vector (`svg`) media leaf.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ImageSpec {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    pub key: String,
    #[serde(default)]
    pub fit: ImageFit,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
}

/// Explicit horizontal or vertical divider leaf.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RuleSpec {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    pub direction: Direction,
    pub weight: f32,
    pub color: String,
    #[serde(default)]
    pub style: StrokeStyle,
    #[serde(default, skip_serializing_if = "ArrowHead::is_none")]
    pub start_arrow: ArrowHead,
    #[serde(default, skip_serializing_if = "ArrowHead::is_none")]
    pub end_arrow: ArrowHead,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
}

/// Inline run inside `text` leaves.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
pub enum InlineSpec {
    Text {
        text: String,
    },
    Strong {
        runs: Vec<InlineSpec>,
    },
    Emph {
        runs: Vec<InlineSpec>,
    },
    Sup {
        runs: Vec<InlineSpec>,
    },
    Link {
        href: String,
        runs: Vec<InlineSpec>,
    },
    Span {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        id: Option<String>,
        #[serde(default)]
        style: SpanStyleSpec,
        runs: Vec<InlineSpec>,
    },
    PageNumber {},
    TotalPages {},
    #[serde(rename_all = "camelCase")]
    PageRef {
        target_id: String,
    },
}

/// Optional base `textStyle` (7 inline axes + lexical `strong`/`link` context; ignores `leading`)
/// plus per-axis inline overrides for `InlineSpec::Span`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SpanStyleSpec {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text_style: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub font_role: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub weight: Option<u16>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub italic: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub letter_spacing: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tnum: Option<bool>,
}
