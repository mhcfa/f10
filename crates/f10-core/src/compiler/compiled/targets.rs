//! Semantic target inventory extraction for `CompiledDocument::targets()`.

use std::num::NonZeroU32;

use indexmap::IndexMap;
use serde::Serialize;

use crate::charts::marks::{ChartMark, XyChartMark};
use crate::charts::{
    ChartPart, ChartPrimitive, ChartRenderSpec, ChartRole, ChartScene, ChartTag, ChartTarget,
    treemap_layout_ranks,
};
use crate::compiler::bind::table::{BoundTable, BoundTableCell, BoundTableRow, BoundTableRowKind};
use crate::compiler::bind::{
    BoundChart, BoundConnector, BoundDiagram, BoundDocument, BoundImage, BoundList, BoundListItem,
    BoundNode, BoundSpanOwner, BoundTextRun,
};
use crate::compiler::compiled::CompiledDocument;
use crate::compiler::ingest::ValidatedConnectorLabel;
use crate::compiler::inspect::chart::{
    bbox_to_positive_rect, collect_chart_target_bboxes, preshape_chart_scene, sankey_node_stage_map,
};
use crate::compiler::inspect::{
    laid_out_chart_scene, normalize_inline, resolve_bound_span_paragraph,
};
use crate::compiler::layout::table::LaidOutTableRow;
use crate::compiler::layout::{
    LaidOutDocument, LaidOutList, LaidOutListItem, LaidOutListMarker, LaidOutNode, LaidOutNodeKind,
};
use crate::fonts::FontSet;
use crate::geometry::{Point, Pt, Rect, Size};
use crate::id::NodeId;
use crate::images::{DecodedImagePayload, ImageFormat};
#[cfg(feature = "svg")]
use crate::images::{IndexedSvgElementKind, index_svg_elements, svg_element_page_rect};
use crate::spec::TableRowKind;
use crate::text::extract_span_rects;

/// Whole-document semantic target inventory returned unconditionally by `CompiledDocument::targets()`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DocumentTargets {
    pub pages: Vec<PageTargets>,
}

/// Page-unique named inline span descriptor (`InlineSpec::Span.id`) with post-shaping per-line rects.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SpanTargetInfo {
    pub id: String,
    pub ast_path: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub owner_node_id: Option<String>,
    pub text: String,
    pub rects: Vec<Rect>,
}

/// Per-page semantic target inventory ordered in deterministic AST pre-order.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PageTargets {
    pub page: NonZeroU32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub page_id: Option<String>,
    pub size: Size,
    pub nodes: Vec<NodeTargetInfo>,
    pub spans: Vec<SpanTargetInfo>,
}

/// Canonical lowercase node kind for an addressable `NodeTargetInfo`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum TargetNodeKind {
    Box,
    Stack,
    Row,
    Grid,
    Layer,
    Diagram,
    Text,
    List,
    Table,
    Image,
    Chart,
    Rule,
}

/// Addressable named node entry (`id` set on the node) with resolved geometry and optional sub-target inventory.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NodeTargetInfo {
    pub id: String,
    pub kind: TargetNodeKind,
    pub ast_path: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    pub rect: Rect,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail: Option<TargetNodeDetail>,
}

/// Composite sub-target detail attached to named `chart`, `table`, `list`, `diagram`, and `image` nodes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum TargetNodeDetail {
    Chart(ChartTargets),
    Table(TableTargets),
    List(ListTargets),
    Diagram(DiagramTargets),
    Image(ImageTargets),
}

/// Canonical lowercase image asset format reported on `ImageTargets`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum TargetImageFormat {
    Png,
    Jpeg,
    Webp,
    Svg,
}

/// Canonical lowercase renderable SVG element kind reported on `SvgElementTargetInfo`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum SvgElementKind {
    Group,
    Path,
    Text,
    Image,
}

/// Uniquely named renderable SVG element descriptor with viewport-clipped page-space `rect`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SvgElementTargetInfo {
    pub id: String,
    pub kind: SvgElementKind,
    pub rect: Rect,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parent_id: Option<String>,
}

/// Sub-target inventory for a named `image` node (`svg_elements` populated for SVG assets only).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImageTargets {
    pub format: TargetImageFormat,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub svg_elements: Option<Vec<SvgElementTargetInfo>>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub duplicate_svg_ids: Vec<String>,
}

/// Canonical camelCase mark kind across Cartesian and XY chart overlay marks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ChartMarkKind {
    ReferenceLine,
    CategoryLine,
    Band,
    PointMarker,
    Callout,
    GrowthArrow,
    LineOverlay,
}

/// Authored chart overlay mark descriptor in declaration order.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChartMarkTargetInfo {
    pub mark_index: usize,
    pub kind: ChartMarkKind,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
}

/// Authored Sankey stage descriptor pairing 0-based stage index, optional stage label, and ordered node IDs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SankeyStageTargetInfo {
    pub stage_index: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    pub node_ids: Vec<String>,
}

/// Single addressable chart sub-target entry with emitted shape/label flags and optional page-space bounding rect.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChartTargetEntry {
    pub target: ChartTarget,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    pub has_shape: bool,
    pub has_label: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub layout_order: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rect: Option<Rect>,
}

/// Sub-target inventory for a named `chart` node.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChartTargets {
    pub preset: String,
    pub categories: Vec<String>,
    pub series: Vec<String>,
    pub marks: Vec<ChartMarkTargetInfo>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sankey_stages: Option<Vec<SankeyStageTargetInfo>>,
    pub targets: Vec<ChartTargetEntry>,
}

/// Physical cell descriptor for a named `table` row (`col_start`, `col_span`, and page-space `rect`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TableCellTargetInfo {
    pub col_start: usize,
    pub col_span: NonZeroU32,
    pub rect: Rect,
}

/// Header row entry for a named `table` node.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TableRowTargetInfo {
    pub index: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub first_cell_text: Option<String>,
    pub rect: Rect,
    pub cells: Vec<TableCellTargetInfo>,
}

/// Body row entry for a named `table` node.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TableBodyRowTargetInfo {
    pub index: usize,
    pub kind: TableRowKind,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub first_cell_text: Option<String>,
    pub rect: Rect,
    pub cells: Vec<TableCellTargetInfo>,
}

/// Column descriptor for a named `table` node with bottom-up single-span header text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TableColumnTargetInfo {
    pub index: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub header_text: Option<String>,
    pub rect: Rect,
}

/// Sub-target inventory for a named `table` node.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TableTargets {
    pub header_rows: Vec<TableRowTargetInfo>,
    pub body_rows: Vec<TableBodyRowTargetInfo>,
    pub columns: Vec<TableColumnTargetInfo>,
}

/// Flattened DFS pre-order list item descriptor for a named `list` node.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListItemTargetInfo {
    pub index: usize,
    pub depth: u32,
    pub text: String,
    pub rect: Rect,
}

/// Sub-target inventory for a named `list` node.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListTargets {
    pub items: Vec<ListItemTargetInfo>,
}

/// Diagram connector label descriptor carrying the label root node's optional `element_id` and page-space `rect`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiagramConnectorLabelTargetInfo {
    pub index: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub element_id: Option<String>,
    pub rect: Rect,
}

/// Diagram lexical anchor descriptor in AST pre-order (`parent_anchor` references nearest enclosing anchor in the same diagram).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiagramAnchorTargetInfo {
    pub name: String,
    pub rect: Rect,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub element_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parent_anchor: Option<String>,
}

/// Diagram bus branch descriptor with target anchor and branch-attached labels.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiagramBusBranchTargetInfo {
    pub index: usize,
    pub to_anchor: String,
    pub labels: Vec<DiagramConnectorLabelTargetInfo>,
}

/// Diagram connector descriptor (`edge` or `bus`) in declaration order.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum DiagramConnectorTargetInfo {
    #[serde(rename_all = "camelCase")]
    Edge {
        index: usize,
        from_anchor: String,
        to_anchor: String,
        labels: Vec<DiagramConnectorLabelTargetInfo>,
    },
    #[serde(rename_all = "camelCase")]
    Bus {
        index: usize,
        from_anchor: String,
        labels: Vec<DiagramConnectorLabelTargetInfo>,
        branches: Vec<DiagramBusBranchTargetInfo>,
    },
}

/// Sub-target inventory for a named `diagram` node.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiagramTargets {
    pub anchors: Vec<DiagramAnchorTargetInfo>,
    pub connectors: Vec<DiagramConnectorTargetInfo>,
}

#[derive(Debug, Clone, Copy, Default)]
struct TargetPresence {
    has_shape: bool,
    has_label: bool,
}

impl TargetPresence {
    const fn merge(self, other: Self) -> Self {
        Self {
            has_shape: self.has_shape || other.has_shape,
            has_label: self.has_label || other.has_label,
        }
    }
}

/// Extracts the complete unconditional semantic target inventory from a compiled document.
pub(super) fn extract_document_targets(compiled: &CompiledDocument) -> DocumentTargets {
    let doc = compiled.doc();
    let layout = compiled.layout();
    let fonts = compiled.fonts();

    let pages = doc
        .pages
        .iter()
        .enumerate()
        .map(|(page_idx, page)| {
            let page_num = u32::try_from(page_idx + 1)
                .ok()
                .and_then(NonZeroU32::new)
                .unwrap_or(NonZeroU32::MIN);
            let mut nodes = Vec::with_capacity(page.node_by_element_id.len());
            for (element_id, &node_id) in &page.node_by_element_id {
                let Some(bound_node) = doc.node(node_id) else {
                    continue;
                };
                let laid_out = layout.node(node_id);
                let rect = laid_out.map_or(Rect::ZERO, |node| node.rect);
                let kind = target_node_kind(&bound_node.kind);
                let detail = match &bound_node.kind {
                    BoundNode::Chart(chart) => {
                        let scene = laid_out.and_then(|node| laid_out_chart_scene(&node.kind));
                        Some(TargetNodeDetail::Chart(extract_chart_targets(
                            chart,
                            scene,
                            rect.origin(),
                            fonts,
                        )))
                    }
                    BoundNode::Table(table) => Some(TargetNodeDetail::Table(
                        extract_table_targets(table, laid_out),
                    )),
                    BoundNode::List(list) => {
                        Some(TargetNodeDetail::List(extract_list_targets(list, laid_out)))
                    }
                    BoundNode::Diagram(diagram) => Some(TargetNodeDetail::Diagram(
                        extract_diagram_targets(doc, layout, node_id, diagram),
                    )),
                    BoundNode::Image(image) => {
                        extract_image_targets(doc, image, laid_out).map(TargetNodeDetail::Image)
                    }
                    BoundNode::Box(_)
                    | BoundNode::Stack(_)
                    | BoundNode::Row(_)
                    | BoundNode::Grid(_)
                    | BoundNode::Layer(_)
                    | BoundNode::Text(_)
                    | BoundNode::Rule(_) => None,
                };
                nodes.push(NodeTargetInfo {
                    id: element_id.as_str().to_owned(),
                    kind,
                    ast_path: bound_node.ast_path.clone(),
                    label: bound_node.label.clone(),
                    rect,
                    detail,
                });
            }
            let mut spans = Vec::with_capacity(page.spans.len());
            for span in &page.spans {
                let owner_node = match span.owner {
                    BoundSpanOwner::Text { node_id }
                    | BoundSpanOwner::ListItem { node_id, .. }
                    | BoundSpanOwner::TableCell { node_id, .. } => node_id,
                };
                let owner_node_id = doc
                    .nearest_named_node_id(owner_node)
                    .map(|id| id.as_str().to_owned());
                let (text, rects) = match resolve_bound_span_paragraph(layout, span.owner) {
                    Some((paragraph, origin)) => {
                        let raw_text = paragraph
                            .text
                            .get(span.byte_start..span.byte_end)
                            .unwrap_or("");
                        let text = normalize_inline(raw_text).trim().to_owned();
                        let rects =
                            extract_span_rects(paragraph, origin, span.byte_start, span.byte_end);
                        (text, rects)
                    }
                    None => (String::new(), Vec::new()),
                };
                spans.push(SpanTargetInfo {
                    id: span.id.as_str().to_owned(),
                    ast_path: span.ast_path.clone(),
                    owner_node_id,
                    text,
                    rects,
                });
            }
            PageTargets {
                page: page_num,
                page_id: page.id.as_ref().map(|id| id.as_str().to_owned()),
                size: page.size,
                nodes,
                spans,
            }
        })
        .collect();

    DocumentTargets { pages }
}

const fn target_node_kind(kind: &BoundNode) -> TargetNodeKind {
    match kind {
        BoundNode::Box(_) => TargetNodeKind::Box,
        BoundNode::Stack(_) => TargetNodeKind::Stack,
        BoundNode::Row(_) => TargetNodeKind::Row,
        BoundNode::Grid(_) => TargetNodeKind::Grid,
        BoundNode::Layer(_) => TargetNodeKind::Layer,
        BoundNode::Diagram(_) => TargetNodeKind::Diagram,
        BoundNode::Text(_) => TargetNodeKind::Text,
        BoundNode::List(_) => TargetNodeKind::List,
        BoundNode::Table(_) => TargetNodeKind::Table,
        BoundNode::Image(_) => TargetNodeKind::Image,
        BoundNode::Chart(_) => TargetNodeKind::Chart,
        BoundNode::Rule(_) => TargetNodeKind::Rule,
    }
}

fn collect_scene_presence(
    primitives: &[ChartPrimitive],
    out: &mut IndexMap<ChartTarget, TargetPresence>,
) {
    for prim in primitives {
        match prim {
            ChartPrimitive::ClipRect { children, .. } => collect_scene_presence(children, out),
            ChartPrimitive::Tagged { tag, children } => match tag.role() {
                ChartRole::Chrome => {}
                ChartRole::Data | ChartRole::Mark => {
                    if let ChartTag::Target { target, part, .. } = tag
                        && !children.is_empty()
                    {
                        let entry = out.entry(target.clone()).or_default();
                        match part {
                            ChartPart::Shape
                            | ChartPart::Stroke
                            | ChartPart::Connector
                            | ChartPart::Marker
                            | ChartPart::Arrowhead
                            | ChartPart::Leader => entry.has_shape = true,
                            ChartPart::Label => entry.has_label = true,
                            ChartPart::Backdrop => {}
                        }
                    }
                }
            },
            ChartPrimitive::Rect { .. }
            | ChartPrimitive::Line { .. }
            | ChartPrimitive::Path { .. }
            | ChartPrimitive::Polygon { .. }
            | ChartPrimitive::Circle { .. }
            | ChartPrimitive::Text(_) => {}
        }
    }
}

fn extract_cartesian_marks(marks: &[ChartMark]) -> Vec<ChartMarkTargetInfo> {
    marks
        .iter()
        .enumerate()
        .map(|(mark_index, mark)| match mark {
            ChartMark::ReferenceLine(m) => ChartMarkTargetInfo {
                mark_index,
                kind: ChartMarkKind::ReferenceLine,
                label: m.label.clone(),
            },
            ChartMark::CategoryLine(m) => ChartMarkTargetInfo {
                mark_index,
                kind: ChartMarkKind::CategoryLine,
                label: m.label.clone(),
            },
            ChartMark::Band(m) => ChartMarkTargetInfo {
                mark_index,
                kind: ChartMarkKind::Band,
                label: m.label.clone(),
            },
            ChartMark::PointMarker(m) => ChartMarkTargetInfo {
                mark_index,
                kind: ChartMarkKind::PointMarker,
                label: m.label.clone(),
            },
            ChartMark::Callout(m) => ChartMarkTargetInfo {
                mark_index,
                kind: ChartMarkKind::Callout,
                label: Some(m.text.clone()),
            },
            ChartMark::GrowthArrow(m) => ChartMarkTargetInfo {
                mark_index,
                kind: ChartMarkKind::GrowthArrow,
                label: Some(m.label.clone()),
            },
            ChartMark::LineOverlay(m) => ChartMarkTargetInfo {
                mark_index,
                kind: ChartMarkKind::LineOverlay,
                label: m.label.clone(),
            },
        })
        .collect()
}

fn extract_xy_marks(marks: &[XyChartMark]) -> Vec<ChartMarkTargetInfo> {
    marks
        .iter()
        .enumerate()
        .map(|(mark_index, mark)| match mark {
            XyChartMark::ReferenceLine(m) => ChartMarkTargetInfo {
                mark_index,
                kind: ChartMarkKind::ReferenceLine,
                label: m.label.clone(),
            },
            XyChartMark::Band(m) => ChartMarkTargetInfo {
                mark_index,
                kind: ChartMarkKind::Band,
                label: m.label.clone(),
            },
            XyChartMark::PointMarker(m) => ChartMarkTargetInfo {
                mark_index,
                kind: ChartMarkKind::PointMarker,
                label: m.label.clone(),
            },
            XyChartMark::Callout(m) => ChartMarkTargetInfo {
                mark_index,
                kind: ChartMarkKind::Callout,
                label: Some(m.text.clone()),
            },
        })
        .collect()
}

fn direct_presence(
    presence: &IndexMap<ChartTarget, TargetPresence>,
    target: &ChartTarget,
) -> TargetPresence {
    presence.get(target).copied().unwrap_or_default()
}

fn push_target_entry(
    targets: &mut Vec<ChartTargetEntry>,
    target: ChartTarget,
    label: Option<String>,
    presence: TargetPresence,
    bboxes: &IndexMap<ChartTarget, [f32; 4]>,
) {
    push_target_entry_with_layout_order(targets, target, label, presence, None, bboxes);
}

fn push_target_entry_with_layout_order(
    targets: &mut Vec<ChartTargetEntry>,
    target: ChartTarget,
    label: Option<String>,
    presence: TargetPresence,
    layout_order: Option<usize>,
    bboxes: &IndexMap<ChartTarget, [f32; 4]>,
) {
    let rect = bboxes.get(&target).copied().and_then(bbox_to_positive_rect);
    targets.push(ChartTargetEntry {
        target,
        label,
        has_shape: presence.has_shape,
        has_label: presence.has_label,
        layout_order,
        rect,
    });
}

fn append_mark_targets(
    targets: &mut Vec<ChartTargetEntry>,
    marks: &[ChartMarkTargetInfo],
    presence: &IndexMap<ChartTarget, TargetPresence>,
    bboxes: &IndexMap<ChartTarget, [f32; 4]>,
) {
    for mark in marks {
        let target = ChartTarget::Mark {
            mark_index: mark.mark_index,
        };
        let p = direct_presence(presence, &target);
        push_target_entry(targets, target, mark.label.clone(), p, bboxes);
    }
}

fn extract_chart_targets(
    chart: &BoundChart,
    scene: Option<&ChartScene>,
    origin: Point,
    fonts: &FontSet,
) -> ChartTargets {
    let mut presence: IndexMap<ChartTarget, TargetPresence> = IndexMap::new();
    let bboxes = match scene {
        Some(scene) if !scene.primitives.is_empty() => {
            collect_scene_presence(&scene.primitives, &mut presence);
            let pre_shaped = preshape_chart_scene(scene, fonts);
            let sankey_node_stage = sankey_node_stage_map(&chart.spec);
            collect_chart_target_bboxes(
                origin.x.get(),
                origin.y.get(),
                scene,
                &pre_shaped,
                &sankey_node_stage,
            )
        }
        Some(_) | None => IndexMap::new(),
    };

    let preset = chart.spec.preset_name().to_owned();
    let mut categories: Vec<String> = Vec::new();
    let mut series: Vec<String> = Vec::new();
    let mut marks: Vec<ChartMarkTargetInfo> = Vec::new();
    let mut sankey_stages: Option<Vec<SankeyStageTargetInfo>> = None;
    let mut targets: Vec<ChartTargetEntry> = Vec::new();

    match &chart.spec {
        ChartRenderSpec::TimelineBars(spec) => {
            categories = spec.categories.clone();
            marks = extract_cartesian_marks(&spec.marks);
            for (c, label) in spec.categories.iter().enumerate() {
                let target = ChartTarget::Bar { category_index: c };
                let p = direct_presence(&presence, &target);
                push_target_entry(&mut targets, target, Some(label.clone()), p, &bboxes);
            }
        }
        ChartRenderSpec::HorizontalBars(spec) => {
            categories = spec.categories.clone();
            marks = extract_cartesian_marks(&spec.marks);
            for (c, label) in spec.categories.iter().enumerate() {
                let target = ChartTarget::Bar { category_index: c };
                let p = direct_presence(&presence, &target);
                push_target_entry(&mut targets, target, Some(label.clone()), p, &bboxes);
            }
        }
        ChartRenderSpec::GroupedBars(spec) => {
            categories = spec.categories.clone();
            series = spec.series.iter().map(|s| s.name.clone()).collect();
            marks = extract_cartesian_marks(&spec.marks);
            populate_grouped_bar_targets(
                &mut targets,
                spec.categories.len(),
                &series,
                &presence,
                &bboxes,
            );
        }
        ChartRenderSpec::GroupedHorizontalBars(spec) => {
            categories = spec.categories.clone();
            series = spec.series.iter().map(|s| s.name.clone()).collect();
            marks = extract_cartesian_marks(&spec.marks);
            populate_grouped_bar_targets(
                &mut targets,
                spec.categories.len(),
                &series,
                &presence,
                &bboxes,
            );
        }
        ChartRenderSpec::StackedTimelineBars(spec) => {
            categories = spec.categories.clone();
            series = spec.series.iter().map(|s| s.name.clone()).collect();
            marks = extract_cartesian_marks(&spec.marks);
            populate_stacked_bar_targets(&mut targets, &categories, &series, &presence, &bboxes);
        }
        ChartRenderSpec::StackedHorizontalBars(spec) => {
            categories = spec.categories.clone();
            series = spec.series.iter().map(|s| s.name.clone()).collect();
            marks = extract_cartesian_marks(&spec.marks);
            populate_stacked_bar_targets(&mut targets, &categories, &series, &presence, &bboxes);
        }
        ChartRenderSpec::VarianceBridge(spec) => {
            categories = spec.steps.iter().map(|s| s.label.clone()).collect();
            marks = extract_cartesian_marks(&spec.marks);
            for (step_index, step) in spec.steps.iter().enumerate() {
                let target = ChartTarget::BridgeStep { step_index };
                let p = direct_presence(&presence, &target);
                push_target_entry(&mut targets, target, Some(step.label.clone()), p, &bboxes);
            }
        }
        ChartRenderSpec::MultiScenarioLines(spec) => {
            categories = spec.categories.clone();
            series = spec.series.iter().map(|s| s.name.clone()).collect();
            marks = extract_cartesian_marks(&spec.marks);
            for (series_index, name) in series.iter().enumerate() {
                let target = ChartTarget::Series { series_index };
                let p = direct_presence(&presence, &target);
                push_target_entry(&mut targets, target, Some(name.clone()), p, &bboxes);
            }
        }
        ChartRenderSpec::StackedArea(spec) => {
            categories = spec.categories.clone();
            series = spec.series.iter().map(|s| s.name.clone()).collect();
            marks = extract_cartesian_marks(&spec.marks);
            for (series_index, name) in series.iter().enumerate() {
                let target = ChartTarget::Series { series_index };
                let p = direct_presence(&presence, &target);
                push_target_entry(&mut targets, target, Some(name.clone()), p, &bboxes);
            }
        }
        ChartRenderSpec::FootballField(spec) => {
            categories = spec.ranges.iter().map(|r| r.label.clone()).collect();
            marks = extract_cartesian_marks(&spec.marks);
            for (range_index, range) in spec.ranges.iter().enumerate() {
                let target = ChartTarget::Range { range_index };
                let p = direct_presence(&presence, &target);
                push_target_entry(&mut targets, target, Some(range.label.clone()), p, &bboxes);
            }
        }
        ChartRenderSpec::Scatter(spec) => {
            series = spec.series.iter().map(|s| s.name.clone()).collect();
            marks = extract_xy_marks(&spec.marks);
            let point_labels: Vec<Vec<Option<String>>> = spec
                .series
                .iter()
                .map(|s| s.points.iter().map(|p| p.label.clone()).collect())
                .collect();
            populate_xy_targets(&mut targets, &series, &point_labels, &presence, &bboxes);
        }
        ChartRenderSpec::Bubble(spec) => {
            series = spec.series.iter().map(|s| s.name.clone()).collect();
            marks = extract_xy_marks(&spec.marks);
            let point_labels: Vec<Vec<Option<String>>> = spec
                .series
                .iter()
                .map(|s| s.points.iter().map(|p| p.label.clone()).collect())
                .collect();
            populate_xy_targets(&mut targets, &series, &point_labels, &presence, &bboxes);
        }
        ChartRenderSpec::Pie(spec) => {
            categories = spec.slices.iter().map(|s| s.label.clone()).collect();
            for (slice_index, slice) in spec.slices.iter().enumerate() {
                let target = ChartTarget::Slice { slice_index };
                let p = direct_presence(&presence, &target);
                push_target_entry(&mut targets, target, Some(slice.label.clone()), p, &bboxes);
            }
        }
        ChartRenderSpec::Donut(spec) => {
            categories = spec.slices.iter().map(|s| s.label.clone()).collect();
            for (slice_index, slice) in spec.slices.iter().enumerate() {
                let target = ChartTarget::Slice { slice_index };
                let p = direct_presence(&presence, &target);
                push_target_entry(&mut targets, target, Some(slice.label.clone()), p, &bboxes);
            }
            if spec.center_value.is_some() || spec.center_label.is_some() {
                let target = ChartTarget::DonutCenter {};
                let p = direct_presence(&presence, &target);
                let label = spec
                    .center_label
                    .clone()
                    .or_else(|| spec.center_value.clone());
                push_target_entry(&mut targets, target, label, p, &bboxes);
            }
        }
        ChartRenderSpec::Treemap(spec) => {
            categories = spec.items.iter().map(|i| i.label.clone()).collect();
            let values: Vec<f64> = spec.items.iter().map(|i| i.value).collect();
            let ranks = treemap_layout_ranks(&values, spec.sort);
            for (item_index, item) in spec.items.iter().enumerate() {
                let target = ChartTarget::Tile {
                    group_index: None,
                    item_index,
                };
                let p = direct_presence(&presence, &target);
                push_target_entry_with_layout_order(
                    &mut targets,
                    target,
                    Some(item.label.clone()),
                    p,
                    ranks.get(item_index).copied(),
                    &bboxes,
                );
            }
        }
        ChartRenderSpec::GroupedTreemap(spec) => {
            series = spec.groups.iter().map(|g| g.label.clone()).collect();
            let group_sums: Vec<f64> = spec
                .groups
                .iter()
                .map(|g| g.items.iter().fold(0.0_f64, |acc, item| acc + item.value))
                .collect();
            let group_ranks = treemap_layout_ranks(&group_sums, spec.sort);
            for (group_index, group) in spec.groups.iter().enumerate() {
                let target = ChartTarget::TreemapGroup { group_index };
                let mut agg = direct_presence(&presence, &target);
                for item_index in 0..group.items.len() {
                    agg = agg.merge(direct_presence(
                        &presence,
                        &ChartTarget::Tile {
                            group_index: Some(group_index),
                            item_index,
                        },
                    ));
                }
                push_target_entry_with_layout_order(
                    &mut targets,
                    target,
                    Some(group.label.clone()),
                    agg,
                    group_ranks.get(group_index).copied(),
                    &bboxes,
                );
            }
            for (group_index, group) in spec.groups.iter().enumerate() {
                let item_values: Vec<f64> = group.items.iter().map(|i| i.value).collect();
                let item_ranks = treemap_layout_ranks(&item_values, spec.sort);
                for (item_index, item) in group.items.iter().enumerate() {
                    let target = ChartTarget::Tile {
                        group_index: Some(group_index),
                        item_index,
                    };
                    let p = direct_presence(&presence, &target);
                    push_target_entry_with_layout_order(
                        &mut targets,
                        target,
                        Some(item.label.clone()),
                        p,
                        item_ranks.get(item_index).copied(),
                        &bboxes,
                    );
                }
            }
        }
        ChartRenderSpec::Sankey(spec) => {
            let stages_info: Vec<SankeyStageTargetInfo> = spec
                .stages
                .iter()
                .enumerate()
                .map(|(stage_index, stage)| SankeyStageTargetInfo {
                    stage_index,
                    label: stage.label.clone(),
                    node_ids: stage.nodes.iter().map(|n| n.id.clone()).collect(),
                })
                .collect();
            for (stage_index, stage) in spec.stages.iter().enumerate() {
                let target = ChartTarget::SankeyStage { stage_index };
                let mut agg = direct_presence(&presence, &target);
                for node in &stage.nodes {
                    agg = agg.merge(direct_presence(
                        &presence,
                        &ChartTarget::SankeyNode {
                            node_id: node.id.clone(),
                        },
                    ));
                }
                push_target_entry(&mut targets, target, stage.label.clone(), agg, &bboxes);
            }
            for stage in &spec.stages {
                for node in &stage.nodes {
                    let target = ChartTarget::SankeyNode {
                        node_id: node.id.clone(),
                    };
                    let p = direct_presence(&presence, &target);
                    push_target_entry(&mut targets, target, Some(node.label.clone()), p, &bboxes);
                }
            }
            for link in &spec.links {
                let target = ChartTarget::SankeyLink {
                    source_id: link.source.clone(),
                    target_id: link.target.clone(),
                };
                let p = direct_presence(&presence, &target);
                push_target_entry(&mut targets, target, None, p, &bboxes);
            }
            sankey_stages = Some(stages_info);
        }
    }

    append_mark_targets(&mut targets, &marks, &presence, &bboxes);

    ChartTargets {
        preset,
        categories,
        series,
        marks,
        sankey_stages,
        targets,
    }
}

fn populate_grouped_bar_targets(
    targets: &mut Vec<ChartTargetEntry>,
    category_count: usize,
    series: &[String],
    presence: &IndexMap<ChartTarget, TargetPresence>,
    bboxes: &IndexMap<ChartTarget, [f32; 4]>,
) {
    for (series_index, name) in series.iter().enumerate() {
        let target = ChartTarget::Series { series_index };
        let mut agg = direct_presence(presence, &target);
        for category_index in 0..category_count {
            agg = agg.merge(direct_presence(
                presence,
                &ChartTarget::GroupedBar {
                    category_index,
                    series_index,
                },
            ));
        }
        push_target_entry(targets, target, Some(name.clone()), agg, bboxes);
    }
    for category_index in 0..category_count {
        for series_index in 0..series.len() {
            let target = ChartTarget::GroupedBar {
                category_index,
                series_index,
            };
            let p = direct_presence(presence, &target);
            push_target_entry(targets, target, None, p, bboxes);
        }
    }
}

fn populate_stacked_bar_targets(
    targets: &mut Vec<ChartTargetEntry>,
    categories: &[String],
    series: &[String],
    presence: &IndexMap<ChartTarget, TargetPresence>,
    bboxes: &IndexMap<ChartTarget, [f32; 4]>,
) {
    for (series_index, name) in series.iter().enumerate() {
        let target = ChartTarget::Series { series_index };
        let mut agg = direct_presence(presence, &target);
        for category_index in 0..categories.len() {
            agg = agg.merge(direct_presence(
                presence,
                &ChartTarget::StackedSegment {
                    category_index,
                    series_index,
                },
            ));
        }
        push_target_entry(targets, target, Some(name.clone()), agg, bboxes);
    }
    for (category_index, label) in categories.iter().enumerate() {
        let target = ChartTarget::StackCategory { category_index };
        let mut agg = direct_presence(presence, &target);
        for series_index in 0..series.len() {
            agg = agg.merge(direct_presence(
                presence,
                &ChartTarget::StackedSegment {
                    category_index,
                    series_index,
                },
            ));
        }
        push_target_entry(targets, target, Some(label.clone()), agg, bboxes);
    }
    for category_index in 0..categories.len() {
        for series_index in 0..series.len() {
            let target = ChartTarget::StackedSegment {
                category_index,
                series_index,
            };
            let p = direct_presence(presence, &target);
            push_target_entry(targets, target, None, p, bboxes);
        }
    }
}

fn populate_xy_targets(
    targets: &mut Vec<ChartTargetEntry>,
    series: &[String],
    point_labels: &[Vec<Option<String>>],
    presence: &IndexMap<ChartTarget, TargetPresence>,
    bboxes: &IndexMap<ChartTarget, [f32; 4]>,
) {
    for (series_index, (name, labels)) in series.iter().zip(point_labels).enumerate() {
        let target = ChartTarget::Series { series_index };
        let mut agg = direct_presence(presence, &target);
        for point_index in 0..labels.len() {
            agg = agg.merge(direct_presence(
                presence,
                &ChartTarget::XyPoint {
                    series_index,
                    point_index,
                },
            ));
        }
        push_target_entry(targets, target, Some(name.clone()), agg, bboxes);
    }
    for (series_index, labels) in point_labels.iter().enumerate() {
        for (point_index, label) in labels.iter().enumerate() {
            let target = ChartTarget::XyPoint {
                series_index,
                point_index,
            };
            let p = direct_presence(presence, &target);
            push_target_entry(targets, target, label.clone(), p, bboxes);
        }
    }
}

fn normalize_runs(runs: &[BoundTextRun]) -> String {
    let mut raw = String::new();
    for run in runs {
        raw.push_str(&run.text);
    }
    normalize_inline(&raw).trim().to_owned()
}

fn non_empty_runs_text(runs: &[BoundTextRun]) -> Option<String> {
    let text = normalize_runs(runs);
    if text.is_empty() { None } else { Some(text) }
}

fn first_cell_text(row: &BoundTableRow) -> Option<String> {
    row.cells
        .first()
        .and_then(|cell| non_empty_runs_text(&cell.runs))
}

fn column_header_text(header_rows: &[&BoundTableRow], col_idx: usize) -> Option<String> {
    for row in header_rows.iter().rev() {
        if let Some(cell) = row
            .cells
            .iter()
            .find(|c: &&BoundTableCell| c.col_start == col_idx && c.col_span.get() == 1)
            && let Some(text) = non_empty_runs_text(&cell.runs)
        {
            return Some(text);
        }
    }
    None
}

fn pt_f64(value: f64) -> Pt {
    Pt::new("coord", value as f32).unwrap_or(Pt::ZERO)
}

fn pt_non_neg_f64(value: f64) -> Pt {
    Pt::non_negative("size", value.max(0.0) as f32).unwrap_or(Pt::ZERO)
}

fn rect_from_f64_xywh(x: f64, y: f64, w: f64, h: f64) -> Rect {
    let size = Size::new(pt_non_neg_f64(w), pt_non_neg_f64(h)).unwrap_or(Size::ZERO);
    Rect::from_origin_size(
        Point {
            x: pt_f64(x),
            y: pt_f64(y),
        },
        size,
    )
}

fn translate_rect(origin: Point, local: Rect) -> Rect {
    rect_from_f64_xywh(
        f64::from(origin.x.get()) + f64::from(local.x().get()),
        f64::from(origin.y.get()) + f64::from(local.y().get()),
        f64::from(local.width().get()),
        f64::from(local.height().get()),
    )
}

fn extract_table_targets(table: &BoundTable, laid_out_node: Option<&LaidOutNode>) -> TableTargets {
    let laid_out_table = laid_out_node.and_then(|node| match &node.kind {
        LaidOutNodeKind::Table(tbl) => Some((node.rect, tbl)),
        LaidOutNodeKind::Box { .. }
        | LaidOutNodeKind::Stack
        | LaidOutNodeKind::Row
        | LaidOutNodeKind::Grid(_)
        | LaidOutNodeKind::Layer
        | LaidOutNodeKind::Diagram(_)
        | LaidOutNodeKind::Text(_)
        | LaidOutNodeKind::List(_)
        | LaidOutNodeKind::Image { .. }
        | LaidOutNodeKind::Chart(_)
        | LaidOutNodeKind::Rule => None,
    });
    let table_origin = laid_out_table.map(|(rect, _)| rect.origin());

    let mut header_row_refs: Vec<&BoundTableRow> = Vec::new();
    let mut header_rows: Vec<TableRowTargetInfo> = Vec::new();
    let mut body_rows: Vec<TableBodyRowTargetInfo> = Vec::new();

    for (raw_row_idx, row) in table.rows.iter().enumerate() {
        let laid_out_row: Option<(Rect, &LaidOutTableRow)> =
            laid_out_table.and_then(|(table_rect, tbl)| {
                tbl.rows.get(raw_row_idx).map(|lo_row| {
                    let row_rect = rect_from_f64_xywh(
                        f64::from(table_rect.x().get()),
                        f64::from(table_rect.y().get()) + f64::from(lo_row.y.get()),
                        f64::from(tbl.tracks_total_width.get()),
                        f64::from(lo_row.height.get()),
                    );
                    (row_rect, lo_row)
                })
            });
        let row_rect = laid_out_row.map_or(Rect::ZERO, |(rect, _)| rect);
        let cells: Vec<TableCellTargetInfo> = row
            .cells
            .iter()
            .enumerate()
            .map(|(cell_idx, cell)| {
                let cell_rect = match (table_origin, laid_out_row) {
                    (Some(origin), Some((_, lo_row))) => lo_row
                        .cells
                        .get(cell_idx)
                        .map_or(Rect::ZERO, |lo_cell| translate_rect(origin, lo_cell.rect)),
                    (None, _) | (_, None) => Rect::ZERO,
                };
                TableCellTargetInfo {
                    col_start: cell.col_start,
                    col_span: cell.col_span,
                    rect: cell_rect,
                }
            })
            .collect();

        let kind = match row.kind {
            BoundTableRowKind::Header => {
                let index = header_rows.len();
                header_row_refs.push(row);
                header_rows.push(TableRowTargetInfo {
                    index,
                    first_cell_text: first_cell_text(row),
                    rect: row_rect,
                    cells,
                });
                continue;
            }
            BoundTableRowKind::Data => TableRowKind::Data,
            BoundTableRowKind::Section => TableRowKind::Section,
            BoundTableRowKind::Subtotal => TableRowKind::Subtotal,
            BoundTableRowKind::Total => TableRowKind::Total,
        };
        let index = body_rows.len();
        body_rows.push(TableBodyRowTargetInfo {
            index,
            kind,
            first_cell_text: first_cell_text(row),
            rect: row_rect,
            cells,
        });
    }

    let columns = (0..table.columns.len())
        .map(|index| {
            let rect = laid_out_table.map_or(Rect::ZERO, |(table_rect, tbl)| {
                match (tbl.col_starts.get(index), tbl.col_ends.get(index)) {
                    (Some(col_start), Some(col_end)) => {
                        let start_f64 = f64::from(col_start.get());
                        let end_f64 = f64::from(col_end.get());
                        rect_from_f64_xywh(
                            f64::from(table_rect.x().get()) + start_f64,
                            f64::from(table_rect.y().get()),
                            (end_f64 - start_f64).max(0.0),
                            f64::from(table_rect.height().get()),
                        )
                    }
                    (None, _) | (_, None) => Rect::ZERO,
                }
            });
            TableColumnTargetInfo {
                index,
                header_text: column_header_text(&header_row_refs, index),
                rect,
            }
        })
        .collect();

    TableTargets {
        header_rows,
        body_rows,
        columns,
    }
}

fn list_item_page_rect(list_origin: Point, leading: Pt, item: &LaidOutListItem) -> Rect {
    let ox = f64::from(list_origin.x.get());
    let oy = f64::from(list_origin.y.get());
    let (mx0, my0, mx1, my1) = match &item.marker {
        LaidOutListMarker::Disc { center, diameter } => {
            let r = f64::from(diameter.get()) * 0.5;
            let cx = f64::from(center.x.get());
            let cy = f64::from(center.y.get());
            (cx - r, cy - r, cx + r, cy + r)
        }
        LaidOutListMarker::Square { rect } | LaidOutListMarker::Dash { rect } => {
            let x = f64::from(rect.x().get());
            let y = f64::from(rect.y().get());
            (
                x,
                y,
                x + f64::from(rect.width().get()),
                y + f64::from(rect.height().get()),
            )
        }
        LaidOutListMarker::Number { origin, paragraph } => {
            let x = f64::from(origin.x.get());
            let y = f64::from(origin.y.get());
            (
                x,
                y,
                x + f64::from(paragraph.width.get()),
                y + f64::from(paragraph.height.get()),
            )
        }
    };
    let tx0 = f64::from(item.text_origin.x.get());
    let ty0 = f64::from(item.text_origin.y.get());
    let th = match item.paragraph.first_baseline() {
        Some(_) => f64::from(item.paragraph.height.get()),
        None => f64::from(leading.get()),
    };
    let tx1 = tx0 + f64::from(item.paragraph.width.get());
    let ty1 = ty0 + th;

    let min_x = mx0.min(tx0);
    let min_y = my0.min(ty0);
    let max_x = mx1.max(tx1);
    let max_y = my1.max(ty1);
    rect_from_f64_xywh(
        ox + min_x,
        oy + min_y,
        (max_x - min_x).max(0.0),
        (max_y - min_y).max(0.0),
    )
}

fn collect_list_items(
    items: &[BoundListItem],
    depth: u32,
    leading: Pt,
    laid_out: Option<(Point, &LaidOutList)>,
    out: &mut Vec<ListItemTargetInfo>,
) {
    for item in items {
        let index = out.len();
        let rect = laid_out.map_or(Rect::ZERO, |(origin, lo_list)| {
            lo_list.items.get(index).map_or(Rect::ZERO, |lo_item| {
                list_item_page_rect(origin, leading, lo_item)
            })
        });
        out.push(ListItemTargetInfo {
            index,
            depth,
            text: normalize_runs(&item.runs),
            rect,
        });
        collect_list_items(
            &item.children,
            depth.saturating_add(1),
            leading,
            laid_out,
            out,
        );
    }
}

fn extract_list_targets(list: &BoundList, laid_out_node: Option<&LaidOutNode>) -> ListTargets {
    let laid_out = laid_out_node.and_then(|node| match &node.kind {
        LaidOutNodeKind::List(lo_list) => Some((node.rect.origin(), lo_list)),
        LaidOutNodeKind::Box { .. }
        | LaidOutNodeKind::Stack
        | LaidOutNodeKind::Row
        | LaidOutNodeKind::Grid(_)
        | LaidOutNodeKind::Layer
        | LaidOutNodeKind::Diagram(_)
        | LaidOutNodeKind::Text(_)
        | LaidOutNodeKind::Table(_)
        | LaidOutNodeKind::Image { .. }
        | LaidOutNodeKind::Chart(_)
        | LaidOutNodeKind::Rule => None,
    });
    let mut items = Vec::new();
    collect_list_items(&list.items, 0, list.leading, laid_out, &mut items);
    ListTargets { items }
}

fn nearest_diagram_parent_anchor(
    doc: &BoundDocument,
    diagram_node_id: NodeId,
    box_node_id: NodeId,
) -> Option<String> {
    let mut current = doc.node(box_node_id)?.parent;
    let max_steps = doc.node_count();
    for _ in 0..max_steps {
        let ancestor_id = current?;
        if ancestor_id == diagram_node_id {
            return None;
        }
        let ancestor = doc.node(ancestor_id)?;
        match &ancestor.kind {
            BoundNode::Diagram(_) => return None,
            BoundNode::Box(bound_box) => {
                if let Some(anc_anchor) = &bound_box.anchor {
                    return Some(anc_anchor.as_str().to_owned());
                }
            }
            BoundNode::Stack(_)
            | BoundNode::Row(_)
            | BoundNode::Grid(_)
            | BoundNode::Layer(_)
            | BoundNode::Text(_)
            | BoundNode::List(_)
            | BoundNode::Table(_)
            | BoundNode::Image(_)
            | BoundNode::Chart(_)
            | BoundNode::Rule(_) => {}
        }
        let next = ancestor.parent;
        if next == Some(ancestor_id) || next == Some(box_node_id) {
            return None;
        }
        current = next;
    }
    None
}

fn extract_connector_labels(
    doc: &BoundDocument,
    layout: &LaidOutDocument,
    labels: &[ValidatedConnectorLabel],
) -> Vec<DiagramConnectorLabelTargetInfo> {
    labels
        .iter()
        .enumerate()
        .map(|(index, label)| DiagramConnectorLabelTargetInfo {
            index,
            element_id: doc
                .node(label.node)
                .and_then(|node| node.element_id.as_ref())
                .map(|id| id.as_str().to_owned()),
            rect: layout.node(label.node).map_or(Rect::ZERO, |n| n.rect),
        })
        .collect()
}

fn extract_diagram_targets(
    doc: &BoundDocument,
    layout: &LaidOutDocument,
    diagram_node_id: NodeId,
    diagram: &BoundDiagram,
) -> DiagramTargets {
    let anchors = diagram
        .anchors
        .iter()
        .map(|(anchor_id, &box_node_id)| DiagramAnchorTargetInfo {
            name: anchor_id.as_str().to_owned(),
            rect: layout.node(box_node_id).map_or(Rect::ZERO, |n| n.rect),
            element_id: doc
                .node(box_node_id)
                .and_then(|node| node.element_id.as_ref())
                .map(|id| id.as_str().to_owned()),
            parent_anchor: nearest_diagram_parent_anchor(doc, diagram_node_id, box_node_id),
        })
        .collect();

    let connectors = diagram
        .connectors
        .iter()
        .enumerate()
        .map(|(index, connector)| match connector {
            BoundConnector::Edge(edge) => DiagramConnectorTargetInfo::Edge {
                index,
                from_anchor: edge.from.anchor.as_str().to_owned(),
                to_anchor: edge.to.anchor.as_str().to_owned(),
                labels: extract_connector_labels(doc, layout, &edge.labels),
            },
            BoundConnector::Bus(bus) => DiagramConnectorTargetInfo::Bus {
                index,
                from_anchor: bus.from.anchor.as_str().to_owned(),
                labels: extract_connector_labels(doc, layout, &bus.labels),
                branches: bus
                    .branches
                    .iter()
                    .enumerate()
                    .map(|(branch_index, branch)| DiagramBusBranchTargetInfo {
                        index: branch_index,
                        to_anchor: branch.to.anchor.as_str().to_owned(),
                        labels: extract_connector_labels(doc, layout, &branch.labels),
                    })
                    .collect(),
            },
        })
        .collect();

    DiagramTargets {
        anchors,
        connectors,
    }
}

fn extract_image_targets(
    doc: &BoundDocument,
    image: &BoundImage,
    laid_out_node: Option<&LaidOutNode>,
) -> Option<ImageTargets> {
    #[cfg(not(feature = "svg"))]
    let _ = laid_out_node;
    let asset = doc.image(image.asset_id)?;
    let format = match asset.format {
        ImageFormat::Png => TargetImageFormat::Png,
        ImageFormat::Jpeg => TargetImageFormat::Jpeg,
        ImageFormat::Webp => TargetImageFormat::Webp,
        ImageFormat::Svg => TargetImageFormat::Svg,
    };

    match &asset.payload {
        DecodedImagePayload::Raster { .. } => Some(ImageTargets {
            format,
            svg_elements: None,
            duplicate_svg_ids: Vec::new(),
        }),
        #[cfg(feature = "svg")]
        DecodedImagePayload::Svg { tree, .. } => {
            let laid_out_rects = laid_out_node.and_then(|node| match &node.kind {
                LaidOutNodeKind::Image { draw_rect } => Some((node.rect, *draw_rect)),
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
                | LaidOutNodeKind::Rule => None,
            });
            let indexed = index_svg_elements(tree);
            let svg_elements = indexed
                .elements
                .into_iter()
                .map(|elem| {
                    let kind = match elem.kind {
                        IndexedSvgElementKind::Group => SvgElementKind::Group,
                        IndexedSvgElementKind::Path => SvgElementKind::Path,
                        IndexedSvgElementKind::Text => SvgElementKind::Text,
                        IndexedSvgElementKind::Image => SvgElementKind::Image,
                    };
                    let rect = match laid_out_rects {
                        Some((slot_rect, draw_rect)) => {
                            svg_element_page_rect(tree, elem.node, image.fit, slot_rect, draw_rect)
                        }
                        None => Rect::ZERO,
                    };
                    SvgElementTargetInfo {
                        id: elem.id.to_owned(),
                        kind,
                        rect,
                        parent_id: elem.parent_id.map(str::to_owned),
                    }
                })
                .collect();
            let duplicate_svg_ids = indexed
                .duplicate_ids
                .into_iter()
                .map(str::to_owned)
                .collect();
            Some(ImageTargets {
                format,
                svg_elements: Some(svg_elements),
                duplicate_svg_ids,
            })
        }
    }
}
