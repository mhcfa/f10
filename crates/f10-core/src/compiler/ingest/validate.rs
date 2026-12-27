//! Pass 1 validation and lowering from canonical `DocumentSpec` into `ValidatedDocument`.

use std::num::NonZeroU32;

use indexmap::{IndexMap, IndexSet};

use crate::compiler::format_map_key;
use crate::compiler::ingest::chart::{validate_chart, validate_chart_theme};
use crate::compiler::ingest::table::{validate_table, validate_table_style};
use crate::compiler::ingest::url::validate_external_url;
use crate::compiler::ingest::{
    IndexedNode, ValidatedAutoGridItem, ValidatedBox, ValidatedBoxStroke, ValidatedBoxStrokeSides,
    ValidatedBusBranch, ValidatedBusConnector, ValidatedColumnTrack, ValidatedConnector,
    ValidatedConnectorLabel, ValidatedDiagram, ValidatedDocument, ValidatedEdgeConnector,
    ValidatedEdgeRoute, ValidatedEdges, ValidatedElbowBend, ValidatedFill, ValidatedFlexItem,
    ValidatedGradientPoint, ValidatedGradientStop, ValidatedGrid, ValidatedGridItems,
    ValidatedImage, ValidatedInline, ValidatedLayer, ValidatedLayerItem, ValidatedLinkTarget,
    ValidatedList, ValidatedListItem, ValidatedListMarker, ValidatedMetadata, ValidatedNode,
    ValidatedPage, ValidatedPinnedGridItem, ValidatedPort, ValidatedRow, ValidatedRowTrack,
    ValidatedRule, ValidatedSlotSize, ValidatedSpanStyle, ValidatedStack, ValidatedStrokeSide,
    ValidatedText, ValidatedTextStyle, ValidatedTheme,
};
use crate::error::{F10Error, NestedInlineKind};
use crate::geometry::{Pt, Size};
use crate::id::NodeId;
use crate::spec::{
    AnchorId, AssetKey, BoxSpec, BoxStrokeSpec, BusBranchSpec, BusConnectorSpec, ColorId,
    ColorSpec, ConnectorLabelSpec, ConnectorSpec, DiagramSpec, DocumentMetadata, DocumentSpec,
    EdgeConnectorSpec, EdgeRouteSpec, EdgesSpec, ElbowBendSpec, ElementId, FillSpec, FlexItemSpec,
    FontRoleId, GradientPointSpec, GradientStopSpec, GridColumnTrackSpec, GridItemSpec,
    GridRowTrackSpec, GridSpec, ImageSpec, InlineSpec, LayerSpec, ListItemSpec, ListMarkerSpec,
    ListSpec, NodeSpec, PageEntrySpec, PageId, PageSizeSpec, PageSpec, PortSide, PortSpec, Rgba,
    RowSpec, RuleSpec, SlotSizeSpec, SpanId, SpanStyleSpec, StackSpec, StrokeSideSpec,
    TableStyleId, TextSpec, TextStyleId, TextStyleSpec, ThemeId, ThemeSpec, parse_hex_rgba,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum NewlinePolicy {
    Forbid,
    AllowLineFeed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum NodeValidationScope {
    Normal,
    ConnectorLabel,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PortSideRelation {
    Same,
    Opposite,
    Perpendicular,
}

pub(crate) struct PageSpanRegistry<'a> {
    pub(crate) page: NonZeroU32,
    pub(crate) seen: &'a mut IndexSet<SpanId>,
}

fn page_number_1based(page_index: usize) -> NonZeroU32 {
    u32::try_from(page_index + 1)
        .ok()
        .and_then(NonZeroU32::new)
        .unwrap_or(NonZeroU32::MIN)
}

#[derive(Debug, Clone, Copy, Default)]
struct InlineAncestors {
    in_link: bool,
    in_sup: bool,
}

#[derive(Clone, Copy)]
pub(super) struct ActiveTheme<'a> {
    pub(super) id: &'a ThemeId,
    pub(super) theme: &'a ValidatedTheme,
}

pub(super) fn validate_document(spec: &DocumentSpec) -> Result<ValidatedDocument, F10Error> {
    // Stage 1: document metadata & defaultPageSize.
    let metadata = match &spec.metadata {
        Some(meta) => validate_metadata(meta)?,
        None => ValidatedMetadata::default(),
    };
    let default_page_size = validate_page_size(&spec.default_page_size, "defaultPageSize")?;

    // Stage 2: eagerly validate all themes in deterministic IndexMap order.
    let mut themes = IndexMap::with_capacity(spec.themes.len());
    for (raw_theme_key, theme_spec) in &spec.themes {
        let theme_path = format_map_key("themes", raw_theme_key);
        let theme_id = validate_theme_id(raw_theme_key, &theme_path)?;
        let validated_theme = validate_theme(&theme_id, theme_spec, &theme_path)?;
        themes.insert(theme_id, validated_theme);
    }

    // Stage 3: validate defaultTheme.
    let default_active_theme = validate_theme_ref(&spec.default_theme, &themes, "defaultTheme")?;
    let default_theme = default_active_theme.id.clone();

    // Stage 4: non-empty pages.
    if spec.pages.is_empty() {
        return Err(F10Error::EmptyDocument);
    }

    // Stage 5: pre-pass over all pages[i].id for uniqueness and forward/backward pageRef lookup.
    let mut page_index_by_id = IndexMap::new();
    for (page_idx, entry) in spec.pages.iter().enumerate() {
        let PageEntrySpec::Page(page) = entry;
        if let Some(raw_id) = &page.id {
            let id_path = format!("pages[{page_idx}].id");
            let page_id = validate_page_id(raw_id, &id_path)?;
            if page_index_by_id.contains_key(page_id.as_str()) {
                return Err(F10Error::DuplicatePageId {
                    ast_path: id_path,
                    page_id: raw_id.clone(),
                });
            }
            page_index_by_id.insert(page_id, page_idx);
        }
    }

    // Stage 6: per-page validation & deterministic pre-order NodeId allocation.
    let mut builder = IngestBuilder {
        themes: &themes,
        page_index_by_id: &page_index_by_id,
        anchor_scopes: Vec::new(),
        page_element_ids: IndexMap::new(),
        page_span_ids: IndexSet::new(),
        next_node_index: Some(0),
        nodes: Vec::new(),
    };

    let mut pages = Vec::with_capacity(spec.pages.len());
    for (page_idx, entry) in spec.pages.iter().enumerate() {
        let PageEntrySpec::Page(page) = entry;
        let validated_page =
            builder.validate_page(page, page_idx, default_page_size, default_active_theme)?;
        pages.push(validated_page);
    }

    let mut nodes = builder.nodes;
    nodes.sort_by_key(|node| node.id);

    Ok(ValidatedDocument::new(
        metadata,
        default_page_size,
        themes,
        default_theme,
        pages,
        page_index_by_id,
        nodes,
    ))
}

struct IngestBuilder<'a> {
    themes: &'a IndexMap<ThemeId, ValidatedTheme>,
    page_index_by_id: &'a IndexMap<PageId, usize>,
    anchor_scopes: Vec<IndexMap<AnchorId, NodeId>>,
    page_element_ids: IndexMap<ElementId, NodeId>,
    page_span_ids: IndexSet<SpanId>,
    next_node_index: Option<usize>,
    nodes: Vec<IndexedNode>,
}

impl<'a> IngestBuilder<'a> {
    fn allocate_node_id(&mut self) -> Result<NodeId, F10Error> {
        let current = self.next_node_index.ok_or(F10Error::NodeCapacityExceeded)?;
        let id = next_node_id(current)?;
        self.next_node_index = current.checked_add(1);
        Ok(id)
    }

    fn validate_page(
        &mut self,
        page: &PageSpec,
        page_index: usize,
        default_page_size: Size,
        default_theme: ActiveTheme<'a>,
    ) -> Result<ValidatedPage, F10Error> {
        let page_path = format!("pages[{page_index}]");

        let id = page
            .id
            .as_ref()
            .map(|raw| PageId::new_unchecked(raw.clone()));

        let size = match &page.size {
            Some(size_spec) => validate_page_size(size_spec, &format!("{page_path}.size"))?,
            None => default_page_size,
        };

        // Activate page.theme before validating page.fill and page.root.
        let active_theme = match &page.theme {
            Some(raw_theme) => {
                validate_theme_ref(raw_theme, self.themes, &format!("{page_path}.theme"))?
            }
            None => default_theme,
        };

        let fill = match &page.fill {
            Some(fill_spec) => Some(validate_fill(
                fill_spec,
                active_theme,
                &format!("{page_path}.fill"),
            )?),
            None => None,
        };

        let page_number = match &page.page_number {
            Some(raw_pn) => {
                validate_non_empty_identifier(raw_pn, &format!("{page_path}.pageNumber"))?;
                Some(raw_pn.clone())
            }
            None => None,
        };

        let bookmark = match &page.bookmark {
            Some(raw_bookmark) => {
                let bookmark_path = format!("{page_path}.bookmark");
                check_control_chars(raw_bookmark, NewlinePolicy::Forbid, &bookmark_path)?;
                if raw_bookmark.trim().is_empty() {
                    return Err(F10Error::InvalidValue {
                        ast_path: bookmark_path,
                        reason: "page bookmark must not be empty or whitespace-only".to_owned(),
                    });
                }
                Some(raw_bookmark.clone())
            }
            None => None,
        };

        self.page_element_ids.clear();
        self.page_span_ids.clear();

        let root = match &page.root {
            Some(root_spec) => Some(self.validate_node(
                root_spec,
                page_index,
                format!("{page_path}.root"),
                active_theme,
                NodeValidationScope::Normal,
            )?),
            None => None,
        };

        let node_by_element_id = std::mem::take(&mut self.page_element_ids);

        Ok(ValidatedPage {
            id,
            size,
            fill,
            page_number,
            bookmark,
            active_theme: active_theme.id.clone(),
            root,
            node_by_element_id,
        })
    }

    fn validate_node(
        &mut self,
        node: &NodeSpec,
        page_index: usize,
        ast_path: String,
        parent_theme: ActiveTheme<'a>,
        scope: NodeValidationScope,
    ) -> Result<NodeId, F10Error> {
        let id = self.allocate_node_id()?;

        let element_id = match node_raw_id(node) {
            Some(raw_id) => {
                let id_path = format!("{ast_path}.id");
                let validated_id = validate_element_id(raw_id, &id_path)?;
                if self.page_element_ids.contains_key(validated_id.as_str()) {
                    return Err(F10Error::DuplicateNodeId {
                        ast_path: id_path,
                        node_id: raw_id.to_owned(),
                    });
                }
                self.page_element_ids.insert(validated_id.clone(), id);
                Some(validated_id)
            }
            None => None,
        };

        let (label, active_theme, kind) = match node {
            NodeSpec::Box(box_spec) => {
                let (label, effective_theme, validated_box) =
                    self.validate_box(id, box_spec, page_index, &ast_path, parent_theme, scope)?;
                (
                    label,
                    effective_theme.id.clone(),
                    ValidatedNode::Box(validated_box),
                )
            }
            NodeSpec::Stack(stack_spec) => {
                let (label, validated_stack) =
                    self.validate_stack(stack_spec, page_index, &ast_path, parent_theme, scope)?;
                (
                    label,
                    parent_theme.id.clone(),
                    ValidatedNode::Stack(validated_stack),
                )
            }
            NodeSpec::Row(row_spec) => {
                let (label, validated_row) =
                    self.validate_row(row_spec, page_index, &ast_path, parent_theme, scope)?;
                (
                    label,
                    parent_theme.id.clone(),
                    ValidatedNode::Row(validated_row),
                )
            }
            NodeSpec::Grid(grid_spec) => {
                let (label, validated_grid) =
                    self.validate_grid(grid_spec, page_index, &ast_path, parent_theme, scope)?;
                (
                    label,
                    parent_theme.id.clone(),
                    ValidatedNode::Grid(validated_grid),
                )
            }
            NodeSpec::Layer(layer_spec) => {
                let (label, validated_layer) =
                    self.validate_layer(layer_spec, page_index, &ast_path, parent_theme, scope)?;
                (
                    label,
                    parent_theme.id.clone(),
                    ValidatedNode::Layer(validated_layer),
                )
            }
            NodeSpec::Diagram(diagram_spec) => {
                let (label, validated_diagram) = self.validate_diagram(
                    diagram_spec,
                    page_index,
                    &ast_path,
                    parent_theme,
                    scope,
                )?;
                (
                    label,
                    parent_theme.id.clone(),
                    ValidatedNode::Diagram(validated_diagram),
                )
            }
            NodeSpec::Text(text_spec) => {
                let (label, validated_text) =
                    self.validate_text(text_spec, page_index, &ast_path, parent_theme)?;
                (
                    label,
                    parent_theme.id.clone(),
                    ValidatedNode::Text(validated_text),
                )
            }
            NodeSpec::List(list_spec) => {
                let (label, validated_list) =
                    self.validate_list(list_spec, page_index, &ast_path, parent_theme)?;
                (
                    label,
                    parent_theme.id.clone(),
                    ValidatedNode::List(validated_list),
                )
            }
            NodeSpec::Table(table_spec) => {
                let mut span_registry = PageSpanRegistry {
                    page: page_number_1based(page_index),
                    seen: &mut self.page_span_ids,
                };
                let (label, validated_table) = validate_table(
                    table_spec,
                    &ast_path,
                    parent_theme.id,
                    parent_theme.theme,
                    self.page_index_by_id,
                    &mut span_registry,
                )?;
                (
                    label,
                    parent_theme.id.clone(),
                    ValidatedNode::Table(validated_table),
                )
            }
            NodeSpec::Image(image_spec) => {
                let (label, validated_image) = validate_image(image_spec, &ast_path)?;
                (
                    label,
                    parent_theme.id.clone(),
                    ValidatedNode::Image(validated_image),
                )
            }
            NodeSpec::Chart(chart_spec) => {
                let (label, validated_chart) = validate_chart(chart_spec, &ast_path, parent_theme)?;
                (
                    label,
                    parent_theme.id.clone(),
                    ValidatedNode::Chart(Box::new(validated_chart)),
                )
            }
            NodeSpec::Rule(rule_spec) => {
                let (label, validated_rule) = validate_rule(rule_spec, &ast_path, parent_theme)?;
                (
                    label,
                    parent_theme.id.clone(),
                    ValidatedNode::Rule(validated_rule),
                )
            }
        };

        self.nodes.push(IndexedNode {
            id,
            element_id,
            page_index,
            ast_path,
            label,
            active_theme,
            kind,
        });
        Ok(id)
    }

    fn validate_box(
        &mut self,
        id: NodeId,
        spec: &BoxSpec,
        page_index: usize,
        ast_path: &str,
        parent_theme: ActiveTheme<'a>,
        scope: NodeValidationScope,
    ) -> Result<(Option<String>, ActiveTheme<'a>, ValidatedBox), F10Error> {
        let label = validate_optional_label(spec.label.as_deref(), ast_path)?;

        let anchor = match &spec.anchor {
            Some(raw_anchor) => {
                let anchor_path = format!("{ast_path}.anchor");
                match scope {
                    NodeValidationScope::ConnectorLabel => {
                        return Err(F10Error::InvalidDiagram {
                            ast_path: anchor_path,
                            reason: "box `anchor` is forbidden inside connector label subtrees"
                                .to_owned(),
                        });
                    }
                    NodeValidationScope::Normal => {
                        let anchor_id = validate_anchor_id(raw_anchor, &anchor_path)?;
                        if let Some(current_scope) = self.anchor_scopes.last_mut() {
                            if current_scope.contains_key(anchor_id.as_str()) {
                                return Err(F10Error::DuplicateAnchor {
                                    ast_path: anchor_path,
                                    anchor: raw_anchor.clone(),
                                });
                            }
                            current_scope.insert(anchor_id.clone(), id);
                        }
                        Some(anchor_id)
                    }
                }
            }
            None => None,
        };

        // Activate box.theme BEFORE validating box.fill, box.stroke, and box.child.
        let (theme_override, effective_theme) = match &spec.theme {
            Some(raw_theme) => {
                let resolved =
                    validate_theme_ref(raw_theme, self.themes, &format!("{ast_path}.theme"))?;
                (Some(resolved.id.clone()), resolved)
            }
            None => (None, parent_theme),
        };

        let width = match spec.width {
            Some(w) => Some(validate_non_negative_pt(w, &format!("{ast_path}.width"))?),
            None => None,
        };
        let height = match spec.height {
            Some(h) => Some(validate_non_negative_pt(h, &format!("{ast_path}.height"))?),
            None => None,
        };
        let max_width = match spec.max_width {
            Some(mw) => Some(validate_non_negative_pt(
                mw,
                &format!("{ast_path}.maxWidth"),
            )?),
            None => None,
        };
        let aspect = match spec.aspect {
            Some(a) => Some(validate_positive_f32(a, &format!("{ast_path}.aspect"))?),
            None => None,
        };

        if width.is_some() && max_width.is_some() {
            return Err(F10Error::InvalidBoxSizing {
                ast_path: ast_path.to_owned(),
                reason: "box cannot specify both `width` and `maxWidth`".to_owned(),
            });
        }
        if width.is_some() && height.is_some() && aspect.is_some() {
            return Err(F10Error::InvalidBoxSizing {
                ast_path: ast_path.to_owned(),
                reason: "box cannot specify `width`, `height`, and `aspect` together".to_owned(),
            });
        }

        let padding = match &spec.padding {
            Some(edges) => validate_edges(edges, &format!("{ast_path}.padding"))?,
            None => ValidatedEdges::ZERO,
        };

        let fill = match &spec.fill {
            Some(fill_spec) => Some(validate_fill(
                fill_spec,
                effective_theme,
                &format!("{ast_path}.fill"),
            )?),
            None => None,
        };

        let radius = validate_non_negative_pt(spec.radius, &format!("{ast_path}.radius"))?;

        let stroke = match &spec.stroke {
            Some(stroke_spec) => {
                validate_box_stroke(stroke_spec, effective_theme, &format!("{ast_path}.stroke"))?
            }
            None => None,
        };

        if radius.is_positive() {
            match &stroke {
                Some(ValidatedBoxStroke::PerSide(_)) => {
                    return Err(F10Error::InvalidBoxStroke {
                        ast_path: ast_path.to_owned(),
                        reason: "per-side box stroke cannot be combined with `radius > 0`"
                            .to_owned(),
                    });
                }
                Some(ValidatedBoxStroke::Uniform(_)) | None => {}
            }
        }

        let opacity = validate_unit_interval(spec.opacity, &format!("{ast_path}.opacity"))?;

        let child = match &spec.child {
            Some(child_spec) => Some(self.validate_node(
                child_spec,
                page_index,
                format!("{ast_path}.child"),
                effective_theme,
                scope,
            )?),
            None => None,
        };

        Ok((
            label,
            effective_theme,
            ValidatedBox {
                width,
                height,
                max_width,
                aspect,
                padding,
                fill,
                stroke,
                radius,
                clip: spec.clip,
                opacity,
                align: spec.align,
                valign: spec.valign,
                theme: theme_override,
                anchor,
                child,
            },
        ))
    }

    fn validate_stack(
        &mut self,
        spec: &StackSpec,
        page_index: usize,
        ast_path: &str,
        active_theme: ActiveTheme<'a>,
        scope: NodeValidationScope,
    ) -> Result<(Option<String>, ValidatedStack), F10Error> {
        let label = validate_optional_label(spec.label.as_deref(), ast_path)?;
        let gap = validate_non_negative_pt(spec.gap, &format!("{ast_path}.gap"))?;
        let children =
            self.validate_flex_items(&spec.children, page_index, ast_path, active_theme, scope)?;
        Ok((
            label,
            ValidatedStack {
                gap,
                align: spec.align,
                justify: spec.justify,
                children,
            },
        ))
    }

    fn validate_row(
        &mut self,
        spec: &RowSpec,
        page_index: usize,
        ast_path: &str,
        active_theme: ActiveTheme<'a>,
        scope: NodeValidationScope,
    ) -> Result<(Option<String>, ValidatedRow), F10Error> {
        let label = validate_optional_label(spec.label.as_deref(), ast_path)?;
        let gap = validate_non_negative_pt(spec.gap, &format!("{ast_path}.gap"))?;
        let children =
            self.validate_flex_items(&spec.children, page_index, ast_path, active_theme, scope)?;
        Ok((
            label,
            ValidatedRow {
                gap,
                valign: spec.valign,
                justify: spec.justify,
                children,
            },
        ))
    }

    fn validate_flex_items(
        &mut self,
        items: &[FlexItemSpec],
        page_index: usize,
        parent_path: &str,
        active_theme: ActiveTheme<'a>,
        scope: NodeValidationScope,
    ) -> Result<Vec<ValidatedFlexItem>, F10Error> {
        let mut validated = Vec::with_capacity(items.len());
        for (idx, item) in items.iter().enumerate() {
            let item_path = format!("{parent_path}.children[{idx}]");
            let size = match item.size {
                SlotSizeSpec::Auto {} => ValidatedSlotSize::Auto,
                SlotSizeSpec::Flex { weight } => ValidatedSlotSize::Flex(validate_positive_f32(
                    weight,
                    &format!("{item_path}.size.weight"),
                )?),
            };
            let node_id = self.validate_node(
                &item.node,
                page_index,
                format!("{item_path}.node"),
                active_theme,
                scope,
            )?;
            validated.push(ValidatedFlexItem {
                size,
                node: node_id,
            });
        }
        Ok(validated)
    }

    fn validate_grid(
        &mut self,
        spec: &GridSpec,
        page_index: usize,
        ast_path: &str,
        active_theme: ActiveTheme<'a>,
        scope: NodeValidationScope,
    ) -> Result<(Option<String>, ValidatedGrid), F10Error> {
        let label = validate_optional_label(spec.label.as_deref(), ast_path)?;

        let columns_path = format!("{ast_path}.columns");
        if spec.columns.is_empty() {
            return Err(F10Error::InvalidGrid {
                ast_path: columns_path,
                reason: "grid `columns` must contain at least one track".to_owned(),
            });
        }
        let mut columns = Vec::with_capacity(spec.columns.len());
        for (idx, track) in spec.columns.iter().enumerate() {
            let track_path = format!("{columns_path}[{idx}]");
            let validated = match track {
                GridColumnTrackSpec::Pt { value } => ValidatedColumnTrack::Pt(
                    validate_non_negative_pt(*value, &format!("{track_path}.value"))?,
                ),
                GridColumnTrackSpec::Fr { weight } => ValidatedColumnTrack::Fr(
                    validate_positive_f32(*weight, &format!("{track_path}.weight"))?,
                ),
            };
            columns.push(validated);
        }

        let rows = match &spec.rows {
            Some(raw_rows) => {
                let rows_path = format!("{ast_path}.rows");
                if raw_rows.is_empty() {
                    return Err(F10Error::InvalidGrid {
                        ast_path: rows_path,
                        reason: "explicit grid `rows` must contain at least one track".to_owned(),
                    });
                }
                let mut validated_rows = Vec::with_capacity(raw_rows.len());
                for (idx, track) in raw_rows.iter().enumerate() {
                    let track_path = format!("{rows_path}[{idx}]");
                    let validated = match track {
                        GridRowTrackSpec::Pt { value } => ValidatedRowTrack::Pt(
                            validate_non_negative_pt(*value, &format!("{track_path}.value"))?,
                        ),
                        GridRowTrackSpec::Fr { weight } => ValidatedRowTrack::Fr(
                            validate_positive_f32(*weight, &format!("{track_path}.weight"))?,
                        ),
                        GridRowTrackSpec::Auto {} => ValidatedRowTrack::Auto,
                    };
                    validated_rows.push(validated);
                }
                Some(validated_rows)
            }
            None => None,
        };

        let col_gap = validate_non_negative_pt(spec.col_gap, &format!("{ast_path}.colGap"))?;
        let row_gap = validate_non_negative_pt(spec.row_gap, &format!("{ast_path}.rowGap"))?;

        let items = self.validate_grid_items(
            &spec.children,
            rows.as_deref(),
            page_index,
            ast_path,
            active_theme,
            scope,
        )?;

        Ok((
            label,
            ValidatedGrid {
                columns,
                rows,
                col_gap,
                row_gap,
                align: spec.align,
                valign: spec.valign,
                items,
            },
        ))
    }

    fn validate_grid_items(
        &mut self,
        items: &[GridItemSpec],
        rows: Option<&[ValidatedRowTrack]>,
        page_index: usize,
        parent_path: &str,
        active_theme: ActiveTheme<'a>,
        scope: NodeValidationScope,
    ) -> Result<ValidatedGridItems, F10Error> {
        let mut mode: Option<ValidatedGridItems> = None;

        for (idx, item) in items.iter().enumerate() {
            let item_path = format!("{parent_path}.children[{idx}]");
            let item_coords = match (item.col, item.row) {
                (Some(col), Some(row)) => Some((col, row)),
                (None, None) => None,
                (Some(_), None) | (None, Some(_)) => {
                    return Err(F10Error::InvalidGrid {
                        ast_path: item_path,
                        reason: "grid item must specify both `col` and `row` or omit both"
                            .to_owned(),
                    });
                }
            };

            let mode_ref = mode.get_or_insert_with(|| match item_coords {
                Some(_) => ValidatedGridItems::Pinned(Vec::with_capacity(items.len())),
                None => ValidatedGridItems::Auto(Vec::with_capacity(items.len())),
            });

            match (item_coords, mode_ref) {
                (Some((col, row)), ValidatedGridItems::Pinned(pinned)) => {
                    let (col_span, row_span) = validate_grid_spans(item, &item_path)?;
                    if row_span.get() > 1 {
                        let crosses_auto = match rows {
                            None => true,
                            Some(row_tracks) => {
                                let start = u64::from(row);
                                let end = start + u64::from(row_span.get());
                                let len = row_tracks.len() as u64;
                                if start < len
                                    && let (Ok(start_idx), Ok(end_idx)) =
                                        (usize::try_from(start), usize::try_from(end.min(len)))
                                    && let Some(slice) = row_tracks.get(start_idx..end_idx)
                                {
                                    slice.iter().copied().any(ValidatedRowTrack::is_auto)
                                } else {
                                    false
                                }
                            }
                        };
                        if crosses_auto {
                            return Err(F10Error::InvalidGrid {
                                ast_path: format!("{item_path}.rowSpan"),
                                reason: "pinned grid `rowSpan > 1` cannot cross an `auto` row"
                                    .to_owned(),
                            });
                        }
                    }
                    let node_id = self.validate_node(
                        &item.node,
                        page_index,
                        format!("{item_path}.node"),
                        active_theme,
                        scope,
                    )?;
                    pinned.push(ValidatedPinnedGridItem {
                        col,
                        row,
                        col_span,
                        row_span,
                        node: node_id,
                    });
                }
                (None, ValidatedGridItems::Auto(auto_items)) => {
                    let (col_span, row_span) = validate_grid_spans(item, &item_path)?;
                    if row_span.get() > 1 {
                        return Err(F10Error::InvalidGrid {
                            ast_path: format!("{item_path}.rowSpan"),
                            reason: "grid `rowSpan > 1` is forbidden in all-auto placement mode"
                                .to_owned(),
                        });
                    }
                    let node_id = self.validate_node(
                        &item.node,
                        page_index,
                        format!("{item_path}.node"),
                        active_theme,
                        scope,
                    )?;
                    auto_items.push(ValidatedAutoGridItem {
                        col_span,
                        node: node_id,
                    });
                }
                (Some(_), ValidatedGridItems::Auto(_)) | (None, ValidatedGridItems::Pinned(_)) => {
                    return Err(F10Error::InvalidGrid {
                        ast_path: item_path,
                        reason: "grid cannot mix pinned and auto-placed children".to_owned(),
                    });
                }
            }
        }

        Ok(mode.unwrap_or_else(|| ValidatedGridItems::Auto(Vec::new())))
    }

    fn validate_layer(
        &mut self,
        spec: &LayerSpec,
        page_index: usize,
        ast_path: &str,
        active_theme: ActiveTheme<'a>,
        scope: NodeValidationScope,
    ) -> Result<(Option<String>, ValidatedLayer), F10Error> {
        let label = validate_optional_label(spec.label.as_deref(), ast_path)?;
        let mut children = Vec::with_capacity(spec.children.len());
        for (idx, item) in spec.children.iter().enumerate() {
            let item_path = format!("{ast_path}.children[{idx}]");
            let inset = match &item.inset {
                Some(edges) => validate_edges(edges, &format!("{item_path}.inset"))?,
                None => ValidatedEdges::ZERO,
            };
            let node_id = self.validate_node(
                &item.node,
                page_index,
                format!("{item_path}.node"),
                active_theme,
                scope,
            )?;
            children.push(ValidatedLayerItem {
                align: item.align,
                valign: item.valign,
                inset,
                node: node_id,
            });
        }
        Ok((label, ValidatedLayer { children }))
    }

    fn validate_diagram(
        &mut self,
        spec: &DiagramSpec,
        page_index: usize,
        ast_path: &str,
        active_theme: ActiveTheme<'a>,
        scope: NodeValidationScope,
    ) -> Result<(Option<String>, ValidatedDiagram), F10Error> {
        match scope {
            NodeValidationScope::ConnectorLabel => {
                return Err(F10Error::InvalidDiagram {
                    ast_path: ast_path.to_owned(),
                    reason: "nested `diagram` is forbidden inside connector label subtrees"
                        .to_owned(),
                });
            }
            NodeValidationScope::Normal => {}
        }

        let label = validate_optional_label(spec.label.as_deref(), ast_path)?;

        self.anchor_scopes.push(IndexMap::new());
        let child_res = self.validate_node(
            &spec.child,
            page_index,
            format!("{ast_path}.child"),
            active_theme,
            NodeValidationScope::Normal,
        );
        let local_anchors = self.anchor_scopes.pop().unwrap_or_default();
        let child = child_res?;

        let mut connectors = Vec::with_capacity(spec.connectors.len());
        for (idx, connector) in spec.connectors.iter().enumerate() {
            let conn_path = format!("{ast_path}.connectors[{idx}]");
            let validated_connector = match connector {
                ConnectorSpec::Edge(edge) => ValidatedConnector::Edge(self.validate_edge(
                    edge,
                    &local_anchors,
                    page_index,
                    &conn_path,
                    active_theme,
                )?),
                ConnectorSpec::Bus(bus) => ValidatedConnector::Bus(self.validate_bus(
                    bus,
                    &local_anchors,
                    page_index,
                    &conn_path,
                    active_theme,
                )?),
            };
            connectors.push(validated_connector);
        }

        Ok((
            label,
            ValidatedDiagram {
                child,
                anchors: local_anchors,
                connectors,
            },
        ))
    }

    fn validate_edge(
        &mut self,
        spec: &EdgeConnectorSpec,
        local_anchors: &IndexMap<AnchorId, NodeId>,
        page_index: usize,
        conn_path: &str,
        active_theme: ActiveTheme<'a>,
    ) -> Result<ValidatedEdgeConnector, F10Error> {
        let from = validate_port(&spec.from, local_anchors, &format!("{conn_path}.from"))?;
        let to = validate_port(&spec.to, local_anchors, &format!("{conn_path}.to"))?;

        if from.target_node == to.target_node
            && from.side == to.side
            && from.at.unwrap_or(0.5) == to.at.unwrap_or(0.5)
        {
            return Err(F10Error::InvalidDiagram {
                ast_path: conn_path.to_owned(),
                reason: "edge connector `from` and `to` resolve to the identical port".to_owned(),
            });
        }

        let route = validate_edge_route(
            spec.route,
            from.side,
            to.side,
            &format!("{conn_path}.route"),
        )?;
        let stroke =
            validate_stroke_side(&spec.stroke, active_theme, &format!("{conn_path}.stroke"))?;

        let logical_segments = route.logical_segment_count();
        let labels = self.validate_connector_labels(
            &spec.labels,
            &format!("{conn_path}.labels"),
            logical_segments,
            page_index,
            active_theme,
        )?;

        Ok(ValidatedEdgeConnector {
            from,
            to,
            route,
            stroke,
            start_arrow: spec.start_arrow,
            end_arrow: spec.end_arrow,
            labels,
        })
    }

    fn validate_bus(
        &mut self,
        spec: &BusConnectorSpec,
        local_anchors: &IndexMap<AnchorId, NodeId>,
        page_index: usize,
        conn_path: &str,
        active_theme: ActiveTheme<'a>,
    ) -> Result<ValidatedBusConnector, F10Error> {
        let from = validate_port(&spec.from, local_anchors, &format!("{conn_path}.from"))?;
        let branch_ports =
            validate_bus_branch_ports(&spec.branches, from.side, local_anchors, conn_path)?;
        let bend = validate_elbow_bend(spec.bend, &format!("{conn_path}.bend"))?;
        let stroke =
            validate_stroke_side(&spec.stroke, active_theme, &format!("{conn_path}.stroke"))?;

        // Allocate NodeIds in strict order: trunk labels first, then branch[0..N-1] labels.
        let labels = self.validate_connector_labels(
            &spec.labels,
            &format!("{conn_path}.labels"),
            1,
            page_index,
            active_theme,
        )?;
        let mut branches = Vec::with_capacity(branch_ports.len());
        for (branch_idx, (to, branch_spec)) in
            branch_ports.into_iter().zip(&spec.branches).enumerate()
        {
            let branch_labels = self.validate_connector_labels(
                &branch_spec.labels,
                &format!("{conn_path}.branches[{branch_idx}].labels"),
                1,
                page_index,
                active_theme,
            )?;
            branches.push(ValidatedBusBranch {
                to,
                labels: branch_labels,
            });
        }

        Ok(ValidatedBusConnector {
            from,
            branches,
            bend,
            stroke,
            start_arrow: spec.start_arrow,
            end_arrow: spec.end_arrow,
            labels,
        })
    }

    fn validate_connector_labels(
        &mut self,
        specs: &[ConnectorLabelSpec],
        labels_path: &str,
        logical_segments: u32,
        page_index: usize,
        active_theme: ActiveTheme<'a>,
    ) -> Result<Vec<ValidatedConnectorLabel>, F10Error> {
        let mut labels = Vec::with_capacity(specs.len());
        for (label_idx, label_spec) in specs.iter().enumerate() {
            let label_path = format!("{labels_path}[{label_idx}]");
            let at = validate_unit_interval(label_spec.at, &format!("{label_path}.at"))?;
            if let Some(seg) = label_spec.segment
                && seg >= logical_segments
            {
                let unit = if logical_segments == 1 {
                    "segment"
                } else {
                    "segments"
                };
                return Err(F10Error::InvalidDiagram {
                    ast_path: format!("{label_path}.segment"),
                    reason: format!(
                        "connector label segment {seg} out of range for route with {logical_segments} logical {unit}"
                    ),
                });
            }
            let (offset_x, offset_y) = match label_spec.offset {
                Some(offset) => (
                    validate_finite_pt(offset.x, &format!("{label_path}.offset.x"))?,
                    validate_finite_pt(offset.y, &format!("{label_path}.offset.y"))?,
                ),
                None => (Pt::ZERO, Pt::ZERO),
            };
            let node = self.validate_node(
                &label_spec.node,
                page_index,
                format!("{label_path}.node"),
                active_theme,
                NodeValidationScope::ConnectorLabel,
            )?;
            labels.push(ValidatedConnectorLabel {
                node,
                at,
                segment: label_spec.segment,
                offset_x,
                offset_y,
            });
        }
        Ok(labels)
    }

    fn validate_text(
        &mut self,
        spec: &TextSpec,
        page_index: usize,
        ast_path: &str,
        active_theme: ActiveTheme<'a>,
    ) -> Result<(Option<String>, ValidatedText), F10Error> {
        let label = validate_optional_label(spec.label.as_deref(), ast_path)?;
        let text_style = validate_text_style_ref(
            &spec.text_style,
            active_theme,
            &format!("{ast_path}.textStyle"),
        )?;

        let color = match &spec.color {
            Some(raw_color) => Some(validate_color_spec(
                raw_color,
                active_theme.id,
                &active_theme.theme.colors,
                &format!("{ast_path}.color"),
            )?),
            None => None,
        };

        let mut span_registry = PageSpanRegistry {
            page: page_number_1based(page_index),
            seen: &mut self.page_span_ids,
        };
        let runs = validate_inlines(
            &spec.runs,
            &format!("{ast_path}.runs"),
            active_theme,
            self.page_index_by_id,
            &mut span_registry,
        )?;

        Ok((
            label,
            ValidatedText {
                text_style,
                color,
                align: spec.align,
                runs,
            },
        ))
    }

    fn validate_list(
        &mut self,
        spec: &ListSpec,
        page_index: usize,
        ast_path: &str,
        active_theme: ActiveTheme<'a>,
    ) -> Result<(Option<String>, ValidatedList), F10Error> {
        let label = validate_optional_label(spec.label.as_deref(), ast_path)?;
        let text_style = validate_text_style_ref(
            &spec.text_style,
            active_theme,
            &format!("{ast_path}.textStyle"),
        )?;

        let color = match &spec.color {
            Some(raw_color) => Some(validate_color_spec(
                raw_color,
                active_theme.id,
                &active_theme.theme.colors,
                &format!("{ast_path}.color"),
            )?),
            None => None,
        };

        let marker = validate_list_marker(&spec.marker, &format!("{ast_path}.marker"))?;

        let marker_color = match &spec.marker_color {
            Some(raw_color) => Some(validate_color_spec(
                raw_color,
                active_theme.id,
                &active_theme.theme.colors,
                &format!("{ast_path}.markerColor"),
            )?),
            None => None,
        };

        let marker_text_style = match &spec.marker_text_style {
            Some(raw_style) => Some(validate_text_style_ref(
                raw_style,
                active_theme,
                &format!("{ast_path}.markerTextStyle"),
            )?),
            None => None,
        };

        let indent = validate_non_negative_pt(spec.indent, &format!("{ast_path}.indent"))?;
        let sub_indent =
            validate_non_negative_pt(spec.sub_indent, &format!("{ast_path}.subIndent"))?;
        let item_gap = validate_non_negative_pt(spec.item_gap, &format!("{ast_path}.itemGap"))?;

        let items = self.validate_list_items(
            &spec.items,
            page_index,
            &format!("{ast_path}.items"),
            active_theme,
        )?;

        Ok((
            label,
            ValidatedList {
                text_style,
                color,
                marker,
                marker_color,
                marker_text_style,
                indent,
                sub_indent,
                item_gap,
                items,
            },
        ))
    }

    fn validate_list_items(
        &mut self,
        items: &[ListItemSpec],
        page_index: usize,
        items_path: &str,
        active_theme: ActiveTheme<'a>,
    ) -> Result<Vec<ValidatedListItem>, F10Error> {
        let mut validated = Vec::with_capacity(items.len());
        for (idx, item) in items.iter().enumerate() {
            let item_path = format!("{items_path}[{idx}]");
            let runs = {
                let mut span_registry = PageSpanRegistry {
                    page: page_number_1based(page_index),
                    seen: &mut self.page_span_ids,
                };
                validate_inlines(
                    &item.runs,
                    &format!("{item_path}.runs"),
                    active_theme,
                    self.page_index_by_id,
                    &mut span_registry,
                )?
            };
            let children = self.validate_list_items(
                &item.children,
                page_index,
                &format!("{item_path}.children"),
                active_theme,
            )?;
            validated.push(ValidatedListItem { runs, children });
        }
        Ok(validated)
    }
}

pub(super) fn validate_inlines(
    runs: &[InlineSpec],
    runs_path: &str,
    active_theme: ActiveTheme<'_>,
    page_index_by_id: &IndexMap<PageId, usize>,
    span_registry: &mut PageSpanRegistry<'_>,
) -> Result<Vec<ValidatedInline>, F10Error> {
    validate_inlines_inner(
        runs,
        runs_path,
        active_theme,
        page_index_by_id,
        span_registry,
        InlineAncestors::default(),
    )
}

fn validate_inlines_inner(
    runs: &[InlineSpec],
    runs_path: &str,
    active_theme: ActiveTheme<'_>,
    page_index_by_id: &IndexMap<PageId, usize>,
    span_registry: &mut PageSpanRegistry<'_>,
    ancestors: InlineAncestors,
) -> Result<Vec<ValidatedInline>, F10Error> {
    let mut validated = Vec::with_capacity(runs.len());
    for (idx, run) in runs.iter().enumerate() {
        let run_path = format!("{runs_path}[{idx}]");
        let item = match run {
            InlineSpec::Text { text } => {
                check_control_chars(
                    text,
                    NewlinePolicy::AllowLineFeed,
                    &format!("{run_path}.text"),
                )?;
                ValidatedInline::Text(text.clone())
            }
            InlineSpec::Strong { runs: child_runs } => {
                ValidatedInline::Strong(validate_inlines_inner(
                    child_runs,
                    &format!("{run_path}.runs"),
                    active_theme,
                    page_index_by_id,
                    span_registry,
                    ancestors,
                )?)
            }
            InlineSpec::Emph { runs: child_runs } => ValidatedInline::Emph(validate_inlines_inner(
                child_runs,
                &format!("{run_path}.runs"),
                active_theme,
                page_index_by_id,
                span_registry,
                ancestors,
            )?),
            InlineSpec::Sup { runs: child_runs } => {
                if ancestors.in_sup {
                    return Err(F10Error::NestedInline {
                        ast_path: run_path,
                        kind: NestedInlineKind::Sup,
                    });
                }
                let next_ancestors = InlineAncestors {
                    in_sup: true,
                    ..ancestors
                };
                ValidatedInline::Sup(validate_inlines_inner(
                    child_runs,
                    &format!("{run_path}.runs"),
                    active_theme,
                    page_index_by_id,
                    span_registry,
                    next_ancestors,
                )?)
            }
            InlineSpec::Link {
                href,
                runs: child_runs,
            } => {
                if ancestors.in_link {
                    return Err(F10Error::NestedInline {
                        ast_path: run_path,
                        kind: NestedInlineKind::Link,
                    });
                }
                let href_path = format!("{run_path}.href");
                check_control_chars(href, NewlinePolicy::Forbid, &href_path)?;
                let target = if let Some(raw_target) = href.strip_prefix('#') {
                    check_strict_id_syntax(raw_target, "page id").map_err(|reason| {
                        F10Error::InvalidLinkUrl {
                            ast_path: href_path.clone(),
                            href: href.clone(),
                            reason,
                        }
                    })?;
                    let Some(&target_page_index) = page_index_by_id.get(raw_target) else {
                        return Err(F10Error::UnknownPageRef {
                            ast_path: href_path,
                            target_id: raw_target.to_owned(),
                        });
                    };
                    ValidatedLinkTarget::InternalPage {
                        target_id: PageId::new_unchecked(raw_target.to_owned()),
                        target_page_index,
                    }
                } else {
                    validate_external_url(href, &href_path)?;
                    ValidatedLinkTarget::External(href.clone())
                };
                let next_ancestors = InlineAncestors {
                    in_link: true,
                    ..ancestors
                };
                let validated_children = validate_inlines_inner(
                    child_runs,
                    &format!("{run_path}.runs"),
                    active_theme,
                    page_index_by_id,
                    span_registry,
                    next_ancestors,
                )?;
                ValidatedInline::Link {
                    target,
                    runs: validated_children,
                }
            }
            InlineSpec::Span {
                id,
                style,
                runs: child_runs,
            } => {
                let validated_id = match id {
                    Some(raw_id) => {
                        let id_path = format!("{run_path}.id");
                        let span_id = validate_span_id(raw_id, &id_path)?;
                        if !span_registry.seen.insert(span_id.clone()) {
                            return Err(F10Error::DuplicateSpanId {
                                ast_path: id_path,
                                page: span_registry.page,
                                id: raw_id.clone(),
                            });
                        }
                        Some(span_id)
                    }
                    None => None,
                };
                let validated_style =
                    validate_span_style(style, active_theme, &format!("{run_path}.style"))?;
                let validated_children = validate_inlines_inner(
                    child_runs,
                    &format!("{run_path}.runs"),
                    active_theme,
                    page_index_by_id,
                    span_registry,
                    ancestors,
                )?;
                ValidatedInline::Span {
                    id: validated_id,
                    style: validated_style,
                    runs: validated_children,
                }
            }
            InlineSpec::PageNumber {} => ValidatedInline::PageNumber,
            InlineSpec::TotalPages {} => ValidatedInline::TotalPages,
            InlineSpec::PageRef { target_id } => {
                let target_path = format!("{run_path}.targetId");
                let validated_target = validate_page_id(target_id, &target_path)?;
                let Some(&target_page_index) = page_index_by_id.get(validated_target.as_str())
                else {
                    return Err(F10Error::UnknownPageRef {
                        ast_path: target_path,
                        target_id: target_id.clone(),
                    });
                };
                ValidatedInline::PageRef {
                    target_id: validated_target,
                    target_page_index,
                }
            }
        };
        validated.push(item);
    }
    Ok(validated)
}

pub(super) fn validate_text_style_ref(
    raw_style: &str,
    active_theme: ActiveTheme<'_>,
    ast_path: &str,
) -> Result<TextStyleId, F10Error> {
    validate_non_empty_identifier(raw_style, ast_path)?;
    if !active_theme.theme.text_styles.contains_key(raw_style) {
        return Err(F10Error::UnknownTextStyle {
            ast_path: ast_path.to_owned(),
            theme: active_theme.id.as_str().to_owned(),
            style: raw_style.to_owned(),
        });
    }
    Ok(TextStyleId::new_unchecked(raw_style.to_owned()))
}

fn validate_list_marker(
    spec: &ListMarkerSpec,
    marker_path: &str,
) -> Result<ValidatedListMarker, F10Error> {
    match spec {
        ListMarkerSpec::Disc { size } => Ok(ValidatedListMarker::Disc {
            size: validate_positive_pt(*size, &format!("{marker_path}.size"))?,
        }),
        ListMarkerSpec::Square { size } => Ok(ValidatedListMarker::Square {
            size: validate_positive_pt(*size, &format!("{marker_path}.size"))?,
        }),
        ListMarkerSpec::Dash { width, thickness } => Ok(ValidatedListMarker::Dash {
            width: validate_positive_pt(*width, &format!("{marker_path}.width"))?,
            thickness: validate_positive_pt(*thickness, &format!("{marker_path}.thickness"))?,
        }),
        ListMarkerSpec::Number { start, suffix } => {
            let start = NonZeroU32::new(*start).ok_or_else(|| F10Error::InvalidValue {
                ast_path: format!("{marker_path}.start"),
                reason: "list marker `start` must be >= 1".to_owned(),
            })?;
            check_control_chars(
                suffix,
                NewlinePolicy::Forbid,
                &format!("{marker_path}.suffix"),
            )?;
            Ok(ValidatedListMarker::Number {
                start,
                suffix: suffix.clone(),
            })
        }
    }
}

fn validate_image(
    spec: &ImageSpec,
    ast_path: &str,
) -> Result<(Option<String>, ValidatedImage), F10Error> {
    let label = validate_optional_label(spec.label.as_deref(), ast_path)?;
    validate_non_empty_identifier(&spec.key, &format!("{ast_path}.key"))?;
    Ok((
        label,
        ValidatedImage {
            key: AssetKey::new_unchecked(spec.key.clone()),
            fit: spec.fit,
        },
    ))
}

fn validate_rule(
    spec: &RuleSpec,
    ast_path: &str,
    active_theme: ActiveTheme<'_>,
) -> Result<(Option<String>, ValidatedRule), F10Error> {
    let label = validate_optional_label(spec.label.as_deref(), ast_path)?;
    let weight = validate_positive_pt(spec.weight, &format!("{ast_path}.weight"))?;
    let color = validate_color_spec(
        &spec.color,
        active_theme.id,
        &active_theme.theme.colors,
        &format!("{ast_path}.color"),
    )?;
    Ok((
        label,
        ValidatedRule {
            direction: spec.direction,
            weight,
            color,
            style: spec.style,
            start_arrow: spec.start_arrow,
            end_arrow: spec.end_arrow,
        },
    ))
}

pub(super) fn next_node_id(current_node_count: usize) -> Result<NodeId, F10Error> {
    let raw = u32::try_from(current_node_count).map_err(|_| F10Error::NodeCapacityExceeded)?;
    Ok(NodeId::new(raw))
}

#[cfg(test)]
pub(super) fn test_allocate_at_u32_max() -> (Result<NodeId, F10Error>, Result<NodeId, F10Error>) {
    let themes = IndexMap::new();
    let page_index_by_id = IndexMap::new();
    let mut builder = IngestBuilder {
        themes: &themes,
        page_index_by_id: &page_index_by_id,
        anchor_scopes: Vec::new(),
        page_element_ids: IndexMap::new(),
        page_span_ids: IndexSet::new(),
        next_node_index: Some(u32::MAX as usize),
        nodes: Vec::new(),
    };
    let at_max = builder.allocate_node_id();
    let past_max = builder.allocate_node_id();
    (at_max, past_max)
}

fn normalize_optional_metadata_field(
    value: Option<&str>,
    ast_path: &str,
) -> Result<Option<String>, F10Error> {
    match value {
        Some(raw) => {
            check_control_chars(raw, NewlinePolicy::Forbid, ast_path)?;
            if raw.trim().is_empty() {
                Ok(None)
            } else {
                Ok(Some(raw.to_owned()))
            }
        }
        None => Ok(None),
    }
}

fn validate_metadata(meta: &DocumentMetadata) -> Result<ValidatedMetadata, F10Error> {
    let title = normalize_optional_metadata_field(meta.title.as_deref(), "metadata.title")?;
    let author = normalize_optional_metadata_field(meta.author.as_deref(), "metadata.author")?;
    let subject = normalize_optional_metadata_field(meta.subject.as_deref(), "metadata.subject")?;
    let mut keywords = Vec::with_capacity(meta.keywords.len());
    for (idx, keyword) in meta.keywords.iter().enumerate() {
        check_control_chars(
            keyword,
            NewlinePolicy::Forbid,
            &format!("metadata.keywords[{idx}]"),
        )?;
        if !keyword.trim().is_empty() {
            keywords.push(keyword.clone());
        }
    }
    Ok(ValidatedMetadata {
        title,
        author,
        subject,
        keywords,
    })
}

fn validate_page_size(size: &PageSizeSpec, ast_path: &str) -> Result<Size, F10Error> {
    let width = validate_positive_pt(size.width, &format!("{ast_path}.width"))?;
    let height = validate_positive_pt(size.height, &format!("{ast_path}.height"))?;
    Size::new(width, height).map_err(F10Error::from)
}

fn validate_theme(
    theme_id: &ThemeId,
    spec: &ThemeSpec,
    theme_path: &str,
) -> Result<ValidatedTheme, F10Error> {
    let colors_root = format!("{theme_path}.colors");
    let mut colors = IndexMap::with_capacity(spec.colors.len());
    for (raw_color_key, raw_hex) in &spec.colors {
        let color_path = format_map_key(&colors_root, raw_color_key);
        let color_id = validate_color_id(raw_color_key, &color_path)?;
        check_control_chars(raw_hex, NewlinePolicy::Forbid, &color_path)?;
        let Some(rgba) = parse_hex_rgba(raw_hex) else {
            return Err(F10Error::InvalidColor {
                ast_path: color_path,
                value: raw_hex.clone(),
            });
        };
        colors.insert(color_id, rgba);
    }

    let fonts_root = format!("{theme_path}.fonts");
    let mut fonts = IndexMap::with_capacity(spec.fonts.len());
    for (raw_role_key, families) in &spec.fonts {
        let role_path = format_map_key(&fonts_root, raw_role_key);
        validate_non_empty_identifier(raw_role_key, &role_path)?;
        let role_id = FontRoleId::new_unchecked(raw_role_key.clone());
        if families.is_empty() {
            return Err(F10Error::InvalidValue {
                ast_path: role_path,
                reason: "font stack must contain at least one family".to_owned(),
            });
        }
        for (idx, family) in families.iter().enumerate() {
            validate_non_empty_identifier(family, &format!("{role_path}[{idx}]"))?;
        }
        fonts.insert(role_id, families.clone());
    }

    let styles_root = format!("{theme_path}.textStyles");
    let mut text_styles = IndexMap::with_capacity(spec.text_styles.len());
    for (raw_style_key, style_spec) in &spec.text_styles {
        let style_path = format_map_key(&styles_root, raw_style_key);
        validate_non_empty_identifier(raw_style_key, &style_path)?;
        let style_id = TextStyleId::new_unchecked(raw_style_key.clone());
        let validated = validate_text_style(style_spec, theme_id, &colors, &fonts, &style_path)?;
        text_styles.insert(style_id, validated);
    }

    let chart = match &spec.chart {
        Some(chart_spec) => Some(validate_chart_theme(
            chart_spec,
            theme_id,
            &colors,
            &fonts,
            &format!("{theme_path}.chart"),
        )?),
        None => None,
    };

    let mut validated_theme = ValidatedTheme {
        colors,
        fonts,
        text_styles,
        table_styles: IndexMap::with_capacity(spec.table_styles.len()),
        chart,
    };

    let table_styles_root = format!("{theme_path}.tableStyles");
    for (raw_style_key, style_spec) in &spec.table_styles {
        let style_path = format_map_key(&table_styles_root, raw_style_key);
        validate_non_empty_identifier(raw_style_key, &style_path)?;
        let style_id = TableStyleId::new_unchecked(raw_style_key.clone());
        let validated = validate_table_style(style_spec, theme_id, &validated_theme, &style_path)?;
        validated_theme.table_styles.insert(style_id, validated);
    }

    Ok(validated_theme)
}

fn validate_text_style(
    spec: &TextStyleSpec,
    theme_id: &ThemeId,
    colors: &IndexMap<ColorId, Rgba>,
    fonts: &IndexMap<FontRoleId, Vec<String>>,
    style_path: &str,
) -> Result<ValidatedTextStyle, F10Error> {
    let font_role_path = format!("{style_path}.fontRole");
    validate_non_empty_identifier(&spec.font_role, &font_role_path)?;
    if !fonts.contains_key(spec.font_role.as_str()) {
        return Err(F10Error::UnknownFontRole {
            ast_path: font_role_path,
            theme: theme_id.as_str().to_owned(),
            role: spec.font_role.clone(),
        });
    }
    let font_role = FontRoleId::new_unchecked(spec.font_role.clone());

    let size = validate_positive_pt(spec.size, &format!("{style_path}.size"))?;
    let weight = validate_font_weight(spec.weight, &format!("{style_path}.weight"))?;
    let leading = validate_positive_pt(spec.leading, &format!("{style_path}.leading"))?;
    let letter_spacing =
        validate_finite_pt(spec.letter_spacing, &format!("{style_path}.letterSpacing"))?;
    let color = validate_color_spec(
        &spec.color,
        theme_id,
        colors,
        &format!("{style_path}.color"),
    )?;

    let strong_weight = match spec.strong_weight {
        Some(w) => Some(validate_font_weight(
            w,
            &format!("{style_path}.strongWeight"),
        )?),
        None => None,
    };
    let strong_color = match &spec.strong_color {
        Some(c) => Some(validate_color_spec(
            c,
            theme_id,
            colors,
            &format!("{style_path}.strongColor"),
        )?),
        None => None,
    };
    let link_color = match &spec.link_color {
        Some(c) => Some(validate_color_spec(
            c,
            theme_id,
            colors,
            &format!("{style_path}.linkColor"),
        )?),
        None => None,
    };

    Ok(ValidatedTextStyle {
        font_role,
        size,
        weight,
        italic: spec.italic,
        leading,
        letter_spacing,
        color,
        strong_weight,
        strong_color,
        link_color,
        link_underline: spec.link_underline,
        tnum: spec.tnum,
    })
}

fn validate_span_style(
    spec: &SpanStyleSpec,
    active_theme: ActiveTheme<'_>,
    style_path: &str,
) -> Result<ValidatedSpanStyle, F10Error> {
    let text_style = match &spec.text_style {
        Some(raw_style) => Some(validate_text_style_ref(
            raw_style,
            active_theme,
            &format!("{style_path}.textStyle"),
        )?),
        None => None,
    };
    let font_role = match &spec.font_role {
        Some(raw_role) => {
            let role_path = format!("{style_path}.fontRole");
            validate_non_empty_identifier(raw_role, &role_path)?;
            if !active_theme.theme.fonts.contains_key(raw_role.as_str()) {
                return Err(F10Error::UnknownFontRole {
                    ast_path: role_path,
                    theme: active_theme.id.as_str().to_owned(),
                    role: raw_role.clone(),
                });
            }
            Some(FontRoleId::new_unchecked(raw_role.clone()))
        }
        None => None,
    };
    let size = match spec.size {
        Some(s) => Some(validate_positive_pt(s, &format!("{style_path}.size"))?),
        None => None,
    };
    let weight = match spec.weight {
        Some(w) => Some(validate_font_weight(w, &format!("{style_path}.weight"))?),
        None => None,
    };
    let letter_spacing = match spec.letter_spacing {
        Some(ls) => Some(validate_finite_pt(
            ls,
            &format!("{style_path}.letterSpacing"),
        )?),
        None => None,
    };
    let color = match &spec.color {
        Some(raw_color) => Some(validate_color_spec(
            raw_color,
            active_theme.id,
            &active_theme.theme.colors,
            &format!("{style_path}.color"),
        )?),
        None => None,
    };

    Ok(ValidatedSpanStyle {
        text_style,
        font_role,
        size,
        weight,
        italic: spec.italic,
        letter_spacing,
        color,
        tnum: spec.tnum,
    })
}

pub(super) fn validate_fill(
    spec: &FillSpec,
    active_theme: ActiveTheme<'_>,
    fill_path: &str,
) -> Result<ValidatedFill, F10Error> {
    match spec {
        FillSpec::Solid { color } => {
            let validated_color = validate_color_spec(
                color,
                active_theme.id,
                &active_theme.theme.colors,
                &format!("{fill_path}.color"),
            )?;
            Ok(ValidatedFill::Solid(validated_color))
        }
        FillSpec::LinearGradient { start, end, stops } => {
            validate_linear_gradient(*start, *end, stops, active_theme, fill_path)
        }
    }
}

pub(super) fn validate_linear_gradient(
    start: GradientPointSpec,
    end: GradientPointSpec,
    stops: &[GradientStopSpec],
    active_theme: ActiveTheme<'_>,
    fill_path: &str,
) -> Result<ValidatedFill, F10Error> {
    let start_pt = ValidatedGradientPoint {
        x: validate_unit_interval(start.x, &format!("{fill_path}.start.x"))?,
        y: validate_unit_interval(start.y, &format!("{fill_path}.start.y"))?,
    };
    let end_pt = ValidatedGradientPoint {
        x: validate_unit_interval(end.x, &format!("{fill_path}.end.x"))?,
        y: validate_unit_interval(end.y, &format!("{fill_path}.end.y"))?,
    };
    if start_pt.x == end_pt.x && start_pt.y == end_pt.y {
        return Err(F10Error::InvalidValue {
            ast_path: fill_path.to_owned(),
            reason: "linear gradient `start` and `end` points must differ".to_owned(),
        });
    }
    if stops.len() < 2 {
        return Err(F10Error::InvalidValue {
            ast_path: format!("{fill_path}.stops"),
            reason: "linear gradient requires at least 2 stops".to_owned(),
        });
    }

    let mut validated_stops = Vec::with_capacity(stops.len());
    let mut prev_offset: Option<f32> = None;
    for (idx, stop) in stops.iter().enumerate() {
        let stop_path = format!("{fill_path}.stops[{idx}]");
        let offset_path = format!("{stop_path}.offset");
        let offset = validate_unit_interval(stop.offset, &offset_path)?;
        if let Some(prev) = prev_offset
            && offset < prev
        {
            return Err(F10Error::InvalidValue {
                ast_path: offset_path,
                reason: format!(
                    "gradient stop offset ({offset}) must be >= previous offset ({prev})"
                ),
            });
        }
        prev_offset = Some(offset);
        let color = validate_color_spec(
            &stop.color,
            active_theme.id,
            &active_theme.theme.colors,
            &format!("{stop_path}.color"),
        )?;
        validated_stops.push(ValidatedGradientStop { offset, color });
    }

    Ok(ValidatedFill::LinearGradient {
        start: start_pt,
        end: end_pt,
        stops: validated_stops,
    })
}

pub(super) fn validate_edges(
    edges: &EdgesSpec,
    ast_path: &str,
) -> Result<ValidatedEdges, F10Error> {
    Ok(ValidatedEdges {
        top: validate_non_negative_pt(edges.top, &format!("{ast_path}.top"))?,
        right: validate_non_negative_pt(edges.right, &format!("{ast_path}.right"))?,
        bottom: validate_non_negative_pt(edges.bottom, &format!("{ast_path}.bottom"))?,
        left: validate_non_negative_pt(edges.left, &format!("{ast_path}.left"))?,
    })
}

fn validate_box_stroke(
    stroke: &BoxStrokeSpec,
    active_theme: ActiveTheme<'_>,
    stroke_path: &str,
) -> Result<Option<ValidatedBoxStroke>, F10Error> {
    let top = match &stroke.top {
        Some(side) => Some(validate_stroke_side(
            side,
            active_theme,
            &format!("{stroke_path}.top"),
        )?),
        None => None,
    };
    let right = match &stroke.right {
        Some(side) => Some(validate_stroke_side(
            side,
            active_theme,
            &format!("{stroke_path}.right"),
        )?),
        None => None,
    };
    let bottom = match &stroke.bottom {
        Some(side) => Some(validate_stroke_side(
            side,
            active_theme,
            &format!("{stroke_path}.bottom"),
        )?),
        None => None,
    };
    let left = match &stroke.left {
        Some(side) => Some(validate_stroke_side(
            side,
            active_theme,
            &format!("{stroke_path}.left"),
        )?),
        None => None,
    };

    match (top, right, bottom, left) {
        (None, None, None, None) => Ok(None),
        (Some(t), Some(r), Some(b), Some(l)) if t == r && r == b && b == l => {
            Ok(Some(ValidatedBoxStroke::Uniform(t)))
        }
        (top, right, bottom, left) => {
            Ok(Some(ValidatedBoxStroke::PerSide(ValidatedBoxStrokeSides {
                top,
                right,
                bottom,
                left,
            })))
        }
    }
}

fn validate_stroke_side(
    side: &StrokeSideSpec,
    active_theme: ActiveTheme<'_>,
    side_path: &str,
) -> Result<ValidatedStrokeSide, F10Error> {
    let weight = validate_positive_pt(side.weight, &format!("{side_path}.weight"))?;
    let color = validate_color_spec(
        &side.color,
        active_theme.id,
        &active_theme.theme.colors,
        &format!("{side_path}.color"),
    )?;
    Ok(ValidatedStrokeSide {
        weight,
        color,
        style: side.style,
    })
}

pub(super) fn validate_optional_label(
    label: Option<&str>,
    node_path: &str,
) -> Result<Option<String>, F10Error> {
    match label {
        Some(raw) => {
            validate_non_empty_identifier(raw, &format!("{node_path}.label"))?;
            Ok(Some(raw.to_owned()))
        }
        None => Ok(None),
    }
}

fn validate_theme_id(raw: &str, ast_path: &str) -> Result<ThemeId, F10Error> {
    validate_non_empty_identifier(raw, ast_path)?;
    Ok(ThemeId::new_unchecked(raw.to_owned()))
}

fn validate_theme_ref<'a>(
    raw: &str,
    themes: &'a IndexMap<ThemeId, ValidatedTheme>,
    ast_path: &str,
) -> Result<ActiveTheme<'a>, F10Error> {
    validate_non_empty_identifier(raw, ast_path)?;
    let Some((id, theme)) = themes.get_key_value(raw) else {
        return Err(F10Error::UnknownTheme {
            ast_path: ast_path.to_owned(),
            theme: raw.to_owned(),
        });
    };
    Ok(ActiveTheme { id, theme })
}

fn validate_color_id(raw: &str, ast_path: &str) -> Result<ColorId, F10Error> {
    validate_non_empty_identifier(raw, ast_path)?;
    if raw.starts_with('#') {
        return Err(F10Error::InvalidIdentifier {
            ast_path: ast_path.to_owned(),
            reason: "color token id must not start with '#'".to_owned(),
        });
    }
    Ok(ColorId::new_unchecked(raw.to_owned()))
}

fn node_raw_id(node: &NodeSpec) -> Option<&str> {
    match node {
        NodeSpec::Box(spec) => spec.id.as_deref(),
        NodeSpec::Stack(spec) => spec.id.as_deref(),
        NodeSpec::Row(spec) => spec.id.as_deref(),
        NodeSpec::Grid(spec) => spec.id.as_deref(),
        NodeSpec::Layer(spec) => spec.id.as_deref(),
        NodeSpec::Diagram(spec) => spec.id.as_deref(),
        NodeSpec::Text(spec) => spec.id.as_deref(),
        NodeSpec::List(spec) => spec.id.as_deref(),
        NodeSpec::Table(spec) => spec.id.as_deref(),
        NodeSpec::Image(spec) => spec.id.as_deref(),
        NodeSpec::Chart(spec) => spec.id.as_deref(),
        NodeSpec::Rule(spec) => spec.id.as_deref(),
    }
}

fn check_strict_id_syntax(raw: &str, kind_label: &str) -> Result<(), String> {
    if raw.is_empty() {
        return Err(format!("{kind_label} must not be empty"));
    }
    if raw.contains('#') {
        return Err(format!("{kind_label} must not contain '#'"));
    }
    if raw.chars().any(char::is_whitespace) {
        return Err(format!("{kind_label} must not contain whitespace"));
    }
    Ok(())
}

fn validate_strict_id(raw: &str, kind_label: &str, ast_path: &str) -> Result<String, F10Error> {
    check_control_chars(raw, NewlinePolicy::Forbid, ast_path)?;
    check_strict_id_syntax(raw, kind_label).map_err(|reason| F10Error::InvalidIdentifier {
        ast_path: ast_path.to_owned(),
        reason,
    })?;
    Ok(raw.to_owned())
}

fn validate_page_id(raw: &str, ast_path: &str) -> Result<PageId, F10Error> {
    validate_strict_id(raw, "page id", ast_path).map(PageId::new_unchecked)
}

fn validate_anchor_id(raw: &str, ast_path: &str) -> Result<AnchorId, F10Error> {
    validate_strict_id(raw, "anchor id", ast_path).map(AnchorId::new_unchecked)
}

fn validate_element_id(raw: &str, ast_path: &str) -> Result<ElementId, F10Error> {
    validate_strict_id(raw, "node id", ast_path).map(ElementId::new_unchecked)
}

fn validate_span_id(raw: &str, ast_path: &str) -> Result<SpanId, F10Error> {
    validate_strict_id(raw, "span id", ast_path).map(SpanId::new_unchecked)
}

fn validate_port(
    spec: &PortSpec,
    local_anchors: &IndexMap<AnchorId, NodeId>,
    port_path: &str,
) -> Result<ValidatedPort, F10Error> {
    let anchor_path = format!("{port_path}.anchor");
    let anchor = validate_anchor_id(&spec.anchor, &anchor_path)?;
    let Some(&target_node) = local_anchors.get(anchor.as_str()) else {
        return Err(F10Error::UnknownAnchor {
            ast_path: anchor_path,
            anchor: spec.anchor.clone(),
        });
    };
    let at = match spec.at {
        Some(value) => Some(validate_unit_interval(value, &format!("{port_path}.at"))?),
        None => None,
    };
    Ok(ValidatedPort {
        anchor,
        target_node,
        side: spec.side,
        at,
    })
}

const fn port_side_relation(from: PortSide, to: PortSide) -> PortSideRelation {
    match (from, to) {
        (PortSide::Top, PortSide::Top)
        | (PortSide::Right, PortSide::Right)
        | (PortSide::Bottom, PortSide::Bottom)
        | (PortSide::Left, PortSide::Left) => PortSideRelation::Same,
        (PortSide::Top, PortSide::Bottom)
        | (PortSide::Bottom, PortSide::Top)
        | (PortSide::Left, PortSide::Right)
        | (PortSide::Right, PortSide::Left) => PortSideRelation::Opposite,
        (PortSide::Top | PortSide::Bottom, PortSide::Left | PortSide::Right)
        | (PortSide::Left | PortSide::Right, PortSide::Top | PortSide::Bottom) => {
            PortSideRelation::Perpendicular
        }
    }
}

const fn opposite_port_side(side: PortSide) -> PortSide {
    match side {
        PortSide::Top => PortSide::Bottom,
        PortSide::Bottom => PortSide::Top,
        PortSide::Left => PortSide::Right,
        PortSide::Right => PortSide::Left,
    }
}

const fn port_side_str(side: PortSide) -> &'static str {
    match side {
        PortSide::Top => "top",
        PortSide::Right => "right",
        PortSide::Bottom => "bottom",
        PortSide::Left => "left",
    }
}

fn validate_bus_branch_ports(
    branches: &[BusBranchSpec],
    from_side: PortSide,
    local_anchors: &IndexMap<AnchorId, NodeId>,
    conn_path: &str,
) -> Result<Vec<ValidatedPort>, F10Error> {
    if branches.is_empty() {
        return Err(F10Error::InvalidDiagram {
            ast_path: format!("{conn_path}.branches"),
            reason: "bus connector `branches` must contain at least one branch".to_owned(),
        });
    }

    let expected_side = opposite_port_side(from_side);
    let mut seen_ports: IndexSet<(NodeId, u32)> = IndexSet::with_capacity(branches.len());
    let mut validated_ports = Vec::with_capacity(branches.len());
    for (branch_idx, branch) in branches.iter().enumerate() {
        let to_path = format!("{conn_path}.branches[{branch_idx}].to");
        let to = validate_port(&branch.to, local_anchors, &to_path)?;
        if to.side != expected_side {
            return Err(F10Error::InvalidDiagram {
                ast_path: format!("{to_path}.side"),
                reason: format!(
                    "bus branch `to.side` must be opposite to `from.side` (expected `{}`)",
                    port_side_str(expected_side)
                ),
            });
        }
        let port_key = (to.target_node, to.at.unwrap_or(0.5).to_bits());
        if !seen_ports.insert(port_key) {
            return Err(F10Error::InvalidDiagram {
                ast_path: to_path,
                reason: format!(
                    "bus connector has duplicate branch target port on anchor `{}`",
                    to.anchor
                ),
            });
        }
        validated_ports.push(to);
    }
    Ok(validated_ports)
}

fn validate_elbow_bend(
    bend: Option<ElbowBendSpec>,
    bend_path: &str,
) -> Result<ValidatedElbowBend, F10Error> {
    match bend {
        None => Ok(ValidatedElbowBend::Ratio(0.5)),
        Some(ElbowBendSpec::Ratio { value }) => Ok(ValidatedElbowBend::Ratio(
            validate_unit_interval(value, &format!("{bend_path}.value"))?,
        )),
        Some(ElbowBendSpec::Offset { value }) => Ok(ValidatedElbowBend::Offset(
            validate_non_negative_pt(value, &format!("{bend_path}.value"))?,
        )),
    }
}

fn validate_edge_route(
    route: EdgeRouteSpec,
    from_side: PortSide,
    to_side: PortSide,
    route_path: &str,
) -> Result<ValidatedEdgeRoute, F10Error> {
    match route {
        EdgeRouteSpec::Straight {} => Ok(ValidatedEdgeRoute::Straight),
        EdgeRouteSpec::Elbow { bend } => match port_side_relation(from_side, to_side) {
            PortSideRelation::Same => Err(F10Error::InvalidDiagram {
                ast_path: route_path.to_owned(),
                reason: "elbow route cannot connect ports on the same side".to_owned(),
            }),
            PortSideRelation::Perpendicular => {
                if bend.is_some() {
                    return Err(F10Error::InvalidDiagram {
                        ast_path: format!("{route_path}.bend"),
                        reason: "elbow `bend` is only valid for opposite-side ports".to_owned(),
                    });
                }
                Ok(ValidatedEdgeRoute::ElbowPerpendicular)
            }
            PortSideRelation::Opposite => {
                let validated_bend = validate_elbow_bend(bend, &format!("{route_path}.bend"))?;
                Ok(ValidatedEdgeRoute::ElbowOpposite(validated_bend))
            }
        },
        EdgeRouteSpec::Corridor { clearance } => match port_side_relation(from_side, to_side) {
            PortSideRelation::Same => {
                let clearance =
                    validate_positive_pt(clearance, &format!("{route_path}.clearance"))?;
                Ok(ValidatedEdgeRoute::Corridor { clearance })
            }
            PortSideRelation::Opposite | PortSideRelation::Perpendicular => {
                Err(F10Error::InvalidDiagram {
                    ast_path: route_path.to_owned(),
                    reason: "corridor route requires `from.side` and `to.side` to match".to_owned(),
                })
            }
        },
    }
}

pub(super) fn validate_non_empty_identifier(raw: &str, ast_path: &str) -> Result<(), F10Error> {
    check_control_chars(raw, NewlinePolicy::Forbid, ast_path)?;
    if raw.trim().is_empty() {
        return Err(F10Error::InvalidIdentifier {
            ast_path: ast_path.to_owned(),
            reason: "identifier must not be empty or whitespace-only".to_owned(),
        });
    }
    Ok(())
}

pub(super) fn validate_color_spec(
    raw: &str,
    theme_id: &ThemeId,
    colors: &IndexMap<ColorId, Rgba>,
    ast_path: &str,
) -> Result<ColorSpec, F10Error> {
    check_control_chars(raw, NewlinePolicy::Forbid, ast_path)?;
    if raw.starts_with('#') {
        let Some(rgba) = parse_hex_rgba(raw) else {
            return Err(F10Error::InvalidColor {
                ast_path: ast_path.to_owned(),
                value: raw.to_owned(),
            });
        };
        return Ok(ColorSpec::Literal(rgba));
    }
    if raw.trim().is_empty() {
        return Err(F10Error::InvalidIdentifier {
            ast_path: ast_path.to_owned(),
            reason: "color token must not be empty or whitespace-only".to_owned(),
        });
    }
    if !colors.contains_key(raw) {
        return Err(F10Error::UnknownColorToken {
            ast_path: ast_path.to_owned(),
            theme: theme_id.as_str().to_owned(),
            token: raw.to_owned(),
        });
    }
    Ok(ColorSpec::Token(ColorId::new_unchecked(raw.to_owned())))
}

pub(super) fn check_control_chars(
    value: &str,
    policy: NewlinePolicy,
    ast_path: &str,
) -> Result<(), F10Error> {
    for ch in value.chars() {
        let allowed = match policy {
            NewlinePolicy::Forbid => false,
            NewlinePolicy::AllowLineFeed => ch == '\n',
        };
        if ch.is_control() && !allowed {
            return Err(F10Error::ControlCharacter {
                ast_path: ast_path.to_owned(),
                code_point: u32::from(ch),
            });
        }
    }
    Ok(())
}

fn validate_finite_pt(value: f32, ast_path: &str) -> Result<Pt, F10Error> {
    Pt::new("pt", value).map_err(|err| F10Error::InvalidValue {
        ast_path: ast_path.to_owned(),
        reason: format!("value ({value}) {}", err.kind),
    })
}

pub(super) fn validate_non_negative_pt(value: f32, ast_path: &str) -> Result<Pt, F10Error> {
    Pt::non_negative("pt", value).map_err(|err| F10Error::InvalidValue {
        ast_path: ast_path.to_owned(),
        reason: format!("value ({value}) {}", err.kind),
    })
}

pub(super) fn validate_positive_pt(value: f32, ast_path: &str) -> Result<Pt, F10Error> {
    Pt::positive("pt", value).map_err(|err| F10Error::InvalidValue {
        ast_path: ast_path.to_owned(),
        reason: format!("value ({value}) {}", err.kind),
    })
}

pub(super) fn validate_positive_f32(value: f32, ast_path: &str) -> Result<f32, F10Error> {
    if !value.is_finite() {
        return Err(F10Error::InvalidValue {
            ast_path: ast_path.to_owned(),
            reason: format!("value ({value}) must be finite"),
        });
    }
    if value <= 0.0 {
        return Err(F10Error::InvalidValue {
            ast_path: ast_path.to_owned(),
            reason: format!("value ({value}) must be positive"),
        });
    }
    Ok(normalize_zero(value))
}

pub(super) fn validate_unit_interval(value: f32, ast_path: &str) -> Result<f32, F10Error> {
    if !value.is_finite() {
        return Err(F10Error::InvalidValue {
            ast_path: ast_path.to_owned(),
            reason: format!("value ({value}) must be finite"),
        });
    }
    if !(0.0..=1.0).contains(&value) {
        return Err(F10Error::InvalidValue {
            ast_path: ast_path.to_owned(),
            reason: format!("value ({value}) must be within 0.0..=1.0"),
        });
    }
    Ok(normalize_zero(value))
}

fn validate_font_weight(weight: u16, ast_path: &str) -> Result<u16, F10Error> {
    if !(1..=1000).contains(&weight) {
        return Err(F10Error::InvalidValue {
            ast_path: ast_path.to_owned(),
            reason: format!("font weight ({weight}) must be within 1..=1000"),
        });
    }
    Ok(weight)
}

fn validate_grid_spans(
    item: &GridItemSpec,
    item_path: &str,
) -> Result<(NonZeroU32, NonZeroU32), F10Error> {
    let col_span = NonZeroU32::new(item.col_span).ok_or_else(|| F10Error::InvalidValue {
        ast_path: format!("{item_path}.colSpan"),
        reason: "grid `colSpan` must be >= 1".to_owned(),
    })?;
    let row_span = NonZeroU32::new(item.row_span).ok_or_else(|| F10Error::InvalidValue {
        ast_path: format!("{item_path}.rowSpan"),
        reason: "grid `rowSpan` must be >= 1".to_owned(),
    })?;
    Ok((col_span, row_span))
}

fn normalize_zero(value: f32) -> f32 {
    if value == 0.0 { 0.0 } else { value }
}
