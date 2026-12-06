//! Pass 2 hydration logic lowering `ValidatedDocument` + `FontSet` into `BoundDocument`.

use std::fmt::Write as _;
use std::hash::{Hash, Hasher};
use std::sync::Arc;

use indexmap::{Equivalent, IndexMap};

use crate::charts::{
    BarSeriesInput, CalloutMark, ChartMark, ChartRenderSpec, ChartTheme, GroupedBarsInput,
    LineSeriesInput, MultiScenarioLinesInput, ReferenceLineMark, StackedTimelineBarsInput,
    TimelineBarsInput, VarianceBridgeInput, VarianceBridgeStepInput,
};
use crate::compiler::bind::table::{bind_table, bind_table_style};
use crate::compiler::bind::{
    BoundBox, BoundBoxStroke, BoundBoxStrokeSides, BoundChart, BoundDocument, BoundFill,
    BoundFontFamily, BoundFontStack, BoundGradientStop, BoundImage, BoundImageAsset,
    BoundIndexedNode, BoundList, BoundListItem, BoundListMarker, BoundNode, BoundPage, BoundRule,
    BoundRunStyle, BoundStrokeSide, BoundText, BoundTextRun, BoundTextStyle, BoundTheme,
    FontStackId, ImageAssetId,
};
use crate::compiler::format_map_key;
use crate::compiler::ingest::chart::{
    ValidatedBarSeries, ValidatedChart, ValidatedChartMark, ValidatedChartSpec, ValidatedChartTheme,
};
use crate::compiler::ingest::{
    IndexedNode, ValidatedBox, ValidatedBoxStroke, ValidatedDocument, ValidatedFill,
    ValidatedGridItems, ValidatedInline, ValidatedLinkTarget, ValidatedList, ValidatedListItem,
    ValidatedListMarker, ValidatedNode, ValidatedRule, ValidatedSpanStyle, ValidatedStrokeSide,
    ValidatedText, ValidatedTextStyle, ValidatedTheme,
};
use crate::error::{F10Error, NestedInlineKind};
use crate::fonts::FontSet;
use crate::id::{FontFaceId, NodeId};
use crate::images::{ImageAssets, decode_image};
use crate::spec::{
    AssetKey, ColorId, ColorSpec, FontRoleId, Rgba, TableStyleId, TextStyleId, ThemeId,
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

struct FontStackInterner {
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

    fn stack(&self, id: FontStackId) -> Option<&BoundFontStack> {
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
        key: &AssetKey,
        key_path: PathNode<'_>,
        images: &ImageAssets,
        fonts: &FontSet,
    ) -> Result<ImageAssetId, F10Error> {
        if let Some(&existing) = self.by_key.get(key) {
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
            payload: decoded.payload,
        });
        self.by_key.insert(key.clone(), id);
        Ok(id)
    }

    fn into_assets(self) -> Vec<BoundImageAsset> {
        self.assets
    }
}

pub(super) enum ActiveLink<'a> {
    None,
    Pending(&'a ValidatedLinkTarget),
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

#[derive(Default)]
pub(super) struct InlineRunSink {
    pub(super) runs: Vec<BoundTextRun>,
    pub(super) links: Vec<ValidatedLinkTarget>,
}

impl InlineRunSink {
    fn push_text(&mut self, text: &str, style: BoundRunStyle, active_link: &mut ActiveLink<'_>) {
        if text.is_empty() {
            return;
        }
        let link_index = match *active_link {
            ActiveLink::None => None,
            ActiveLink::Pending(target) => {
                let index = self.links.len();
                self.links.push(target.clone());
                *active_link = ActiveLink::Allocated(index);
                Some(index)
            }
            ActiveLink::Allocated(index) => Some(index),
        };
        if let Some(last) = self.runs.last_mut()
            && last.style == style
            && last.link_index == link_index
        {
            last.text.push_str(text);
        } else {
            self.runs.push(BoundTextRun {
                text: text.to_owned(),
                style,
                link_index,
            });
        }
    }
}

pub(super) fn bind_document(
    doc: &ValidatedDocument,
    fonts: &FontSet,
    images: &ImageAssets,
) -> Result<BoundDocument, F10Error> {
    // Stage 1: eagerly validate all theme font stacks and bind all themes in deterministic IndexMap order.
    let mut font_interner = FontStackInterner::new();
    let mut themes = IndexMap::with_capacity(doc.themes.len());
    for (theme_id, validated_theme) in &doc.themes {
        let bound_theme = bind_theme(theme_id, validated_theme, fonts, &mut font_interner)?;
        themes.insert(theme_id.clone(), bound_theme);
    }

    if !themes.contains_key(&doc.default_theme) {
        return Err(F10Error::UnknownTheme {
            ast_path: "defaultTheme".to_owned(),
            theme: doc.default_theme.as_str().to_owned(),
        });
    }

    // Stage 2: resolve static page numbers (`override ?? 1-based physical index`) and page fills.
    let mut pages = Vec::with_capacity(doc.pages.len());
    for (page_index, page) in doc.pages.iter().enumerate() {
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
        let page_number = match &page.page_number {
            Some(override_value) => override_value.clone(),
            None => (page_index + 1).to_string(),
        };
        pages.push(BoundPage {
            id: page.id.clone(),
            size: page.size,
            fill,
            page_number,
            bookmark: page.bookmark.clone(),
            active_theme: page.active_theme.clone(),
            root: page.root,
        });
    }

    // Stage 3: bind nodes in exact 1:1 Pass 1 pre-order `NodeId` order.
    // Pass 1 already resolves `box.theme ?? parent_theme` into `IndexedNode.active_theme`.
    let parents = compute_parent_links(doc.nodes());
    let total_pages = pages.len().to_string();
    let mut image_interner = ImageAssetInterner::new();
    let mut nodes = Vec::with_capacity(doc.nodes().len());
    for node in doc.nodes() {
        let node_path = PathNode::Root(&node.ast_path);
        let active_theme_id = &node.active_theme;
        let active_theme = lookup_theme(&themes, active_theme_id, node_path.field("theme"))?;
        let page = pages
            .get(node.page_index)
            .ok_or_else(|| F10Error::InvalidValue {
                ast_path: node.ast_path.clone(),
                reason: format!(
                    "node page index {} out of bounds for {} pages",
                    node.page_index,
                    pages.len()
                ),
            })?;

        let kind = match &node.kind {
            ValidatedNode::Box(validated_box) => BoundNode::Box(bind_box(
                validated_box,
                active_theme_id,
                &active_theme.colors,
                node_path,
            )?),
            ValidatedNode::Stack(validated_stack) => BoundNode::Stack(validated_stack.clone()),
            ValidatedNode::Row(validated_row) => BoundNode::Row(validated_row.clone()),
            ValidatedNode::Grid(validated_grid) => BoundNode::Grid(validated_grid.clone()),
            ValidatedNode::Layer(validated_layer) => BoundNode::Layer(validated_layer.clone()),
            ValidatedNode::Text(validated_text) => {
                let page_ctx = PageNumberContext {
                    page_number: &page.page_number,
                    total_pages: &total_pages,
                    pages: &pages,
                };
                BoundNode::Text(bind_text(
                    validated_text,
                    active_theme_id,
                    active_theme,
                    node_path,
                    &page_ctx,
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
                    active_theme_id,
                    active_theme,
                    node_path,
                    &page_ctx,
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
                    active_theme_id,
                    active_theme,
                    node_path,
                    &page_ctx,
                )?)
            }
            ValidatedNode::Image(validated_image) => {
                let asset_id = image_interner.intern(
                    &validated_image.key,
                    node_path.field("key"),
                    images,
                    fonts,
                )?;
                BoundNode::Image(BoundImage {
                    asset_id,
                    fit: validated_image.fit,
                })
            }
            ValidatedNode::Chart(validated_chart) => BoundNode::Chart(bind_chart(
                validated_chart,
                active_theme_id,
                active_theme,
                node_path,
            )?),
            ValidatedNode::Rule(validated_rule) => BoundNode::Rule(bind_rule(
                validated_rule,
                active_theme_id,
                &active_theme.colors,
                node_path,
            )?),
        };

        nodes.push(BoundIndexedNode {
            id: node.id,
            parent: parents.get(node.id.as_usize()).copied().flatten(),
            page_index: node.page_index,
            ast_path: node.ast_path.clone(),
            label: node.label.clone(),
            active_theme: active_theme_id.clone(),
            kind,
        });
    }

    Ok(BoundDocument {
        metadata: doc.metadata.clone(),
        #[cfg(test)]
        default_page_size: doc.default_page_size,
        #[cfg(test)]
        themes,
        #[cfg(test)]
        default_theme: doc.default_theme.clone(),
        pages,
        page_index_by_id: doc.page_index_by_id.clone(),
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
    theme: &ValidatedTheme,
    fonts: &FontSet,
    interner: &mut FontStackInterner,
) -> Result<BoundTheme, F10Error> {
    let mut bound_fonts = IndexMap::with_capacity(theme.fonts.len());
    for (role_id, raw_stack) in &theme.fonts {
        let mut resolved = Vec::with_capacity(raw_stack.len());
        for (idx, raw_family) in raw_stack.iter().enumerate() {
            let Some(entry) = fonts.resolve_family(raw_family) else {
                let theme_path = format_map_key("themes", theme_id.as_str());
                let fonts_root = format!("{theme_path}.fonts");
                let role_path = format_map_key(&fonts_root, role_id.as_str());
                return Err(F10Error::UnknownFontFamily {
                    ast_path: format!("{role_path}[{idx}]"),
                    theme: theme_id.as_str().to_owned(),
                    role: role_id.as_str().to_owned(),
                    family: raw_family.clone(),
                });
            };
            resolved.push(entry);
        }
        let stack_id = interner.intern(&resolved);
        bound_fonts.insert(role_id.clone(), stack_id);
    }

    let mut bound_text_styles = IndexMap::with_capacity(theme.text_styles.len());
    for (style_id, style) in &theme.text_styles {
        let style_path = PathNode::TextStyle(theme_id, style_id);
        let bound_style =
            bind_text_style(theme_id, style, &theme.colors, &bound_fonts, style_path)?;
        bound_text_styles.insert(style_id.clone(), bound_style);
    }

    let chart = match &theme.chart {
        Some(chart_theme) => Some(Arc::new(bind_chart_theme(
            theme_id,
            chart_theme,
            &theme.colors,
            &bound_fonts,
            interner,
        )?)),
        None => None,
    };

    let mut bound_theme = BoundTheme {
        colors: theme.colors.clone(),
        fonts: bound_fonts,
        text_styles: bound_text_styles,
        table_styles: IndexMap::with_capacity(theme.table_styles.len()),
        chart,
    };

    for (style_id, style) in &theme.table_styles {
        let bound_style = bind_table_style(style, theme_id, &bound_theme, style_id)?;
        bound_theme
            .table_styles
            .insert(style_id.clone(), bound_style);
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
    let strong_color = match strong_color {
        Some(spec) => Some(resolve_color(
            spec,
            theme_id,
            colors,
            style_path.field("strongColor"),
        )?),
        None => None,
    };
    let link_color = match link_color {
        Some(spec) => Some(resolve_color(
            spec,
            theme_id,
            colors,
            style_path.field("linkColor"),
        )?),
        None => None,
    };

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
        child: *child,
    })
}

fn bind_chart_theme(
    theme_id: &ThemeId,
    chart: &ValidatedChartTheme,
    colors: &IndexMap<ColorId, Rgba>,
    fonts: &IndexMap<FontRoleId, FontStackId>,
    interner: &FontStackInterner,
) -> Result<ChartTheme, F10Error> {
    let chart_path = PathNode::ChartTheme(theme_id);
    let font_stack_id =
        fonts
            .get(&chart.font_role)
            .copied()
            .ok_or_else(|| F10Error::UnknownFontRole {
                ast_path: chart_path.field("fontRole").to_path_string(),
                theme: theme_id.as_str().to_owned(),
                role: chart.font_role.as_str().to_owned(),
            })?;
    let font_families = interner
        .stack(font_stack_id)
        .ok_or_else(|| F10Error::UnknownFontRole {
            ast_path: chart_path.field("fontRole").to_path_string(),
            theme: theme_id.as_str().to_owned(),
            role: chart.font_role.as_str().to_owned(),
        })?
        .families
        .iter()
        .map(|f| f.canonical_name.clone())
        .collect();

    let series_path = chart_path.field("series");
    let mut series = Vec::with_capacity(chart.series.len());
    for (idx, color_spec) in chart.series.iter().enumerate() {
        series.push(resolve_color(
            color_spec,
            theme_id,
            colors,
            series_path.index(idx),
        )?);
    }

    Ok(ChartTheme {
        font_families,
        series,
        actual_color: resolve_color(
            &chart.actual_color,
            theme_id,
            colors,
            chart_path.field("actualColor"),
        )?,
        forecast_color: resolve_color(
            &chart.forecast_color,
            theme_id,
            colors,
            chart_path.field("forecastColor"),
        )?,
        positive_color: resolve_color(
            &chart.positive_color,
            theme_id,
            colors,
            chart_path.field("positiveColor"),
        )?,
        negative_color: resolve_color(
            &chart.negative_color,
            theme_id,
            colors,
            chart_path.field("negativeColor"),
        )?,
        muted_bar_color: resolve_color(
            &chart.muted_bar_color,
            theme_id,
            colors,
            chart_path.field("mutedBarColor"),
        )?,
        axis_color: resolve_color(
            &chart.axis_color,
            theme_id,
            colors,
            chart_path.field("axisColor"),
        )?,
        grid_color: resolve_color(
            &chart.grid_color,
            theme_id,
            colors,
            chart_path.field("gridColor"),
        )?,
        label_color: resolve_color(
            &chart.label_color,
            theme_id,
            colors,
            chart_path.field("labelColor"),
        )?,
        muted_label_color: resolve_color(
            &chart.muted_label_color,
            theme_id,
            colors,
            chart_path.field("mutedLabelColor"),
        )?,
        forecast_zone_fill: resolve_color(
            &chart.forecast_zone_fill,
            theme_id,
            colors,
            chart_path.field("forecastZoneFill"),
        )?,
        legend_card_fill: resolve_color(
            &chart.legend_card_fill,
            theme_id,
            colors,
            chart_path.field("legendCardFill"),
        )?,
        legend_card_border: resolve_color(
            &chart.legend_card_border,
            theme_id,
            colors,
            chart_path.field("legendCardBorder"),
        )?,
        callout_fill: resolve_color(
            &chart.callout_fill,
            theme_id,
            colors,
            chart_path.field("calloutFill"),
        )?,
        reference_line_color: resolve_color(
            &chart.reference_line_color,
            theme_id,
            colors,
            chart_path.field("referenceLineColor"),
        )?,
        marker_halo_color: resolve_color(
            &chart.marker_halo_color,
            theme_id,
            colors,
            chart_path.field("markerHaloColor"),
        )?,
        compact_thresholds: chart.compact_thresholds,
        min_plot_size: chart.min_plot_size,
        typography: chart.typography,
    })
}

fn bind_chart(
    chart: &ValidatedChart,
    theme_id: &ThemeId,
    theme: &BoundTheme,
    ast_path: PathNode<'_>,
) -> Result<BoundChart, F10Error> {
    let Some(chart_theme) = theme.chart.as_ref() else {
        return Err(F10Error::MissingChartTheme {
            ast_path: ast_path.to_path_string(),
            theme: theme_id.as_str().to_owned(),
        });
    };

    let spec_path = ast_path.field("spec");
    let spec = match &chart.spec {
        ValidatedChartSpec::TimelineBars(tb) => {
            let actual_color = match &tb.actual_color {
                Some(color_spec) => Some(resolve_color(
                    color_spec,
                    theme_id,
                    &theme.colors,
                    spec_path.field("actualColor"),
                )?),
                None => None,
            };
            let forecast_color = match &tb.forecast_color {
                Some(color_spec) => Some(resolve_color(
                    color_spec,
                    theme_id,
                    &theme.colors,
                    spec_path.field("forecastColor"),
                )?),
                None => None,
            };
            let marks =
                bind_chart_marks(&tb.marks, theme_id, &theme.colors, spec_path.field("marks"))?;
            ChartRenderSpec::TimelineBars(TimelineBarsInput {
                categories: tb.categories.clone(),
                values: tb.values.clone(),
                forecast_start: tb.forecast_start,
                actual_color,
                forecast_color,
                actual_label: tb.actual_label.clone(),
                forecast_label: tb.forecast_label.clone(),
                axis_label: tb.axis_label.clone(),
                value_fmt: tb.value_fmt.clone(),
                y_lim: tb.y_lim,
                show_values: tb.show_values,
                legend_loc: tb.legend_loc,
                legend_ncol: tb.legend_ncol,
                marks,
            })
        }
        ValidatedChartSpec::StackedTimelineBars(stb) => {
            let series = bind_bar_series(
                &stb.series,
                theme_id,
                &theme.colors,
                spec_path.field("series"),
            )?;
            let marks = bind_chart_marks(
                &stb.marks,
                theme_id,
                &theme.colors,
                spec_path.field("marks"),
            )?;
            ChartRenderSpec::StackedTimelineBars(StackedTimelineBarsInput {
                categories: stb.categories.clone(),
                series,
                forecast_start: stb.forecast_start,
                axis_label: stb.axis_label.clone(),
                value_fmt: stb.value_fmt.clone(),
                y_lim: stb.y_lim,
                show_totals: stb.show_totals,
                legend_loc: stb.legend_loc,
                legend_ncol: stb.legend_ncol,
                marks,
            })
        }
        ValidatedChartSpec::GroupedBars(gb) => {
            let series = bind_bar_series(
                &gb.series,
                theme_id,
                &theme.colors,
                spec_path.field("series"),
            )?;
            let marks =
                bind_chart_marks(&gb.marks, theme_id, &theme.colors, spec_path.field("marks"))?;
            ChartRenderSpec::GroupedBars(GroupedBarsInput {
                categories: gb.categories.clone(),
                series,
                axis_label: gb.axis_label.clone(),
                value_fmt: gb.value_fmt.clone(),
                y_lim: gb.y_lim,
                show_values: gb.show_values,
                legend_loc: gb.legend_loc,
                legend_ncol: gb.legend_ncol,
                marks,
            })
        }
        ValidatedChartSpec::MultiScenarioLines(msl) => {
            let series_path = spec_path.field("series");
            let mut series = Vec::with_capacity(msl.series.len());
            for (idx, s) in msl.series.iter().enumerate() {
                let s_path = series_path.index(idx);
                let color = match &s.color {
                    Some(color_spec) => Some(resolve_color(
                        color_spec,
                        theme_id,
                        &theme.colors,
                        s_path.field("color"),
                    )?),
                    None => None,
                };
                series.push(LineSeriesInput {
                    name: s.name.clone(),
                    values: s.values.clone(),
                    color,
                    line_style: s.line_style,
                    marker: s.marker,
                });
            }
            let marks = bind_chart_marks(
                &msl.marks,
                theme_id,
                &theme.colors,
                spec_path.field("marks"),
            )?;
            ChartRenderSpec::MultiScenarioLines(MultiScenarioLinesInput {
                categories: msl.categories.clone(),
                series,
                forecast_start: msl.forecast_start,
                axis_label: msl.axis_label.clone(),
                value_fmt: msl.value_fmt.clone(),
                y_lim: msl.y_lim,
                domain_mode: msl.domain_mode,
                end_labels: msl.end_labels,
                legend_loc: msl.legend_loc,
                legend_ncol: msl.legend_ncol,
                marks,
            })
        }
        ValidatedChartSpec::VarianceBridge(vb) => {
            let total_color = match &vb.total_color {
                Some(color_spec) => Some(resolve_color(
                    color_spec,
                    theme_id,
                    &theme.colors,
                    spec_path.field("totalColor"),
                )?),
                None => None,
            };
            let positive_color = match &vb.positive_color {
                Some(color_spec) => Some(resolve_color(
                    color_spec,
                    theme_id,
                    &theme.colors,
                    spec_path.field("positiveColor"),
                )?),
                None => None,
            };
            let negative_color = match &vb.negative_color {
                Some(color_spec) => Some(resolve_color(
                    color_spec,
                    theme_id,
                    &theme.colors,
                    spec_path.field("negativeColor"),
                )?),
                None => None,
            };
            let steps = vb
                .steps
                .iter()
                .map(|step| VarianceBridgeStepInput {
                    label: step.label.clone(),
                    kind: step.kind,
                    value: step.value,
                })
                .collect();
            let marks =
                bind_chart_marks(&vb.marks, theme_id, &theme.colors, spec_path.field("marks"))?;
            ChartRenderSpec::VarianceBridge(VarianceBridgeInput {
                steps,
                total_color,
                positive_color,
                negative_color,
                total_label: vb.total_label.clone(),
                positive_label: vb.positive_label.clone(),
                negative_label: vb.negative_label.clone(),
                axis_label: vb.axis_label.clone(),
                value_fmt: vb.value_fmt.clone(),
                y_lim: vb.y_lim,
                show_values: vb.show_values,
                legend_loc: vb.legend_loc,
                legend_ncol: vb.legend_ncol,
                marks,
            })
        }
    };

    Ok(BoundChart {
        theme: Arc::clone(chart_theme),
        spec,
    })
}

fn bind_bar_series(
    series: &[ValidatedBarSeries],
    theme_id: &ThemeId,
    colors: &IndexMap<ColorId, Rgba>,
    series_path: PathNode<'_>,
) -> Result<Vec<BarSeriesInput>, F10Error> {
    let mut out = Vec::with_capacity(series.len());
    for (idx, s) in series.iter().enumerate() {
        let s_path = series_path.index(idx);
        let color = match &s.color {
            Some(color_spec) => Some(resolve_color(
                color_spec,
                theme_id,
                colors,
                s_path.field("color"),
            )?),
            None => None,
        };
        out.push(BarSeriesInput {
            name: s.name.clone(),
            values: s.values.clone(),
            color,
        });
    }
    Ok(out)
}

fn bind_chart_marks(
    marks: &[ValidatedChartMark],
    theme_id: &ThemeId,
    colors: &IndexMap<ColorId, Rgba>,
    marks_path: PathNode<'_>,
) -> Result<Vec<ChartMark>, F10Error> {
    let mut out = Vec::with_capacity(marks.len());
    for (idx, mark) in marks.iter().enumerate() {
        let mark_path = marks_path.index(idx);
        match mark {
            ValidatedChartMark::ReferenceLine(rl) => {
                let color = match &rl.color {
                    Some(color_spec) => Some(resolve_color(
                        color_spec,
                        theme_id,
                        colors,
                        mark_path.field("color"),
                    )?),
                    None => None,
                };
                out.push(ChartMark::ReferenceLine(ReferenceLineMark {
                    value: rl.value,
                    label: rl.label.clone(),
                    color,
                    line_style: rl.line_style,
                }));
            }
            ValidatedChartMark::Callout(co) => {
                let color = match &co.color {
                    Some(color_spec) => Some(resolve_color(
                        color_spec,
                        theme_id,
                        colors,
                        mark_path.field("color"),
                    )?),
                    None => None,
                };
                out.push(ChartMark::Callout(CalloutMark {
                    category_index: co.category_index,
                    value: co.value,
                    text: co.text.clone(),
                    color,
                }));
            }
        }
    }
    Ok(out)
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
    text: &ValidatedText,
    theme_id: &ThemeId,
    theme: &BoundTheme,
    ast_path: PathNode<'_>,
    page_ctx: &PageNumberContext<'_>,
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
        &text.runs,
        ast_path.field("runs"),
        &ctx,
        base_style,
        &mut active_link,
        &mut sink,
    )?;

    Ok(BoundText {
        text_style: text.text_style.clone(),
        base_style,
        leading: text_style.leading,
        align: text.align,
        runs: sink.runs,
        links: sink.links,
    })
}

fn bind_list(
    list: &ValidatedList,
    theme_id: &ThemeId,
    theme: &BoundTheme,
    ast_path: PathNode<'_>,
    page_ctx: &PageNumberContext<'_>,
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

    let marker = match &list.marker {
        ValidatedListMarker::Disc { size } => BoundListMarker::Disc {
            size: *size,
            color: marker_color,
        },
        ValidatedListMarker::Square { size } => BoundListMarker::Square {
            size: *size,
            color: marker_color,
        },
        ValidatedListMarker::Dash { width, thickness } => BoundListMarker::Dash {
            width: *width,
            thickness: *thickness,
            color: marker_color,
        },
        ValidatedListMarker::Number { start, suffix } => {
            let effective_ts = marker_text_style.unwrap_or(text_style);
            BoundListMarker::Number {
                start: *start,
                suffix: suffix.clone(),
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
    let items = bind_list_items(&list.items, ast_path.field("items"), &ctx, base_style)?;

    Ok(BoundList {
        text_style: list.text_style.clone(),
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
    items: &[ValidatedListItem],
    items_path: PathNode<'_>,
    ctx: &InlineBindContext<'_>,
    base_style: BoundRunStyle,
) -> Result<Vec<BoundListItem>, F10Error> {
    let mut bound = Vec::with_capacity(items.len());
    for (idx, item) in items.iter().enumerate() {
        let item_path = items_path.index(idx);
        let mut active_link = ActiveLink::None;
        let mut sink = InlineRunSink::default();
        bind_inlines(
            &item.runs,
            item_path.field("runs"),
            ctx,
            base_style,
            &mut active_link,
            &mut sink,
        )?;
        let children =
            bind_list_items(&item.children, item_path.field("children"), ctx, base_style)?;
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
    runs: &[ValidatedInline],
    runs_path: PathNode<'_>,
    ctx: &InlineBindContext<'_>,
    current_style: BoundRunStyle,
    active_link: &mut ActiveLink<'_>,
    sink: &mut InlineRunSink,
) -> Result<(), F10Error> {
    for (idx, run) in runs.iter().enumerate() {
        match run {
            ValidatedInline::Text(text) => {
                sink.push_text(text, current_style, active_link);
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
                match *active_link {
                    ActiveLink::None => {}
                    ActiveLink::Pending(_) | ActiveLink::Allocated(_) => {
                        return Err(F10Error::NestedInline {
                            ast_path: run_path.to_path_string(),
                            kind: NestedInlineKind::Link,
                        });
                    }
                }
                match target {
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
                style,
                runs: child_runs,
            } => {
                let run_path = runs_path.index(idx);
                let (next_text_style, next_style) = apply_span_style(
                    current_style,
                    style,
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
            }
            ValidatedInline::PageNumber => {
                sink.push_text(ctx.page_ctx.page_number, current_style, active_link);
            }
            ValidatedInline::TotalPages => {
                sink.push_text(ctx.page_ctx.total_pages, current_style, active_link);
            }
            ValidatedInline::PageRef {
                target_id,
                target_page_index,
            } => {
                let target_page = ctx.page_ctx.pages.get(*target_page_index).ok_or_else(|| {
                    let run_path = runs_path.index(idx);
                    F10Error::UnknownPageRef {
                        ast_path: run_path.field("targetId").to_path_string(),
                        target_id: target_id.as_str().to_owned(),
                    }
                })?;
                sink.push_text(&target_page.page_number, current_style, active_link);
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
