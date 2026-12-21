//! Pass 2 bind & hydrate output: theme-free, token-free, font-validated IR.

mod chart;
mod hydrate;
pub(crate) mod table;

#[cfg(test)]
mod tests;

use std::num::NonZeroU32;
use std::sync::Arc;

use indexmap::IndexMap;

use crate::charts::{ChartRenderSpec, ChartTheme};
use crate::compiler::bind::table::{BoundTable, BoundTableStyle};
use crate::compiler::ingest::{
    ValidatedBusBranch, ValidatedConnectorLabel, ValidatedDocument, ValidatedEdgeRoute,
    ValidatedEdges, ValidatedElbowBend, ValidatedGradientPoint, ValidatedGrid, ValidatedLayer,
    ValidatedLinkTarget, ValidatedMetadata, ValidatedPort, ValidatedRow, ValidatedStack,
};
use crate::error::F10Error;
use crate::fonts::FontSet;
use crate::geometry::{Pt, Size};
use crate::id::{FontFaceId, NodeId};
#[cfg(any(feature = "pptx", feature = "raster", test))]
use crate::images::ImageBytes;
use crate::images::{DecodedImagePayload, ImageAssets, ImageFormat};
use crate::spec::{
    Align, AnchorId, ArrowHead, AssetKey, ColorId, Direction, ElementId, FontRoleId, ImageFit,
    PageId, Rgba, SpanId, StrokeStyle, TableStyleId, TextAlign, TextStyleId, ThemeId,
};

/// Binds static page tokens, scoped theme surfaces, hermetic font stacks, image assets, and flat inline runs.
pub(crate) fn bind_document(
    doc: ValidatedDocument,
    fonts: &FontSet,
    images: &ImageAssets,
) -> Result<BoundDocument, F10Error> {
    hydrate::bind_document(doc, fonts, images)
}

/// Dense 0-based interned image asset identifier assigned in deterministic pre-order AST order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) struct ImageAssetId(u32);

impl ImageAssetId {
    pub(crate) const fn new(raw: u32) -> Self {
        Self(raw)
    }

    pub(crate) const fn as_usize(self) -> usize {
        self.0 as usize
    }
}

/// Decoded image asset interned once per referenced `AssetKey` in Pass 2.
#[derive(Debug, Clone)]
#[cfg_attr(test, derive(PartialEq))]
pub(crate) struct BoundImageAsset {
    pub key: AssetKey,
    pub format: ImageFormat,
    pub natural_width: f64,
    pub natural_height: f64,
    #[cfg(any(feature = "pptx", feature = "raster", test))]
    pub raw_bytes: ImageBytes,
    pub payload: DecodedImagePayload,
}

/// Dense 0-based interned font stack identifier assigned in first-seen deterministic order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) struct FontStackId(usize);

impl FontStackId {
    pub(crate) const fn new(raw: usize) -> Self {
        Self(raw)
    }

    pub(crate) const fn as_usize(self) -> usize {
        self.0
    }
}

/// Single hermetic font family resolved against `FontSet`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct BoundFontFamily {
    pub canonical_name: String,
    pub face_ids: Vec<FontFaceId>,
}

/// Ordered fallback sequence of resolved hermetic font families.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct BoundFontStack {
    pub families: Vec<BoundFontFamily>,
}

/// Bound Pass 2 document with resolved colors, static page tokens, interned font stacks, decoded images, and 1:1 `NodeId` arena.
#[derive(Debug, Clone)]
#[cfg_attr(test, derive(PartialEq))]
pub(crate) struct BoundDocument {
    pub metadata: ValidatedMetadata,
    #[cfg(test)]
    pub default_page_size: Size,
    #[cfg(any(feature = "pptx", test))]
    pub themes: IndexMap<ThemeId, BoundTheme>,
    #[cfg(any(feature = "pptx", test))]
    pub default_theme: ThemeId,
    pub pages: Vec<BoundPage>,
    pub page_index_by_id: IndexMap<PageId, usize>,
    font_stacks: Vec<BoundFontStack>,
    images: Vec<BoundImageAsset>,
    nodes: Vec<BoundIndexedNode>,
}

impl BoundDocument {
    pub(crate) fn font_stacks(&self) -> &[BoundFontStack] {
        &self.font_stacks
    }

    #[cfg(any(feature = "pptx", test))]
    pub(crate) fn font_stack(&self, id: FontStackId) -> Option<&BoundFontStack> {
        self.font_stacks.get(id.as_usize())
    }

    #[cfg(any(feature = "svg", test))]
    pub(crate) fn images(&self) -> &[BoundImageAsset] {
        &self.images
    }

    pub(crate) fn image(&self, id: ImageAssetId) -> Option<&BoundImageAsset> {
        self.images.get(id.as_usize())
    }

    pub(crate) fn nodes(&self) -> &[BoundIndexedNode] {
        &self.nodes
    }

    #[cfg(test)]
    pub(crate) fn nodes_mut(&mut self) -> &mut [BoundIndexedNode] {
        &mut self.nodes
    }

    pub(crate) fn node(&self, id: NodeId) -> Option<&BoundIndexedNode> {
        self.nodes.get(id.as_usize())
    }

    pub(crate) fn node_count(&self) -> usize {
        self.nodes.len()
    }

    /// Walks `parent` links upward from `node_id` (excluding `node_id` itself) and returns the nearest label.
    pub(crate) fn nearest_ancestor_label(&self, node_id: NodeId) -> Option<&str> {
        let mut current = self.node(node_id)?.parent?;
        if current == node_id {
            return None;
        }
        let max_steps = self.node_count();
        for _ in 0..max_steps {
            let ancestor = self.node(current)?;
            if let Some(label) = ancestor.label.as_deref() {
                return Some(label);
            }
            let next = ancestor.parent?;
            if next == current || next == node_id {
                return None;
            }
            current = next;
        }
        None
    }

    /// Walks `parent` links upward starting from `node_id` itself and returns the nearest `ElementId`.
    pub(crate) fn nearest_named_node_id(&self, node_id: NodeId) -> Option<&ElementId> {
        let mut current = node_id;
        let max_steps = self.node_count();
        for _ in 0..max_steps {
            let node = self.node(current)?;
            if let Some(elem_id) = node.element_id.as_ref() {
                return Some(elem_id);
            }
            let next = node.parent?;
            if next == current {
                return None;
            }
            current = next;
        }
        None
    }
}

/// Bound theme entry with concrete colors, interned font stacks, bound text styles, bound table styles, and optional chart theme.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct BoundTheme {
    pub colors: IndexMap<ColorId, Rgba>,
    pub fonts: IndexMap<FontRoleId, FontStackId>,
    pub text_styles: IndexMap<TextStyleId, BoundTextStyle>,
    pub table_styles: IndexMap<TableStyleId, BoundTableStyle>,
    pub chart: Option<Arc<ChartTheme>>,
}

/// Bound named text style with resolved `FontStackId` and concrete `Rgba` colors.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct BoundTextStyle {
    pub font_stack: FontStackId,
    pub size: Pt,
    pub weight: u16,
    pub italic: bool,
    pub leading: Pt,
    pub letter_spacing: Pt,
    pub color: Rgba,
    pub strong_weight: Option<u16>,
    pub strong_color: Option<Rgba>,
    pub link_color: Option<Rgba>,
    pub link_underline: bool,
    pub tnum: bool,
}

/// Owning text-bearing container for a named inline span (`BoundSpan`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum BoundSpanOwner {
    Text {
        node_id: NodeId,
    },
    ListItem {
        node_id: NodeId,
        item_index: usize,
    },
    TableCell {
        node_id: NodeId,
        raw_row_index: usize,
        cell_index: usize,
    },
}

/// Bound page-unique named inline span referencing UTF-8 byte range `byte_start..byte_end`
/// inside its owner's `ShapedParagraph.text`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct BoundSpan {
    pub id: SpanId,
    pub ast_path: String,
    pub owner: BoundSpanOwner,
    pub byte_start: usize,
    pub byte_end: usize,
}

/// Bound single-spread page with resolved printed `page_number`, optional `bookmark`, and concrete fill.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct BoundPage {
    pub id: Option<PageId>,
    pub size: Size,
    pub fill: Option<BoundFill>,
    pub page_number: String,
    pub bookmark: Option<String>,
    pub active_theme: ThemeId,
    pub root: Option<NodeId>,
    pub node_by_element_id: IndexMap<ElementId, NodeId>,
    pub spans: Vec<BoundSpan>,
    pub span_by_id: IndexMap<SpanId, usize>,
}

/// Bound linear gradient color stop with concrete `Rgba`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct BoundGradientStop {
    pub offset: f32,
    pub color: Rgba,
}

/// Bound fill surface (`Solid` or normalized `LinearGradient`) with concrete `Rgba` colors.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum BoundFill {
    Solid(Rgba),
    LinearGradient {
        start: ValidatedGradientPoint,
        end: ValidatedGradientPoint,
        stops: Vec<BoundGradientStop>,
    },
}

/// Bound single-side stroke definition with concrete `Rgba`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct BoundStrokeSide {
    pub weight: Pt,
    pub color: Rgba,
    pub style: StrokeStyle,
}

/// Bound 4-side stroke table preserving Pass 1 `PerSide` classification.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct BoundBoxStrokeSides {
    pub top: Option<BoundStrokeSide>,
    pub right: Option<BoundStrokeSide>,
    pub bottom: Option<BoundStrokeSide>,
    pub left: Option<BoundStrokeSide>,
}

/// Bound `box` stroke preserving `Uniform` vs `PerSide` classification from Pass 1.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum BoundBoxStroke {
    Uniform(BoundStrokeSide),
    PerSide(BoundBoxStrokeSides),
}

/// Dense arena entry preserving Pass 1 pre-order `NodeId`, page index, source metadata, and active theme.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct BoundIndexedNode {
    pub id: NodeId,
    pub element_id: Option<ElementId>,
    pub parent: Option<NodeId>,
    pub page_index: usize,
    pub ast_path: String,
    pub label: Option<String>,
    pub active_theme: ThemeId,
    pub kind: BoundNode,
}

/// Bound layout AST node payload.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum BoundNode {
    Box(BoundBox),
    Stack(ValidatedStack),
    Row(ValidatedRow),
    Grid(ValidatedGrid),
    Layer(ValidatedLayer),
    Diagram(BoundDiagram),
    Text(BoundText),
    List(BoundList),
    Table(BoundTable),
    Image(BoundImage),
    Chart(Box<BoundChart>),
    Rule(BoundRule),
}

impl BoundNode {
    /// Returns the canonical lowercase IR kind name for this bound node.
    pub(crate) const fn kind_str(&self) -> &'static str {
        match self {
            Self::Box(_) => "box",
            Self::Stack(_) => "stack",
            Self::Row(_) => "row",
            Self::Grid(_) => "grid",
            Self::Layer(_) => "layer",
            Self::Diagram(_) => "diagram",
            Self::Text(_) => "text",
            Self::List(_) => "list",
            Self::Table(_) => "table",
            Self::Image(_) => "image",
            Self::Chart(_) => "chart",
            Self::Rule(_) => "rule",
        }
    }
}

/// Bound 1-to-1 edge connector with concrete `Rgba` stroke color.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct BoundEdgeConnector {
    pub from: ValidatedPort,
    pub to: ValidatedPort,
    pub route: ValidatedEdgeRoute,
    pub stroke: BoundStrokeSide,
    pub start_arrow: ArrowHead,
    pub end_arrow: ArrowHead,
    pub labels: Vec<ValidatedConnectorLabel>,
}

/// Bound 1-to-N / N-to-1 orthogonal bus connector with concrete `Rgba` stroke color.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct BoundBusConnector {
    pub from: ValidatedPort,
    pub branches: Vec<ValidatedBusBranch>,
    pub bend: ValidatedElbowBend,
    pub stroke: BoundStrokeSide,
    pub start_arrow: ArrowHead,
    pub end_arrow: ArrowHead,
    pub labels: Vec<ValidatedConnectorLabel>,
}

/// Bound connector inside a `diagram`.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum BoundConnector {
    Edge(BoundEdgeConnector),
    Bus(BoundBusConnector),
}

/// Bound `diagram` pass-through container with lexical anchors and concrete connector strokes.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct BoundDiagram {
    pub child: NodeId,
    pub anchors: IndexMap<AnchorId, NodeId>,
    pub connectors: Vec<BoundConnector>,
}

/// Bound `chart` leaf pairing resolved theme (`Arc<ChartTheme>`) and preset specification.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct BoundChart {
    pub theme: Arc<ChartTheme>,
    pub spec: ChartRenderSpec,
}

/// Bound `image` leaf referencing an interned `BoundImageAsset`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct BoundImage {
    pub asset_id: ImageAssetId,
    pub fit: ImageFit,
}

/// Bound `box` container with concrete fill and stroke surfaces.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct BoundBox {
    pub width: Option<Pt>,
    pub height: Option<Pt>,
    pub max_width: Option<Pt>,
    pub aspect: Option<f32>,
    pub padding: ValidatedEdges,
    pub fill: Option<BoundFill>,
    pub stroke: Option<BoundBoxStroke>,
    pub radius: Pt,
    pub clip: bool,
    pub opacity: f32,
    pub align: Align,
    pub valign: Align,
    pub anchor: Option<AnchorId>,
    pub child: Option<NodeId>,
}

impl BoundBox {
    /// Returns per-side stroke weights as `(top, right, bottom, left)`.
    pub(crate) fn stroke_weights(&self) -> (Pt, Pt, Pt, Pt) {
        match self.stroke {
            None => (Pt::ZERO, Pt::ZERO, Pt::ZERO, Pt::ZERO),
            Some(BoundBoxStroke::Uniform(side)) => {
                (side.weight, side.weight, side.weight, side.weight)
            }
            Some(BoundBoxStroke::PerSide(sides)) => (
                sides.top.map_or(Pt::ZERO, |s| s.weight),
                sides.right.map_or(Pt::ZERO, |s| s.weight),
                sides.bottom.map_or(Pt::ZERO, |s| s.weight),
                sides.left.map_or(Pt::ZERO, |s| s.weight),
            ),
        }
    }

    /// Returns total border-box `(horizontal, vertical)` insets (`padding + stroke`) in `f64` pt.
    pub(crate) fn insets_f64(&self) -> (f64, f64) {
        let (stroke_top, stroke_right, stroke_bottom, stroke_left) = self.stroke_weights();
        let insets_w = f64::from(self.padding.left.get())
            + f64::from(stroke_left.get())
            + f64::from(self.padding.right.get())
            + f64::from(stroke_right.get());
        let insets_h = f64::from(self.padding.top.get())
            + f64::from(stroke_top.get())
            + f64::from(self.padding.bottom.get())
            + f64::from(stroke_bottom.get());
        (insets_w, insets_h)
    }

    /// Returns `true` when this box declares an explicit horizontal dimension (`width` or `aspect`).
    pub(crate) const fn has_explicit_width(&self) -> bool {
        self.width.is_some() || self.aspect.is_some()
    }

    /// Returns `true` when this box declares an explicit vertical dimension (`height` or `aspect`).
    pub(crate) const fn has_explicit_height(&self) -> bool {
        self.height.is_some() || self.aspect.is_some()
    }

    /// Returns `true` when this box paints a fill or stroke surface.
    pub(crate) const fn is_painted(&self) -> bool {
        self.fill.is_some() || self.stroke.is_some()
    }

    /// Returns `true` when this childless box paints a fill or stroke surface (visual leaf).
    pub(crate) const fn is_painted_leaf(&self) -> bool {
        self.child.is_none() && self.is_painted()
    }
}

/// Bound `rule` divider leaf with concrete `Rgba` color.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct BoundRule {
    pub direction: Direction,
    pub weight: Pt,
    pub color: Rgba,
    pub style: StrokeStyle,
    pub start_arrow: ArrowHead,
    pub end_arrow: ArrowHead,
}

/// Fully cascaded concrete inline run style consumed directly by Pass 3 text shaping.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct BoundRunStyle {
    pub font_stack: FontStackId,
    pub size: Pt,
    pub weight: u16,
    pub italic: bool,
    pub letter_spacing: Pt,
    pub color: Rgba,
    pub tnum: bool,
    pub underline: bool,
    pub superscript: bool,
}

/// Coalesced flat text run carrying concrete style and optional index into `BoundText.links`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct BoundTextRun {
    pub text: String,
    pub style: BoundRunStyle,
    pub link_index: Option<usize>,
}

/// Bound `text` leaf with preserved `base_style`, `leading`, coalesced flat runs, and lazily allocated per-link targets.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct BoundText {
    pub text_style: TextStyleId,
    pub base_style: BoundRunStyle,
    pub leading: Pt,
    pub align: TextAlign,
    pub runs: Vec<BoundTextRun>,
    pub links: Vec<ValidatedLinkTarget>,
}

/// Bound marker configuration for `list` leaves with resolved `Rgba` / `BoundRunStyle`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum BoundListMarker {
    Disc {
        size: Pt,
        color: Rgba,
    },
    Square {
        size: Pt,
        color: Rgba,
    },
    Dash {
        width: Pt,
        thickness: Pt,
        color: Rgba,
    },
    Number {
        start: NonZeroU32,
        suffix: String,
        style: BoundRunStyle,
        leading: Pt,
    },
}

/// Bound recursive item entry inside a `list` leaf with coalesced runs and per-item lazy link table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct BoundListItem {
    pub runs: Vec<BoundTextRun>,
    pub links: Vec<ValidatedLinkTarget>,
    pub children: Vec<BoundListItem>,
}

/// Bound `list` leaf with concrete base style, resolved marker, and recursively bound items.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct BoundList {
    pub text_style: TextStyleId,
    pub base_style: BoundRunStyle,
    pub leading: Pt,
    pub marker: BoundListMarker,
    pub indent: Pt,
    pub sub_indent: Pt,
    pub item_gap: Pt,
    pub items: Vec<BoundListItem>,
}
