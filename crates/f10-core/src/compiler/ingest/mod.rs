//! Pass 1 ingest output: validated, `NodeId`-indexed internal AST.

pub(crate) mod chart;
pub(crate) mod table;
mod url;
mod validate;

#[cfg(test)]
pub(crate) use validate::PageSpanRegistry;

#[cfg(test)]
mod tests;

use std::num::NonZeroU32;

use indexmap::IndexMap;

use crate::compiler::ingest::chart::{ValidatedChart, ValidatedChartTheme};
use crate::compiler::ingest::table::{ValidatedTable, ValidatedTableStyle};
use crate::error::F10Error;
use crate::geometry::{Pt, Size};
use crate::id::NodeId;
use crate::spec::{
    Align, AnchorId, ArrowHead, AssetKey, ColorId, ColorSpec, Direction, DocumentSpec, ElementId,
    FontRoleId, ImageFit, Justify, PageId, PortSide, Rgba, SpanId, StrokeStyle, TableStyleId,
    TextAlign, TextStyleId, ThemeId,
};

/// Parses canonical `DocumentSpec` JSON and validates all Pass 1 invariants.
pub(crate) fn ingest_json(json: &str) -> Result<ValidatedDocument, F10Error> {
    let spec: DocumentSpec = serde_json::from_str(json).map_err(|err| F10Error::InvalidJson {
        message: err.to_string(),
    })?;
    validate_document(&spec)
}

/// Validates a canonical `DocumentSpec` and lowers it into a `NodeId`-indexed arena.
pub(crate) fn validate_document(spec: &DocumentSpec) -> Result<ValidatedDocument, F10Error> {
    validate::validate_document(spec)
}

/// Validated Pass 1 document with dense pre-order `NodeId` arena.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ValidatedDocument {
    pub metadata: ValidatedMetadata,
    pub default_page_size: Size,
    pub themes: IndexMap<ThemeId, ValidatedTheme>,
    pub default_theme: ThemeId,
    pub pages: Vec<ValidatedPage>,
    pub page_index_by_id: IndexMap<PageId, usize>,
    pub(crate) nodes: Vec<IndexedNode>,
}

impl ValidatedDocument {
    pub(super) fn new(
        metadata: ValidatedMetadata,
        default_page_size: Size,
        themes: IndexMap<ThemeId, ValidatedTheme>,
        default_theme: ThemeId,
        pages: Vec<ValidatedPage>,
        page_index_by_id: IndexMap<PageId, usize>,
        nodes: Vec<IndexedNode>,
    ) -> Self {
        Self {
            metadata,
            default_page_size,
            themes,
            default_theme,
            pages,
            page_index_by_id,
            nodes,
        }
    }

    #[cfg(test)]
    pub(crate) fn nodes(&self) -> &[IndexedNode] {
        &self.nodes
    }

    #[cfg(test)]
    pub(crate) fn node(&self, id: NodeId) -> Option<&IndexedNode> {
        self.nodes.get(id.as_usize())
    }

    #[cfg(test)]
    pub(crate) fn node_count(&self) -> usize {
        self.nodes.len()
    }
}

/// Validated deterministic document metadata (blank optional fields normalized to `None`; blank keywords omitted).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct ValidatedMetadata {
    pub title: Option<String>,
    pub author: Option<String>,
    pub subject: Option<String>,
    pub keywords: Vec<String>,
}

/// Validated theme entry with parsed RGBA colors, non-empty font stacks, text styles, table styles, and optional chart theme.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ValidatedTheme {
    pub colors: IndexMap<ColorId, Rgba>,
    pub fonts: IndexMap<FontRoleId, Vec<String>>,
    pub text_styles: IndexMap<TextStyleId, ValidatedTextStyle>,
    pub table_styles: IndexMap<TableStyleId, ValidatedTableStyle>,
    pub chart: Option<ValidatedChartTheme>,
}

/// Validated named text style.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ValidatedTextStyle {
    pub font_role: FontRoleId,
    pub size: Pt,
    pub weight: u16,
    pub italic: bool,
    pub leading: Pt,
    pub letter_spacing: Pt,
    pub color: ColorSpec,
    pub strong_weight: Option<u16>,
    pub strong_color: Option<ColorSpec>,
    pub link_color: Option<ColorSpec>,
    pub link_underline: bool,
    pub tnum: bool,
}

/// Validated single-spread page with resolved dimensions and active theme.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ValidatedPage {
    pub id: Option<PageId>,
    pub size: Size,
    pub fill: Option<ValidatedFill>,
    pub page_number: Option<String>,
    pub bookmark: Option<String>,
    pub active_theme: ThemeId,
    pub root: Option<NodeId>,
    pub node_by_element_id: IndexMap<ElementId, NodeId>,
}

/// Validated fill surface (`Solid` or normalized `LinearGradient`).
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum ValidatedFill {
    Solid(ColorSpec),
    LinearGradient {
        start: ValidatedGradientPoint,
        end: ValidatedGradientPoint,
        stops: Vec<ValidatedGradientStop>,
    },
}

/// Validated normalized gradient point (`x`, `y` in `0.0..=1.0`, `-0.0` normalized).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct ValidatedGradientPoint {
    pub x: f32,
    pub y: f32,
}

/// Validated gradient color stop (`offset` in `0.0..=1.0`, monotonic non-decreasing).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ValidatedGradientStop {
    pub offset: f32,
    pub color: ColorSpec,
}

/// Dense arena entry carrying pre-order `NodeId`, source location, active theme, and payload.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct IndexedNode {
    pub id: NodeId,
    pub element_id: Option<ElementId>,
    pub page_index: usize,
    pub ast_path: String,
    pub label: Option<String>,
    pub active_theme: ThemeId,
    pub kind: ValidatedNode,
}

/// Validated layout AST node payload.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum ValidatedNode {
    Box(ValidatedBox),
    Stack(ValidatedStack),
    Row(ValidatedRow),
    Grid(ValidatedGrid),
    Layer(ValidatedLayer),
    Diagram(ValidatedDiagram),
    Text(ValidatedText),
    List(ValidatedList),
    Table(ValidatedTable),
    Image(ValidatedImage),
    Chart(Box<ValidatedChart>),
    Rule(ValidatedRule),
}

/// Validated 4-side edge insets in non-negative `Pt`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct ValidatedEdges {
    pub top: Pt,
    pub right: Pt,
    pub bottom: Pt,
    pub left: Pt,
}

impl ValidatedEdges {
    pub const ZERO: Self = Self {
        top: Pt::ZERO,
        right: Pt::ZERO,
        bottom: Pt::ZERO,
        left: Pt::ZERO,
    };
}

/// Validated single-side stroke definition.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) struct ValidatedStrokeSide {
    pub weight: Pt,
    pub color: ColorSpec,
    pub style: StrokeStyle,
}

/// Validated 4-side stroke table when at least one side differs or is omitted.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) struct ValidatedBoxStrokeSides {
    pub top: Option<ValidatedStrokeSide>,
    pub right: Option<ValidatedStrokeSide>,
    pub bottom: Option<ValidatedStrokeSide>,
    pub left: Option<ValidatedStrokeSide>,
}

/// Normalized `box` stroke classification (`Uniform` permits `radius > 0`; `PerSide` requires `radius == 0`).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) enum ValidatedBoxStroke {
    Uniform(ValidatedStrokeSide),
    PerSide(ValidatedBoxStrokeSides),
}

/// Validated `box` container.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ValidatedBox {
    pub width: Option<Pt>,
    pub height: Option<Pt>,
    pub max_width: Option<Pt>,
    pub aspect: Option<f32>,
    pub padding: ValidatedEdges,
    pub fill: Option<ValidatedFill>,
    pub stroke: Option<ValidatedBoxStroke>,
    pub radius: Pt,
    pub clip: bool,
    pub opacity: f32,
    pub align: Align,
    pub valign: Align,
    pub theme: Option<ThemeId>,
    pub anchor: Option<AnchorId>,
    pub child: Option<NodeId>,
}

/// Validated parent-slot sizing inside `stack` / `row`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum ValidatedSlotSize {
    Auto,
    Flex(f32),
}

impl ValidatedSlotSize {
    pub(crate) const fn is_auto(self) -> bool {
        match self {
            Self::Auto => true,
            Self::Flex(_) => false,
        }
    }

    pub(crate) const fn is_flexible(self) -> bool {
        match self {
            Self::Flex(_) => true,
            Self::Auto => false,
        }
    }

    pub(crate) const fn flex_weight(self) -> Option<f32> {
        match self {
            Self::Flex(weight) => Some(weight),
            Self::Auto => None,
        }
    }
}

/// Validated flex slot referencing a child `NodeId`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct ValidatedFlexItem {
    pub size: ValidatedSlotSize,
    pub node: NodeId,
}

/// Validated vertical `stack` container.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ValidatedStack {
    pub gap: Pt,
    pub align: Align,
    pub justify: Justify,
    pub children: Vec<ValidatedFlexItem>,
}

/// Validated horizontal `row` container.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ValidatedRow {
    pub gap: Pt,
    pub valign: Align,
    pub justify: Justify,
    pub children: Vec<ValidatedFlexItem>,
}

/// Validated column track inside `grid`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum ValidatedColumnTrack {
    Pt(Pt),
    Fr(f32),
}

impl ValidatedColumnTrack {
    pub(crate) const fn is_flexible(self) -> bool {
        match self {
            Self::Fr(_) => true,
            Self::Pt(_) => false,
        }
    }
}

/// Validated row track inside `grid`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum ValidatedRowTrack {
    Pt(Pt),
    Fr(f32),
    Auto,
}

impl ValidatedRowTrack {
    pub(crate) const fn is_auto(self) -> bool {
        match self {
            Self::Auto => true,
            Self::Pt(_) | Self::Fr(_) => false,
        }
    }

    pub(crate) const fn is_flexible(self) -> bool {
        match self {
            Self::Fr(_) => true,
            Self::Pt(_) | Self::Auto => false,
        }
    }
}

/// Validated pinned item inside `grid`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ValidatedPinnedGridItem {
    pub col: u32,
    pub row: u32,
    pub col_span: NonZeroU32,
    pub row_span: NonZeroU32,
    pub node: NodeId,
}

/// Validated auto-placed item inside `grid` (`row_span == 1` statically enforced).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ValidatedAutoGridItem {
    pub col_span: NonZeroU32,
    pub node: NodeId,
}

/// Statically typed `grid` placement mode (all-pinned XOR all-auto).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ValidatedGridItems {
    Pinned(Vec<ValidatedPinnedGridItem>),
    Auto(Vec<ValidatedAutoGridItem>),
}

/// Validated 2D `grid` container.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ValidatedGrid {
    pub columns: Vec<ValidatedColumnTrack>,
    pub rows: Option<Vec<ValidatedRowTrack>>,
    pub col_gap: Pt,
    pub row_gap: Pt,
    pub align: Align,
    pub valign: Align,
    pub items: ValidatedGridItems,
}

/// Validated bounded-only `layer` container.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ValidatedLayer {
    pub children: Vec<ValidatedLayerItem>,
}

/// Validated slot entry inside `layer`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ValidatedLayerItem {
    pub align: Align,
    pub valign: Align,
    pub inset: ValidatedEdges,
    pub node: NodeId,
}

/// Validated connector port pre-resolved to its target anchored `box` `NodeId`.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ValidatedPort {
    pub anchor: AnchorId,
    pub target_node: NodeId,
    pub side: PortSide,
    pub at: Option<f32>,
}

/// Validated bend split for opposite-side `elbow` connectors.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum ValidatedElbowBend {
    Ratio(f32),
    Offset(Pt),
}

/// Validated routing mode for a 1-to-1 `edge` connector.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum ValidatedEdgeRoute {
    Straight,
    ElbowPerpendicular,
    ElbowOpposite(ValidatedElbowBend),
    Corridor { clearance: Pt },
}

impl ValidatedEdgeRoute {
    /// Returns the number of uncollapsed logical segments for this route (`1`, `2`, or `3`).
    pub(crate) const fn logical_segment_count(self) -> u32 {
        match self {
            Self::Straight => 1,
            Self::ElbowPerpendicular => 2,
            Self::ElbowOpposite(_) | Self::Corridor { .. } => 3,
        }
    }
}

/// Validated composable label attached along a connector's logical polyline.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct ValidatedConnectorLabel {
    pub node: NodeId,
    pub at: f32,
    pub segment: Option<u32>,
    pub offset_x: Pt,
    pub offset_y: Pt,
}

/// Validated 1-to-1 edge connector.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ValidatedEdgeConnector {
    pub from: ValidatedPort,
    pub to: ValidatedPort,
    pub route: ValidatedEdgeRoute,
    pub stroke: ValidatedStrokeSide,
    pub start_arrow: ArrowHead,
    pub end_arrow: ArrowHead,
    pub labels: Vec<ValidatedConnectorLabel>,
}

/// Validated single branch on a `bus` connector.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ValidatedBusBranch {
    pub to: ValidatedPort,
    pub labels: Vec<ValidatedConnectorLabel>,
}

/// Validated 1-to-N / N-to-1 orthogonal bus connector.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ValidatedBusConnector {
    pub from: ValidatedPort,
    pub branches: Vec<ValidatedBusBranch>,
    pub bend: ValidatedElbowBend,
    pub stroke: ValidatedStrokeSide,
    pub start_arrow: ArrowHead,
    pub end_arrow: ArrowHead,
    pub labels: Vec<ValidatedConnectorLabel>,
}

/// Validated connector inside a `diagram`.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum ValidatedConnector {
    Edge(ValidatedEdgeConnector),
    Bus(ValidatedBusConnector),
}

/// Validated `diagram` pass-through container with pre-resolved lexical anchors and connectors.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ValidatedDiagram {
    pub child: NodeId,
    pub anchors: IndexMap<AnchorId, NodeId>,
    pub connectors: Vec<ValidatedConnector>,
}

/// Validated link destination shared across Pass 1, Pass 2, and Pass 4.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) enum ValidatedLinkTarget {
    External(String),
    InternalPage {
        target_id: PageId,
        target_page_index: usize,
    },
}

/// Validated `text` leaf.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ValidatedText {
    pub text_style: TextStyleId,
    pub color: Option<ColorSpec>,
    pub align: TextAlign,
    pub runs: Vec<ValidatedInline>,
}

/// Validated optional base `textStyle` plus per-axis inline overrides for `ValidatedInline::Span`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ValidatedSpanStyle {
    pub text_style: Option<TextStyleId>,
    pub font_role: Option<FontRoleId>,
    pub size: Option<Pt>,
    pub weight: Option<u16>,
    pub italic: Option<bool>,
    pub letter_spacing: Option<Pt>,
    pub color: Option<ColorSpec>,
    pub tnum: Option<bool>,
}

/// Validated inline run with pre-resolved `PageRef.target_page_index` and internal page link targets.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ValidatedInline {
    Text(String),
    Strong(Vec<ValidatedInline>),
    Emph(Vec<ValidatedInline>),
    Sup(Vec<ValidatedInline>),
    Link {
        target: ValidatedLinkTarget,
        runs: Vec<ValidatedInline>,
    },
    Span {
        id: Option<SpanId>,
        style: ValidatedSpanStyle,
        runs: Vec<ValidatedInline>,
    },
    PageNumber,
    TotalPages,
    PageRef {
        target_id: PageId,
        target_page_index: usize,
    },
}

/// Validated marker configuration for `list` leaves.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ValidatedListMarker {
    Disc { size: Pt },
    Square { size: Pt },
    Dash { width: Pt, thickness: Pt },
    Number { start: NonZeroU32, suffix: String },
}

/// Validated recursive item entry inside a `list` leaf.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ValidatedListItem {
    pub runs: Vec<ValidatedInline>,
    pub children: Vec<ValidatedListItem>,
}

/// Validated `list` leaf.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ValidatedList {
    pub text_style: TextStyleId,
    pub color: Option<ColorSpec>,
    pub marker: ValidatedListMarker,
    pub marker_color: Option<ColorSpec>,
    pub marker_text_style: Option<TextStyleId>,
    pub indent: Pt,
    pub sub_indent: Pt,
    pub item_gap: Pt,
    pub items: Vec<ValidatedListItem>,
}

/// Validated `image` leaf.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ValidatedImage {
    pub key: AssetKey,
    pub fit: ImageFit,
}

/// Validated `rule` divider leaf.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ValidatedRule {
    pub direction: Direction,
    pub weight: Pt,
    pub color: ColorSpec,
    pub style: StrokeStyle,
    pub start_arrow: ArrowHead,
    pub end_arrow: ArrowHead,
}
