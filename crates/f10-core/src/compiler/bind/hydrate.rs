//! Pass 2 hydration logic lowering `ValidatedDocument` + `FontSet` into `BoundDocument`.

use std::borrow::Cow;
use std::fmt::Write as _;
use std::hash::{Hash, Hasher};
use std::num::NonZeroU32;
use std::sync::Arc;

use indexmap::{Equivalent, IndexMap};

use crate::compiler::bind::chart::{bind_chart, bind_chart_theme};
use crate::compiler::bind::table::{bind_table, bind_table_style};
use crate::compiler::bind::{
    BoundBox, BoundBoxStroke, BoundBoxStrokeSides, BoundBusConnector, BoundConnector, BoundDiagram,
    BoundDocument, BoundEdgeConnector, BoundFill, BoundFontFamily, BoundFontStack,
    BoundGradientStop, BoundImage, BoundImageAsset, BoundIndexedNode, BoundList, BoundListItem,
    BoundListMarker, BoundNode, BoundPage, BoundRule, BoundRunStyle, BoundSpan, BoundSpanOwner,
    BoundStrokeSide, BoundText, BoundTextRun, BoundTextStyle, BoundTheme, FontStackId,
    ImageAssetId,
};
use crate::compiler::format_map_key;
use crate::compiler::ingest::{
    IndexedNode, ValidatedBox, ValidatedBoxStroke, ValidatedConnector, ValidatedDiagram,
    ValidatedDocument, ValidatedFill, ValidatedGridItems, ValidatedInline, ValidatedLinkTarget,
    ValidatedList, ValidatedListItem, ValidatedListMarker, ValidatedNode, ValidatedRule,
    ValidatedSpanStyle, ValidatedStrokeSide, ValidatedText, ValidatedTextStyle, ValidatedTheme,
};
use crate::error::{F10Error, NestedInlineKind};
use crate::fonts::FontSet;
use crate::id::{FontFaceId, NodeId};
use crate::images::{ImageAssets, decode_image};
use crate::spec::{
    AssetKey, ColorId, ColorSpec, FontRoleId, Rgba, SpanId, TableStyleId, TextStyleId, ThemeId,
};

/// Stack-linked AST path node avoiding heap allocations on the Pass 2 success path.
#[derive(Clone, Copy)]
pub(crate) enum PathNode<'a> {
    Root(&'a str),
    Page(usize),
    TextStyle(&'a ThemeId, &'a TextStyleId),
    TableStyle(&'a ThemeId, &'a TableStyleId),
    ChartTheme(&'a ThemeId),
    Field(&'a PathNode<'a>, &'a str),
    Index(&'a PathNode<'a>, usize),
}

impl<'a> PathNode<'a> {
    pub(super) fn field<'b>(&'b self, name: &'b str) -> PathNode<'b> {
        PathNode::Field(self, name)
    }

    pub(super) fn index<'b>(&'b self, idx: usize) -> PathNode<'b> {
        PathNode::Index(self, idx)
    }

    pub(super) fn to_path_string(self) -> String {
        let mut out = String::new();
        self.write_to(&mut out);
        out
    }

    fn write_to(self, out: &mut String) {
        match self {
            Self::Root(base) => out.push_str(base),
            Self::Page(page_index) => {
                let _ = write!(out, "pages[{page_index}]");
            }
            Self::TextStyle(theme_id, style_id) => {
                let theme_path = format_map_key("themes", theme_id.as_str());
                let styles_root = format!("{theme_path}.textStyles");
                out.push_str(&format_map_key(&styles_root, style_id.as_str()));
            }
            Self::TableStyle(theme_id, style_id) => {
                let theme_path = format_map_key("themes", theme_id.as_str());
                let styles_root = format!("{theme_path}.tableStyles");
                out.push_str(&format_map_key(&styles_root, style_id.as_str()));
            }
            Self::ChartTheme(theme_id) => {
                let theme_path = format_map_key("themes", theme_id.as_str());
                out.push_str(&theme_path);
                out.push_str(".chart");
            }
            Self::Field(parent, field) => {
                parent.write_to(out);
                out.push('.');
                out.push_str(field);
            }
            Self::Index(parent, idx) => {
                parent.write_to(out);
                let _ = write!(out, "[{idx}]");
            }
        }
    }
}

struct StackKeyRef<'a>(&'a [&'a str]);

impl Hash for StackKeyRef<'_> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.0.hash(state);
    }
}

impl Equivalent<Vec<String>> for StackKeyRef<'_> {
    fn equivalent(&self, key: &Vec<String>) -> bool {
        self.0.len() == key.len()
            && self
                .0
                .iter()
                .zip(key.iter())
                .all(|(lhs, rhs)| *lhs == rhs.as_str())
    }
}

pub(super) struct FontStackInterner {
    stacks: Vec<BoundFontStack>,
    by_canonical_names: IndexMap<Vec<String>, FontStackId>,
}

impl FontStackInterner {
    fn new() -> Self {
        Self {
            stacks: Vec::new(),
            by_canonical_names: IndexMap::new(),
        }
    }

    fn intern(&mut self, resolved: &[(&str, &[FontFaceId])]) -> FontStackId {
        let names: Vec<&str> = resolved.iter().map(|(name, _)| *name).collect();
        if let Some(&existing) = self.by_canonical_names.get(&StackKeyRef(&names)) {
            return existing;
        }
        let id = FontStackId::new(self.stacks.len());
        let key: Vec<String> = names.into_iter().map(str::to_owned).collect();
        let families = resolved
            .iter()
            .map(|(canonical_name, face_ids)| BoundFontFamily {
                canonical_name: (*canonical_name).to_owned(),
                face_ids: (*face_ids).to_vec(),
            })
            .collect();
        self.stacks.push(BoundFontStack { families });
        self.by_canonical_names.insert(key, id);
        id
    }

    pub(super) fn stack(&self, id: FontStackId) -> Option<&BoundFontStack> {
        self.stacks.get(id.as_usize())
    }

    fn into_stacks(self) -> Vec<BoundFontStack> {
        self.stacks
    }
}

struct ImageAssetInterner {
    assets: Vec<BoundImageAsset>,
    by_key: IndexMap<AssetKey, ImageAssetId>,
}

impl ImageAssetInterner {
    fn new() -> Self {
        Self {
            assets: Vec::new(),
            by_key: IndexMap::new(),
        }
    }

    fn intern(
        &mut self,
        key: AssetKey,
        key_path: PathNode<'_>,
        images: &ImageAssets,
        fonts: &FontSet,
    ) -> Result<ImageAssetId, F10Error> {
        if let Some(&existing) = self.by_key.get(&key) {
            return Ok(existing);
        }

        let Some(raw_bytes) = images.get_bytes(key.as_str()) else {
            return Err(F10Error::UnknownImageAsset {
                ast_path: key_path.to_path_string(),
                key: key.as_str().to_owned(),
            });
        };

        let decoded =
            decode_image(raw_bytes, fonts).map_err(|reason| F10Error::InvalidImageAsset {
                ast_path: key_path.to_path_string(),
                key: key.as_str().to_owned(),
                reason,
            })?;

        let raw_id = u32::try_from(self.assets.len()).map_err(|_| F10Error::InvalidImageAsset {
            ast_path: key_path.to_path_string(),
            key: key.as_str().to_owned(),
            reason: "image asset table capacity exceeded".to_owned(),
        })?;
        let id = ImageAssetId::new(raw_id);
        self.assets.push(BoundImageAsset {
            key: key.clone(),
            format: decoded.format,
            natural_width: decoded.natural_width,
            natural_height: decoded.natural_height,
            #[cfg(any(feature = "pptx", feature = "raster", test))]
            raw_bytes: decoded.raw_bytes,
            payload: decoded.payload,
        });
        self.by_key.insert(key, id);
        Ok(id)
    }

    fn into_assets(self) -> Vec<BoundImageAsset> {
        self.assets
    }
}

pub(super) enum ActiveLink {
    None,
    Pending(ValidatedLinkTarget),
    Allocated(usize),
}

/// Static page numbering context shared across Pass 2 text, list, and table binding.
pub(crate) struct PageNumberContext<'a> {
    pub(crate) page_number: &'a str,
    pub(crate) total_pages: &'a str,
    pub(crate) pages: &'a [BoundPage],
}

pub(super) struct InlineBindContext<'a> {
    pub(super) theme_id: &'a ThemeId,
    pub(super) theme: &'a BoundTheme,
    pub(super) text_style: &'a BoundTextStyle,
    pub(super) page_ctx: &'a PageNumberContext<'a>,
}

pub(super) struct CapturedSpan {
    pub(super) id: SpanId,
    pub(super) ast_path: String,
    pub(super) byte_start: usize,
    pub(super) byte_end: usize,
}

#[derive(Default)]
pub(super) struct InlineRunSink {
    pub(super) runs: Vec<BoundTextRun>,
    pub(super) links: Vec<ValidatedLinkTarget>,
    pub(super) total_byte_len: usize,
    pub(super) spans: Vec<CapturedSpan>,
}

impl InlineRunSink {
    fn resolve_link_index(&mut self, active_link: &mut ActiveLink) -> Option<usize> {
        match std::mem::replace(active_link, ActiveLink::None) {
            ActiveLink::None => None,
            ActiveLink::Pending(target) => {
                let index = self.links.len();
                self.links.push(target);
                *active_link = ActiveLink::Allocated(index);
                Some(index)
            }
            ActiveLink::Allocated(index) => {
                *active_link = ActiveLink::Allocated(index);
                Some(index)
            }
        }
    }

    fn push_text(
        &mut self,
        text: Cow<'_, str>,
        style: BoundRunStyle,
        active_link: &mut ActiveLink,
    ) {
        if text.is_empty() {
            return;
        }
        self.total_byte_len += text.len();
        let link_index = self.resolve_link_index(active_link);
        if let Some(last) = self.runs.last_mut()
            && last.style == style
            && last.link_index == link_index
        {
            last.text.push_str(&text);
        } else {
            self.runs.push(BoundTextRun {
                text: text.into_owned(),
                style,
                link_index,
            });
        }
    }
}

pub(crate) struct SpanCollector<'a> {
    pub(crate) node_id: NodeId,
    pub(crate) out: &'a mut Vec<BoundSpan>,
}

pub(super) fn bind_document(
    doc: ValidatedDocument,
    fonts: &FontSet,
    images: &ImageAssets,
) -> Result<BoundDocument, F10Error> {
    let ValidatedDocument {
        metadata,
        #[cfg(test)]
        default_page_size,
        #[cfg(not(test))]
            default_page_size: _,
        themes: validated_themes,
        default_theme,
        pages: validated_pages,
        page_index_by_id,
        nodes: validated_nodes,
    } = doc;

    // Stage 1: eagerly validate all theme font stacks and bind all themes in deterministic IndexMap order.
    let mut font_interner = FontStackInterner::new();
    let mut themes = IndexMap::with_capacity(validated_themes.len());
    for (theme_id, validated_theme) in validated_themes {
        let bound_theme = bind_theme(&theme_id, validated_theme, fonts, &mut font_interner)?;
        themes.insert(theme_id, bound_theme);
    }

    if !themes.contains_key(&default_theme) {
        return Err(F10Error::UnknownTheme {
            ast_path: "defaultTheme".to_owned(),
            theme: default_theme.as_str().to_owned(),
        });
    }

    // Stage 2: resolve static page numbers (`override ?? 1-based physical index`) and page fills.
    let mut pages = Vec::with_capacity(validated_pages.len());
    for (page_index, page) in validated_pages.into_iter().enumerate() {
        let page_path = PathNode::Page(page_index);
        let active_theme = lookup_theme(&themes, &page.active_theme, page_path.field("theme"))?;
        let fill = match &page.fill {
            Some(fill_spec) => Some(bind_fill(
                fill_spec,
                &page.active_theme,
                &active_theme.colors,
                page_path.field("fill"),
            )?),
            None => None,
        };
        let page_number = match page.page_number {
            Some(override_value) => override_value,
            None => (page_index + 1).to_string(),
        };
        pages.push(BoundPage {
            id: page.id,
            size: page.size,
            fill,
            page_number,
            bookmark: page.bookmark,
            active_theme: page.active_theme,
            root: page.root,
            node_by_element_id: page.node_by_element_id,
            spans: Vec::new(),
            span_by_id: IndexMap::new(),
        });
    }

    // Stage 3: bind nodes in exact 1:1 Pass 1 pre-order `NodeId` order.
    // Pass 1 already resolves `box.theme ?? parent_theme` into `IndexedNode.active_theme`.
    let parents = compute_parent_links(&validated_nodes);
    let total_pages = pages.len().to_string();
    let mut image_interner = ImageAssetInterner::new();
    let mut page_spans: Vec<Vec<BoundSpan>> = vec![Vec::new(); pages.len()];
    let mut nodes = Vec::with_capacity(validated_nodes.len());
    for node in validated_nodes {
        let IndexedNode {
            id,
            element_id,
            page_index,
            ast_path,
            label,
            active_theme: active_theme_id,
            kind: validated_kind,
        } = node;
        let node_path = PathNode::Root(&ast_path);
        let active_theme = lookup_theme(&themes, &active_theme_id, node_path.field("theme"))?;
        let page = pages
            .get(page_index)
            .ok_or_else(|| F10Error::InvalidValue {
                ast_path: ast_path.clone(),
                reason: format!(
                    "node page index {page_index} out of bounds for {} pages",
                    pages.len()
                ),
            })?;
        let out_spans = page_spans
            .get_mut(page_index)
            .ok_or_else(|| F10Error::InvalidValue {
                ast_path: ast_path.clone(),
                reason: format!(
                    "node page index {page_index} out of bounds for {} pages",
                    pages.len()
                ),
            })?;

        let kind = match validated_kind {
            ValidatedNode::Box(validated_box) => BoundNode::Box(bind_box(
                &validated_box,
                &active_theme_id,
                &active_theme.colors,
                node_path,
            )?),
            ValidatedNode::Stack(validated_stack) => BoundNode::Stack(validated_stack),
            ValidatedNode::Row(validated_row) => BoundNode::Row(validated_row),
            ValidatedNode::Grid(validated_grid) => BoundNode::Grid(validated_grid),
            ValidatedNode::Layer(validated_layer) => BoundNode::Layer(validated_layer),
            ValidatedNode::Diagram(validated_diagram) => BoundNode::Diagram(bind_diagram(
                validated_diagram,
                &active_theme_id,
                &active_theme.colors,
                node_path,
            )?),
            ValidatedNode::Text(validated_text) => {
                let page_ctx = PageNumberContext {
                    page_number: &page.page_number,
                    total_pages: &total_pages,
                    pages: &pages,
                };
                BoundNode::Text(bind_text(
                    validated_text,
                    &active_theme_id,
                    active_theme,
                    node_path,
                    &page_ctx,
                    &mut SpanCollector {
                        node_id: id,
                        out: out_spans,
                    },
                )?)
            }
            ValidatedNode::List(validated_list) => {
                let page_ctx = PageNumberContext {
                    page_number: &page.page_number,
                    total_pages: &total_pages,
                    pages: &pages,
                };
                BoundNode::List(bind_list(
                    validated_list,
                    &active_theme_id,
                    active_theme,
                    node_path,
                    &page_ctx,
                    &mut SpanCollector {
                        node_id: id,
                        out: out_spans,
                    },
                )?)
            }
            ValidatedNode::Table(validated_table) => {
                let page_ctx = PageNumberContext {
                    page_number: &page.page_number,
                    total_pages: &total_pages,
                    pages: &pages,
                };
                BoundNode::Table(bind_table(
                    validated_table,
                    &active_theme_id,
                    active_theme,
                    node_path,
                    &page_ctx,
                    &mut SpanCollector {
                        node_id: id,
                        out: out_spans,
                    },
                )?)
            }
            ValidatedNode::Image(validated_image) => {
                let asset_id = image_interner.intern(
                    validated_image.key,
                    node_path.field("key"),
                    images,
                    fonts,
                )?;
                BoundNode::Image(BoundImage {
                    asset_id,
                    fit: validated_image.fit,
                })
            }
            ValidatedNode::Chart(validated_chart) => BoundNode::Chart(Box::new(bind_chart(
                *validated_chart,
                &active_theme_id,
                active_theme,
                node_path,
            )?)),
            ValidatedNode::Rule(validated_rule) => BoundNode::Rule(bind_rule(
                &validated_rule,
                &active_theme_id,
                &active_theme.colors,
                node_path,
            )?),
        };

        nodes.push(BoundIndexedNode {
            id,
            element_id,
            parent: parents.get(id.as_usize()).copied().flatten(),
            page_index,
            ast_path,
            label,
            active_theme: active_theme_id,
            kind,
        });
    }

    for (page_index, (page, spans)) in pages.iter_mut().zip(page_spans).enumerate() {
        let page_num = u32::try_from(page_index + 1)
            .ok()
            .and_then(NonZeroU32::new)
            .unwrap_or(NonZeroU32::MIN);
        let mut span_by_id = IndexMap::with_capacity(spans.len());
        for (span_idx, span) in spans.iter().enumerate() {
            if span_by_id.insert(span.id.clone(), span_idx).is_some() {
                return Err(F10Error::DuplicateSpanId {
                    ast_path: format!("{}.id", span.ast_path),
                    page: page_num,
                    id: span.id.as_str().to_owned(),
                });
            }
        }
        page.spans = spans;
        page.span_by_id = span_by_id;
    }

    Ok(BoundDocument {
        metadata,
        #[cfg(test)]
        default_page_size,
        #[cfg(any(feature = "pptx", test))]
        themes,
        #[cfg(any(feature = "pptx", test))]
        default_theme,
        pages,
        page_index_by_id,
        font_stacks: font_interner.into_stacks(),
        images: image_interner.into_assets(),
        nodes,
    })
}

fn compute_parent_links(nodes: &[IndexedNode]) -> Vec<Option<NodeId>> {
    let mut parents = vec![None; nodes.len()];
    let mut record = |child: NodeId, parent: NodeId| {
        if let Some(slot) = parents.get_mut(child.as_usize()) {
            *slot = Some(parent);
        }
    };
    for node in nodes {
        match &node.kind {
            ValidatedNode::Box(b) => {
                if let Some(child) = b.child {
                    record(child, node.id);
                }
            }
            ValidatedNode::Stack(s) => {
                for item in &s.children {
                    record(item.node, node.id);
                }
            }
            ValidatedNode::Row(r) => {
                for item in &r.children {
                    record(item.node, node.id);
                }
            }
            ValidatedNode::Grid(g) => match &g.items {
                ValidatedGridItems::Pinned(items) => {
                    for item in items {
                        record(item.node, node.id);
                    }
                }
                ValidatedGridItems::Auto(items) => {
                    for item in items {
                        record(item.node, node.id);
                    }
                }
            },
            ValidatedNode::Layer(l) => {
                for item in &l.children {
                    record(item.node, node.id);
                }
            }
            ValidatedNode::Diagram(d) => {
                record(d.child, node.id);
                for connector in &d.connectors {
                    match connector {
                        ValidatedConnector::Edge(edge) => {
                            for label in &edge.labels {
                                record(label.node, node.id);
                            }
                        }
                        ValidatedConnector::Bus(bus) => {
                            for label in &bus.labels {
                                record(label.node, node.id);
                            }
                            for branch in &bus.branches {
                                for label in &branch.labels {
                                    record(label.node, node.id);
                                }
                            }
                        }
                    }
                }
            }
            ValidatedNode::Text(_)
            | ValidatedNode::List(_)
            | ValidatedNode::Table(_)
            | ValidatedNode::Image(_)
            | ValidatedNode::Chart(_)
            | ValidatedNode::Rule(_) => {}
        }
    }
    parents
}

fn bind_theme(
    theme_id: &ThemeId,
    theme: ValidatedTheme,
    fonts: &FontSet,
    interner: &mut FontStackInterner,
) -> Result<BoundTheme, F10Error> {
    let ValidatedTheme {
        colors,
        fonts: theme_fonts,
        text_styles,
        table_styles,
        chart: theme_chart,
    } = theme;

    let mut bound_fonts = IndexMap::with_capacity(theme_fonts.len());
    for (role_id, raw_stack) in theme_fonts {
        let mut resolved = Vec::with_capacity(raw_stack.len());
        for (idx, raw_family) in raw_stack.into_iter().enumerate() {
            let Some(entry) = fonts.resolve_family(&raw_family) else {
                let theme_path = format_map_key("themes", theme_id.as_str());
                let fonts_root = format!("{theme_path}.fonts");
                let role_path = format_map_key(&fonts_root, role_id.as_str());
                return Err(F10Error::UnknownFontFamily {
                    ast_path: format!("{role_path}[{idx}]"),
                    theme: theme_id.as_str().to_owned(),
                    role: role_id.as_str().to_owned(),
                    family: raw_family,
                });
            };
            resolved.push(entry);
        }
        let stack_id = interner.intern(&resolved);
        bound_fonts.insert(role_id, stack_id);
    }

    let mut bound_text_styles = IndexMap::with_capacity(text_styles.len());
    for (style_id, style) in text_styles {
        let style_path = PathNode::TextStyle(theme_id, &style_id);
        let bound_style = bind_text_style(theme_id, &style, &colors, &bound_fonts, style_path)?;
        bound_text_styles.insert(style_id, bound_style);
    }

    let chart = match theme_chart {
        Some(chart_theme) => Some(Arc::new(bind_chart_theme(
            theme_id,
            &chart_theme,
            &colors,
            &bound_fonts,
            interner,
        )?)),
        None => None,
    };

    let mut bound_theme = BoundTheme {
        colors,
        fonts: bound_fonts,
        text_styles: bound_text_styles,
        table_styles: IndexMap::with_capacity(table_styles.len()),
        chart,
    };

    for (style_id, style) in table_styles {
        let bound_style = bind_table_style(&style, theme_id, &bound_theme, &style_id)?;
        bound_theme.table_styles.insert(style_id, bound_style);
    }

    Ok(bound_theme)
}

fn bind_text_style(
    theme_id: &ThemeId,
    style: &ValidatedTextStyle,
    colors: &IndexMap<ColorId, Rgba>,
    fonts: &IndexMap<FontRoleId, FontStackId>,
    style_path: PathNode<'_>,
) -> Result<BoundTextStyle, F10Error> {
    let ValidatedTextStyle {
        font_role,
        size,
        weight,
        italic,
        leading,
        letter_spacing,
        color,
        strong_weight,
        strong_color,
        link_color,
        link_underline,
        tnum,
    } = style;

    let font_stack = fonts
        .get(font_role)
        .copied()
        .ok_or_else(|| F10Error::UnknownFontRole {
            ast_path: style_path.field("fontRole").to_path_string(),
            theme: theme_id.as_str().to_owned(),
            role: font_role.as_str().to_owned(),
        })?;
    let color = resolve_color(color, theme_id, colors, style_path.field("color"))?;
    let strong_color = resolve_optional_color(
        strong_color.as_ref(),
        theme_id,
        colors,
        style_path.field("strongColor"),
    )?;
    let link_color = resolve_optional_color(
        link_color.as_ref(),
        theme_id,
        colors,
        style_path.field("linkColor"),
    )?;

    Ok(BoundTextStyle {
        font_stack,
        size: *size,
        weight: *weight,
        italic: *italic,
        leading: *leading,
        letter_spacing: *letter_spacing,
        color,
        strong_weight: *strong_weight,
        strong_color,
        link_color,
        link_underline: *link_underline,
        tnum: *tnum,
    })
}

fn bind_box(
    validated_box: &ValidatedBox,
    theme_id: &ThemeId,
    colors: &IndexMap<ColorId, Rgba>,
    ast_path: PathNode<'_>,
) -> Result<BoundBox, F10Error> {
    let ValidatedBox {
        width,
        height,
        max_width,
        aspect,
        padding,
        fill,
        stroke,
        radius,
        clip,
        opacity,
        align,
        valign,
        theme: _,
        anchor,
        child,
    } = validated_box;

    let fill = match fill {
        Some(fill_spec) => Some(bind_fill(
            fill_spec,
            theme_id,
            colors,
            ast_path.field("fill"),
        )?),
        None => None,
    };
    let stroke = match stroke {
        Some(stroke_spec) => Some(bind_box_stroke(
            stroke_spec,
            theme_id,
            colors,
            ast_path.field("stroke"),
        )?),
        None => None,
    };

    Ok(BoundBox {
        width: *width,
        height: *height,
        max_width: *max_width,
        aspect: *aspect,
        padding: *padding,
        fill,
        stroke,
        radius: *radius,
        clip: *clip,
        opacity: *opacity,
        align: *align,
        valign: *valign,
        anchor: anchor.clone(),
        child: *child,
    })
}

fn bind_diagram(
    diagram: ValidatedDiagram,
    theme_id: &ThemeId,
    colors: &IndexMap<ColorId, Rgba>,
    ast_path: PathNode<'_>,
) -> Result<BoundDiagram, F10Error> {
    let connectors_path = ast_path.field("connectors");
    let mut connectors = Vec::with_capacity(diagram.connectors.len());
    for (idx, connector) in diagram.connectors.into_iter().enumerate() {
        let conn_path = connectors_path.index(idx);
        let bound_connector = match connector {
            ValidatedConnector::Edge(edge) => BoundConnector::Edge(BoundEdgeConnector {
                from: edge.from,
                to: edge.to,
                route: edge.route,
                stroke: bind_stroke_side(
                    &edge.stroke,
                    theme_id,
                    colors,
                    conn_path.field("stroke"),
                )?,
                start_arrow: edge.start_arrow,
                end_arrow: edge.end_arrow,
                labels: edge.labels,
            }),
            ValidatedConnector::Bus(bus) => BoundConnector::Bus(BoundBusConnector {
                from: bus.from,
                branches: bus.branches,
                bend: bus.bend,
                stroke: bind_stroke_side(&bus.stroke, theme_id, colors, conn_path.field("stroke"))?,
                start_arrow: bus.start_arrow,
                end_arrow: bus.end_arrow,
                labels: bus.labels,
            }),
        };
        connectors.push(bound_connector);
    }
    Ok(BoundDiagram {
        child: diagram.child,
        anchors: diagram.anchors,
        connectors,
    })
}

fn bind_rule(
    rule: &ValidatedRule,
    theme_id: &ThemeId,
    colors: &IndexMap<ColorId, Rgba>,
    ast_path: PathNode<'_>,
) -> Result<BoundRule, F10Error> {
    let color = resolve_color(&rule.color, theme_id, colors, ast_path.field("color"))?;
    Ok(BoundRule {
        direction: rule.direction,
        weight: rule.weight,
        color,
        style: rule.style,
        start_arrow: rule.start_arrow,
        end_arrow: rule.end_arrow,
    })
}

pub(super) fn bind_fill(
    fill: &ValidatedFill,
    theme_id: &ThemeId,
    colors: &IndexMap<ColorId, Rgba>,
    fill_path: PathNode<'_>,
) -> Result<BoundFill, F10Error> {
    match fill {
        ValidatedFill::Solid(color) => Ok(BoundFill::Solid(resolve_color(
            color,
            theme_id,
            colors,
            fill_path.field("color"),
        )?)),
        ValidatedFill::LinearGradient { start, end, stops } => {
            let stops_path = fill_path.field("stops");
            let mut bound_stops = Vec::with_capacity(stops.len());
            for (idx, stop) in stops.iter().enumerate() {
                let stop_path = stops_path.index(idx);
                let color = resolve_color(&stop.color, theme_id, colors, stop_path.field("color"))?;
                bound_stops.push(BoundGradientStop {
                    offset: stop.offset,
                    color,
                });
            }
            Ok(BoundFill::LinearGradient {
                start: *start,
                end: *end,
                stops: bound_stops,
            })
        }
    }
}

fn bind_box_stroke(
    stroke: &ValidatedBoxStroke,
    theme_id: &ThemeId,
    colors: &IndexMap<ColorId, Rgba>,
    stroke_path: PathNode<'_>,
) -> Result<BoundBoxStroke, F10Error> {
    match stroke {
        ValidatedBoxStroke::Uniform(side) => Ok(BoundBoxStroke::Uniform(bind_stroke_side(
            side,
            theme_id,
            colors,
            stroke_path,
        )?)),
        ValidatedBoxStroke::PerSide(sides) => {
            let top = match &sides.top {
                Some(side) => Some(bind_stroke_side(
                    side,
                    theme_id,
                    colors,
                    stroke_path.field("top"),
                )?),
                None => None,
            };
            let right = match &sides.right {
                Some(side) => Some(bind_stroke_side(
                    side,
                    theme_id,
                    colors,
                    stroke_path.field("right"),
                )?),
                None => None,
            };
            let bottom = match &sides.bottom {
                Some(side) => Some(bind_stroke_side(
                    side,
                    theme_id,
                    colors,
                    stroke_path.field("bottom"),
                )?),
                None => None,
            };
            let left = match &sides.left {
                Some(side) => Some(bind_stroke_side(
                    side,
                    theme_id,
                    colors,
                    stroke_path.field("left"),
                )?),
                None => None,
            };
            Ok(BoundBoxStroke::PerSide(BoundBoxStrokeSides {
                top,
                right,
                bottom,
                left,
            }))
        }
    }
}

fn bind_stroke_side(
    side: &ValidatedStrokeSide,
    theme_id: &ThemeId,
    colors: &IndexMap<ColorId, Rgba>,
    side_path: PathNode<'_>,
) -> Result<BoundStrokeSide, F10Error> {
    let color = resolve_color(&side.color, theme_id, colors, side_path.field("color"))?;
    Ok(BoundStrokeSide {
        weight: side.weight,
        color,
        style: side.style,
    })
}

fn bind_text(
    text: ValidatedText,
    theme_id: &ThemeId,
    theme: &BoundTheme,
    ast_path: PathNode<'_>,
    page_ctx: &PageNumberContext<'_>,
    span_collector: &mut SpanCollector<'_>,
) -> Result<BoundText, F10Error> {
    let text_style = lookup_text_style(
        theme,
        theme_id,
        &text.text_style,
        ast_path.field("textStyle"),
    )?;

    let base_color = match &text.color {
        Some(spec) => resolve_color(spec, theme_id, &theme.colors, ast_path.field("color"))?,
        None => text_style.color,
    };

    let base_style = run_style_from_text_style(text_style, base_color);

    let ctx = InlineBindContext {
        theme_id,
        theme,
        text_style,
        page_ctx,
    };
    let mut active_link = ActiveLink::None;
    let mut sink = InlineRunSink::default();
    bind_inlines(
        text.runs,
        ast_path.field("runs"),
        &ctx,
        base_style,
        &mut active_link,
        &mut sink,
    )?;

    for cap in sink.spans {
        span_collector.out.push(BoundSpan {
            id: cap.id,
            ast_path: cap.ast_path,
            owner: BoundSpanOwner::Text {
                node_id: span_collector.node_id,
            },
            byte_start: cap.byte_start,
            byte_end: cap.byte_end,
        });
    }

    Ok(BoundText {
        text_style: text.text_style,
        base_style,
        leading: text_style.leading,
        align: text.align,
        runs: sink.runs,
        links: sink.links,
    })
}

fn bind_list(
    list: ValidatedList,
    theme_id: &ThemeId,
    theme: &BoundTheme,
    ast_path: PathNode<'_>,
    page_ctx: &PageNumberContext<'_>,
    span_collector: &mut SpanCollector<'_>,
) -> Result<BoundList, F10Error> {
    let text_style = lookup_text_style(
        theme,
        theme_id,
        &list.text_style,
        ast_path.field("textStyle"),
    )?;

    let base_color = match &list.color {
        Some(spec) => resolve_color(spec, theme_id, &theme.colors, ast_path.field("color"))?,
        None => text_style.color,
    };

    let base_style = run_style_from_text_style(text_style, base_color);

    let marker_text_style = match &list.marker_text_style {
        Some(style_id) => Some(lookup_text_style(
            theme,
            theme_id,
            style_id,
            ast_path.field("markerTextStyle"),
        )?),
        None => None,
    };

    // Marker color precedence lattice:
    // `markerColor` > `markerTextStyle.color` (when set) > `color` > `textStyle.color`.
    let marker_color = match &list.marker_color {
        Some(spec) => resolve_color(spec, theme_id, &theme.colors, ast_path.field("markerColor"))?,
        None => match marker_text_style {
            Some(style) => style.color,
            None => base_color,
        },
    };

    let marker = match list.marker {
        ValidatedListMarker::Disc { size } => BoundListMarker::Disc {
            size,
            color: marker_color,
        },
        ValidatedListMarker::Square { size } => BoundListMarker::Square {
            size,
            color: marker_color,
        },
        ValidatedListMarker::Dash { width, thickness } => BoundListMarker::Dash {
            width,
            thickness,
            color: marker_color,
        },
        ValidatedListMarker::Number { start, suffix } => {
            let effective_ts = marker_text_style.unwrap_or(text_style);
            BoundListMarker::Number {
                start,
                suffix,
                style: run_style_from_text_style(effective_ts, marker_color),
                leading: effective_ts.leading,
            }
        }
    };

    let ctx = InlineBindContext {
        theme_id,
        theme,
        text_style,
        page_ctx,
    };
    let mut next_item_index = 0_usize;
    let items = bind_list_items(
        list.items,
        ast_path.field("items"),
        &ctx,
        base_style,
        &mut next_item_index,
        span_collector,
    )?;

    Ok(BoundList {
        text_style: list.text_style,
        base_style,
        leading: text_style.leading,
        marker,
        indent: list.indent,
        sub_indent: list.sub_indent,
        item_gap: list.item_gap,
        items,
    })
}

fn bind_list_items(
    items: Vec<ValidatedListItem>,
    items_path: PathNode<'_>,
    ctx: &InlineBindContext<'_>,
    base_style: BoundRunStyle,
    next_item_index: &mut usize,
    span_collector: &mut SpanCollector<'_>,
) -> Result<Vec<BoundListItem>, F10Error> {
    let mut bound = Vec::with_capacity(items.len());
    for (idx, item) in items.into_iter().enumerate() {
        let item_index = *next_item_index;
        *next_item_index += 1;
        let item_path = items_path.index(idx);
        let mut active_link = ActiveLink::None;
        let mut sink = InlineRunSink::default();
        bind_inlines(
            item.runs,
            item_path.field("runs"),
            ctx,
            base_style,
            &mut active_link,
            &mut sink,
        )?;
        for cap in sink.spans {
            span_collector.out.push(BoundSpan {
                id: cap.id,
                ast_path: cap.ast_path,
                owner: BoundSpanOwner::ListItem {
                    node_id: span_collector.node_id,
                    item_index,
                },
                byte_start: cap.byte_start,
                byte_end: cap.byte_end,
            });
        }
        let children = bind_list_items(
            item.children,
            item_path.field("children"),
            ctx,
            base_style,
            next_item_index,
            span_collector,
        )?;
        bound.push(BoundListItem {
            runs: sink.runs,
            links: sink.links,
            children,
        });
    }
    Ok(bound)
}

pub(super) fn lookup_text_style<'a>(
    theme: &'a BoundTheme,
    theme_id: &ThemeId,
    style_id: &TextStyleId,
    ast_path: PathNode<'_>,
) -> Result<&'a BoundTextStyle, F10Error> {
    theme
        .text_styles
        .get(style_id)
        .ok_or_else(|| F10Error::UnknownTextStyle {
            ast_path: ast_path.to_path_string(),
            theme: theme_id.as_str().to_owned(),
            style: style_id.as_str().to_owned(),
        })
}

pub(super) fn run_style_from_text_style(text_style: &BoundTextStyle, color: Rgba) -> BoundRunStyle {
    BoundRunStyle {
        font_stack: text_style.font_stack,
        size: text_style.size,
        weight: text_style.weight,
        italic: text_style.italic,
        letter_spacing: text_style.letter_spacing,
        color,
        tnum: text_style.tnum,
        underline: false,
        superscript: false,
    }
}

pub(super) fn bind_inlines(
    runs: Vec<ValidatedInline>,
    runs_path: PathNode<'_>,
    ctx: &InlineBindContext<'_>,
    current_style: BoundRunStyle,
    active_link: &mut ActiveLink,
    sink: &mut InlineRunSink,
) -> Result<(), F10Error> {
    for (idx, run) in runs.into_iter().enumerate() {
        match run {
            ValidatedInline::Text(text) => {
                sink.push_text(Cow::Owned(text), current_style, active_link);
            }
            ValidatedInline::Strong(child_runs) => {
                let run_path = runs_path.index(idx);
                let mut next_style = current_style;
                next_style.weight = ctx
                    .text_style
                    .strong_weight
                    .unwrap_or_else(|| current_style.weight.max(700));
                if let Some(strong_color) = ctx.text_style.strong_color {
                    next_style.color = strong_color;
                }
                bind_inlines(
                    child_runs,
                    run_path.field("runs"),
                    ctx,
                    next_style,
                    active_link,
                    sink,
                )?;
            }
            ValidatedInline::Emph(child_runs) => {
                let run_path = runs_path.index(idx);
                let mut next_style = current_style;
                next_style.italic = true;
                bind_inlines(
                    child_runs,
                    run_path.field("runs"),
                    ctx,
                    next_style,
                    active_link,
                    sink,
                )?;
            }
            ValidatedInline::Sup(child_runs) => {
                let run_path = runs_path.index(idx);
                if current_style.superscript {
                    return Err(F10Error::NestedInline {
                        ast_path: run_path.to_path_string(),
                        kind: NestedInlineKind::Sup,
                    });
                }
                let mut next_style = current_style;
                next_style.superscript = true;
                bind_inlines(
                    child_runs,
                    run_path.field("runs"),
                    ctx,
                    next_style,
                    active_link,
                    sink,
                )?;
            }
            ValidatedInline::Link {
                target,
                runs: child_runs,
            } => {
                let run_path = runs_path.index(idx);
                match active_link {
                    ActiveLink::None => {}
                    ActiveLink::Pending(_) | ActiveLink::Allocated(_) => {
                        return Err(F10Error::NestedInline {
                            ast_path: run_path.to_path_string(),
                            kind: NestedInlineKind::Link,
                        });
                    }
                }
                match &target {
                    ValidatedLinkTarget::External(_) => {}
                    ValidatedLinkTarget::InternalPage {
                        target_id,
                        target_page_index,
                    } => {
                        if ctx
                            .page_ctx
                            .pages
                            .get(*target_page_index)
                            .and_then(|page| page.id.as_ref())
                            != Some(target_id)
                        {
                            return Err(F10Error::UnknownPageRef {
                                ast_path: run_path.field("href").to_path_string(),
                                target_id: target_id.as_str().to_owned(),
                            });
                        }
                    }
                }
                let mut next_style = current_style;
                if let Some(link_color) = ctx.text_style.link_color {
                    next_style.color = link_color;
                }
                next_style.underline |= ctx.text_style.link_underline;
                let mut link_state = ActiveLink::Pending(target);
                bind_inlines(
                    child_runs,
                    run_path.field("runs"),
                    ctx,
                    next_style,
                    &mut link_state,
                    sink,
                )?;
            }
            ValidatedInline::Span {
                id,
                style,
                runs: child_runs,
            } => {
                let run_path = runs_path.index(idx);
                let span_slot = id.map(|span_id| {
                    let slot = sink.spans.len();
                    sink.spans.push(CapturedSpan {
                        id: span_id,
                        ast_path: run_path.to_path_string(),
                        byte_start: sink.total_byte_len,
                        byte_end: sink.total_byte_len,
                    });
                    slot
                });
                let (next_text_style, next_style) = apply_span_style(
                    current_style,
                    &style,
                    ctx.text_style,
                    ctx.theme_id,
                    ctx.theme,
                    run_path.field("style"),
                )?;
                let next_ctx = InlineBindContext {
                    theme_id: ctx.theme_id,
                    theme: ctx.theme,
                    text_style: next_text_style,
                    page_ctx: ctx.page_ctx,
                };
                bind_inlines(
                    child_runs,
                    run_path.field("runs"),
                    &next_ctx,
                    next_style,
                    active_link,
                    sink,
                )?;
                if let Some(slot) = span_slot
                    && let Some(entry) = sink.spans.get_mut(slot)
                {
                    entry.byte_end = sink.total_byte_len;
                }
            }
            ValidatedInline::PageNumber => {
                sink.push_text(
                    Cow::Borrowed(ctx.page_ctx.page_number),
                    current_style,
                    active_link,
                );
            }
            ValidatedInline::TotalPages => {
                sink.push_text(
                    Cow::Borrowed(ctx.page_ctx.total_pages),
                    current_style,
                    active_link,
                );
            }
            ValidatedInline::PageRef {
                target_id,
                target_page_index,
            } => {
                let target_page = ctx.page_ctx.pages.get(target_page_index).ok_or_else(|| {
                    let run_path = runs_path.index(idx);
                    F10Error::UnknownPageRef {
                        ast_path: run_path.field("targetId").to_path_string(),
                        target_id: target_id.as_str().to_owned(),
                    }
                })?;
                sink.push_text(
                    Cow::Borrowed(&target_page.page_number),
                    current_style,
                    active_link,
                );
            }
        }
    }
    Ok(())
}

fn apply_span_style<'a>(
    current: BoundRunStyle,
    span_style: &ValidatedSpanStyle,
    current_text_style: &'a BoundTextStyle,
    theme_id: &ThemeId,
    theme: &'a BoundTheme,
    style_path: PathNode<'_>,
) -> Result<(&'a BoundTextStyle, BoundRunStyle), F10Error> {
    let ValidatedSpanStyle {
        text_style,
        font_role,
        size,
        weight,
        italic,
        letter_spacing,
        color,
        tnum,
    } = span_style;

    let (active_text_style, mut next) = match text_style {
        Some(style_id) => {
            let resolved =
                lookup_text_style(theme, theme_id, style_id, style_path.field("textStyle"))?;
            let mut base = run_style_from_text_style(resolved, resolved.color);
            base.underline = current.underline;
            base.superscript = current.superscript;
            (resolved, base)
        }
        None => (current_text_style, current),
    };
    if let Some(role) = font_role {
        let font_stack =
            theme
                .fonts
                .get(role)
                .copied()
                .ok_or_else(|| F10Error::UnknownFontRole {
                    ast_path: style_path.field("fontRole").to_path_string(),
                    theme: theme_id.as_str().to_owned(),
                    role: role.as_str().to_owned(),
                })?;
        next.font_stack = font_stack;
    }
    if let Some(size) = size {
        next.size = *size;
    }
    if let Some(weight) = weight {
        next.weight = *weight;
    }
    if let Some(italic) = italic {
        next.italic = *italic;
    }
    if let Some(letter_spacing) = letter_spacing {
        next.letter_spacing = *letter_spacing;
    }
    if let Some(color_spec) = color {
        next.color = resolve_color(
            color_spec,
            theme_id,
            &theme.colors,
            style_path.field("color"),
        )?;
    }
    if let Some(tnum) = tnum {
        next.tnum = *tnum;
    }
    Ok((active_text_style, next))
}

fn lookup_theme<'a>(
    themes: &'a IndexMap<ThemeId, BoundTheme>,
    theme_id: &ThemeId,
    ast_path: PathNode<'_>,
) -> Result<&'a BoundTheme, F10Error> {
    themes.get(theme_id).ok_or_else(|| F10Error::UnknownTheme {
        ast_path: ast_path.to_path_string(),
        theme: theme_id.as_str().to_owned(),
    })
}

pub(super) fn resolve_optional_color(
    spec: Option<&ColorSpec>,
    theme_id: &ThemeId,
    colors: &IndexMap<ColorId, Rgba>,
    ast_path: PathNode<'_>,
) -> Result<Option<Rgba>, F10Error> {
    spec.map(|color_spec| resolve_color(color_spec, theme_id, colors, ast_path))
        .transpose()
}

pub(super) fn resolve_color(
    spec: &ColorSpec,
    theme_id: &ThemeId,
    colors: &IndexMap<ColorId, Rgba>,
    ast_path: PathNode<'_>,
) -> Result<Rgba, F10Error> {
    match spec {
        ColorSpec::Literal(rgba) => Ok(*rgba),
        ColorSpec::Token(token) => {
            colors
                .get(token)
                .copied()
                .ok_or_else(|| F10Error::UnknownColorToken {
                    ast_path: ast_path.to_path_string(),
                    theme: theme_id.as_str().to_owned(),
                    token: token.as_str().to_owned(),
                })
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::compiler::bind::hydrate::PathNode;
    use crate::spec::{TextStyleId, ThemeId};

    #[test]
    fn path_node_formats_all_segments_deterministically() {
        let page = PathNode::Page(2);
        let fill = page.field("fill");
        let stops = fill.field("stops");
        let stop = stops.index(1);
        assert_eq!(
            stop.field("color").to_path_string(),
            "pages[2].fill.stops[1].color"
        );

        let root = PathNode::Root("pages[0].root");
        let runs = root.field("runs");
        let run0 = runs.index(0);
        let style = run0.field("style");
        assert_eq!(
            style.field("fontRole").to_path_string(),
            "pages[0].root.runs[0].style.fontRole"
        );

        let theme_id = ThemeId::new_unchecked("dark\"1".to_owned());
        let style_id = TextStyleId::new_unchecked("body\\a".to_owned());
        let text_style = PathNode::TextStyle(&theme_id, &style_id);
        assert_eq!(
            text_style.field("strongColor").to_path_string(),
            "themes[\"dark\\\"1\"].textStyles[\"body\\\\a\"].strongColor"
        );
    }
}
