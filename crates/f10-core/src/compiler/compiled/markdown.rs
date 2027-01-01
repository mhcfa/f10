//! Deterministic `MarkdownView::Layout` renderer for `CompiledDocument::to_markdown`.

use std::collections::BTreeSet;
use std::fmt::Write as _;

use indexmap::IndexSet;

use crate::charts::{
    ChartAxisBounds, ChartClipState, ChartCompactMode, ChartCornerLegendLoc,
    ChartExternalLegendLoc, ChartLegendStats, ChartResolvedDomains, ChartTreemapLabelBreakdown,
    MAX_COLLISION_TEXT_CHARS, truncate_inline_text,
};
use crate::compiler::bind::table::BoundTableRowKind;
use crate::compiler::bind::{BoundConnector, BoundDocument, BoundFill, BoundListMarker, BoundNode};
use crate::compiler::compiled::{CompiledDocument, MarkdownOptions};
use crate::compiler::ingest::{
    ValidatedEdgeRoute, ValidatedElbowBend, ValidatedGridItems, ValidatedPort, ValidatedSlotSize,
};
use crate::compiler::inspect::{
    AvailSize, CollapsedNode, OVERFLOW_THRESHOLD_PT, SLACK_THRESHOLD_PT, SelectedPages,
    WrapperDisplay, collect_node_diag_codes, format_positive_delta, laid_out_box_inner_rect,
    laid_out_chart_scene, laid_out_diagram_payload, laid_out_grid_payload, normalize_inline,
    resolve_box_inner_avail, resolve_collapsed_node, resolve_selected_pages,
};
use crate::compiler::layout::table::LaidOutTable;
use crate::compiler::layout::{
    LaidOutConnector, LaidOutConnectorCollision, LaidOutDocument, LaidOutGridItemPlacement,
    LaidOutGridRows, LaidOutList, LaidOutNodeKind,
};
use crate::diagnostic::{Diagnostic, DiagnosticCode};
use crate::error::F10Error;
use crate::geometry::{Pt, Rect, format_pt, format_pt_f64, normalize_f32_zero};
use crate::id::NodeId;
use crate::images::ImageFormat;
use crate::spec::{
    Align, ArrowHead, Direction, ImageFit, Justify, NumericScaleKind, PortSide, StrokeStyle,
    ThemeId, TreemapTiling,
};
use crate::text::ShapedParagraph;

const MAX_PREVIEW_CHARS: usize = 48;
const MAX_BUS_BRANCH_PREVIEW: usize = 6;
const IMAGE_CUE_EPS_PT: f64 = 0.05;
const DOMAIN_SCIENTIFIC_MAX_ABS: f64 = 1e15;
const DOMAIN_SCIENTIFIC_MIN_ABS: f64 = 1e-6;

struct NodeRenderArgs<'a> {
    node_id: NodeId,
    depth: usize,
    slot_tag: Option<&'a str>,
    parent_theme: &'a ThemeId,
    enclosing_avail: Option<AvailSize>,
}

struct RenderContext<'a> {
    doc: &'a BoundDocument,
    layout: &'a LaidOutDocument,
    wrappers: WrapperDisplay,
    node_diag_codes: Vec<IndexSet<DiagnosticCode>>,
}

pub(super) fn render_layout(
    compiled: &CompiledDocument,
    options: &MarkdownOptions,
) -> Result<String, F10Error> {
    let doc = compiled.doc();
    let selected = resolve_selected_pages(doc, options.pages.as_deref())?;
    let summary = compiled.summary();
    let diagnostics = compiled.diagnostics();

    let mut out = String::new();

    // 2-line document header (always reflects whole-document counts).
    let title = doc
        .metadata
        .title
        .as_deref()
        .map(normalize_inline)
        .unwrap_or_else(|| "Document".to_owned());
    let emit_status = if summary.can_emit_pdf {
        "ok"
    } else {
        "blocked"
    };
    let _ = writeln!(out, "# {title}");
    let _ = writeln!(
        out,
        "Pages: {} | Nodes: {} | Errors: {} | Warnings: {} | Emit PDF: {emit_status}",
        summary.page_count, summary.node_count, summary.error_count, summary.warning_count
    );

    // Scoped `## Diagnostics` section preserving exact canonical order.
    let scoped_diags = collect_scoped_diagnostics(diagnostics, &selected);
    if !scoped_diags.is_empty() {
        out.push_str("\n## Diagnostics\n\n");
        for diag in scoped_diags {
            write_diagnostic_line(&mut out, diag);
            out.push('\n');
        }
    }

    let page_indices: Vec<usize> = match selected {
        SelectedPages::All => (0..doc.pages.len()).collect(),
        SelectedPages::Filtered(set) => set.into_iter().collect(),
    };
    if page_indices.is_empty() {
        return Ok(out);
    }

    let mut node_diag_codes = collect_node_diag_codes(doc, diagnostics);
    attach_label_label_collision_codes(doc, compiled.layout(), &mut node_diag_codes);

    let ctx = RenderContext {
        doc,
        layout: compiled.layout(),
        wrappers: options.wrappers,
        node_diag_codes,
    };

    for page_idx in page_indices {
        let (Some(page), Some(page_summary)) =
            (doc.pages.get(page_idx), summary.pages.get(page_idx))
        else {
            continue;
        };

        out.push('\n');
        let page_num = page_summary.page;
        let _ = write!(out, "## Page {page_num}");
        let has_custom_number = page.page_number != page_num.to_string();
        match (page.id.as_ref(), has_custom_number) {
            (Some(id), true) => {
                let num = normalize_inline(&page.page_number);
                let _ = write!(out, " (`{id}`, number=\"{num}\")");
            }
            (Some(id), false) => {
                let _ = write!(out, " (`{id}`)");
            }
            (None, true) => {
                let num = normalize_inline(&page.page_number);
                let _ = write!(out, " (number=\"{num}\")");
            }
            (None, false) => {}
        }
        if let Some(bookmark) = &page.bookmark {
            let normalized = normalize_inline(bookmark);
            let _ = write!(out, " — \"{normalized}\"");
        }
        out.push('\n');

        let _ = write!(
            out,
            "Canvas: {}x{}pt | Theme: {} | Nodes: {} | Errors: {}",
            format_pt(page.size.width()),
            format_pt(page.size.height()),
            page.active_theme,
            page_summary.node_count,
            page_summary.error_count,
        );
        if page_summary.warning_count > 0 {
            let _ = write!(out, " | Warnings: {}", page_summary.warning_count);
        }
        if let Some(fill) = &page.fill {
            let _ = write!(out, " | Fill: {}", fill_kind_str(fill));
        }
        out.push_str("\n\n");

        match page.root {
            None => out.push_str("_(empty)_\n"),
            Some(root_id) => {
                ctx.render_node(
                    &mut out,
                    NodeRenderArgs {
                        node_id: root_id,
                        depth: 0,
                        slot_tag: None,
                        parent_theme: &page.active_theme,
                        enclosing_avail: Some(AvailSize::from_size(page.size)),
                    },
                );
            }
        }
    }

    Ok(out)
}

fn collect_scoped_diagnostics<'a>(
    diagnostics: &'a [Diagnostic],
    selected: &SelectedPages,
) -> Vec<&'a Diagnostic> {
    match selected {
        SelectedPages::All => diagnostics.iter().collect(),
        SelectedPages::Filtered(set) => {
            if set.is_empty() {
                return Vec::new();
            }
            diagnostics
                .iter()
                .filter(|diag| {
                    diag.page
                        .and_then(|p| usize::try_from(p.get()).ok())
                        .and_then(|n| n.checked_sub(1))
                        .is_some_and(|idx| set.contains(&idx))
                })
                .collect()
        }
    }
}

fn write_diagnostic_line(out: &mut String, diag: &Diagnostic) {
    out.push_str("- [");
    out.push_str(diag.severity.as_str());
    out.push(']');
    if let Some(page) = diag.page {
        let _ = write!(out, " Page {page}");
    }
    if let Some(page_id) = &diag.page_id {
        let _ = write!(out, " (`{page_id}`)");
    }
    let _ = write!(out, " `{}`", diag.code.as_str());
    if let Some(ast_path) = &diag.ast_path {
        let _ = write!(out, " `{ast_path}`");
    }
    if let Some(label) = &diag.label {
        let normalized = normalize_inline(label);
        let _ = write!(out, " (`{normalized}`)");
    } else if let Some(ancestor_label) = &diag.ancestor_label {
        let normalized = normalize_inline(ancestor_label);
        let _ = write!(out, " (in `{normalized}`)");
    }
    let normalized_msg = normalize_inline(&diag.message);
    let _ = write!(out, ": {normalized_msg}");
}

impl<'a> RenderContext<'a> {
    fn diag_codes(&self, id: NodeId) -> Option<&IndexSet<DiagnosticCode>> {
        self.node_diag_codes
            .get(id.as_usize())
            .filter(|set| !set.is_empty())
    }

    fn render_node(&self, out: &mut String, args: NodeRenderArgs<'_>) {
        let Some(CollapsedNode {
            bound,
            laid_out,
            enclosing_avail,
            enclosing_origin: _,
        }) = resolve_collapsed_node(
            self.doc,
            self.layout,
            self.wrappers,
            &self.node_diag_codes,
            args.node_id,
            args.enclosing_avail,
            None,
        )
        else {
            return;
        };

        self.render_resolved_node(
            out,
            bound,
            laid_out,
            NodeRenderArgs {
                node_id: bound.id,
                depth: args.depth,
                slot_tag: args.slot_tag,
                parent_theme: args.parent_theme,
                enclosing_avail,
            },
        );
    }

    fn render_resolved_node(
        &self,
        out: &mut String,
        node: &crate::compiler::bind::BoundIndexedNode,
        laid_out: &crate::compiler::layout::LaidOutNode,
        args: NodeRenderArgs<'_>,
    ) {
        let NodeRenderArgs {
            node_id: _,
            depth,
            slot_tag,
            parent_theme,
            enclosing_avail,
        } = args;
        let rect = laid_out.rect;
        let content_size = laid_out.content_size;

        // Node prefix: `<indent>- [slot_tag ]`<kind>`[ (`<label>`)] [<x>,<y> <w>x<h>pt]`
        for _ in 0..(depth * 2) {
            out.push(' ');
        }
        out.push_str("- ");
        if let Some(tag) = slot_tag {
            out.push_str(tag);
            out.push(' ');
        }
        let _ = write!(out, "`{}`", node.kind.kind_str());
        if let Some(label) = &node.label {
            let normalized = normalize_inline(label);
            let _ = write!(out, " (`{normalized}`)");
        }
        let _ = write!(
            out,
            " [{},{} {}x{}pt]",
            format_pt(rect.x()),
            format_pt(rect.y()),
            format_pt(rect.width()),
            format_pt(rect.height()),
        );

        // Optional `| id=<element_id>` when node carries a page-unique `id`.
        if let Some(element_id) = &node.element_id {
            let _ = write!(out, " | id={element_id}");
        }

        // Optional `| theme=<id>` when active theme diverges from rendered parent theme.
        if &node.active_theme != parent_theme {
            let _ = write!(out, " | theme={}", node.active_theme);
        }

        // Kind-specific segments, slack calculation, and optional trailing text preview.
        let mut slack_v: Option<f64> = None;
        let mut slack_h: Option<f64> = None;
        let mut text_preview: Option<String> = None;

        match &node.kind {
            BoundNode::Box(bound_box) => {
                if let Some(anchor) = &bound_box.anchor {
                    let _ = write!(out, " | anchor={anchor}");
                }
                if let Some(inner_rect) = laid_out_box_inner_rect(&laid_out.kind) {
                    if inner_rect.size() != rect.size() {
                        let _ = write!(
                            out,
                            " | inner: {}x{}pt",
                            format_pt(inner_rect.width()),
                            format_pt(inner_rect.height()),
                        );
                    }
                    if let Some(child_id) = bound_box.child
                        && let Some(child_lo) = self.layout.node(child_id)
                    {
                        let avail = resolve_box_inner_avail(bound_box, inner_rect, enclosing_avail);
                        slack_v = Some(avail.height - f64::from(child_lo.rect.height().get()));
                    }
                }
                if bound_box.child.is_none()
                    && let Some(fill) = &bound_box.fill
                {
                    let _ = write!(out, " | fill={}", fill_kind_str(fill));
                }
            }
            BoundNode::Stack(stack) => {
                if stack.gap.is_positive() {
                    let _ = write!(out, " | gap: {}pt", format_pt(stack.gap));
                }
                if stack.justify != Justify::Start {
                    let _ = write!(out, " | justify: {}", justify_str(stack.justify));
                }
                if stack.align != Align::Start {
                    let _ = write!(out, " | align: {}", align_str(stack.align));
                }
                let avail_h =
                    enclosing_avail.map_or_else(|| f64::from(rect.height().get()), |a| a.height);
                slack_v = Some(avail_h - f64::from(content_size.height().get()));
            }
            BoundNode::Row(row) => {
                if row.gap.is_positive() {
                    let _ = write!(out, " | gap: {}pt", format_pt(row.gap));
                }
                if row.justify != Justify::Start {
                    let _ = write!(out, " | justify: {}", justify_str(row.justify));
                }
                if row.valign != Align::Start {
                    let _ = write!(out, " | valign: {}", align_str(row.valign));
                }
                let avail_w =
                    enclosing_avail.map_or_else(|| f64::from(rect.width().get()), |a| a.width);
                let avail_h =
                    enclosing_avail.map_or_else(|| f64::from(rect.height().get()), |a| a.height);
                slack_h = Some(avail_w - f64::from(content_size.width().get()));
                slack_v = Some(avail_h - f64::from(content_size.height().get()));
            }
            BoundNode::Grid(grid) => {
                if let Some(laid_out_grid) = laid_out_grid_payload(&laid_out.kind) {
                    let _ = write!(
                        out,
                        " | cols: {}",
                        format_rle_pts(&laid_out_grid.col_widths)
                    );
                    let _ = write!(out, " | rows: {}", format_grid_rows(&laid_out_grid.rows));
                }
                if grid.col_gap.is_positive() {
                    let _ = write!(out, " | colGap: {}pt", format_pt(grid.col_gap));
                }
                if grid.row_gap.is_positive() {
                    let _ = write!(out, " | rowGap: {}pt", format_pt(grid.row_gap));
                }
                if grid.align != Align::Start {
                    let _ = write!(out, " | align: {}", align_str(grid.align));
                }
                if grid.valign != Align::Start {
                    let _ = write!(out, " | valign: {}", align_str(grid.valign));
                }
            }
            BoundNode::Layer(layer) => {
                let _ = write!(out, " | layers: {}", layer.children.len());
            }
            BoundNode::Diagram(diagram) => {
                let _ = write!(out, " | connectors: {}", diagram.connectors.len());
                if let Some(laid_out_diagram) = laid_out_diagram_payload(&laid_out.kind) {
                    let _ = write!(out, " | anchors: {}", laid_out_diagram.anchor_count);
                    if !laid_out_diagram.collisions.is_empty() {
                        let _ = write!(out, " | collisions: {}", laid_out_diagram.collisions.len());
                    }
                }
            }
            BoundNode::Text(bound_text) => {
                let _ = write!(out, " | {}", bound_text.text_style);
                if let Some(paragraph) = laid_out_text_payload(&laid_out.kind) {
                    let _ = write!(out, " | {}L", paragraph.lines.len());
                    text_preview = Some(format_text_preview(&paragraph.text));
                }
                let avail_h =
                    enclosing_avail.map_or_else(|| f64::from(rect.height().get()), |a| a.height);
                slack_v = Some(avail_h - f64::from(content_size.height().get()));
            }
            BoundNode::List(bound_list) => {
                let _ = write!(out, " | {}", list_marker_str(&bound_list.marker));
                if let Some(laid_out_list) = laid_out_list_payload(&laid_out.kind) {
                    let item_count = laid_out_list.items.len();
                    let line_count: usize = laid_out_list
                        .items
                        .iter()
                        .map(|item| item.paragraph.lines.len().max(1))
                        .sum();
                    let _ = write!(out, " | {item_count} items, {line_count}L");
                }
                let avail_h =
                    enclosing_avail.map_or_else(|| f64::from(rect.height().get()), |a| a.height);
                slack_v = Some(avail_h - f64::from(content_size.height().get()));
            }
            BoundNode::Table(bound_table) => {
                let _ = write!(out, " | {}", bound_table.table_style);
                if let Some(laid_out_table) = laid_out_table_payload(&laid_out.kind) {
                    let col_count = bound_table.columns.len();
                    let total_rows = laid_out_table.rows.len();
                    let header_rows = laid_out_table
                        .rows
                        .iter()
                        .filter(|row| match row.kind {
                            BoundTableRowKind::Header => true,
                            BoundTableRowKind::Data
                            | BoundTableRowKind::Section
                            | BoundTableRowKind::Subtotal
                            | BoundTableRowKind::Total => false,
                        })
                        .count();
                    let body_rows = total_rows.saturating_sub(header_rows);
                    let col_widths: Vec<Pt> = laid_out_table
                        .col_starts
                        .iter()
                        .zip(&laid_out_table.col_ends)
                        .map(|(&start, &end)| {
                            end.checked_sub(start).map_or(Pt::ZERO, |d| d.max(Pt::ZERO))
                        })
                        .collect();
                    let _ = write!(
                        out,
                        " | {col_count}c x {total_rows}r ({header_rows}h+{body_rows}b) | cols: {}",
                        format_rle_pts(&col_widths)
                    );

                    let mut wrapped_cells = 0_usize;
                    let mut max_lines = 0_usize;
                    for row in &laid_out_table.rows {
                        for cell in &row.cells {
                            let lines = cell.paragraph.lines.len();
                            if lines > 1 {
                                wrapped_cells += 1;
                                max_lines = max_lines.max(lines);
                            }
                        }
                    }
                    if wrapped_cells > 0 {
                        let _ = write!(out, " | wrap: {wrapped_cells} cells (max {max_lines}L)");
                    }
                }
                let avail_h =
                    enclosing_avail.map_or_else(|| f64::from(rect.height().get()), |a| a.height);
                slack_v = Some(avail_h - f64::from(content_size.height().get()));
            }
            BoundNode::Image(bound_image) => {
                if let Some(asset) = self.doc.image(bound_image.asset_id) {
                    let _ = write!(
                        out,
                        " | key=\"{}\" | {} {}x{}",
                        asset.key,
                        image_format_str(asset.format),
                        format_pt_f64(asset.natural_width),
                        format_pt_f64(asset.natural_height),
                    );
                }
                let draw_rect = laid_out_image_draw_rect(&laid_out.kind);
                write_image_fit_segment(out, bound_image.fit, rect, draw_rect);
                let avail_h =
                    enclosing_avail.map_or_else(|| f64::from(rect.height().get()), |a| a.height);
                slack_v = Some(avail_h - f64::from(content_size.height().get()));
            }
            BoundNode::Chart(bound_chart) => {
                let _ = write!(out, " | {}", bound_chart.spec.preset_name());
                if let Some(scene) = laid_out_chart_scene(&laid_out.kind) {
                    let _ = write!(
                        out,
                        " | plotBox: {}x{}pt",
                        format_pt(scene.plot_box.width()),
                        format_pt(scene.plot_box.height()),
                    );
                    let is_unbounded = self
                        .diag_codes(node.id)
                        .is_some_and(|codes| codes.contains(&DiagnosticCode::UnboundedSize));
                    let has_nonzero_viewport =
                        scene.viewport.width() != Pt::ZERO || scene.viewport.height() != Pt::ZERO;
                    if !is_unbounded && has_nonzero_viewport {
                        let vw = f64::from(scene.viewport.width().get());
                        let vh = f64::from(scene.viewport.height().get());
                        let left = f64::from(scene.plot_box.x().get());
                        let top = f64::from(scene.plot_box.y().get());
                        let right = (vw - left - f64::from(scene.plot_box.width().get())).max(0.0);
                        let bottom = (vh - top - f64::from(scene.plot_box.height().get())).max(0.0);
                        let _ = write!(
                            out,
                            " (L{} T{} R{} B{})",
                            format_pt_f64(left),
                            format_pt_f64(top),
                            format_pt_f64(right),
                            format_pt_f64(bottom),
                        );
                    }
                    if let Some(domains) = scene.domains {
                        match domains {
                            ChartResolvedDomains::Vertical { y, y2 } => {
                                write_domain_bounds_segment(out, "y", y);
                                if let Some(y2) = y2 {
                                    write_domain_bounds_segment(out, "y2", y2);
                                }
                            }
                            ChartResolvedDomains::Horizontal { x } => {
                                write_domain_bounds_segment(out, "x", x);
                            }
                            ChartResolvedDomains::Xy {
                                x,
                                y,
                                x_scale,
                                y_scale,
                            } => {
                                let x_label = match x_scale {
                                    NumericScaleKind::Linear => "x",
                                    NumericScaleKind::Log10 => "x(log10)",
                                };
                                let y_label = match y_scale {
                                    NumericScaleKind::Linear => "y",
                                    NumericScaleKind::Log10 => "y(log10)",
                                };
                                write_domain_bounds_segment(out, x_label, x);
                                write_domain_bounds_segment(out, y_label, y);
                            }
                        }
                    }
                    if let Some(ticks) = scene.category_ticks {
                        let _ = write!(out, " | xTicks: {}/{}", ticks.rendered(), ticks.total());
                    }
                    if let Some(legend) = scene.legend {
                        write_chart_legend_segment(out, legend);
                    }
                    if let Some(val_labels) = scene.value_labels {
                        let _ = write!(
                            out,
                            " | valLabels: {}in/{}out",
                            val_labels.inside(),
                            val_labels.outside(),
                        );
                    }
                    if let Some(stats) = scene.segment_labels {
                        let _ = write!(out, " | segLabels: {}/{}", stats.fitted(), stats.drawn());
                    }
                    if let Some(end_labels) = scene.end_labels {
                        let _ = write!(out, " | endLabels: {}", end_labels.total());
                        if end_labels.displaced() > 0 {
                            let _ = write!(
                                out,
                                " ({} displaced, max {}pt)",
                                end_labels.displaced(),
                                format_pt(end_labels.max_shift()),
                            );
                        }
                    }
                    if let Some(stacked_area) = scene.stacked_area {
                        let _ = write!(
                            out,
                            " | minBand: {}pt",
                            format_pt(stacked_area.min_series_peak_height()),
                        );
                    }
                    if let Some(polar) = scene.polar {
                        let _ = write!(out, " | r: {}pt", format_pt(polar.radius()));
                        if let Some(labels) = polar.slice_labels() {
                            let _ = write!(
                                out,
                                " | sliceLabels: {}in/{}out",
                                labels.inside(),
                                labels.outside()
                            );
                        }
                    }
                    if let Some(sankey) = scene.sankey {
                        let _ = write!(
                            out,
                            " | stages: {} | nodes: {} | links: {} | colGap: {}pt | minNode: {}pt",
                            sankey.stages(),
                            sankey.nodes(),
                            sankey.links(),
                            format_pt(sankey.col_gap()),
                            format_pt(sankey.min_node_height()),
                        );
                        if let Some(disp) = sankey.displaced_labels() {
                            if let Some(min_gap) = disp.min_interior_gap() {
                                let _ = write!(out, " | minLabelGap: {}pt", format_pt(min_gap));
                            }
                            if disp.displaced() > 0 {
                                let _ = write!(
                                    out,
                                    " | displaced: {}/{} (max {}pt)",
                                    disp.displaced(),
                                    sankey.nodes(),
                                    format_pt(disp.max_shift()),
                                );
                            }
                        }
                        if sankey.skip_occlusions() > 0 {
                            let _ = write!(out, " | skipOcclusions: {}", sankey.skip_occlusions());
                        }
                    }
                    if let Some(treemap) = &scene.treemap {
                        match treemap.tiling() {
                            TreemapTiling::Squarified => {}
                            TreemapTiling::Columns => out.push_str(" | tiling: columns"),
                        }
                        if let Some((fitted, total)) = treemap.group_totals() {
                            let _ = write!(out, " | groupTotals: {fitted}/{total}");
                        }
                        if let (Some(groups), Some(groups_drawn)) =
                            (treemap.groups(), treemap.groups_drawn())
                        {
                            if groups_drawn < groups {
                                let _ = write!(out, " | groups: {groups_drawn}/{groups} drawn");
                            } else {
                                let _ = write!(out, " | groups: {groups}");
                            }
                        }
                        if treemap.tiles_drawn() < treemap.tiles() {
                            let _ = write!(
                                out,
                                " | tiles: {}/{} drawn",
                                treemap.tiles_drawn(),
                                treemap.tiles(),
                            );
                        } else {
                            let _ = write!(out, " | tiles: {}", treemap.tiles());
                        }
                        if let (Some(groups), Some(group_labels)) =
                            (treemap.groups(), treemap.group_labels())
                        {
                            write_treemap_label_breakdown(out, "groupLabels", groups, group_labels);
                        }
                        if let Some(tile_labels) = treemap.tile_labels() {
                            write_treemap_label_breakdown(
                                out,
                                "tileLabels",
                                treemap.tiles(),
                                tile_labels,
                            );
                        }
                        if let Some(min_tile_dim) = treemap.min_tile_dim() {
                            let _ = write!(out, " | minTile: {}pt", format_pt(min_tile_dim));
                        }
                    }
                    match scene.compact_mode {
                        ChartCompactMode::Regular => {}
                        ChartCompactMode::Narrow => out.push_str(" | compact(narrow)"),
                        ChartCompactMode::Short => out.push_str(" | compact(short)"),
                        ChartCompactMode::NarrowAndShort => {
                            out.push_str(" | compact(narrow, short)");
                        }
                    }
                    match scene.clip_state {
                        ChartClipState::Unclipped => {}
                        ChartClipState::Clipped => out.push_str(" | clipped"),
                    }
                }
                let avail_h =
                    enclosing_avail.map_or_else(|| f64::from(rect.height().get()), |a| a.height);
                slack_v = Some(avail_h - f64::from(content_size.height().get()));
            }
            BoundNode::Rule(bound_rule) => {
                let _ = write!(
                    out,
                    " | {} {}pt",
                    direction_str(bound_rule.direction),
                    format_pt(bound_rule.weight),
                );
                match bound_rule.style {
                    StrokeStyle::Solid => {}
                    StrokeStyle::Dashed => out.push_str(" dashed"),
                    StrokeStyle::Dotted => out.push_str(" dotted"),
                }
                write_arrows_segment(out, bound_rule.start_arrow, bound_rule.end_arrow);
            }
        }

        // Suffix 1: `| slack: ...`
        write_slack_segment(out, slack_v, slack_h);

        // Suffix 2: `| overflow: ...`
        let over_h = f64::from(content_size.width().get()) - f64::from(rect.width().get());
        let over_v = f64::from(content_size.height().get()) - f64::from(rect.height().get());
        write_overflow_segment(out, over_h, over_v);

        // Suffix 3: `| !<CODE1>, !<CODE2>`
        if let Some(codes) = self.diag_codes(node.id) {
            out.push_str(" | ");
            for (idx, &code) in codes.iter().enumerate() {
                if idx > 0 {
                    out.push_str(", ");
                }
                out.push('!');
                out.push_str(code.as_str());
            }
        }

        // Suffix 4: `| "<preview>"` (`text` leaves only)
        if let Some(preview) = text_preview {
            let _ = write!(out, " | \"{preview}\"");
        }

        out.push('\n');

        // Recurse into children.
        let child_depth = depth + 1;
        match &node.kind {
            BoundNode::Box(bound_box) => {
                if let Some(child_id) = bound_box.child {
                    self.render_node(
                        out,
                        NodeRenderArgs {
                            node_id: child_id,
                            depth: child_depth,
                            slot_tag: None,
                            parent_theme: &node.active_theme,
                            enclosing_avail: None,
                        },
                    );
                }
            }
            BoundNode::Stack(stack) => {
                for item in &stack.children {
                    let tag = format_flex_slot_tag(item.size);
                    self.render_node(
                        out,
                        NodeRenderArgs {
                            node_id: item.node,
                            depth: child_depth,
                            slot_tag: tag.as_deref(),
                            parent_theme: &node.active_theme,
                            enclosing_avail: None,
                        },
                    );
                }
            }
            BoundNode::Row(row) => {
                for item in &row.children {
                    let tag = format_flex_slot_tag(item.size);
                    self.render_node(
                        out,
                        NodeRenderArgs {
                            node_id: item.node,
                            depth: child_depth,
                            slot_tag: tag.as_deref(),
                            parent_theme: &node.active_theme,
                            enclosing_avail: None,
                        },
                    );
                }
            }
            BoundNode::Grid(grid) => {
                let placements = laid_out_grid_payload(&laid_out.kind)
                    .map(|g| g.item_placements.as_slice())
                    .unwrap_or(&[]);
                match &grid.items {
                    ValidatedGridItems::Pinned(items) => {
                        for (idx, item) in items.iter().enumerate() {
                            let placement = placements
                                .get(idx)
                                .copied()
                                .unwrap_or(LaidOutGridItemPlacement::OutOfBounds);
                            self.render_grid_child(
                                out,
                                item.node,
                                placement,
                                child_depth,
                                &node.active_theme,
                            );
                        }
                    }
                    ValidatedGridItems::Auto(items) => {
                        for (idx, item) in items.iter().enumerate() {
                            let placement = placements
                                .get(idx)
                                .copied()
                                .unwrap_or(LaidOutGridItemPlacement::OutOfBounds);
                            self.render_grid_child(
                                out,
                                item.node,
                                placement,
                                child_depth,
                                &node.active_theme,
                            );
                        }
                    }
                }
            }
            BoundNode::Layer(layer) => {
                for item in &layer.children {
                    self.render_node(
                        out,
                        NodeRenderArgs {
                            node_id: item.node,
                            depth: child_depth,
                            slot_tag: None,
                            parent_theme: &node.active_theme,
                            enclosing_avail: None,
                        },
                    );
                }
            }
            BoundNode::Diagram(diagram) => {
                self.render_node(
                    out,
                    NodeRenderArgs {
                        node_id: diagram.child,
                        depth: child_depth,
                        slot_tag: None,
                        parent_theme: &node.active_theme,
                        enclosing_avail,
                    },
                );
                let laid_out_diagram = laid_out_diagram_payload(&laid_out.kind);
                let mut colliding_connectors: BTreeSet<usize> = BTreeSet::new();
                if let Some(laid_diag) = laid_out_diagram {
                    for collision in &laid_diag.collisions {
                        match collision {
                            LaidOutConnectorCollision::SegmentObstacle {
                                connector_index, ..
                            } => {
                                colliding_connectors.insert(*connector_index);
                            }
                            LaidOutConnectorCollision::LabelObstacle { .. }
                            | LaidOutConnectorCollision::LabelLabel { .. } => {}
                        }
                    }
                }
                let label_depth = child_depth + 1;
                for (conn_idx, connector) in diagram.connectors.iter().enumerate() {
                    let laid_conn = laid_out_diagram.and_then(|d| d.connectors.get(conn_idx));
                    let has_seg_collision = colliding_connectors.contains(&conn_idx);
                    for _ in 0..(child_depth * 2) {
                        out.push(' ');
                    }
                    match connector {
                        BoundConnector::Edge(edge) => {
                            let _ = write!(out, "- [conn {conn_idx}] `edge` ");
                            write_port(out, &edge.from);
                            out.push_str(" -> ");
                            write_port(out, &edge.to);
                            out.push_str(" | ");
                            write_edge_route(out, edge.route);
                            let mut has_overflow = false;
                            if let Some(LaidOutConnector::Edge {
                                from_point,
                                to_point,
                                projected,
                                overflowed,
                                render_points,
                                label_nodes: _,
                            }) = laid_conn
                            {
                                has_overflow = *overflowed;
                                if *projected {
                                    out.push_str(" (projected)");
                                }
                                let _ = write!(
                                    out,
                                    " | ({},{}) -> ({},{}) | ",
                                    format_pt(from_point.x),
                                    format_pt(from_point.y),
                                    format_pt(to_point.x),
                                    format_pt(to_point.y),
                                );
                                if render_points.len() < 2 {
                                    out.push_str("collapsed");
                                } else if render_points.len() == 2 {
                                    out.push_str("1 seg");
                                } else {
                                    let seg_count = render_points.len() - 1;
                                    let _ = write!(out, "{seg_count} segs via ");
                                    for (idx, pt) in
                                        render_points[1..render_points.len() - 1].iter().enumerate()
                                    {
                                        if idx > 0 {
                                            out.push_str(", ");
                                        }
                                        let _ = write!(
                                            out,
                                            "({},{})",
                                            format_pt(pt.x),
                                            format_pt(pt.y),
                                        );
                                    }
                                }
                            }
                            write_arrows_segment(out, edge.start_arrow, edge.end_arrow);
                            write_connector_diag_suffix(
                                out,
                                ConnectorDiagFlags {
                                    has_overflow,
                                    has_collision: has_seg_collision,
                                },
                            );
                            out.push('\n');

                            for (label_idx, label) in edge.labels.iter().enumerate() {
                                let tag = format!("[conn {conn_idx} label {label_idx}]");
                                self.render_node(
                                    out,
                                    NodeRenderArgs {
                                        node_id: label.node,
                                        depth: label_depth,
                                        slot_tag: Some(&tag),
                                        parent_theme: &node.active_theme,
                                        enclosing_avail: None,
                                    },
                                );
                            }
                        }
                        BoundConnector::Bus(bus) => {
                            let _ = write!(out, "- [conn {conn_idx}] `bus` ");
                            write_port(out, &bus.from);
                            out.push_str(" -> [");
                            for (b_idx, branch) in
                                bus.branches.iter().take(MAX_BUS_BRANCH_PREVIEW).enumerate()
                            {
                                if b_idx > 0 {
                                    out.push_str(", ");
                                }
                                write_port(out, &branch.to);
                            }
                            if bus.branches.len() > MAX_BUS_BRANCH_PREVIEW {
                                let rest = bus.branches.len() - MAX_BUS_BRANCH_PREVIEW;
                                let _ = write!(out, ", +{rest} more");
                            }
                            out.push_str("] | ");
                            write_elbow_bend(out, bus.bend);
                            let mut has_overflow = false;
                            if let Some(LaidOutConnector::Bus {
                                from_point,
                                branch_points: _,
                                bar_coord,
                                overflowed,
                                trunk,
                                crossbar,
                                drops,
                                trunk_label_nodes: _,
                                branch_label_nodes: _,
                            }) = laid_conn
                            {
                                has_overflow = *overflowed;
                                let bar_axis = match bus.from.side {
                                    PortSide::Top | PortSide::Bottom => 'y',
                                    PortSide::Left | PortSide::Right => 'x',
                                };
                                let _ = write!(
                                    out,
                                    " | ({},{}) bar {bar_axis}={}pt",
                                    format_pt(from_point.x),
                                    format_pt(from_point.y),
                                    format_pt(*bar_coord),
                                );
                                if let Some((ca, cb)) = *crossbar {
                                    let (lo, hi) = match bus.from.side {
                                        PortSide::Top | PortSide::Bottom => {
                                            (ca.x.min(cb.x), ca.x.max(cb.x))
                                        }
                                        PortSide::Left | PortSide::Right => {
                                            (ca.y.min(cb.y), ca.y.max(cb.y))
                                        }
                                    };
                                    let _ = write!(out, " [{}..{}]", format_pt(lo), format_pt(hi));
                                }
                                let total = 2 + bus.branches.len();
                                let drawn = usize::from(trunk.is_some())
                                    + usize::from(crossbar.is_some())
                                    + drops.iter().filter(|d| d.is_some()).count();
                                let _ = write!(out, " | {drawn}/{total} segs");
                            }
                            write_arrows_segment(out, bus.start_arrow, bus.end_arrow);
                            write_connector_diag_suffix(
                                out,
                                ConnectorDiagFlags {
                                    has_overflow,
                                    has_collision: has_seg_collision,
                                },
                            );
                            out.push('\n');

                            for (label_idx, label) in bus.labels.iter().enumerate() {
                                let tag = format!("[conn {conn_idx} label {label_idx}]");
                                self.render_node(
                                    out,
                                    NodeRenderArgs {
                                        node_id: label.node,
                                        depth: label_depth,
                                        slot_tag: Some(&tag),
                                        parent_theme: &node.active_theme,
                                        enclosing_avail: None,
                                    },
                                );
                            }
                            for (branch_idx, branch) in bus.branches.iter().enumerate() {
                                for (label_idx, label) in branch.labels.iter().enumerate() {
                                    let tag = format!(
                                        "[conn {conn_idx} branch {branch_idx} label {label_idx}]"
                                    );
                                    self.render_node(
                                        out,
                                        NodeRenderArgs {
                                            node_id: label.node,
                                            depth: label_depth,
                                            slot_tag: Some(&tag),
                                            parent_theme: &node.active_theme,
                                            enclosing_avail: None,
                                        },
                                    );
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

    fn render_grid_child(
        &self,
        out: &mut String,
        child_id: NodeId,
        placement: LaidOutGridItemPlacement,
        depth: usize,
        parent_theme: &ThemeId,
    ) {
        let (tag, avail) = match placement {
            LaidOutGridItemPlacement::Placed {
                col,
                row,
                col_span,
                row_span,
                cell_size,
            } => {
                let tag = if col_span == 1 && row_span == 1 {
                    format!("[{col},{row}]")
                } else {
                    format!("[{col},{row} {col_span}x{row_span}]")
                };
                (tag, Some(AvailSize::from_size(cell_size)))
            }
            LaidOutGridItemPlacement::OutOfBounds => ("[oob]".to_owned(), None),
        };
        self.render_node(
            out,
            NodeRenderArgs {
                node_id: child_id,
                depth,
                slot_tag: Some(&tag),
                parent_theme,
                enclosing_avail: avail,
            },
        );
    }
}

fn write_domain_bounds_segment(out: &mut String, label: &str, bounds: ChartAxisBounds) {
    let _ = write!(out, " | {label}: [");
    write_domain_bound(out, bounds.min());
    out.push_str(", ");
    write_domain_bound(out, bounds.max());
    out.push(']');
}

fn write_chart_legend_segment(out: &mut String, legend: ChartLegendStats) {
    match legend {
        ChartLegendStats::External { loc, rows } => {
            let loc_str = match loc {
                ChartExternalLegendLoc::Top => "top",
                ChartExternalLegendLoc::Bottom => "bottom",
                ChartExternalLegendLoc::Right => "right",
            };
            let _ = write!(out, " | legend: {loc_str} ({}r)", rows.get());
        }
        ChartLegendStats::Corner {
            loc,
            overlaps_series,
        } => {
            let loc_str = match loc {
                ChartCornerLegendLoc::UpperLeft => "upperLeft",
                ChartCornerLegendLoc::UpperRight => "upperRight",
                ChartCornerLegendLoc::LowerLeft => "lowerLeft",
                ChartCornerLegendLoc::LowerRight => "lowerRight",
            };
            let _ = write!(out, " | legend: {loc_str}");
            if overlaps_series {
                out.push_str(" (overlaps series)");
            }
        }
    }
}

fn write_treemap_label_breakdown(
    out: &mut String,
    cue: &str,
    total: usize,
    breakdown: &ChartTreemapLabelBreakdown,
) {
    let _ = write!(out, " | {cue}: {}/{total}", breakdown.fitted());
    if breakdown.name_only() == 0 && breakdown.omitted_total() == 0 {
        return;
    }
    out.push_str(" (");
    let has_tier_split = breakdown.name_only() > 0;
    if has_tier_split {
        let _ = write!(
            out,
            "{} full, {} name-only",
            breakdown.full(),
            breakdown.name_only(),
        );
    }
    if breakdown.omitted_total() > 0 {
        if has_tier_split {
            out.push_str("; ");
        }
        out.push_str("omitted: ");
        for (idx, item) in breakdown.top_omitted().iter().enumerate() {
            if idx > 0 {
                out.push_str(", ");
            }
            let label = truncate_inline_text(item.label(), MAX_COLLISION_TEXT_CHARS);
            let _ = write!(out, "\"{label}\" ");
            write_treemap_share_pct(out, item.share());
        }
        let rest = breakdown
            .omitted_total()
            .saturating_sub(breakdown.top_omitted().len());
        if rest > 0 {
            let _ = write!(out, ", +{rest} more");
        }
    }
    out.push(')');
}

fn write_treemap_share_pct(out: &mut String, share: f64) {
    let tenths = (share * 1000.0).round() as u64;
    if tenths == 0 {
        out.push_str("<0.1%");
    } else {
        let _ = write!(out, "{}.{}%", tenths / 10, tenths % 10);
    }
}

fn write_domain_bound(out: &mut String, value: f64) {
    let v = if value == 0.0 { 0.0 } else { value };
    let abs = v.abs();
    if abs >= DOMAIN_SCIENTIFIC_MAX_ABS || (abs > 0.0 && abs < DOMAIN_SCIENTIFIC_MIN_ABS) {
        let _ = write!(out, "{v:e}");
    } else {
        let _ = write!(out, "{v}");
    }
}

fn write_image_fit_segment(out: &mut String, fit: ImageFit, rect: Rect, draw_rect: Option<Rect>) {
    match fit {
        ImageFit::Cover => {
            out.push_str(" | fit=cover");
            if let Some(draw) = draw_rect {
                let over_w = f64::from(draw.width().get()) - f64::from(rect.width().get());
                let over_h = f64::from(draw.height().get()) - f64::from(rect.height().get());
                if over_w > IMAGE_CUE_EPS_PT || over_h > IMAGE_CUE_EPS_PT {
                    out.push_str(" (cropped)");
                }
            }
        }
        ImageFit::Contain => {
            out.push_str(" | fit=contain");
            if let Some(draw) = draw_rect {
                let under_w = f64::from(rect.width().get()) - f64::from(draw.width().get());
                let under_h = f64::from(rect.height().get()) - f64::from(draw.height().get());
                if under_w > IMAGE_CUE_EPS_PT || under_h > IMAGE_CUE_EPS_PT {
                    let _ = write!(
                        out,
                        " (draw {}x{}pt)",
                        format_pt(draw.width()),
                        format_pt(draw.height()),
                    );
                }
            }
        }
        ImageFit::Fill => {
            out.push_str(" | fit=fill");
        }
    }
}

fn write_slack_segment(out: &mut String, slack_v: Option<f64>, slack_h: Option<f64>) {
    let v = slack_v.and_then(|val| format_positive_delta(val, SLACK_THRESHOLD_PT));
    let h = slack_h.and_then(|val| format_positive_delta(val, SLACK_THRESHOLD_PT));
    match (v, h) {
        (Some(v_str), Some(h_str)) => {
            let _ = write!(out, " | slack: +{v_str}pt v, +{h_str}pt h");
        }
        (Some(v_str), None) => {
            let _ = write!(out, " | slack: +{v_str}pt v");
        }
        (None, Some(h_str)) => {
            let _ = write!(out, " | slack: +{h_str}pt h");
        }
        (None, None) => {}
    }
}

fn write_overflow_segment(out: &mut String, over_h: f64, over_v: f64) {
    let h = format_positive_delta(over_h, OVERFLOW_THRESHOLD_PT);
    let v = format_positive_delta(over_v, OVERFLOW_THRESHOLD_PT);
    match (h, v) {
        (Some(h_str), Some(v_str)) => {
            let _ = write!(out, " | overflow: +{h_str}pt h, +{v_str}pt v");
        }
        (Some(h_str), None) => {
            let _ = write!(out, " | overflow: +{h_str}pt h");
        }
        (None, Some(v_str)) => {
            let _ = write!(out, " | overflow: +{v_str}pt v");
        }
        (None, None) => {}
    }
}

fn format_flex_slot_tag(size: ValidatedSlotSize) -> Option<String> {
    match size {
        ValidatedSlotSize::Auto => None,
        ValidatedSlotSize::Flex(weight) => {
            let normalized = if weight == 0.0 { 0.0 } else { weight };
            Some(format!("[flex({normalized})]"))
        }
    }
}

pub(super) fn format_rle_pts(values: &[Pt]) -> String {
    let mut out = String::new();
    let mut current: Option<String> = None;
    let mut run_len = 0_usize;

    for &val in values {
        let formatted = format_pt(val);
        if current.as_deref() == Some(formatted.as_str()) {
            run_len += 1;
        } else {
            if let Some(prev) = current.take() {
                push_rle_run(&mut out, &prev, run_len);
            }
            current = Some(formatted);
            run_len = 1;
        }
    }
    if let Some(prev) = current {
        push_rle_run(&mut out, &prev, run_len);
    }

    out
}

fn push_rle_run(out: &mut String, formatted: &str, count: usize) {
    if !out.is_empty() {
        out.push_str(", ");
    }
    if count > 1 {
        let _ = write!(out, "{count}x{formatted}pt");
    } else {
        let _ = write!(out, "{formatted}pt");
    }
}

fn format_grid_rows(rows: &LaidOutGridRows) -> String {
    match rows {
        LaidOutGridRows::Explicit(heights) => {
            if heights.is_empty() {
                "0".to_owned()
            } else {
                format_rle_pts(heights)
            }
        }
        LaidOutGridRows::Implicit(map) => {
            if map.is_empty() {
                return "0".to_owned();
            }
            let dense_from_zero = map
                .keys()
                .enumerate()
                .all(|(idx, &row_idx)| usize::try_from(row_idx).ok() == Some(idx));
            if dense_from_zero {
                let heights: Vec<Pt> = map.values().copied().collect();
                format_rle_pts(&heights)
            } else {
                let mut out = String::new();
                for (idx, (&row_idx, &height)) in map.iter().enumerate() {
                    if idx > 0 {
                        out.push_str(", ");
                    }
                    let _ = write!(out, "r{row_idx}:{}pt", format_pt(height));
                }
                out
            }
        }
    }
}

pub(super) fn format_text_preview(raw: &str) -> String {
    truncate_inline_text(raw, MAX_PREVIEW_CHARS)
}

const fn fill_kind_str(fill: &BoundFill) -> &'static str {
    match fill {
        BoundFill::Solid(_) => "solid",
        BoundFill::LinearGradient { .. } => "gradient",
    }
}

const fn align_str(align: Align) -> &'static str {
    match align {
        Align::Start => "start",
        Align::Center => "center",
        Align::End => "end",
        Align::Stretch => "stretch",
    }
}

const fn justify_str(justify: Justify) -> &'static str {
    match justify {
        Justify::Start => "start",
        Justify::Center => "center",
        Justify::End => "end",
        Justify::SpaceBetween => "space-between",
    }
}

const fn direction_str(direction: Direction) -> &'static str {
    match direction {
        Direction::Horizontal => "horizontal",
        Direction::Vertical => "vertical",
    }
}

const fn arrow_head_str(arrow: ArrowHead) -> Option<&'static str> {
    match arrow {
        ArrowHead::None => None,
        ArrowHead::Triangle => Some("triangle"),
    }
}

fn write_port(out: &mut String, port: &ValidatedPort) {
    let _ = write!(out, "{}.{}", port.anchor, port.side.as_str());
    if let Some(at) = port.at {
        let _ = write!(out, "@{}", normalize_f32_zero(at));
    }
}

fn write_elbow_bend(out: &mut String, bend: ValidatedElbowBend) {
    match bend {
        ValidatedElbowBend::Ratio(r) => {
            let _ = write!(out, "ratio={}", normalize_f32_zero(r));
        }
        ValidatedElbowBend::Offset(d) => {
            let _ = write!(out, "offset={}pt", format_pt(d));
        }
    }
}

fn write_edge_route(out: &mut String, route: ValidatedEdgeRoute) {
    match route {
        ValidatedEdgeRoute::Straight => out.push_str("straight"),
        ValidatedEdgeRoute::ElbowPerpendicular => out.push_str("elbow"),
        ValidatedEdgeRoute::ElbowOpposite(bend) => {
            out.push_str("elbow(");
            write_elbow_bend(out, bend);
            out.push(')');
        }
        ValidatedEdgeRoute::Corridor { clearance } => {
            let _ = write!(out, "corridor({}pt)", format_pt(clearance));
        }
    }
}

fn attach_label_label_collision_codes(
    doc: &BoundDocument,
    layout: &LaidOutDocument,
    node_diag_codes: &mut [IndexSet<DiagnosticCode>],
) {
    for node in doc.nodes() {
        match &node.kind {
            BoundNode::Diagram(_) => {}
            BoundNode::Box(_)
            | BoundNode::Stack(_)
            | BoundNode::Row(_)
            | BoundNode::Grid(_)
            | BoundNode::Layer(_)
            | BoundNode::Text(_)
            | BoundNode::List(_)
            | BoundNode::Table(_)
            | BoundNode::Image(_)
            | BoundNode::Chart(_)
            | BoundNode::Rule(_) => continue,
        }
        let Some(laid_out) = layout.node(node.id) else {
            continue;
        };
        let Some(laid_diag) = laid_out_diagram_payload(&laid_out.kind) else {
            continue;
        };
        for collision in &laid_diag.collisions {
            match collision {
                LaidOutConnectorCollision::LabelLabel {
                    connector_a: _,
                    label_a,
                    rect_a: _,
                    connector_b: _,
                    label_b,
                    rect_b: _,
                    overlap_rect: _,
                } => {
                    if let Some(set) = node_diag_codes.get_mut(label_a.as_usize()) {
                        set.insert(DiagnosticCode::ConnectorCollision);
                    }
                    if let Some(set) = node_diag_codes.get_mut(label_b.as_usize()) {
                        set.insert(DiagnosticCode::ConnectorCollision);
                    }
                }
                LaidOutConnectorCollision::SegmentObstacle { .. }
                | LaidOutConnectorCollision::LabelObstacle { .. } => {}
            }
        }
    }
}

struct ConnectorDiagFlags {
    has_overflow: bool,
    has_collision: bool,
}

fn write_connector_diag_suffix(out: &mut String, flags: ConnectorDiagFlags) {
    match (flags.has_overflow, flags.has_collision) {
        (false, false) => {}
        (true, false) => out.push_str(" | !OVERFLOW"),
        (false, true) => out.push_str(" | !CONNECTOR_COLLISION"),
        (true, true) => out.push_str(" | !OVERFLOW, !CONNECTOR_COLLISION"),
    }
}

fn write_arrows_segment(out: &mut String, start: ArrowHead, end: ArrowHead) {
    match (arrow_head_str(start), arrow_head_str(end)) {
        (None, None) => {}
        (Some(s), None) => {
            let _ = write!(out, " | arrows: start={s}");
        }
        (None, Some(e)) => {
            let _ = write!(out, " | arrows: end={e}");
        }
        (Some(s), Some(e)) => {
            let _ = write!(out, " | arrows: start={s}, end={e}");
        }
    }
}

const fn list_marker_str(marker: &BoundListMarker) -> &'static str {
    match marker {
        BoundListMarker::Disc { .. } => "disc",
        BoundListMarker::Square { .. } => "square",
        BoundListMarker::Dash { .. } => "dash",
        BoundListMarker::Number { .. } => "number",
    }
}

const fn image_format_str(format: ImageFormat) -> &'static str {
    match format {
        ImageFormat::Png => "PNG",
        ImageFormat::Jpeg => "JPEG",
        ImageFormat::Webp => "WebP",
        ImageFormat::Svg => "SVG",
    }
}

const fn laid_out_text_payload(kind: &LaidOutNodeKind) -> Option<&ShapedParagraph> {
    match kind {
        LaidOutNodeKind::Text(paragraph) => Some(paragraph),
        LaidOutNodeKind::Box { .. }
        | LaidOutNodeKind::Stack
        | LaidOutNodeKind::Row
        | LaidOutNodeKind::Grid(_)
        | LaidOutNodeKind::Layer
        | LaidOutNodeKind::Diagram(_)
        | LaidOutNodeKind::List(_)
        | LaidOutNodeKind::Table(_)
        | LaidOutNodeKind::Image { .. }
        | LaidOutNodeKind::Chart(_)
        | LaidOutNodeKind::Rule => None,
    }
}

const fn laid_out_list_payload(kind: &LaidOutNodeKind) -> Option<&LaidOutList> {
    match kind {
        LaidOutNodeKind::List(list) => Some(list),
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
    }
}

const fn laid_out_table_payload(kind: &LaidOutNodeKind) -> Option<&LaidOutTable> {
    match kind {
        LaidOutNodeKind::Table(table) => Some(table),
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
    }
}

const fn laid_out_image_draw_rect(kind: &LaidOutNodeKind) -> Option<Rect> {
    match kind {
        LaidOutNodeKind::Image { draw_rect } => Some(*draw_rect),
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
    }
}
